//! Test-only CPU renderer for egui snapshots. No window, GPU or event loop needed.
use eframe::egui::{
    self,
    epaint::{Primitive, Vertex},
    Color32, ColorImage, Context, ImageData, Pos2, Rect, Rgba, TextureId, Vec2,
};
use std::collections::HashMap;
use std::path::Path;

type Textures = HashMap<TextureId, ColorImage>;

pub fn render(ctx: &Context, size: Vec2, filename: &str, frame: impl FnMut(&Context)) {
    save(Path::new(filename), snapshot(ctx, size, size.y, 1., frame));
}

// Keep the full logical viewport for layout, but only rasterize the requested
// number of rows from the top. The output is never resized after rendering.
pub(super) fn snapshot(
    ctx: &Context,
    size: Vec2,
    height: f32,
    native_scale: f32,
    mut frame: impl FnMut(&Context),
) -> ColorImage {
    let key = egui::Id::new("snapshot-textures");
    let mut textures = ctx
        .data_mut(|d| d.remove_temp::<Textures>(key))
        .unwrap_or_default();
    let screen = Rect::from_min_size(Pos2::ZERO, size);
    let mut canvas = None;
    for pass in 0..3 {
        let mut input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(native_scale);
        let output = ctx.run(input, &mut frame);
        for (id, delta) in output.textures_delta.set {
            let patch = match delta.image {
                ImageData::Color(image) => (*image).clone(),
                ImageData::Font(font) => ColorImage {
                    size: font.size,
                    pixels: font.srgba_pixels(None).collect(),
                },
            };
            if let Some([x, y]) = delta.pos {
                let atlas = textures.get_mut(&id).expect("missing texture for patch");
                for (i, row) in patch.pixels.chunks_exact(patch.width()).enumerate() {
                    let start = (y + i) * atlas.width() + x;
                    atlas.pixels[start..start + row.len()].copy_from_slice(row);
                }
            } else {
                textures.insert(id, patch);
            }
        }
        if pass == 2 {
            let scale = output.pixels_per_point;
            let w = (size.x * scale).round() as usize;
            let h = (height.min(size.y) * scale).round() as usize;
            let viewport = Rect::from_min_size(Pos2::ZERO, egui::vec2(w as f32, h as f32));
            let mut pixels = ColorImage::new([w, h], Color32::TRANSPARENT);
            for item in ctx.tessellate(output.shapes, scale) {
                let Primitive::Mesh(mut mesh) = item.primitive else {
                    continue;
                };
                // egui_glow rounds the scissor in physical pixels. Positions
                // keep their subpixel precision, and UVs stay normalized.
                let scissor = |p: Pos2| egui::pos2((p.x * scale).round(), (p.y * scale).round());
                let clip = viewport.intersect(Rect::from_min_max(
                    scissor(item.clip_rect.min),
                    scissor(item.clip_rect.max),
                ));
                if !clip.is_positive() {
                    continue;
                }
                for v in &mut mesh.vertices {
                    v.pos.x *= scale;
                    v.pos.y *= scale;
                }
                let texture = &textures[&mesh.texture_id];
                for indices in mesh.indices.as_chunks::<3>().0 {
                    let vertices = std::array::from_fn(|i| mesh.vertices[indices[i] as usize]);
                    triangle(&mut pixels, texture, clip, vertices);
                }
            }
            canvas = Some(pixels);
        }
        for id in output.textures_delta.free {
            textures.remove(&id);
        }
    }
    ctx.data_mut(|d| d.insert_temp(key, textures));
    canvas.expect("final frame")
}

fn save(filename: &Path, canvas: ColorImage) {
    let [w, h] = canvas.size;
    let bytes: Vec<_> = canvas
        .pixels
        .into_iter()
        .flat_map(|c| {
            if c.a() == 255 {
                c.to_array()
            } else {
                c.to_srgba_unmultiplied()
            }
        })
        .collect();
    image::save_buffer(
        filename,
        &bytes,
        w as u32,
        h as u32,
        image::ColorType::Rgba8,
    )
    .expect("save egui snapshot");
}

fn sample(tex: &ColorImage, u: f32, v: f32) -> Color32 {
    let [w, h] = tex.size;
    let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
    let y = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let next_x = (x as usize + 1).min(w - 1);
    let next_y = (y as usize + 1).min(h - 1);
    let a = tex.pixels[y as usize * w + x as usize];
    let b = tex.pixels[y as usize * w + next_x];
    let c = tex.pixels[next_y * w + x as usize];
    let d = tex.pixels[next_y * w + next_x];
    if (a == b && a == c && a == d) || (x.fract() == 0. && y.fract() == 0.) {
        return a;
    }
    // Like a GL_SRGB8_ALPHA8 texture, filter premultiplied samples in linear
    // space. Convert back to gamma space before applying egui's vertex tint.
    let (tx, ty) = (x.fract(), y.fract());
    let top = Rgba::from(a) * (1. - tx) + Rgba::from(b) * tx;
    let bottom = Rgba::from(c) * (1. - tx) + Rgba::from(d) * tx;
    Color32::from(top * (1. - ty) + bottom * ty)
}

fn edge(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

// Shared edges belong to exactly one triangle, including translucent rectangles.
fn inside(d: f32, a: Pos2, b: Pos2) -> bool {
    d > 0.0 || (d == 0.0 && (b.y < a.y || (b.y == a.y && b.x > a.x)))
}

fn triangle(canvas: &mut ColorImage, tex: &ColorImage, clip: Rect, [a, mut b, mut c]: [Vertex; 3]) {
    let area = edge(a.pos, b.pos, c.pos);
    if area == 0.0 {
        return;
    }
    if area < 0.0 {
        std::mem::swap(&mut b, &mut c);
    }
    let inv = area.abs().recip();
    let min = a.pos.min(b.pos).min(c.pos).max(clip.min);
    let max = a.pos.max(b.pos).max(c.pos).min(clip.max);
    let fixed = (a.uv == b.uv && b.uv == c.uv).then(|| sample(tex, a.uv.x, a.uv.y));
    let solid = a.color == b.color && b.color == c.color;
    // Sample at pixel centers, including top and left edges exactly on a half-pixel.
    let bound = |v: f32| (v - 0.5).ceil() as usize;
    for y in bound(min.y)..bound(max.y) {
        for x in bound(min.x)..bound(max.x) {
            let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
            let u = edge(b.pos, c.pos, p);
            let v = edge(c.pos, a.pos, p);
            let w = edge(a.pos, b.pos, p);
            if !inside(u, b.pos, c.pos) || !inside(v, c.pos, a.pos) || !inside(w, a.pos, b.pos) {
                continue;
            }
            let mix = |aa: f32, bb: f32, cc: f32| (aa * u + bb * v + cc * w) * inv;
            let texel = fixed.unwrap_or_else(|| {
                sample(
                    tex,
                    mix(a.uv.x, b.uv.x, c.uv.x),
                    mix(a.uv.y, b.uv.y, c.uv.y),
                )
            });
            let tint = if solid {
                a.color
            } else {
                let channel = |i: usize| {
                    mix(a.color[i] as f32, b.color[i] as f32, c.color[i] as f32).round() as u8
                };
                Color32::from_rgba_premultiplied(channel(0), channel(1), channel(2), channel(3))
            };
            let index = y * canvas.width() + x;
            // Both inputs are already premultiplied. Only the PNG needs straight alpha.
            canvas.pixels[index] = canvas.pixels[index].blend(texel * tint);
        }
    }
}

#[test]
fn filtering_keeps_premultiplied_edges() {
    let mut tex = ColorImage::new([2, 2], Color32::TRANSPARENT);
    tex.pixels[0] = Color32::RED;
    tex.pixels[3] = Color32::RED;
    assert_eq!(sample(&tex, 0.25, 0.25), Color32::RED);
    assert_eq!(sample(&tex, 0.75, 0.25), Color32::TRANSPARENT);
    let middle = sample(&tex, 0.5, 0.5);
    assert_eq!(middle.to_array(), [188, 0, 0, 128]);
    assert_eq!(Color32::BLUE.blend(middle).to_array(), [188, 0, 127, 255]);
}

#[test]
fn scaled_clip_and_translucent_quad_share_one_pixel_grid() {
    let color = Color32::from_rgba_premultiplied(80, 40, 20, 128);
    let image = snapshot(&Context::default(), egui::vec2(8., 8.), 6., 2., |ctx| {
        let clip = Rect::from_min_max(egui::pos2(2., 2.), egui::pos2(6., 6.));
        ctx.layer_painter(egui::LayerId::background())
            .with_clip_rect(clip)
            .rect_filled(
                Rect::from_min_size(Pos2::ZERO, egui::vec2(8., 8.)),
                0.,
                color,
            );
    });
    assert_eq!(image.size, [16, 12]);
    for y in 0..12 {
        for x in 0..16 {
            let inside = (4..12).contains(&x) && y >= 4;
            assert_eq!(
                image.pixels[y * 16 + x],
                if inside { color } else { Color32::TRANSPARENT }
            );
        }
    }
}

#[test]
#[ignore = "Compare native Windows DPI scales without opening a window"]
fn dpi_previews() {
    use crate::{app::Radio, model::Library};
    let output = std::env::var_os("RADIO_SHOTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&output).expect("create snapshot directory");
    let ctx = Context::default();
    let mut radio = Radio::init(&ctx, Library::default(), false);
    // Compare the same phase of the wave at every scale.
    radio.lib.settings.wave_motion = false;
    radio.t = 1.75;
    for (percent, height) in [(100, 118), (125, 148), (150, 177), (200, 236)] {
        let pixels = snapshot(
            &ctx,
            egui::vec2(1152., 750.),
            118.,
            percent as f32 / 100.,
            |c| radio.frame(c),
        );
        assert_eq!(pixels.size, [1152 * percent / 100, height]);
        save(&output.join(format!("radio-dpi-{percent}.png")), pixels);
    }
}

#[test]
#[ignore = "Explicit offscreen screenshots, no audio, network or user profile"]
fn previews() {
    use crate::{
        app::{Dialog, Page, Radio},
        model::Library,
    };
    use egui::vec2;
    let ctx = Context::default();
    let library = Library {
        settings: crate::model::Settings::portable_defaults(),
        ..Library::default()
    };
    let mut radio = Radio::init(&ctx, library, false);
    let output = std::env::var_os("RADIO_SHOTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let save = |app: &mut Radio, name: &str, size: Vec2| {
        // Each preview shows the settled layout at that size, independent
        // of any asynchronous work from the previous viewport.
        app.art = crate::art::Art::new(&ctx, false);
        render(
            &ctx,
            size,
            output.join(format!("radio-{name}.png")).to_str().unwrap(),
            |c| app.frame(c),
        );
    };
    save(&mut radio, "home", vec2(1320., 884.));
    save(&mut radio, "small", vec2(860., 590.));
    save(&mut radio, "medium", vec2(1060., 800.));
    radio.popup(Dialog::Style);
    save(&mut radio, "style", vec2(1320., 884.));
    save(&mut radio, "compact-style", vec2(860., 590.));
    radio.lib.settings.android_logo = false;
    save(&mut radio, "style-classic", vec2(1100., 735.));
    radio.lib.settings.android_logo = true;
    radio.dialog = None;
    radio.go(Page::Queue);
    save(&mut radio, "queue", vec2(1100., 710.));
    radio.go(Page::Home);
    radio.popup(Dialog::Tune);
    save(&mut radio, "tune", vec2(940., 630.));
    radio.popup(Dialog::Filters);
    save(&mut radio, "filters", vec2(1024., 680.));
    // Keep the README example separate from the long synthetic test URL below.
    radio.go(Page::Playing);
    radio.station_menu(&radio.player.current.clone());
    save(&mut radio, "station", vec2(1120., 800.));
    radio.lib.settings.theme = "light".into();
    radio.go(Page::Settings);
    save(&mut radio, "settings", vec2(1100., 735.));
    radio.go(Page::Playing);
    radio.popup(Dialog::Eq);
    save(&mut radio, "eq", vec2(940., 630.));
    radio.mini = true;
    save(&mut radio, "mini", vec2(460., 104.));
}

#[test]
#[ignore = "Offline multilingual dialogs at normal and minimum window sizes"]
fn localization_previews() {
    use crate::{
        app::{Dialog, Page, Radio},
        model::Library,
    };
    use egui::vec2;
    let output = std::env::var_os("RADIO_SHOTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&output).unwrap();
    for (lang, name, size, light) in [
        ("ru", "station", vec2(1120., 800.), false),
        ("ru", "folder", vec2(940., 658.), false),
        ("ru", "settings", vec2(1150., 884.), false),
        ("en", "station", vec2(860., 590.), false),
        ("de", "folder", vec2(860., 590.), true),
        ("en", "settings", vec2(1100., 760.), true),
        ("zh-Hans", "settings", vec2(980., 750.), false),
        ("ja", "folder", vec2(860., 590.), true),
        ("ko", "station", vec2(940., 740.), false),
        ("ar", "settings", vec2(1020., 760.), false),
        ("de", "station", vec2(1100., 800.), true),
    ] {
        let ctx = Context::default();
        let mut lib = Library::default();
        lib.settings.language = lang.into();
        if light {
            lib.settings.theme = "light".into();
        }
        let mut a = Radio::init(&ctx, lib, false);
        match name {
            "settings" => a.go(Page::Settings),
            "folder" => a.add_folder(),
            _ => {
                a.go(Page::Playing);
                let mut station = a.player.current.clone();
                station.url = format!("https://radio.example/live?access={}", "x".repeat(900));
                station.homepage = "https://radio.example/".into();
                station.tags = vec!["jazz".into(), "soul".into(), "lo-fi".into()];
                station.votes = 51;
                station.clicks = 79;
                a.draft = station;
                a.popup(Dialog::Actions);
            }
        }
        render(
            &ctx,
            size,
            output
                .join(format!("radio-{lang}-{name}.png"))
                .to_str()
                .unwrap(),
            |c| a.frame(c),
        );
    }
}

#[test]
#[ignore = "Offline listener badges, search filters and player at minimum size"]
fn audience_previews() {
    use crate::{
        app::{Dialog, Page, Radio},
        catalog::Filters,
        model::Library,
        player::Phase,
    };
    let output = std::env::var_os("RADIO_SHOTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&output).unwrap();
    let ctx = Context::default();
    let mut app = Radio::init(&ctx, Library::default(), false);
    let save = |app: &mut Radio, name: &str, size: Vec2| {
        app.art = crate::art::Art::new(&ctx, false);
        render(
            &ctx,
            size,
            output.join(format!("radio-{name}.png")).to_str().unwrap(),
            |c| app.frame(c),
        );
    };
    let small = egui::vec2(860., 590.);
    app.go(Page::Search(
        Filters {
            order: "listeners".into(),
            ..Default::default()
        },
        "Результаты поиска".into(),
    ));
    app.matches.truncate(5);
    for (s, n) in app.matches.iter().zip([620, 2672, 0]) {
        app.audience.seed(s, n);
    }
    app.player.start(&app.matches, 1, false);
    app.player.phase = Phase::Live;
    save(&mut app, "counts", small);
    save(&mut app, "counts-wide", egui::vec2(1440., 800.));
    app.popup(Dialog::Filters);
    save(&mut app, "count-filter", small);
    app.go(Page::Playing);
    save(&mut app, "count-player", small);
    app.mini = true;
    save(&mut app, "count-mini", egui::vec2(460., 104.));
}

#[test]
#[ignore = "Offline player settings and three listener positions at minimum window size"]
fn player_layout_previews() {
    use crate::{
        app::{Page, Radio},
        model::{Library, ListenerPosition},
        player::Phase,
    };
    const WIDTH: usize = 860;
    const HEIGHT: usize = 590;
    const DECK: usize = 76;
    let output = std::env::var_os("RADIO_SHOTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&output).expect("create snapshot directory");
    let ctx = Context::default();
    let mut lib = Library::default();
    lib.settings.language = "ru".into();
    lib.settings.show_listeners = true;
    lib.settings.wave_motion = false;
    let mut app = Radio::init(&ctx, lib, false);
    app.go(Page::Settings);
    let tune = |app: &mut Radio, name: &str| {
        let index = app
            .all
            .iter()
            .position(|s| s.name == name)
            .expect("bundled preview station");
        app.player.start(&app.all, index, false);
        app.player.phase = Phase::Live;
        app.audience.seed(&app.player.current, 2672);
    };
    tune(&mut app, "SomaFM Groove Salad");
    let size = egui::vec2(1240., 970.);
    save(
        &output.join("radio-deck-settings.png"),
        snapshot(&ctx, size, size.y, 1., |c| app.frame(c)),
    );

    // Keep the same station and font sizes within each strip for comparison.
    let positions = [
        ListenerPosition::BesideName,
        ListenerPosition::BelowName,
        ListenerPosition::AfterHeart,
    ];
    let small = egui::vec2(WIDTH as f32, HEIGHT as f32);
    for (name, filename, badge, text) in [
        ("DFM", "radio-deck-positions.png", 13, 15),
        (
            "SomaFM Heavyweight Reggae",
            "radio-deck-positions-long.png",
            18,
            20,
        ),
    ] {
        tune(&mut app, name);
        // Keep the embedded logo consistent while comparing the three positions.
        app.art = crate::art::Art::new(&ctx, false);
        app.lib.settings.listener_size = badge;
        app.lib.settings.player_text_size = text;
        let mut strip = ColorImage::new([WIDTH, DECK * positions.len()], Color32::TRANSPARENT);
        for (row, position) in positions.into_iter().enumerate() {
            app.lib.settings.listener_position = position;
            let frame = snapshot(&ctx, small, small.y, 1., |c| app.frame(c));
            assert_eq!(frame.size, [WIDTH, HEIGHT]);
            let start = row * WIDTH * DECK;
            strip.pixels[start..start + WIDTH * DECK]
                .copy_from_slice(&frame.pixels[(HEIGHT - DECK) * WIDTH..]);
        }
        save(&output.join(filename), strip);
    }
}

#[test]
#[ignore = "Offline UI zoom previews at fixed physical window sizes"]
fn ui_scale_previews() {
    use crate::{
        app::{Page, Radio},
        model::Library,
        player::Phase,
    };

    fn window(ctx: &Context, app: &mut Radio, size: [usize; 2]) -> ColorImage {
        let zoom = f32::from(app.lib.settings.ui_scale) / 100.;
        ctx.options_mut(|options| options.zoom_factor = zoom);
        // A 100% Windows display supplies one native pixel per point. egui
        // applies zoom to the meshes, font atlas and scissor in snapshot().
        let logical = egui::vec2(size[0] as f32, size[1] as f32) / zoom;
        let image = snapshot(ctx, logical, logical.y, 1., |c| app.frame(c));
        assert_eq!(ctx.native_pixels_per_point(), Some(1.));
        assert!((ctx.pixels_per_point() - zoom).abs() < 0.001);
        assert_eq!(image.size, size);
        // The panel should cover the viewport all the way to its four edges.
        let [w, h] = size;
        for i in [w / 2, h / 2 * w, h / 2 * w + w - 1, (h - 1) * w + w / 2] {
            assert_ne!(image.pixels[i].a(), 0, "clipped viewport at {zoom}x");
        }
        image
    }

    let output = std::env::var_os("RADIO_SHOTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&output).expect("create snapshot directory");
    for (name, percent, size, page) in [
        ("settings", 100, [1240, 970], Page::Settings),
        ("compact", 110, [860, 590], Page::Settings),
        ("player", 150, [1320, 884], Page::Home),
        ("small", 80, [1100, 720], Page::Home),
    ] {
        let ctx = Context::default();
        let mut lib = Library::default();
        lib.settings.language = "ru".into();
        lib.settings.ui_scale = percent;
        lib.settings.wave_motion = false;
        let mut app = Radio::init(&ctx, lib, false);
        app.go(page);
        app.player.start(&app.all, 1, false);
        app.player.phase = Phase::Live;
        app.audience.seed(&app.player.current, 2672);
        save(
            &output.join(format!("radio-zoom-{name}.png")),
            window(&ctx, &mut app, size),
        );
    }
}

#[test]
#[ignore = "Offline catalog, grid and folder layout previews"]
fn discovery_previews() {
    use crate::{
        app::{Dialog, Page, Radio},
        catalog::Filters,
        covers::Cover,
        model::{Folder, Library},
        player::Phase,
    };
    let output = std::env::var_os("RADIO_SHOTS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&output).unwrap();
    let ctx = Context::default();
    let mut lib = Library::default();
    lib.settings.wave_motion = false;
    lib.folders.push(Folder {
        id: "music".into(),
        name: "Мой плейлист".into(),
        cover: Cover::Preset("genre_jazz.jpg"),
        ..Default::default()
    });
    let mut app = Radio::init(&ctx, lib, false);
    app.lib.favorites = app.all[..12].to_vec();
    app.lib.folders[0].ids = app.lib.favorites.iter().map(|s| s.id.clone()).collect();
    app.player.start(&app.all, 1, false);
    app.player.phase = Phase::Live;
    let show = |app: &mut Radio, name: &str, w: f32, h: f32| {
        app.art = crate::art::Art::new(&ctx, false);
        save(
            &output.join(format!("radio-{name}.png")),
            snapshot(&ctx, egui::vec2(w, h), h, 1., |c| app.frame(c)),
        );
    };
    app.go(Page::Search(Filters::default(), "Результаты поиска".into()));
    app.lib.settings.station_grid = true;
    for (s, n) in app
        .matches
        .iter()
        .zip([136, 2672, 11, 3120, 105, 73, 4, 0, 45, 210])
    {
        app.audience.seed(s, n);
    }
    show(&mut app, "grid", 1340., 844.);
    show(&mut app, "grid-small", 860., 590.);
    app.popup(Dialog::Filters);
    show(&mut app, "advanced", 1130., 735.);
    show(&mut app, "advanced-small", 860., 590.);
    app.go(Page::World);
    show(&mut app, "flags", 1160., 765.);
    app.go(Page::Genres);
    show(&mut app, "genres", 1260., 778.);
    app.go(Page::Mixes);
    show(&mut app, "mixes", 1330., 866.);
    show(&mut app, "mixes-overview", 1330., 1680.);
    app.go(Page::Folder("music".into()));
    show(&mut app, "my-music", 1120., 720.);
    app.folder_id = "music".into();
    app.folder_name = app.lib.folders[0].name.clone();
    app.popup(Dialog::Folder);
    show(&mut app, "covers", 1024., 710.);
    app.go(Page::Home);
    show(&mut app, "home-discovery", 1320., 2170.);
    show(&mut app, "home-small", 860., 590.);
    app.lib.settings.menu_counts.countries = false;
    app.lib.settings.menu_counts.folders = false;
    app.go(Page::Settings);
    show(&mut app, "menu-counts", 1200., 1230.);
    app.lib.settings.show_sidebar_queue = false;
    show(&mut app, "sidebar-queue-off", 1060., 1760.);
    app.lib.settings.menu_counts.enabled = false;
    show(&mut app, "menu-counts-off", 860., 1230.);
}
