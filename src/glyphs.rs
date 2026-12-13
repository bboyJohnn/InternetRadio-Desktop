//! Render Lucide outlines on the physical pixel grid. The normal text atlas
//! rounds the font size and position independently, which is very noticeable
//! on a small, symmetric control such as a cog or a pair of chevrons.
use ab_glyph::{point, Font, FontRef};
use eframe::egui::{
    pos2, Color32, ColorImage, Id, Pos2, Rect, TextureHandle, TextureOptions, Ui, Vec2,
};
use std::collections::HashMap;
use std::sync::LazyLock;

static LUCIDE: LazyLock<FontRef<'static>> = LazyLock::new(|| {
    FontRef::try_from_slice(include_bytes!("../assets/lucide.ttf")).expect("embedded Lucide font")
});

#[derive(Clone, Default)]
struct Masks {
    scale: f32,
    textures: HashMap<(char, usize), TextureHandle>,
}

// The deck needs solid icons with the same smooth edges as the line icons.
// A 24-unit view box keeps them independent of the installed text fonts.
fn outline(symbol: char, extent: f32) -> Option<ab_glyph::OutlinedGlyph> {
    use ab_glyph::{
        GlyphId, Outline,
        OutlineCurve::{Cubic, Line, Quad},
        OutlinedGlyph, PxScaleFactor,
    };
    let p = |x: f32, y: f32| point(x, 24. - y);
    let curves = match symbol {
        // GitHub Octicons mark-github-16, converted to absolute curves.
        // https://github.com/primer/octicons/blob/main/icons/mark-github-16.svg
        // Copyright GitHub Inc. MIT license in NOTICE.txt.
        c if crate::icons::GITHUB.starts_with(c) => {
            let g = |x: f32, y: f32| p(x * 1.5, y * 1.5);
            vec![
                Cubic(
                    g(6.766, 11.328),
                    g(4.703, 11.078),
                    g(3.25, 9.594),
                    g(3.25, 7.672),
                ),
                Cubic(
                    g(3.25, 7.672),
                    g(3.25, 6.891),
                    g(3.531, 6.047),
                    g(4., 5.484),
                ),
                Cubic(
                    g(4., 5.484),
                    g(3.797, 4.969),
                    g(3.828, 3.875),
                    g(4.063, 3.422),
                ),
                Cubic(
                    g(4.063, 3.422),
                    g(4.688, 3.344),
                    g(5.531, 3.672),
                    g(6.031, 4.125),
                ),
                Cubic(
                    g(6.031, 4.125),
                    g(6.625, 3.938),
                    g(7.25, 3.844),
                    g(8.016, 3.844),
                ),
                Cubic(
                    g(8.016, 3.844),
                    g(8.781, 3.844),
                    g(9.406, 3.938),
                    g(9.969, 4.109),
                ),
                Cubic(
                    g(9.969, 4.109),
                    g(10.453, 3.672),
                    g(11.313, 3.344),
                    g(11.938, 3.422),
                ),
                Cubic(
                    g(11.938, 3.422),
                    g(12.156, 3.844),
                    g(12.188, 4.937),
                    g(11.984, 5.469),
                ),
                Cubic(
                    g(11.984, 5.469),
                    g(12.484, 6.062),
                    g(12.75, 6.859),
                    g(12.75, 7.672),
                ),
                Cubic(
                    g(12.75, 7.672),
                    g(12.75, 9.594),
                    g(11.297, 11.047),
                    g(9.203, 11.312),
                ),
                Cubic(
                    g(9.203, 11.312),
                    g(9.734, 11.656),
                    g(10.093, 12.406),
                    g(10.093, 13.266),
                ),
                Line(g(10.093, 13.266), g(10.093, 14.891)),
                Cubic(
                    g(10.093, 14.891),
                    g(10.093, 15.359),
                    g(10.484, 15.625),
                    g(10.953, 15.438),
                ),
                Cubic(
                    g(10.953, 15.438),
                    g(13.781, 14.359),
                    g(16., 11.53),
                    g(16., 8.03),
                ),
                Cubic(g(16., 8.03), g(16., 3.61), g(12.406, 0.), g(7.984, 0.)),
                Cubic(g(7.984, 0.), g(3.563, 0.), g(0., 3.61), g(0., 8.031)),
                Cubic(
                    g(0., 8.031),
                    g(-0.0092, 11.3467),
                    g(2.0582, 14.3135),
                    g(5.172, 15.453),
                ),
                Cubic(
                    g(5.172, 15.453),
                    g(5.594, 15.609),
                    g(6., 15.328),
                    g(6., 14.906),
                ),
                Line(g(6., 14.906), g(6., 13.656)),
                Cubic(
                    g(6., 13.656),
                    g(5.781, 13.75),
                    g(5.5, 13.812),
                    g(5.25, 13.812),
                ),
                Cubic(
                    g(5.25, 13.812),
                    g(4.219, 13.812),
                    g(3.61, 13.25),
                    g(3.172, 12.203),
                ),
                Cubic(
                    g(3.172, 12.203),
                    g(3., 11.781),
                    g(2.812, 11.531),
                    g(2.453, 11.484),
                ),
                Cubic(
                    g(2.453, 11.484),
                    g(2.266, 11.469),
                    g(2.203, 11.391),
                    g(2.203, 11.297),
                ),
                Cubic(
                    g(2.203, 11.297),
                    g(2.203, 11.109),
                    g(2.516, 10.969),
                    g(2.828, 10.969),
                ),
                Cubic(
                    g(2.828, 10.969),
                    g(3.281, 10.969),
                    g(3.672, 11.25),
                    g(4.078, 11.829),
                ),
                Cubic(
                    g(4.078, 11.829),
                    g(4.391, 12.281),
                    g(4.718, 12.484),
                    g(5.109, 12.484),
                ),
                Cubic(
                    g(5.109, 12.484),
                    g(5.5, 12.484),
                    g(5.75, 12.344),
                    g(6.109, 11.984),
                ),
                Cubic(
                    g(6.109, 11.984),
                    g(6.375, 11.719),
                    g(6.579, 11.484),
                    g(6.766, 11.328),
                ),
            ]
        }
        '♥' => vec![
            Cubic(p(12., 6.), p(6., -1.), p(-3., 8.), p(4., 15.)),
            Line(p(4., 15.), p(10.6, 21.)),
            Quad(p(10.6, 21.), p(12., 22.2), p(13.4, 21.)),
            Line(p(13.4, 21.), p(20., 15.)),
            Cubic(p(20., 15.), p(27., 8.), p(18., -1.), p(12., 6.)),
        ],
        '▶' => vec![
            Quad(p(5., 5.), p(5., 1.), p(8.5, 3.)),
            Line(p(8.5, 3.), p(20.5, 10.)),
            Quad(p(20.5, 10.), p(24., 12.), p(20.5, 14.)),
            Line(p(20.5, 14.), p(8.5, 21.)),
            Quad(p(8.5, 21.), p(5., 23.), p(5., 19.)),
            Line(p(5., 19.), p(5., 5.)),
        ],
        _ => {
            let font = &*LUCIDE;
            let id = font.glyph_id(symbol);
            let scale = extent / font.height_unscaled();
            let origin = point(
                (extent - font.h_advance_unscaled(id) * scale) * 0.5,
                font.ascent_unscaled() * scale,
            );
            return font.outline_glyph(id.with_scale_and_position(extent, origin));
        }
    };
    let shape = Outline {
        bounds: ab_glyph::Rect {
            min: p(0., 0.),
            max: p(24., 24.),
        },
        curves,
    };
    let scale = PxScaleFactor {
        horizontal: extent / 24.,
        vertical: extent / 24.,
    };
    Some(OutlinedGlyph::new(
        GlyphId(0).with_scale_and_position(extent, point(0., extent)),
        shape,
        scale,
    ))
}

fn coverage(symbol: char, side: usize) -> ColorImage {
    // Each output texel integrates the outline over a square of subpixels.
    // ab_glyph additionally gives fractional coverage at the subpixel edges.
    const S: usize = 6;
    let mut density = vec![0.0; side * side];
    if let Some(outline) = outline(symbol, (side * S) as f32) {
        let start = outline.px_bounds().min;
        outline.draw(|x, y, area| {
            let px = ((start.x as i32 + x as i32) as usize) / S;
            let py = ((start.y as i32 + y as i32) as usize) / S;
            if px < side && py < side {
                density[py * side + px] += area.min(1.);
            }
        });
    }
    let pixels = density
        .into_iter()
        .map(|area| {
            let a = (area * 255. / (S * S) as f32).round() as u8;
            // Egui multiplies vertex tint and texture samples in gamma space.
            Color32::from_rgba_premultiplied(a, a, a, a)
        })
        .collect();
    ColorImage {
        size: [side, side],
        pixels,
    }
}

pub fn paint(ui: &Ui, center: Pos2, label: &str, points: f32, color: Color32) {
    let Some(symbol) = label.chars().next() else {
        return;
    };
    let scale = ui.ctx().pixels_per_point();
    let side = (points * scale).round().clamp(1., 192.) as usize;
    let at = (center.to_vec2() * scale - Vec2::splat(side as f32 * 0.5)).round() / scale;
    let rect = Rect::from_min_size(at.to_pos2(), Vec2::splat(side as f32 / scale));
    if !ui.is_rect_visible(rect) {
        return;
    }
    let id = Id::new("lucide-masks");
    let key = (symbol, side);
    let cached = ui.data_mut(|d| {
        let masks = d.get_temp_mut_or_default::<Masks>(id);
        if masks.scale != scale {
            masks.textures.clear();
            masks.scale = scale;
        }
        masks.textures.get(&key).map(TextureHandle::id)
    });
    let texture = cached.unwrap_or_else(|| {
        let handle =
            ui.ctx()
                .load_texture("lucide", coverage(symbol, side), TextureOptions::LINEAR);
        let texture = handle.id();
        ui.data_mut(|d| {
            d.get_temp_mut_or_default::<Masks>(id)
                .textures
                .insert(key, handle);
        });
        texture
    });
    ui.painter().image(
        texture,
        rect,
        Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::icons;
    #[test]
    fn outlines_keep_partial_coverage_and_solid_interiors() {
        for icon in [
            icons::GITHUB,
            icons::HOUSE,
            icons::EARTH,
            icons::SETTINGS,
            icons::PALETTE,
            icons::RADIO,
            icons::HEART,
            "♥",
            "▶",
        ] {
            for side in [16, 20, 24, 32] {
                let image = coverage(icon.chars().next().unwrap(), side);
                assert!(image.pixels.iter().any(|c| c.a() > 225));
                assert!(
                    image
                        .pixels
                        .iter()
                        .filter(|c| (10..245).contains(&c.a()))
                        .count()
                        > side
                );
                assert!(image.pixels.iter().all(|c| c.r() == c.a()));
            }
        }
    }
}
