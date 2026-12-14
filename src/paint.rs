use crate::model::Settings;
use eframe::egui::*;
use std::sync::Arc;

pub const WHITE: Color32 = Color32::WHITE;
pub fn hex(value: u32) -> Color32 {
    Color32::from_rgb((value >> 16) as u8, (value >> 8) as u8, value as u8)
}
pub fn fade(col: Color32, t: f32) -> Color32 {
    col.gamma_multiply(t.clamp(0., 1.))
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t.clamp(0., 1.)) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w.max(0.), h.max(0.)))
}
pub fn square(c: Pos2, w: f32) -> Rect {
    Rect::from_center_size(c, Vec2::splat(w))
}
pub fn fill(ui: &Ui, rect: Rect, radius: f32, c: Color32) {
    ui.painter().rect_filled(rect, radius, c);
}
pub fn border(ui: &Ui, rect: Rect, radius: f32, c: Color32) {
    ui.painter()
        .rect_stroke(rect, radius, (1., c), StrokeKind::Inside);
}
pub fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, FontFamily::Name("strong".into()))
    } else {
        FontId::proportional(size)
    }
}
pub fn fonts(ctx: &Context) {
    let mut def = FontDefinitions::default();
    let dir = std::path::PathBuf::from(
        std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into()),
    )
    .join("Fonts");
    for (name, file, family) in [
        ("inter-ui", "segoeui.ttf", FontFamily::Proportional),
        ("strong", "segoeuib.ttf", FontFamily::Name("strong".into())),
    ] {
        let mut keys = def.families[&FontFamily::Proportional].clone();
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            def.font_data
                .insert(name.into(), Arc::new(FontData::from_owned(bytes)));
            keys.insert(0, name.into());
        }
        def.families.insert(family, keys);
    }

    // Prefer a local font for the selected script. Avoid loading large CJK
    // collections on every Windows installation when only Latin is needed.
    let faces: &[&str] = match crate::i18n::current().code {
        "zh-Hans" => &[
            "msyh.ttc",
            "simsun.ttc",
            "msjh.ttc",
            "YuGothM.ttc",
            "ARIAL_UNICODE_MS.ttf",
        ],
        "zh-Hant" => &[
            "msjh.ttc",
            "msyh.ttc",
            "simsun.ttc",
            "YuGothM.ttc",
            "ARIAL_UNICODE_MS.ttf",
        ],
        "ja" => &[
            "YuGothM.ttc",
            "msgothic.ttc",
            "meiryo.ttc",
            "msyh.ttc",
            "ARIAL_UNICODE_MS.ttf",
        ],
        "ko" => &["malgun.ttf", "gulim.ttc", "ARIAL_UNICODE_MS.ttf"],
        "ar" => &["tahoma.ttf", "arial.ttf"],
        _ => &[],
    };
    if let Some(data) = faces.iter().find_map(|file| {
        let bytes = std::fs::read(dir.join(file)).ok()?;
        ab_glyph::FontRef::try_from_slice(&bytes).ok()?;
        let mut face = FontData::from_owned(bytes);
        if *file == "YuGothM.ttc" {
            // Yu Gothic sits high against the Segoe UI baseline.
            face.tweak.y_offset_factor = 0.21;
        }
        Some(face)
    }) {
        def.font_data.insert("script".into(), Arc::new(data));
        for family in [FontFamily::Proportional, FontFamily::Name("strong".into())] {
            def.families.get_mut(&family).unwrap().push("script".into());
        }
    }
    ctx.set_fonts(def);
    ctx.all_styles_mut(|s| {
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(14.));
        s.spacing.interact_size.y = 30.;
        s.spacing.button_padding = vec2(12., 6.);
        s.spacing.item_spacing = vec2(8., 8.);
        s.visuals.window_corner_radius = 18.into();
        s.visuals.window_shadow = epaint::Shadow {
            offset: [0, 14],
            blur: 40,
            spread: 0,
            color: Color32::from_black_alpha(85),
        };
    });
}
pub fn text(ui: &Ui, p: Pos2, t: &str, size: f32, bold: bool, col: Color32, width: f32) {
    if width <= 1. || !ui.is_rect_visible(r(p.x, p.y - size, width, size * 2.)) {
        return;
    }
    let galley = single_line(ui, t, font(size, bold), col, width);
    ui.painter()
        .galley(p - vec2(0., galley.size().y / 2.), galley, col);
}

pub fn single_line(ui: &Ui, t: &str, font: FontId, col: Color32, width: f32) -> Arc<Galley> {
    let mut job = text::LayoutJob::simple_singleline(t.into(), font, col);
    job.wrap.max_width = width.max(1.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    ui.painter().layout_job(job)
}
pub fn center(ui: &Ui, p: Pos2, t: &str, size: f32, bold: bool, col: Color32) {
    ui.painter()
        .text(p, Align2::CENTER_CENTER, t, font(size, bold), col);
}
pub fn icon(ui: &Ui, p: Pos2, name: &str, size: f32, col: Color32) {
    crate::glyphs::paint(ui, p, name, size, col);
}
pub fn target(ui: &mut Ui, area: Rect, label: &str) -> Response {
    let resp = ui
        .allocate_rect(area, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if label.is_empty() {
        resp
    } else {
        resp.on_hover_text(label)
    }
}
pub fn ib(ui: &mut Ui, p: Pos2, name: &str, tip: &str, col: Color32, w: f32) -> bool {
    let rect = square(p, w);
    let response = target(ui, rect, tip);
    if response.hovered() {
        fill(ui, rect, w / 2., fade(col, 0.12))
    }
    icon(ui, p, name, (w * 0.52).min(21.), col);
    response.clicked()
}
pub fn button(ui: &mut Ui, rect: Rect, name: &str, label: &str, bg: Color32, fg: Color32) -> bool {
    let response = target(ui, rect, "");
    button_face(ui, &response, name, label, bg, fg);
    response.clicked()
}

pub fn action(ui: &mut Ui, width: f32, glyph: &str, label: &str, bg: Color32, fg: Color32) -> bool {
    let (_, response) = ui.allocate_exact_size(vec2(width, 42.), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    button_face(ui, &response, glyph, label, bg, fg);
    response.clicked()
}

pub fn button_face(
    ui: &Ui,
    response: &Response,
    name: &str,
    label: &str,
    bg: Color32,
    fg: Color32,
) {
    let rect = response.rect;
    fill(ui, rect, rect.height() / 2., bg);
    if response.hovered() {
        fill(ui, rect, rect.height() / 2., fade(fg, 0.10))
    }
    if bg.a() < 250 {
        border(ui, rect, rect.height() / 2., fade(fg, 0.2))
    }
    if response.has_focus() {
        border(ui, rect.expand(2.), rect.height() / 2. + 2., fg)
    }
    let glyph = if name.is_empty() { 0. } else { 23. };
    let padding = if rect.width() < 130. { 12. } else { 16. };
    let space = (rect.width() - glyph - padding).max(1.);
    let mut size = if rect.height() >= 42. { 15. } else { 13.5 };
    let measure = |size| {
        ui.painter()
            .layout_no_wrap(label.into(), font(size, true), fg)
            .size()
            .x
    };
    let mut width = measure(size);
    if width > space {
        // The text atlas rounds glyph metrics at each DPI. Check the actual
        // width again instead of assuming font sizes scale linearly.
        size = (size * space / width).max(11.5);
        width = measure(size);
        while width > space && size > 11.5 {
            size = (size - 0.5).max(11.5);
            width = measure(size);
        }
        if width > space {
            response.clone().on_hover_text(label);
            width = space;
        }
    }
    let start = rect.center() - vec2((width + glyph) / 2., 0.);
    if !name.is_empty() {
        icon(ui, start + vec2(8., 0.), name, 16., fg);
    }
    text(
        ui,
        start + vec2(glyph, 0.),
        label,
        size,
        true,
        fg,
        width + 2.,
    );
}
pub fn headphones(ui: &Ui, c: Pos2, scale: f32, fg: Color32) {
    let points = (0..=16)
        .map(|i| {
            let angle = std::f32::consts::PI * (1. + i as f32 / 16.);
            c + Vec2::angled(angle) * (6. * scale)
        })
        .collect();
    ui.painter().add(Shape::line(points, (1.6 * scale, fg)));
    for direction in [-1., 1.] {
        let ear = Rect::from_center_size(
            c + vec2(direction * 5.15, 2.4) * scale,
            vec2(3.4, 6.6) * scale,
        );
        fill(ui, ear, 1.7 * scale, fg);
    }
}

pub enum ListenerBadge {
    Player { left: Pos2, size: f32 },
    Right(Pos2),
    OnArt(Pos2),
}

fn badge_width(ui: &Ui, label: &str, size: f32, compact: bool) -> f32 {
    let width = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font(size, true), WHITE)
        .size()
        .x;
    if compact {
        let scale = size / 13.;
        width.max(10. * scale) + 35. * scale
    } else {
        width.max(17.) + 39.
    }
}

pub fn player_badge_width(ui: &Ui, reading: crate::audience::Reading, size: f32) -> f32 {
    badge_width(ui, &reading.label(), size, true)
}

/// Returns the space to reserve for the badge and its gap to the adjacent text.
pub fn listener_badge(
    ui: &mut Ui,
    placement: ListenerBadge,
    reading: crate::audience::Reading,
    p: Palette,
) -> f32 {
    use crate::{
        audience::Reading,
        i18n::{msg, tr},
    };
    let on_art = matches!(placement, ListenerBadge::OnArt(_));
    let compact = matches!(placement, ListenerBadge::Player { .. });
    let label = if on_art && ui.clip_rect().width() >= 820. {
        msg("Сейчас слушают  ·  {}", &[&reading.label()])
    } else {
        reading.label()
    };
    let fg = if on_art {
        WHITE
    } else if reading.count().is_some() {
        p.accent
    } else {
        p.dim
    };
    let size = match placement {
        ListenerBadge::Player { size, .. } => size,
        _ => 13.,
    };
    let scale = size / 13.;
    let (radius, inset) = if compact {
        (11. * scale, 8. * scale)
    } else {
        (13., 10.)
    };
    let width = badge_width(ui, &label, size, compact);
    let left = match placement {
        ListenerBadge::Player { left, .. } => left,
        ListenerBadge::Right(right) | ListenerBadge::OnArt(right) => right - vec2(width, 0.),
    };
    let rect = r(left.x, left.y - radius, width, radius * 2.);
    let bg = if on_art {
        Color32::from_black_alpha(155)
    } else if reading.count().is_some() {
        p.tint
    } else {
        mix(p.side, p.dim, 0.10)
    };
    fill(ui, rect, radius, bg);
    if !compact {
        border(ui, rect, radius, fade(fg, 0.22));
    }
    let c = left + vec2(inset + 6. * scale, 0.);
    headphones(ui, c, scale, fg);
    text(
        ui,
        left + vec2(inset + 19. * scale, 0.),
        &label,
        size,
        true,
        fg,
        width - inset - 19. * scale - 2.,
    );
    let hint = match reading {
        Reading::Known { count, .. } => format!(
            "{}\n{}",
            msg("Сейчас слушают  ·  {}", &[&count]),
            reading.hint()
        ),
        _ => format!("{}\n{}", tr("Сейчас слушают"), reading.hint()),
    };
    ui.interact(
        rect,
        ui.next_auto_id()
            .with(("listeners", rect.min.x.to_bits(), rect.min.y.to_bits())),
        Sense::hover(),
    )
    .on_hover_text(hint);
    width + inset
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub side: Color32,
    pub player: Color32,
    pub card: Color32,
    pub fg: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub ink: Color32,
    pub line: Color32,
    pub tint: Color32,
}
impl Palette {
    pub fn from(s: &Settings, dark: bool) -> Self {
        let color = |a, b| hex(if dark { a } else { b });
        let a = u32::from_str_radix(s.accent.trim_start_matches('#'), 16)
            .map(hex)
            .unwrap_or_else(|_| {
                oklch(
                    0.80,
                    0.14 * s.wave_saturation as f32 / 100.,
                    s.wave_hue as f32,
                )
            });
        let accent = if dark { a } else { mix(a, hex(0x100b32), 0.47) };
        let side = color(0x1c1f29, 0xf1f2fa);
        Self {
            dark,
            bg: color(0x101116, 0xfcfcff),
            side,
            player: color(0x212431, 0xe8eaf5),
            card: color(0x242631, 0xebeef6),
            fg: color(0xf6f6fe, 0x1a1b29),
            dim: color(0xabb0c6, 0x5c617a),
            accent,
            ink: color(0x161426, 0xffffff),
            line: color(0x323441, 0xdedfeb),
            tint: mix(side, accent, 0.16),
        }
    }
}
// Port of Download Internet Video 1.6 BannerWidget (bboyJohnn, MIT).
fn oklch(l: f32, c: f32, h: f32) -> Color32 {
    let (b, a) = h.to_radians().sin_cos();
    let (a, b) = (a * c, b * c);
    let x = (l + 0.39633778 * a + 0.21580376 * b).powi(3);
    let y = (l - 0.10556135 * a - 0.06385417 * b).powi(3);
    let z = (l - 0.08948418 * a - 1.2914855 * b).powi(3);
    let ch = |v: f32| {
        let v = v.clamp(0., 1.);
        (255.
            * if v < 0.0031308 {
                v * 12.92
            } else {
                1.055 * v.powf(1. / 2.4) - 0.055
            })
        .round() as u8
    };
    Color32::from_rgb(
        ch(4.076742 * x - 3.3077116 * y + 0.23096994 * z),
        ch(-1.268438 * x + 2.6097574 * y - 0.3413194 * z),
        ch(-0.004196086 * x - 0.7034186 * y + 1.7076147 * z),
    )
}

pub fn banner(ui: &Ui, rect: Rect, s: &Settings, p: Palette, t: f32, boost: f32) {
    let h = s.wave_hue as f32;
    let sat = s.wave_saturation as f32 / 100.;
    let stops = if p.dark {
        [(0.46, 0.15, -14.), (0.56, 0.16, 0.), (0.66, 0.13, 24.)]
    } else {
        [(0.52, 0.16, -14.), (0.62, 0.16, 0.), (0.74, 0.12, 24.)]
    };
    let [a, b, c] = stops.map(|(l, ch, d)| oklch(l, ch * sat, h + d));
    let w = rect.width();
    let ht = rect.height();
    let glows = [
        (0.8, 0.05, 1.45, 0.235, 0.33),
        (0.3, 0.95, 1.1, 0.15, 0.21),
        (0.58, 0.40, 0.75, 0.11, 0.47),
    ]
    .map(|(x, y, r, f, speed)| {
        (
            pos2(
                w * (x + (t * speed).sin() * 0.05),
                ht * (y + (t * speed * 1.3).cos() * 0.1),
            ),
            r * ht,
            f,
        )
    });
    let columns = (w / 10.).ceil().clamp(48., 256.) as u32;
    gradient(ui, rect, 18., [columns, 10], |u, v| {
        let mut color = if u <= 0.55 {
            mix(a, b, u / 0.55)
        } else {
            mix(b, c, (u - 0.55) / 0.45)
        };
        for (center, r, f) in glows {
            color = mix(
                color,
                WHITE,
                f * (1. - pos2(u * w, v * ht).distance(center) / r).max(0.),
            );
        }
        color
    });
    let scale = 30. * (1. + 0.22 * boost) / 32.;
    for (offset, alpha, duration) in [
        (0., 0.25, 7.),
        (3., 0.5, 10.),
        (5., 0.75, 13.),
        (7., 1., 20.),
    ] {
        wave_edge(
            ui,
            rect,
            fade(p.bg, alpha),
            scale,
            offset,
            t.rem_euclid(duration) * 176. / duration,
        );
    }
}

// Join consecutive cross-sections. The first and last vertices of a
// section can be transparent, to integrate coverage at the silhouette.
fn join_row(mesh: &mut Mesh, stride: u32) {
    let n = mesh.vertices.len() as u32;
    if n < stride * 2 {
        return;
    }
    for i in n - stride..n - 1 {
        mesh.add_triangle(i - stride, i - stride + 1, i);
        mesh.add_triangle(i, i - stride + 1, i + 1);
    }
}

// Use circular arcs for the corners, independently of the resolution of
// the gradient. An extra strip follows the normal of the rounded outline.
pub fn gradient(
    ui: &Ui,
    rect: Rect,
    radius: f32,
    grid: [u32; 2],
    color: impl Fn(f32, f32) -> Color32,
) {
    let [nx, ny] = grid;
    let (w, h) = (rect.width(), rect.height());
    let ppp = ui.ctx().pixels_per_point();
    let half = 0.58 / ppp;
    let r = radius.min(w.min(h) * 0.5);
    let steps = (2.0 * (r * ppp).sqrt()).ceil().clamp(6., 24.) as u32;
    let stride = nx + 3;
    let rows = 2 * steps + ny + 3;
    let mut mesh = Mesh::default();
    mesh.vertices.reserve((rows * stride) as usize);
    mesh.indices
        .reserve(((rows - 1) * (stride - 1) * 6) as usize);
    let mut row = |center_y: f32, normal: Vec2, outer: bool| {
        let outside = vec2(r, center_y) + normal * (r + half);
        let inside = if outer {
            outside
        } else {
            vec2(r, center_y) + normal * (r - half)
        };
        mesh.colored_vertex(rect.min + outside, Color32::TRANSPARENT);
        for col in 0..=nx {
            let x = inside.x + (w - 2. * inside.x) * col as f32 / nx as f32;
            let c = if outer {
                Color32::TRANSPARENT
            } else {
                color(x / w, inside.y / h)
            };
            mesh.colored_vertex(rect.min + vec2(x, inside.y), c);
        }
        mesh.colored_vertex(
            rect.min + vec2(w - outside.x, outside.y),
            Color32::TRANSPARENT,
        );
        join_row(&mut mesh, stride);
    };
    row(r, Vec2::UP, true);
    for j in 0..=steps {
        let (sin, cos) = (std::f32::consts::FRAC_PI_2 * j as f32 / steps as f32).sin_cos();
        row(r, vec2(-sin, -cos), false);
    }
    for j in 1..ny {
        row(r + (h - 2. * r) * j as f32 / ny as f32, Vec2::LEFT, false);
    }
    for j in (0..=steps).rev() {
        let (sin, cos) = (std::f32::consts::FRAC_PI_2 * j as f32 / steps as f32).sin_cos();
        row(h - r, vec2(-sin, cos), false);
    }
    row(h - r, Vec2::DOWN, true);
    ui.painter().add(Shape::mesh(mesh));
}

fn wave_edge(ui: &Ui, rect: Rect, color: Color32, scale: f32, offset: f32, phase: f32) {
    let ppp = ui.ctx().pixels_per_point();
    let count = (rect.width() * ppp / 5.).ceil().clamp(128., 1024.) as u32;
    // Keep the transition just over one physical pixel, even on a HiDPI
    // display. Never round the moving curve to whole rows of pixels.
    let half = 0.675 / ppp;
    let mut mesh = Mesh::default();
    mesh.vertices.reserve((3 * (count + 1)) as usize);
    mesh.indices.reserve((12 * count) as usize);
    for k in 0..=count {
        let u = k as f32 / count as f32;
        let x = rect.left() + u * rect.width();
        let t = (150. * u + 26. - phase).rem_euclid(176.) / 88.;
        let f = t.min(2. - t);
        let y = rect.bottom() + (-8. + offset - 18. * f * f * (3. - 2. * f)) * scale;
        mesh.colored_vertex(pos2(x, y - half), Color32::TRANSPARENT);
        mesh.colored_vertex(pos2(x, y + half), color);
        mesh.colored_vertex(pos2(x, rect.bottom().max(y + half)), color);
        join_row(&mut mesh, 3);
    }
    ui.painter().add(Shape::mesh(mesh));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_wave_has_fractional_coverage_at_each_dpi() {
        let ctx = Context::default();
        for scale in [1., 1.25, 1.5, 2.] {
            let frame = |phase| {
                crate::snapshot::snapshot(&ctx, vec2(430., 48.), 48., scale, |ctx| {
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        wave_edge(ui, ui.max_rect(), WHITE, 1.0, 0., phase);
                    });
                })
            };
            let first = frame(0.);
            let next = frame(0.25);
            let mut covered = 0;
            let mut changed = 0;
            for x in 0..first.width() {
                let column = (0..first.height()).map(|y| y * first.width() + x);
                if column
                    .clone()
                    .any(|i| (1..255).contains(&first.pixels[i].a()))
                {
                    covered += 1
                }
                if column
                    .clone()
                    .any(|i| first.pixels[i].a() != next.pixels[i].a())
                {
                    changed += 1
                }
            }
            // A hard, pixel-snapped boundary only changes in a few columns.
            assert!(
                covered * 100 > first.width() * 98,
                "coverage at {scale}x: {covered}"
            );
            assert!(
                changed * 100 > first.width() * 85,
                "motion at {scale}x: {changed}"
            );
        }
    }
}
