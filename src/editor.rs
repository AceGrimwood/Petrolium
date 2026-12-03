//! Fullscreen overlay editor: drag the overlay where it should sit, drag stats into order,
//! tick which to show, rename and recolor them, and see the result live.

use crate::overlay::{self, Content, Preset};
use crate::sensors::Stat;
use crate::theme::{OverlayStyle, Rgba, Show, color, default_label_color};
use eframe::egui::{self, Color32, Context, Id, Rect, Sense, Stroke, Ui, Vec2, ViewportBuilder, ViewportId};

/// Moves the stat at `from` so it ends up at position `to` (counted before the move).
pub fn move_item<T>(v: &mut Vec<T>, from: usize, to: usize) {
    if from >= v.len() {
        return;
    }
    let item = v.remove(from);
    let to = if to > from { to - 1 } else { to }.min(v.len());
    v.insert(to, item);
}

fn color_button(ui: &mut Ui, c: &mut Rgba) -> bool {
    ui.color_edit_button_srgba_unmultiplied(c).changed()
}

/// Draws the editor for one frame. Returns false once the user closes it.
/// `backdrop` is a screenshot taken as the editor opened, shown dimmed behind.
pub fn show(ctx: &Context, o: &mut OverlayStyle, bad: Color32, content: &Content, title: &str, backdrop: Option<&egui::TextureHandle>) -> bool {
    let mut keep_open = true;
    let screen = ctx.input(|i| i.viewport().monitor_size).unwrap_or(Vec2::new(1920.0, 1080.0));
    let builder = ViewportBuilder::default()
        .with_title("Petrolium overlay editor")
        .with_decorations(false)
        .with_always_on_top()
        .with_position([0.0, 0.0])
        .with_inner_size(screen);
    let z = ctx.zoom_factor();
    ctx.show_viewport_immediate(ViewportId::from_hash_of("overlay-editor"), builder, |ctx, _| {
        if ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape)) {
            keep_open = false;
        }
        egui::CentralPanel::default().frame(egui::Frame::new().fill(Color32::from_gray(20))).show(ctx, |ui| {
            let area = ui.max_rect();
            if let Some(t) = backdrop {
                let uv = Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                ui.painter().image(t.id(), area, uv, Color32::from_gray(120));
            }
            ui.painter().text(
                area.center_bottom() - Vec2::new(0.0, 30.0),
                egui::Align2::CENTER_BOTTOM,
                "Drag the overlay to place it. The screen corner stands for the game window's corner. Esc or Done closes.",
                egui::FontId::proportional(16.0),
                Color32::from_gray(210),
            );
            // The overlay itself, draggable.
            let origin = area.min + Vec2::new(o.pos[0], o.pos[1]) / z;
            let size_key = Id::new("editor-overlay-size");
            let size: Vec2 = ui.ctx().data(|d| d.get_temp(size_key)).unwrap_or(Vec2::splat(100.0));
            let r = ui.interact(Rect::from_min_size(origin, size), Id::new("editor-drag-overlay"), Sense::drag());
            if r.dragged() {
                let d = r.drag_delta() * z;
                o.pos[0] = (o.pos[0] + d.x).max(0.0);
                o.pos[1] = (o.pos[1] + d.y).max(0.0);
            }
            let used = overlay::paint(ui.painter(), origin, o, content, 1.0 / z, bad, true);
            ui.ctx().data_mut(|d| d.insert_temp(size_key, used));
            let frame_c = if r.hovered() || r.dragged() { Color32::from_rgb(255, 200, 60) } else { Color32::from_gray(160) };
            ui.painter().rect_stroke(Rect::from_min_size(origin, used).expand(2.0), 2.0, Stroke::new(1.5, frame_c), egui::StrokeKind::Outside);
            if r.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
            }
        });

        egui::Window::new(format!("Overlay editor: {title}"))
            .default_pos([screen.x - 520.0, 60.0])
            .default_width(460.0)
            .resizable(true)
            .collapsible(false)
            .show(ctx, |ui| {
                // Dragging a handle must not select label text instead.
                ui.style_mut().interaction.selectable_labels = false;
                egui::ScrollArea::vertical().max_height(screen.y - 200.0).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Done").clicked() {
                            keep_open = false;
                        }
                        if ui.button("Reset to Afterburner look").clicked() {
                            *o = OverlayStyle::default();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label("Presets:");
                        for p in Preset::ALL {
                            if ui.button(p.name()).clicked() {
                                o.stats = p.stats().to_vec();
                            }
                        }
                    });
                    ui.add_space(6.0);
                    ui.strong("Stats: drag the handle to reorder, tick to show, type a name, pick a color, choose text or graph");
                    stat_list(ui, o);
                    ui.add_space(6.0);
                    ui.strong("Look");
                    ui.add(egui::Slider::new(&mut o.font_size, 8.0..=48.0).text("Text size"));
                    ui.horizontal(|ui| {
                        color_button(ui, &mut o.value);
                        ui.label("Values");
                        color_button(ui, &mut o.bg);
                        ui.label("Background (opacity 0 = none, like Afterburner)");
                    });
                    ui.horizontal(|ui| {
                        color_button(ui, &mut o.border);
                        ui.label("Border color (alpha = opacity)");
                        ui.add(egui::Slider::new(&mut o.border_width, 0.0..=12.0).text("Thickness"));
                    });
                    ui.checkbox(&mut o.outline, "Dark outline around text");
                    ui.horizontal(|ui| {
                        ui.label("Font:");
                        crate::fonts::picker(ui, "overlay-font", &mut o.font);
                    });
                    ui.add_enabled(o.font.is_empty(), egui::Checkbox::new(&mut o.mono, "Monospace font"));
                    ui.checkbox(&mut o.show_units, "Units (°C, %, MB…)");
                    ui.checkbox(&mut o.grouped, "One line per label (stats with the same label share a line)");
                    ui.add(egui::Slider::new(&mut o.cores_per_line, 1..=16).text("CPU cores per line"));
                    ui.checkbox(&mut o.show_clock, "Clock");
                    ui.horizontal(|ui| {
                        ui.label("Position from the game's corner (px):");
                        ui.add(egui::DragValue::new(&mut o.pos[0]).range(0.0..=7680.0).prefix("x "));
                        ui.add(egui::DragValue::new(&mut o.pos[1]).range(0.0..=4320.0).prefix("y "));
                    });
                });
            });
    });
    keep_open
}

/// All stats: shown ones in overlay order (draggable), then the hidden ones.
fn stat_list(ui: &mut Ui, o: &mut OverlayStyle) {
    o.repair();
    let drag_key = Id::new("editor-dragging-stat");
    let dragging: Option<usize> = ui.ctx().data(|d| d.get_temp(drag_key));
    let mut row_rects: Vec<Rect> = Vec::new();
    let mut toggle: Option<Stat> = None;
    let order: Vec<Stat> = o.stats.iter().copied().chain(Stat::by_group().into_iter().filter(|s| !o.stats.contains(s))).collect();
    let shown = o.stats.len();
    for (i, stat) in order.into_iter().enumerate() {
        let r = ui.horizontal(|ui| {
            let handle = if i < shown {
                let h = ui.add(egui::Label::new(egui::RichText::new(" = ").strong().monospace()).sense(Sense::drag()));
                if h.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
                }
                Some(h)
            } else {
                ui.add_space(ui.spacing().interact_size.y);
                None
            };
            let mut on = i < shown;
            if ui.checkbox(&mut on, "").changed() {
                toggle = Some(stat);
            }
            let idx = stat.index();
            ui.add(egui::TextEdit::singleline(&mut o.labels[idx]).hint_text(if o.grouped { stat.group() } else { overlay::short(stat) }).desired_width(110.0));
            if color_button(ui, &mut o.label_colors[idx]) && o.grouped {
                // A grouped line takes its first stat's color: keep the whole line in step.
                let (c, line) = (o.label_colors[idx], o.line(stat).to_string());
                let same: Vec<usize> = Stat::ALL.into_iter().filter(|s| o.line(*s) == line).map(Stat::index).collect();
                for i in same {
                    o.label_colors[i] = c;
                }
            }
            if o.label_colors[idx] != default_label_color(stat) && ui.small_button("default").clicked() {
                o.label_colors[idx] = default_label_color(stat);
            }
            let mode = &mut o.modes[idx];
            egui::ComboBox::from_id_salt(("mode", idx)).width(100.0).selected_text(mode.name()).show_ui(ui, |ui| {
                for m in Show::ALL {
                    ui.selectable_value(mode, m, m.name());
                }
            });
            ui.label(egui::RichText::new(stat.label()).color(if i < shown { ui.visuals().text_color() } else { ui.visuals().weak_text_color() }));
            handle
        });
        if let Some(h) = r.inner {
            if h.drag_started() {
                ui.ctx().data_mut(|d| d.insert_temp(drag_key, i));
            }
        }
        if i < shown {
            row_rects.push(r.response.rect);
        }
    }
    if let Some(t) = toggle {
        if o.stats.contains(&t) {
            o.stats.retain(|s| *s != t);
        } else {
            o.stats.push(t);
        }
    }
    let Some(from) = dragging else { return };
    let Some(y) = ui.ctx().pointer_interact_pos().map(|p| p.y) else { return };
    // Insertion point: before the first row whose middle is below the pointer.
    let to = row_rects.iter().position(|r| y < r.center().y).unwrap_or(row_rects.len());
    let line_y = row_rects.get(to).map_or_else(|| row_rects.last().map_or(y, |r| r.bottom()), |r| r.top());
    if let Some(first) = row_rects.first() {
        ui.painter().hline(first.x_range(), line_y, Stroke::new(2.0, color([255, 200, 60, 255])));
    }
    if ui.ctx().input(|i| i.pointer.any_released()) {
        move_item(&mut o.stats, from, to);
        ui.ctx().data_mut(|d| d.remove::<usize>(drag_key));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_item_puts_it_where_dropped() {
        let mut v = vec!['a', 'b', 'c', 'd'];
        move_item(&mut v, 0, 3); // drop before 'd'
        assert_eq!(v, ['b', 'c', 'a', 'd']);
        move_item(&mut v, 3, 0); // 'd' to the top
        assert_eq!(v, ['d', 'b', 'c', 'a']);
        move_item(&mut v, 1, 4); // to the end
        assert_eq!(v, ['d', 'c', 'a', 'b']);
        move_item(&mut v, 2, 2); // onto itself
        assert_eq!(v, ['d', 'c', 'a', 'b']);
        move_item(&mut v, 9, 0); // out of range: no change
        assert_eq!(v, ['d', 'c', 'a', 'b']);
    }
}
