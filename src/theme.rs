//! Everything the user can restyle, its built-in themes, and how it is applied to egui.
//! Default look: MSI Afterburner (dark grey, red graphs on black).

use crate::sensors::Stat;
use eframe::egui::{self, Color32, Context, CornerRadius, FontId, TextStyle, Visuals};
use serde::{Deserialize, Serialize};

pub type Rgba = [u8; 4];

pub fn color(x: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(x[0], x[1], x[2], x[3])
}

/// Meaning of a value's color; the actual color comes from the user's theme.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Good,
    Warn,
    Bad,
    Dim,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DashboardView {
    #[default]
    Monitoring,
    Cards,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayStyle {
    pub stats: Vec<Stat>,
    pub font_size: f32,
    /// Monospace digits instead of the proportional font.
    pub mono: bool,
    /// Installed font family for the overlay; empty = built-in font (monospace if `mono`).
    pub font: String,
    /// Offset from the game window's top-left corner, in screen pixels.
    pub pos: [f32; 2],
    pub show_units: bool,
    /// One line per group (GPU, MEM, CPU, RAM, FPS) like Afterburner, instead of one line per stat.
    pub grouped: bool,
    /// How each stat appears, one per `Stat::ALL`.
    pub modes: Vec<Show>,
    /// Per-core CPU usage: how many cores share a line.
    pub cores_per_line: usize,
    pub show_clock: bool,
    /// Dark edge around every letter so text reads on any background (Afterburner style).
    pub outline: bool,
    /// Custom row names, one per `Stat::ALL`; empty = built-in name.
    pub labels: Vec<String>,
    /// Row name colors, one per `Stat::ALL`; a grouped line uses its first stat's color.
    pub label_colors: Vec<Rgba>,
    pub bg: Rgba,
    /// Frame around the overlay box: color (alpha = opacity) and thickness in points, 0 = none.
    pub border: Rgba,
    pub border_width: f32,
    pub value: Rgba,
}

impl Default for OverlayStyle {
    fn default() -> Self {
        Self {
            stats: crate::overlay::Preset::Detailed.stats().to_vec(),
            font_size: 20.0,
            mono: false,
            font: String::new(),
            pos: [12.0, 12.0],
            show_units: true,
            grouped: true,
            modes: Stat::ALL.iter().map(|s| default_mode(*s)).collect(),
            cores_per_line: 4,
            show_clock: true,
            outline: true,
            labels: Vec::new(),
            label_colors: Stat::ALL.iter().map(|s| default_label_color(*s)).collect(),
            bg: [0, 0, 0, 0],
            border: [255, 255, 255, 255],
            border_width: 0.0,
            value: [255, 150, 20, 255],
        }
    }
}

/// How a stat appears on the overlay.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
pub enum Show {
    #[default]
    Text,
    Graph,
    Both,
}

impl Show {
    pub const ALL: [Show; 3] = [Show::Text, Show::Graph, Show::Both];

    pub fn name(self) -> &'static str {
        match self {
            Show::Text => "Text",
            Show::Graph => "Graph",
            Show::Both => "Text + graph",
        }
    }

    pub fn text(self) -> bool {
        self != Show::Graph
    }

    pub fn graph(self) -> bool {
        self != Show::Text
    }
}

/// Afterburner shows frame time as a graph, everything else as text.
pub fn default_mode(s: Stat) -> Show {
    if s == Stat::FrameTime { Show::Both } else { Show::Text }
}

/// Afterburner's colors: GPU and memory green, CPU and RAM blue, frame rate pink.
pub fn default_label_color(s: Stat) -> Rgba {
    match s.group() {
        "GPU" | "MEM" => [40, 200, 80, 255],
        "CPU" | "RAM" => [40, 150, 255, 255],
        _ => [230, 140, 140, 255],
    }
}

impl OverlayStyle {
    /// The row name for a stat: the user's text if set, else the built-in short name.
    pub fn label(&self, s: Stat) -> &str {
        self.labels.get(s.index()).map(String::as_str).filter(|l| !l.trim().is_empty()).unwrap_or_else(|| crate::overlay::short(s))
    }

    /// The line a stat joins in the grouped layout: its label if the user gave one, else its
    /// group. Stats with the same label share a line.
    pub fn line(&self, s: Stat) -> &str {
        self.labels.get(s.index()).map(|l| l.trim()).filter(|l| !l.is_empty()).unwrap_or_else(|| s.group())
    }

    pub fn mode(&self, s: Stat) -> Show {
        self.modes.get(s.index()).copied().unwrap_or_else(|| default_mode(s))
    }

    pub fn label_color(&self, s: Stat) -> Rgba {
        self.label_colors.get(s.index()).copied().unwrap_or_else(|| default_label_color(s))
    }

    /// Settings from an older version may hold too few names or colors.
    pub fn repair(&mut self) {
        self.labels.resize(Stat::ALL.len(), String::new());
        while self.label_colors.len() < Stat::ALL.len() {
            self.label_colors.push(default_label_color(Stat::ALL[self.label_colors.len()]));
        }
        while self.modes.len() < Stat::ALL.len() {
            self.modes.push(default_mode(Stat::ALL[self.modes.len()]));
        }
        self.font_size = self.font_size.clamp(8.0, 48.0);
        self.cores_per_line = self.cores_per_line.clamp(1, 32);
        self.border_width = self.border_width.clamp(0.0, 12.0);
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub ui_scale: f32,
    pub font_size: f32,
    /// Milliseconds between sensor readings.
    pub poll_ms: u32,
    /// Installed font family for the interface; empty = built-in font.
    pub font: String,
    pub rounding: f32,
    pub window_bg: Rgba,
    pub panel_bg: Rgba,
    pub accent: Rgba,
    pub text: Rgba,
    pub dim: Rgba,
    pub good: Rgba,
    pub warn: Rgba,
    pub bad: Rgba,
    pub graph_bg: Rgba,
    pub grid: Rgba,
    pub graph_line_width: f32,
    pub graph_height: f32,
    pub graph_seconds: f32,
    pub graph_fill: bool,
    /// One per `Stat::ALL`, same order.
    pub graph_colors: Vec<Rgba>,
    pub dashboard: DashboardView,
    pub overlay: OverlayStyle,
}

impl Default for Appearance {
    fn default() -> Self {
        let mut a = Self {
            ui_scale: 1.0,
            font_size: 14.0,
            poll_ms: 1000,
            font: String::new(),
            rounding: 2.0,
            window_bg: [0; 4],
            panel_bg: [0; 4],
            accent: [0; 4],
            text: [0; 4],
            dim: [0; 4],
            good: [0; 4],
            warn: [0; 4],
            bad: [0; 4],
            graph_bg: [0; 4],
            grid: [0; 4],
            graph_line_width: 1.5,
            graph_height: 90.0,
            graph_seconds: 300.0,
            graph_fill: false,
            graph_colors: Vec::new(),
            dashboard: DashboardView::default(),
            overlay: OverlayStyle::default(),
        };
        a.set_theme(Theme::Afterburner);
        a
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Afterburner,
    Dark,
    Light,
    Midnight,
    Terminal,
}

impl Theme {
    pub const ALL: [Theme; 5] = [Theme::Afterburner, Theme::Dark, Theme::Light, Theme::Midnight, Theme::Terminal];

    pub fn name(self) -> &'static str {
        match self {
            Theme::Afterburner => "Afterburner",
            Theme::Dark => "Dark",
            Theme::Light => "Light",
            Theme::Midnight => "Midnight",
            Theme::Terminal => "Terminal",
        }
    }
}

impl Appearance {
    /// Replaces every color; layout, sizes and overlay stat choices are kept.
    pub fn set_theme(&mut self, t: Theme) {
        // window, panel, accent, text, dim, graph bg, grid
        let (w, p, acc, tx, dim, gbg, grid): (Rgba, Rgba, Rgba, Rgba, Rgba, Rgba, Rgba) = match t {
            Theme::Afterburner => ([40, 40, 40, 255], [58, 58, 58, 255], [214, 38, 38, 255], [225, 225, 225, 255], [150, 150, 150, 255], [0, 0, 0, 255], [70, 70, 70, 255]),
            Theme::Dark => ([27, 27, 27, 255], [37, 37, 37, 255], [80, 150, 230, 255], [220, 220, 220, 255], [135, 135, 135, 255], [14, 14, 14, 255], [55, 55, 55, 255]),
            Theme::Light => ([240, 240, 240, 255], [225, 225, 225, 255], [40, 110, 210, 255], [30, 30, 30, 255], [110, 110, 110, 255], [255, 255, 255, 255], [210, 210, 210, 255]),
            Theme::Midnight => ([14, 18, 32, 255], [22, 28, 48, 255], [90, 140, 255, 255], [215, 225, 245, 255], [125, 140, 175, 255], [6, 8, 16, 255], [34, 44, 74, 255]),
            Theme::Terminal => ([8, 12, 8, 255], [14, 22, 14, 255], [60, 220, 90, 255], [150, 255, 170, 255], [80, 150, 95, 255], [0, 0, 0, 255], [20, 60, 25, 255]),
        };
        self.window_bg = w;
        self.panel_bg = p;
        self.accent = acc;
        self.text = tx;
        self.dim = dim;
        self.graph_bg = gbg;
        self.grid = grid;
        let light = t == Theme::Light;
        self.good = if light { [30, 150, 70, 255] } else { [92, 205, 92, 255] };
        self.warn = if light { [190, 130, 0, 255] } else { [240, 190, 60, 255] };
        self.bad = if light { [200, 40, 40, 255] } else { [235, 70, 60, 255] };
        self.graph_colors = vec![acc; Stat::ALL.len()];
        self.graph_fill = t == Theme::Midnight || t == Theme::Terminal;
    }

    pub fn level(&self, l: Level) -> Color32 {
        color(match l {
            Level::Good => self.good,
            Level::Warn => self.warn,
            Level::Bad => self.bad,
            Level::Dim => self.dim,
        })
    }

    pub fn graph_color(&self, s: Stat) -> Color32 {
        self.graph_colors.get(s.index()).map_or_else(|| color(self.accent), |c| color(*c))
    }

    /// A settings file from an older version may hold too few graph colors.
    pub fn repair(&mut self) {
        let accent = self.accent;
        self.graph_colors.resize(Stat::ALL.len(), accent);
        self.ui_scale = self.ui_scale.clamp(0.5, 3.0);
        self.poll_ms = self.poll_ms.clamp(200, 5000);
        self.overlay.repair();
    }
}

/// Pushes the appearance into egui. Cheap, but only needed when it changes.
pub fn apply(ctx: &Context, a: &Appearance) {
    let light = (a.window_bg[0] as u32 + a.window_bg[1] as u32 + a.window_bg[2] as u32) / 3 > 128;
    let mut v = if light { Visuals::light() } else { Visuals::dark() };
    let (win, panel, accent, text) = (color(a.window_bg), color(a.panel_bg), color(a.accent), color(a.text));
    v.panel_fill = win;
    v.window_fill = win;
    v.extreme_bg_color = color(a.graph_bg);
    v.faint_bg_color = panel;
    v.override_text_color = Some(text);
    v.selection.bg_fill = accent;
    v.selection.stroke.color = Color32::WHITE;
    v.hyperlink_color = accent;
    let r = CornerRadius::same(a.rounding.clamp(0.0, 20.0) as u8);
    for w in [&mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = r;
    }
    v.widgets.noninteractive.bg_stroke.color = color(a.grid);
    v.widgets.inactive.bg_fill = panel;
    v.widgets.inactive.weak_bg_fill = panel;
    v.widgets.hovered.bg_fill = accent.gamma_multiply(0.55);
    v.widgets.hovered.weak_bg_fill = accent.gamma_multiply(0.55);
    v.widgets.active.bg_fill = accent;
    v.widgets.active.weak_bg_fill = accent;
    ctx.set_visuals_of(egui::Theme::Dark, v.clone());
    ctx.set_visuals_of(egui::Theme::Light, v);

    let f = a.font_size.clamp(8.0, 32.0);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        s.text_styles.insert(TextStyle::Body, FontId::proportional(f));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(f));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(f * 0.8));
        s.text_styles.insert(TextStyle::Heading, FontId::proportional(f * 1.5));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(f));
    });
    ctx.set_zoom_factor(a.ui_scale);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrips_through_json() {
        let mut a = Appearance::default();
        a.set_theme(Theme::Midnight);
        a.overlay.stats = vec![Stat::Fan, Stat::Ram];
        let back: Appearance = serde_json::from_str(&serde_json::to_string(&a).unwrap()).unwrap();
        assert!(a == back);
    }

    #[test]
    fn old_or_partial_settings_still_load_with_defaults() {
        let a: Appearance = serde_json::from_str(r#"{"ui_scale":1.5}"#).unwrap();
        assert_eq!(a.ui_scale, 1.5);
        assert_eq!(a.accent, Appearance::default().accent);
    }

    #[test]
    fn custom_overlay_label_falls_back_to_default_when_blank() {
        let mut o = OverlayStyle::default();
        assert_eq!(o.label(Stat::Fan), "Fan");
        o.labels = vec![String::new(); Stat::ALL.len()];
        o.labels[Stat::Fan.index()] = "Case fan".into();
        assert_eq!(o.label(Stat::Fan), "Case fan");
        o.labels[Stat::Fan.index()] = "  ".into();
        assert_eq!(o.label(Stat::Fan), "Fan");
    }

    #[test]
    fn repair_fixes_short_color_list_and_silly_scale() {
        let mut a = Appearance { graph_colors: vec![[1, 2, 3, 255]], ui_scale: 99.0, ..Default::default() };
        a.repair();
        assert_eq!(a.graph_colors.len(), Stat::ALL.len());
        assert_eq!(a.ui_scale, 3.0);
    }

    #[test]
    fn default_is_afterburner_red_on_black() {
        let a = Appearance::default();
        assert_eq!(a.graph_bg, [0, 0, 0, 255]);
        assert_eq!(a.graph_colors[0], a.accent);
        assert!(a.accent[0] > 180 && a.accent[1] < 80);
    }
}
