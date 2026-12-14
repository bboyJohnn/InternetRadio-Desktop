//! User zoom is applied to egui's logical coordinates, independently of Windows DPI.
use crate::{app::Radio, i18n::tr, icons as i, paint::*};
use eframe::egui::*;
use std::time::{Duration, Instant};

const MIN: u16 = 70;
const MAX: u16 = 200;
const STEP: u16 = 10;

pub fn normalize(percent: u16) -> u16 {
    (percent.clamp(MIN, MAX) + STEP / 2) / STEP * STEP
}

fn limit(size: Vec2) -> u16 {
    // At the minimum native size (860 x 590) the compact layout still has
    // room for one zoom-in step. Larger windows can take additional steps.
    let fit = (size.x / 780.).min(size.y / 530.);
    ((fit * 10. + 0.001).floor().clamp(10., 20.) as u16) * STEP
}

#[derive(Clone, Copy)]
enum Change {
    In,
    Out,
    Reset,
}

fn key_change(key: Key) -> Option<Change> {
    match key {
        Key::Plus | Key::Equals => Some(Change::In),
        Key::Minus => Some(Change::Out),
        Key::Num0 => Some(Change::Reset),
        _ => None,
    }
}

impl Radio {
    fn zoom_limit(&self, ctx: &Context) -> u16 {
        if self.mini {
            MAX
        } else {
            limit(ctx.screen_rect().size() * ctx.zoom_factor())
        }
    }

    fn change_zoom(&mut self, ctx: &Context, change: Change, feedback: bool) {
        let max = self.zoom_limit(ctx);
        let old = self.lib.settings.ui_scale.min(max);
        let next = match change {
            Change::In if old >= max && max < MAX => {
                self.say(tr("Увеличьте окно для большего масштаба"));
                return;
            }
            Change::In => (old + STEP).min(max),
            Change::Out => old.saturating_sub(STEP).max(MIN),
            Change::Reset => 100,
        };
        if next != self.lib.settings.ui_scale {
            self.lib.settings.ui_scale = next;
            // Cancelling a colour or wave preview must not revert a zoom shortcut.
            self.before.ui_scale = next;
            self.changed();
        }
        if feedback && !self.mini {
            self.toast = Some((
                format!("{}  ·  {next}%", tr("Масштаб интерфейса")),
                Instant::now() + Duration::from_millis(850),
            ));
        }
        ctx.request_repaint();
    }

    pub fn handle_zoom(&mut self, ctx: &Context) {
        let mut changes = Vec::new();
        ctx.input_mut(|input| {
            let mut used_wheel = false;
            input.events.retain(|event| {
                match event {
                    Event::Key {
                        key,
                        physical_key,
                        pressed: true,
                        modifiers,
                        ..
                    } if modifiers.ctrl && !modifiers.alt => {
                        if let Some(action) =
                            key_change(*key).or_else(|| physical_key.and_then(key_change))
                        {
                            changes.push(action);
                            return false;
                        }
                    }
                    Event::MouseWheel {
                        unit,
                        delta,
                        modifiers,
                    } if modifiers.ctrl && !modifiers.alt && delta.y != 0. => {
                        used_wheel = true;
                        // Accumulate small trackpad events instead of zooming once per pixel.
                        let steps = match unit {
                            MouseWheelUnit::Point => delta.y / 32.,
                            MouseWheelUnit::Line => delta.y,
                            MouseWheelUnit::Page => delta.y.signum(),
                        };
                        if self.zoom_wheel.signum() != steps.signum() {
                            self.zoom_wheel = 0.;
                        }
                        self.zoom_wheel += steps.clamp(-13., 13.);
                        while self.zoom_wheel.abs() >= 1. {
                            changes.push(if self.zoom_wheel > 0. {
                                Change::In
                            } else {
                                Change::Out
                            });
                            self.zoom_wheel -= self.zoom_wheel.signum();
                        }
                        return false;
                    }
                    _ => {}
                }
                true
            });
            if used_wheel {
                input.raw_scroll_delta.y = 0.;
                input.smooth_scroll_delta.y = 0.;
            }
            if !input.modifiers.ctrl {
                self.zoom_wheel = 0.;
            }
        });
        for change in changes {
            self.change_zoom(ctx, change, true);
        }
    }

    pub fn apply_zoom(&self, ctx: &Context, was_mini: bool) {
        use ViewportCommand as V;
        let old = ctx.zoom_factor();
        let wanted = self.lib.settings.ui_scale;
        let max = if was_mini && !self.mini {
            limit(self.normal_size)
        } else {
            self.zoom_limit(ctx)
        };
        let factor = f32::from(wanted.min(max)) / 100.;
        // Winit converts these commands with the current scale. The new egui
        // scale takes effect at the beginning of the next frame.
        if self.mini && (!was_mini || old != factor) {
            let ratio = factor / old;
            ctx.send_viewport_cmd(V::MinInnerSize(vec2(420., 94.) * ratio));
            ctx.send_viewport_cmd(V::InnerSize(vec2(460., 104.) * ratio));
        } else if was_mini && !self.mini {
            ctx.send_viewport_cmd(V::MinInnerSize(vec2(860., 590.) / old));
            ctx.send_viewport_cmd(V::InnerSize(self.normal_size / old));
            if self.maximized {
                ctx.send_viewport_cmd(V::Maximized(true));
            }
        }
        if old != factor {
            ctx.set_zoom_factor(factor);
        }
    }

    pub fn zoom_row(&mut self, ui: &mut Ui) {
        let p = self.p;
        let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 40.), Sense::hover());
        let mark = square(row.left_center() + vec2(20., 0.), 40.);
        fill(ui, mark, 13., p.tint);
        icon(ui, mark.center(), i::MAXIMIZE_2, 20., p.accent);
        let value = row.right_center() - vec2(125., 0.);
        let controls = Rect::from_center_size(value, vec2(158., 38.));
        fill(ui, controls, 12., p.bg);
        border(ui, controls, 12., p.line);
        let x = row.left() + 52.;
        let label = tr("Масштаб интерфейса");
        let title_width = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font(17., true), p.fg)
            .size()
            .x;
        text(
            ui,
            pos2(x, value.y),
            label,
            17.,
            true,
            p.fg,
            controls.left() - x - 8.,
        );
        let hint = tr("Ctrl + колесо мыши");
        let hint_width = ui
            .painter()
            .layout_no_wrap(hint.to_owned(), font(13., false), p.dim)
            .size()
            .x;
        if x + title_width + hint_width + 32. < controls.left() {
            text(
                ui,
                pos2(x + title_width + 16., value.y),
                hint,
                13.,
                false,
                p.dim,
                hint_width + 4.,
            );
        }
        let max = self.zoom_limit(ui.ctx());
        let percent = self.lib.settings.ui_scale.min(max);
        center(ui, value, &format!("{percent}%"), 16., true, p.fg);
        for (x, icon_name, command, tip, active) in [
            (
                -58.,
                i::MINUS,
                Change::Out,
                tr("Уменьшить масштаб"),
                percent > MIN,
            ),
            (
                58.,
                i::PLUS,
                Change::In,
                if max < MAX && max == percent {
                    tr("Увеличьте окно для большего масштаба")
                } else {
                    tr("Увеличить масштаб")
                },
                percent < max,
            ),
            (
                103.,
                i::REFRESH_CW,
                Change::Reset,
                tr("Сбросить масштаб"),
                true,
            ),
        ] {
            if ib(
                ui,
                value + vec2(x, 0.),
                icon_name,
                tip,
                if active { p.accent } else { p.dim },
                33.,
            ) {
                self.change_zoom(ui.ctx(), command, false);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scale_defaults_and_limits() {
        let old: crate::model::Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(old.ui_scale, 100);
        assert_eq!(
            (normalize(0), normalize(117), normalize(u16::MAX)),
            (70, 120, 200)
        );
        assert_eq!(limit(vec2(860., 590.)), 110);
        assert_eq!(limit(vec2(1320., 884.)), 160);
        assert_eq!(limit(vec2(1920., 1080.)), 200);
    }
}
