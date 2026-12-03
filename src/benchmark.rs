//! Built-in benchmark: a fixed fill-rate-heavy scene drawn for DURATION while sensors are sampled.
//! Same scene every run, so results compare on one machine; not against other tools.

use crate::sensors::Snapshot;
use eframe::egui::{self, Color32, Pos2, Rect, Ui, Vec2};
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

pub const DURATION: Duration = Duration::from_secs(30);
/// Scene size in points; fixed so the pixel workload does not depend on window size.
pub const SCENE: Vec2 = Vec2::new(1280.0, 720.0);
const LAYERS: usize = 300;

#[derive(Clone, Serialize, Deserialize)]
pub struct Run {
    pub unix_secs: u64,
    pub gpu: String,
    pub pixels_per_point: f32,
    pub fps_avg: f32,
    pub fps_1pct_low: f32,
    pub fps_min: f32,
    pub fps_max: f32,
    pub temp_avg: Option<f32>,
    pub temp_max: Option<f32>,
    pub power_avg: Option<f32>,
    pub power_max: Option<f32>,
    pub throttle_events: u32,
}

struct Active {
    start: Instant,
    last_frame: Instant,
    frame_secs: Vec<f32>,
    samples: Vec<Snapshot>,
}

#[derive(Default)]
pub struct Benchmark {
    active: Option<Active>,
}

impl Benchmark {
    pub fn running(&self) -> bool {
        self.active.is_some()
    }

    pub fn start(&mut self) {
        let now = Instant::now();
        self.active = Some(Active { start: now, last_frame: now, frame_secs: Vec::new(), samples: Vec::new() });
    }

    pub fn cancel(&mut self) {
        self.active = None;
    }

    pub fn on_sample(&mut self, s: &Snapshot) {
        if let Some(a) = &mut self.active {
            a.samples.push(s.clone());
        }
    }

    /// Draws one frame of the scene. Returns the finished run when time is up.
    pub fn frame(&mut self, ui: &mut Ui, gpu: &str) -> Option<Run> {
        let a = self.active.as_mut()?;
        let now = Instant::now();
        a.frame_secs.push(now.duration_since(a.last_frame).as_secs_f32());
        a.last_frame = now;
        let elapsed = now.duration_since(a.start);
        if elapsed >= DURATION {
            let run = summarize(a, gpu, ui.ctx().pixels_per_point());
            self.active = None;
            return Some(run);
        }

        let (rect, _) = ui.allocate_exact_size(SCENE, egui::Sense::hover());
        let painter = ui.painter_at(rect);
        let t = elapsed.as_secs_f32();
        for i in 0..LAYERS {
            let f = i as f32 / LAYERS as f32;
            let shift = (t * (0.4 + f) + f * 6.28).sin() * 60.0;
            let r = Rect::from_min_size(
                rect.min + Vec2::new(f * 300.0 + shift, f * 160.0 - shift * 0.5),
                SCENE * (0.5 + 0.5 * f),
            );
            let c = Color32::from_rgba_unmultiplied((255.0 * f) as u8, (120.0 + 100.0 * (1.0 - f)) as u8, 220, 10);
            painter.rect_filled(r, 0.0, c);
        }
        painter.circle_filled(Pos2::new(rect.center().x + (t * 2.0).sin() * 200.0, rect.center().y), 40.0, Color32::WHITE);
        ui.ctx().request_repaint();
        None
    }

    pub fn progress(&self) -> f32 {
        self.active.as_ref().map_or(0.0, |a| a.start.elapsed().as_secs_f32() / DURATION.as_secs_f32()).min(1.0)
    }
}

fn avg(v: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, n) = v.fold((0.0, 0u32), |(s, n), x| (s + x, n + 1));
    (n > 0).then(|| sum / n as f32)
}

fn summarize(a: &Active, gpu: &str, pixels_per_point: f32) -> Run {
    // Drop the first frame: its delta spans window setup, not rendering.
    let mut times: Vec<f32> = a.frame_secs.iter().copied().skip(1).filter(|t| *t > 0.0).collect();
    times.sort_by(|x, y| y.total_cmp(x)); // slowest first
    let fps = |t: f32| 1.0 / t;
    let total: f32 = times.iter().sum();
    let worst = (times.len() / 100).max(1);
    let low_1pct = times.iter().take(worst).sum::<f32>() / worst as f32;
    let temps = || a.samples.iter().filter_map(|s| s.gpu_temp);
    let powers = || a.samples.iter().filter_map(|s| s.power_w);
    let mut events = 0;
    let mut was = false;
    for s in &a.samples {
        let now = s.throttle.is_some();
        if now && !was {
            events += 1;
        }
        was = now;
    }
    Run {
        unix_secs: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        gpu: gpu.to_string(),
        pixels_per_point,
        fps_avg: times.len() as f32 / total.max(f32::EPSILON),
        fps_1pct_low: fps(low_1pct.max(f32::EPSILON)),
        fps_min: fps(times.first().copied().unwrap_or(1.0)),
        fps_max: fps(times.last().copied().unwrap_or(1.0)),
        temp_avg: avg(temps()),
        temp_max: temps().reduce(f32::max),
        power_avg: avg(powers()),
        power_max: powers().reduce(f32::max),
        throttle_events: events,
    }
}

/// "+5%" / "-3%" against a previous value; empty if there is nothing to compare.
fn delta(now: f32, before: Option<f32>) -> String {
    match before {
        Some(b) if b > 0.0 => format!(" ({:+.0}%)", (now / b - 1.0) * 100.0),
        _ => String::new(),
    }
}

fn age(unix_secs: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    match now.saturating_sub(unix_secs) {
        s if s < 90 => "just now".into(),
        s if s < 5400 => format!("{} min ago", s / 60),
        s if s < 172800 => format!("{} h ago", s / 3600),
        s => format!("{} days ago", s / 86400),
    }
}

pub fn show_runs(ui: &mut Ui, runs: &[Run]) {
    if runs.is_empty() {
        ui.label("No runs yet.");
        return;
    }
    egui::Grid::new("runs").striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
        for h in ["When", "FPS avg", "1% low", "min", "max", "temp max", "power avg", "throttle"] {
            ui.strong(h);
        }
        ui.end_row();
        for (i, r) in runs.iter().enumerate().rev() {
            let prev = i.checked_sub(1).map(|j| &runs[j]);
            ui.label(age(r.unix_secs));
            ui.label(format!("{:.0}{}", r.fps_avg, delta(r.fps_avg, prev.map(|p| p.fps_avg))));
            ui.label(format!("{:.0}", r.fps_1pct_low));
            ui.label(format!("{:.0}", r.fps_min));
            ui.label(format!("{:.0}", r.fps_max));
            ui.label(crate::words::fmt(r.temp_max, "°C"));
            ui.label(crate::words::fmt(r.power_avg, " W"));
            ui.label(format!("{}", r.throttle_events));
            ui.end_row();
        }
    });
}
