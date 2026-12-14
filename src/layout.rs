//! Shared list and card controls for search, the library and the playback queue.
use crate::{app::Radio, i18n::tr, paint::*};
use eframe::egui::*;

pub fn columns(width: f32, requested: u8) -> usize {
    let fit = ((width + 14.) / 174.).floor().clamp(2., 8.) as usize;
    if requested == 0 {
        (((width + 14.) / 222.).round() as usize).clamp(2, fit)
    } else {
        (requested as usize).clamp(2, fit)
    }
}

fn view_icon(ui: &Ui, c: Pos2, grid: bool, fg: Color32) {
    if grid {
        for y in [-5., 5.] {
            for x in [-5., 5.] {
                border(ui, square(c + vec2(x, y), 7.8), 2., fg);
            }
        }
    } else {
        for y in [-6., 0., 6.] {
            ui.painter().circle_filled(c + vec2(-7., y), 1.25, fg);
            fill(ui, r(c.x - 3., c.y + y - 0.8, 12., 1.6), 0.8, fg);
        }
    }
}

impl Radio {
    pub fn view_width(&self) -> f32 {
        if self.lib.settings.station_grid {
            192.
        } else {
            86.
        }
    }

    pub fn view_switch(&mut self, ui: &mut Ui, right: Pos2, width: f32) {
        let p = self.p;
        let s = &mut self.lib.settings;
        let old = (s.station_grid, s.grid_columns);
        let group = r(right.x - 86., right.y - 19., 86., 38.);
        fill(ui, group, 12., p.side);
        border(ui, group, 12., p.line);
        for (grid, label) in [(false, tr("Список")), (true, tr("Сетка"))] {
            let at = group.center() + vec2(if grid { 20. } else { -20. }, 0.);
            let area = Rect::from_center_size(at, vec2(39., 32.));
            let mut response = target(ui, area, label);
            if response.clicked() {
                s.station_grid = grid;
                response.mark_changed();
            }
            let selected = s.station_grid == grid;
            response.widget_info(|| {
                WidgetInfo::selected(WidgetType::RadioButton, true, selected, label)
            });
            if selected || response.hovered() || response.has_focus() {
                fill(ui, area, 9., if selected { p.tint } else { p.card });
            }
            view_icon(ui, at, grid, if selected { p.accent } else { p.dim });
        }
        if old.0 {
            let actual = columns(width, s.grid_columns);
            let area = r(right.x - 192., right.y - 18., 96., 36.);
            let mut pick = ui.new_child(UiBuilder::new().id_salt("column-picker").max_rect(area));
            pick.spacing_mut().interact_size.y = 36.;
            pick.visuals_mut().widgets.inactive.weak_bg_fill = p.card;
            let selected = if s.grid_columns == 0 {
                format!("{} · {actual}", tr("Авто"))
            } else {
                actual.to_string()
            };
            ComboBox::from_id_salt("columns")
                .width(area.width())
                .height(380.)
                .selected_text(RichText::new(selected).size(14.).color(p.fg))
                .show_ui(&mut pick, |ui| {
                    ui.spacing_mut().interact_size.y = 30.;
                    ui.weak(tr("Колонки"));
                    ui.selectable_value(&mut s.grid_columns, 0, tr("Авто"));
                    for n in 2..=8 {
                        ui.add_enabled_ui(n as usize <= columns(width, 8), |ui| {
                            ui.selectable_value(&mut s.grid_columns, n, n.to_string());
                        });
                    }
                })
                .response
                .on_hover_text(tr("Станций в ряд"));
        }
        if old != (s.station_grid, s.grid_columns) {
            self.reset_scroll = true;
            self.changed();
            ui.ctx().request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cards_adapt_and_preserve_requested_density() {
        assert_eq!(columns(562., 8), 3);
        assert_eq!(columns(642., 0), 3);
        assert_eq!(columns(1500., 8), 8);
        for w in 562..=2200 {
            for n in 0..=8 {
                let cols = columns(w as f32, n);
                assert!((2..=8).contains(&cols));
                assert!((w as f32 + 14.) / cols as f32 - 14. >= 160.);
            }
        }
    }
}
