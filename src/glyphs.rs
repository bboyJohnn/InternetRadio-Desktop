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
