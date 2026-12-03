//! Afterburner-style stacked monitoring graphs, or big plain-word cards.

use crate::history::History;
use crate::sensors::{Snapshot, Stat};
use crate::theme::{Appearance, DashboardView, Level, color};
use crate::words;
use eframe::egui::{self, Align2, FontId, Mesh, Pos2, RichText, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};

/// Round up to 1, 2 or 5 x 10^n so the axis top is a tidy number.
fn nice_ceil(v: f32) -> f32 {
    let mag = 10f32.powf(v.max(1.0).log10().floor());
    [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0].iter().map(|m| m * mag).find(|c| *c >= v).unwrap_or(10.0 * mag)
}

/// One graph: title row (name, min/max, current) over a plot of the last `secs` seconds.
pub fn graph(ui: &mut Ui, a: &Appearance, h: &History, stat: Stat, height: f32, secs: f32) {
    let win = secs.max(10.0) as f64;
    let now = h.latest().map_or(0.0, |s| s.t);
    let pts: Vec<(f64, f32)> = h.window(win).filter_map(|s| Some((s.t, stat.value(s)?))).collect();
    let lo = pts.iter().map(|p| p.1).fold(f32::INFINITY, f32::min);
    let hi = pts.iter().map(|p| p.1).fold(f32::NEG_INFINITY, f32::max);
    let cur = pts.last().map(|p| p.1);
    let u = stat.unit();

    ui.horizontal(|ui| {
        ui.label(RichText::new(stat.label()).strong());
        if cur.is_some() {
            ui.label(RichText::new(format!("min {lo:.0}   max {hi:.0}")).small().color(color(a.dim)));
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(words::fmt(cur, u)).strong().color(a.graph_color(stat)));
        });
    });

    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, a.rounding, color(a.graph_bg));
    let top = stat.fixed_max().unwrap_or_else(|| nice_ceil(if hi.is_finite() { hi * 1.05 } else { 1.0 }));
    let grid = Stroke::new(1.0, color(a.grid));
    for i in 1..4 {
        let y = rect.bottom() - rect.height() * i as f32 / 4.0;
        p.hline(rect.x_range(), y, grid);
    }
    p.text(rect.left_top() + vec2(4.0, 2.0), Align2::LEFT_TOP, format!("{top:.0}"), FontId::proportional(a.font_size * 0.75), color(a.dim));
    p.rect_stroke(rect, a.rounding, grid, egui::StrokeKind::Inside);

    if pts.is_empty() {
        p.text(rect.center(), Align2::CENTER_CENTER, format!("n/a — {}", stat.missing_why()), FontId::proportional(a.font_size * 0.85), color(a.dim));
        return;
    }
    let pos = |t: f64, v: f32| -> Pos2 {
        pos2(
            rect.left() + ((t - (now - win)) / win) as f32 * rect.width(),
            rect.bottom() - (v / top).clamp(0.0, 1.0) * rect.height(),
        )
    };
    let line: Vec<Pos2> = pts.iter().map(|(t, v)| pos(*t, *v)).collect();
    let c = a.graph_color(stat);
    if a.graph_fill && line.len() > 1 {
        let fill = c.gamma_multiply(0.25);
        let mut m = Mesh::default();
        for w in line.windows(2) {
            let i = m.vertices.len() as u32;
            for pt in [w[0], w[1], pos2(w[1].x, rect.bottom()), pos2(w[0].x, rect.bottom())] {
                m.colored_vertex(pt, fill);
            }
            m.add_triangle(i, i + 1, i + 2);
            m.add_triangle(i, i + 2, i + 3);
        }
        p.add(Shape::mesh(m));
    }
    if line.len() == 1 {
        p.circle_filled(line[0], a.graph_line_width + 1.0, c);
    } else {
        p.add(Shape::line(line, Stroke::new(a.graph_line_width, c)));
    }
}

fn word_for(stat: Stat, v: f32, s: &Snapshot) -> (&'static str, Level) {
    match stat {
        Stat::GpuTemp => words::gpu_temp(v, s.throttle.is_some()),
        Stat::GpuUsage | Stat::CpuUsage | Stat::Vram | Stat::Ram | Stat::PowerLimit => words::load(v),
        _ => ("", Level::Dim),
    }
}

/// Card width including frame margins and stroke.
const CARD_W: f32 = 190.0 + 24.0 + 4.0;

fn card(ui: &mut Ui, a: &Appearance, stat: Stat, s: &Snapshot, selected: bool) -> egui::Response {
    let value = stat.value(s);
    let (word, level) = value.map(|v| word_for(stat, v, s)).unwrap_or(("n/a", Level::Dim));
    let lc = a.level(level);
    let stroke = if selected { Stroke::new(2.0, lc) } else { Stroke::new(1.0, color(a.grid)) };
    egui::Frame::group(ui.style())
        .stroke(stroke)
        .fill(color(a.panel_bg))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_min_size(Vec2::new(190.0, 96.0));
            ui.set_max_width(190.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(stat.label()).color(color(a.dim)));
                ui.label(RichText::new(words::fmt(value, stat.unit())).size(a.font_size * 2.3).strong());
                if value.is_some() {
                    ui.label(RichText::new(word).color(lc));
                } else {
                    ui.label(RichText::new(stat.missing_why()).small().color(color(a.dim)));
                }
            });
        })
        .response
        .interact(Sense::click())
}

pub fn show(ui: &mut Ui, a: &mut Appearance, h: &History, selected: &mut Stat) {
    ui.horizontal(|ui| {
        ui.selectable_value(&mut a.dashboard, DashboardView::Monitoring, "Monitoring");
        ui.selectable_value(&mut a.dashboard, DashboardView::Cards, "Cards");
    });
    let Some(s) = h.latest() else {
        ui.label("Waiting for first reading…");
        return;
    };
    if let Some(why) = &s.throttle {
        ui.colored_label(a.level(Level::Bad), format!("GPU is throttling: {why}"));
    }
    match a.dashboard {
        DashboardView::Monitoring => {
            let (have, missing): (Vec<Stat>, Vec<Stat>) = Stat::ALL.iter().partition(|st| st.value(s).is_some());
            egui::ScrollArea::vertical().show(ui, |ui| {
                for stat in have {
                    graph(ui, a, h, stat, a.graph_height, a.graph_seconds);
                    ui.add_space(4.0);
                }
                if !missing.is_empty() {
                    ui.separator();
                    ui.label(RichText::new("Not reported on this system").color(color(a.dim)));
                    for m in missing {
                        ui.label(RichText::new(format!("{} — {}", m.label(), m.missing_why())).small().color(color(a.dim)));
                    }
                }
                ui.label(RichText::new("Never available through the safe read-only API: GPU hotspot temp, GPU voltage, CPU temp, FPS in other apps.").small().color(color(a.dim)));
            });
        }
        DashboardView::Cards => {
            // A grid, because horizontal_wrapped does not wrap framed widgets.
            let cols = (((ui.available_width() + 8.0) / (CARD_W + 8.0)) as usize).max(1);
            egui::Grid::new("cards").spacing([8.0, 8.0]).show(ui, |ui| {
                for (i, stat) in Stat::ALL.into_iter().enumerate() {
                    if card(ui, a, stat, s, *selected == stat).clicked() {
                        *selected = stat;
                    }
                    if (i + 1) % cols == 0 {
                        ui.end_row();
                    }
                }
            });
            ui.add_space(8.0);
            if selected.value(s).is_some() {
                graph(ui, a, h, *selected, 220.0, a.graph_seconds);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::nice_ceil;

    #[test]
    fn axis_top_is_a_tidy_number() {
        assert_eq!(nice_ceil(1890.0), 2000.0);
        assert_eq!(nice_ceil(8001.0), 10000.0);
        assert_eq!(nice_ceil(73.0), 80.0);
        assert_eq!(nice_ceil(2016.0), 2500.0);
        assert_eq!(nice_ceil(0.2), 1.0);
    }
}
