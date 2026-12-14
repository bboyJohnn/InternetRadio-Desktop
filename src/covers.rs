//! Folder artwork is part of the portable profile. Only preset names or
//! small, metadata-free JPEG thumbnails are persisted, never source paths.
use crate::{
    art::Art,
    i18n::tr,
    icons as i,
    paint::{action, border, fade, fill, icon, text, Palette},
};
use base64::{engine::general_purpose::STANDARD, Engine};
use eframe::egui::{
    self, vec2, CursorIcon, Id, Rect, Sense, StrokeKind, Ui, Vec2, WidgetInfo, WidgetType,
};
use image::{
    codecs::jpeg::{JpegDecoder, JpegEncoder},
    imageops::FilterType,
    DynamicImage, GenericImageView, ImageDecoder, ImageFormat, ImageReader, Limits,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    io::Cursor,
    path::Path,
    sync::{
        mpsc::{self, Receiver},
        Arc,
    },
};

const SOURCE_LIMIT: usize = 16 * 1024 * 1024;
const MAX_JPEG: usize = 32 * 1024;
const PREFIX: &str = "data:image/jpeg;base64,";
pub const SIDE: u32 = 224;
pub const PRESETS: [(&str, &str); 6] = [
    ("wave.png", "Моя волна"),
    ("genre_jazz.jpg", "Джаз"),
    ("genre_rock.jpg", "Рок"),
    ("genre_electronic.jpg", "Электроника"),
    ("genre_classical.jpg", "Классика"),
    ("genre_chillout.jpg", "Чилаут"),
];

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(into = "String")]
pub enum Cover {
    #[default]
    Plain,
    Preset(&'static str),
    Photo {
        key: [u8; 32],
        jpeg: Arc<[u8]>,
    },
}

impl From<Cover> for String {
    fn from(cover: Cover) -> Self {
        match cover {
            Cover::Plain => String::new(),
            Cover::Preset(path) => path.into(),
            Cover::Photo { jpeg, .. } => {
                let mut value = PREFIX.to_owned();
                STANDARD.encode_string(jpeg, &mut value);
                value
            }
        }
    }
}

impl<'de> Deserialize<'de> for Cover {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        serde_json::Value::deserialize(deserializer).map(Self::from)
    }
}

impl From<serde_json::Value> for Cover {
    fn from(value: serde_json::Value) -> Self {
        let Some(value) = value.as_str() else {
            return Self::Plain;
        };
        if let Some(&(path, _)) = PRESETS.iter().find(|(path, _)| *path == value) {
            return Self::Preset(path);
        }
        let Some(encoded) = value.strip_prefix(PREFIX) else {
            return Self::Plain;
        };
        if encoded.len() > MAX_JPEG.div_ceil(3) * 4 {
            return Self::Plain;
        }
        let Ok(bytes) = STANDARD.decode(encoded) else {
            return Self::Plain;
        };
        // A broken cover must not invalidate an otherwise usable library.
        if bytes.len() > MAX_JPEG
            || !JpegDecoder::new(Cursor::new(&bytes))
                .is_ok_and(|decoder| decoder.dimensions() == (SIDE, SIDE))
        {
            return Self::Plain;
        }
        Self::photo(bytes)
    }
}

impl Cover {
    pub fn is_plain(&self) -> bool {
        matches!(self, Self::Plain)
    }

    fn photo(bytes: Vec<u8>) -> Self {
        Self::Photo {
            key: Sha256::digest(&bytes).into(),
            jpeg: bytes.into(),
        }
    }

    pub fn open(path: &Path) -> Option<Self> {
        let bytes = crate::model::read_limited(path, SOURCE_LIMIT).ok()?;
        let mut reader = ImageReader::new(Cursor::new(bytes))
            .with_guessed_format()
            .ok()?;
        if !matches!(
            reader.format(),
            Some(ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::WebP | ImageFormat::Gif)
        ) {
            return None;
        }
        let mut limits = Limits::default();
        limits.max_image_width = Some(8192);
        limits.max_image_height = Some(8192);
        limits.max_alloc = Some(128 * 1024 * 1024);
        reader.limits(limits);
        let mut decoder = reader.into_decoder().ok()?;
        let (w, h) = decoder.dimensions();
        if w == 0
            || h == 0
            || u64::from(w) * u64::from(h) > 24_000_000
            || decoder.total_bytes() > 96 * 1024 * 1024
        {
            return None;
        }
        let orientation = decoder.orientation().ok();
        let mut image = DynamicImage::from_decoder(decoder).ok()?;
        if let Some(orientation) = orientation {
            image.apply_orientation(orientation);
        }
        let (w, h) = image.dimensions();
        let side = w.min(h);
        let center = image.view((w - side) / 2, (h - side) / 2, side, side);
        let thumb = image::imageops::resize(&*center, SIDE, SIDE, FilterType::Lanczos3);
        // Composite transparent sources on the dark player background.
        let rgb = image::RgbImage::from_fn(SIDE, SIDE, |x, y| {
            let [r, g, b, a] = thumb.get_pixel(x, y).0;
            let alpha = u16::from(a);
            let blend =
                |c: u8, bg: u16| ((u16::from(c) * alpha + bg * (255 - alpha) + 127) / 255) as u8;
            image::Rgb([blend(r, 28), blend(g, 31), blend(b, 41)])
        });
        // Keep even high-detail photos small enough for a portable library.
        for quality in [88, 72, 50, 32] {
            let mut jpeg = Vec::new();
            JpegEncoder::new_with_quality(&mut jpeg, quality)
                .encode_image(&rgb)
                .ok()?;
            if jpeg.len() <= MAX_JPEG {
                return Some(Self::photo(jpeg));
            }
        }
        None
    }
}

/// A fresh draft per dialog keeps Cancel independent of the stored folder.
/// Decoder results belong to this draft, even if a different folder opens later.
#[derive(Default)]
pub struct CoverDraft {
    pub selected: Cover,
    photo: Option<Cover>,
    pending: Option<Receiver<Option<Cover>>>,
}

impl CoverDraft {
    pub fn new(selected: Cover) -> Self {
        Self {
            photo: matches!(selected, Cover::Photo { .. }).then(|| selected.clone()),
            selected,
            pending: None,
        }
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    fn choose(&mut self, ctx: &egui::Context) {
        let Some(path) = rfd::FileDialog::new()
            .set_title(crate::i18n::native("Обложка папки"))
            .add_filter(
                "JPEG, PNG, WebP, GIF",
                &["jpg", "jpeg", "png", "webp", "gif"],
            )
            .pick_file()
        else {
            return;
        };
        let (sender, receiver) = mpsc::channel();
        self.pending = Some(receiver);
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new()
            .name("radio-cover".into())
            .spawn(move || {
                let _ = sender.send(Cover::open(&path));
                ctx.request_repaint();
            });
    }

    fn poll(&mut self, error: &mut String) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return false,
            Ok(Some(cover)) => {
                self.photo = Some(cover.clone());
                self.selected = cover;
                error.clear();
            }
            _ => *error = tr("Не удалось открыть изображение").to_owned(),
        }
        self.pending = None;
        true
    }

    pub fn show(&mut self, ui: &mut Ui, art: &mut Art, p: Palette, error: &mut String) -> bool {
        let mut changed = self.poll(error);
        let busy = self.busy();
        let mut choose = false;
        ui.horizontal(|ui| {
            let width = ui.available_width() - 186. - ui.spacing().item_spacing.x;
            let (title, _) = ui.allocate_exact_size(vec2(width, 42.), Sense::hover());
            text(
                ui,
                title.left_center(),
                tr("Обложка папки"),
                15.,
                true,
                p.fg,
                width,
            );
            if busy {
                ui.spinner();
            } else {
                choose = action(ui, 186., i::UPLOAD, tr("Выбрать файл"), p.tint, p.fg);
            }
        });

        let gap = 10.;
        let side = (ui.available_width() - 16. - 4. * gap) / 6.;
        let large = 2. * side + gap;
        let (area, _) = ui.allocate_exact_size(vec2(ui.available_width(), large), Sense::hover());
        let preview = Rect::from_min_size(area.min, Vec2::splat(large));
        if !art.cover(ui, &self.selected, preview, 17.) {
            fill(ui, preview, 17., p.tint);
            icon(ui, preview.center(), i::FOLDER, 48., p.accent);
        }
        border(ui, preview, 17., fade(p.fg, 0.13));
        let origin = preview.right_top() + vec2(16., 0.);
        let tiles = std::iter::once((Some(Cover::Plain), tr("Стандартная обложка")))
            .chain(PRESETS.map(|(path, label)| (Some(Cover::Preset(path)), tr(label))))
            .chain(std::iter::once((
                self.photo.clone(),
                if self.photo.is_some() {
                    tr("Обложка папки")
                } else {
                    tr("Выбрать файл")
                },
            )));
        for (index, (choice, label)) in tiles.enumerate() {
            let offset = vec2((index % 4) as f32, (index / 4) as f32) * (side + gap);
            let tile = Rect::from_min_size(origin + offset, Vec2::splat(side));
            let hit = ui
                .interact(tile, Id::new(("folder-cover", index)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .on_hover_text(label);
            let selected = choice.as_ref() == Some(&self.selected);
            hit.widget_info(|| {
                WidgetInfo::selected(WidgetType::RadioButton, !busy, selected, label)
            });
            if !choice.as_ref().is_some_and(|c| art.cover(ui, c, tile, 11.)) {
                fill(ui, tile, 11., p.tint);
                let glyph = if choice.is_none() {
                    i::UPLOAD
                } else {
                    i::FOLDER
                };
                icon(ui, tile.center(), glyph, 24., p.accent);
            }
            if selected || hit.has_focus() || hit.hovered() {
                ui.painter().rect_stroke(
                    tile.expand(3.),
                    14.,
                    (if selected { 2. } else { 1. }, p.accent),
                    StrokeKind::Inside,
                );
            }
            if selected {
                let at = tile.right_bottom() - vec2(13., 13.);
                ui.painter().circle_filled(at, 10., p.accent);
                icon(ui, at, i::CHECK, 14., p.ink);
            }
            if !busy && hit.clicked() {
                if let Some(cover) = choice {
                    self.selected = cover;
                    error.clear();
                    changed = true;
                } else {
                    choose = true;
                }
            }
        }
        if choose {
            self.choose(ui.ctx());
        }
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Dialog, Radio},
        model::{Folder, Library},
    };
    use egui::{Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput};
    use std::fs;

    #[test]
    fn old_or_invalid_artwork_keeps_the_folder() {
        for json in [
            r#"{"name":"Jazz"}"#,
            r#"{"name":"Jazz","cover":null}"#,
            r#"{"name":"Jazz","cover":"file:///old.png"}"#,
            r#"{"name":"Jazz","cover":"data:image/jpeg;base64,AA=="}"#,
        ] {
            let item: Folder = serde_json::from_str(json).unwrap();
            assert!(item.cover.is_plain());
            assert_eq!(item.name, "Jazz");
            assert!(!serde_json::to_string(&item).unwrap().contains("cover"));
        }
        let oversized = format!("{PREFIX}{}", "A".repeat(MAX_JPEG * 2));
        assert!(Cover::from(serde_json::Value::String(oversized)).is_plain());
        for (path, _) in PRESETS {
            let cover = Cover::Preset(path);
            assert_eq!(
                serde_json::from_str::<Cover>(&serde_json::to_string(&cover).unwrap()).unwrap(),
                cover
            );
        }
    }

    #[test]
    fn local_photo_is_cropped_portable_and_private_to_the_profile() {
        let path = std::env::temp_dir().join(format!("{}.png", uuid::Uuid::new_v4()));
        let pixels = image::RgbaImage::from_fn(160, 80, |x, _| {
            if (40..120).contains(&x) {
                image::Rgba([255, 0, 0, 255])
            } else {
                image::Rgba([0, 255, 0, 255])
            }
        });
        pixels.save(&path).unwrap();
        let cover = Cover::open(&path).unwrap();
        fs::remove_file(&path).unwrap();
        let Cover::Photo { jpeg, .. } = &cover else {
            panic!("expected a photo")
        };
        assert!(jpeg.len() <= MAX_JPEG);
        let image = image::load_from_memory(jpeg).unwrap();
        assert_eq!(image.dimensions(), (SIDE, SIDE));
        for x in [4, SIDE / 2, SIDE - 5] {
            assert!(image.get_pixel(x, SIDE / 2).0[0] > 230);
        }
        let lib = Library {
            folders: vec![Folder {
                id: "f".into(),
                name: "Jazz".into(),
                cover,
                ..Default::default()
            }],
            ..Default::default()
        };
        let profile = serde_json::to_string(&lib).unwrap();
        assert!(profile.contains(PREFIX));
        assert!(!profile.contains(path.file_name().unwrap().to_str().unwrap()));
        assert_eq!(serde_json::from_str::<Library>(&profile).unwrap(), lib);

        let playlist = path.with_extension("json");
        crate::playlists::export(&playlist, &lib, true).unwrap();
        let exported = fs::read_to_string(&playlist).unwrap();
        fs::remove_file(playlist).unwrap();
        assert!(!exported.contains("cover"));
        assert!(exported.contains("Jazz"));
    }

    #[test]
    fn oversized_dimensions_and_invalid_files_are_rejected() {
        let path = std::env::temp_dir().join(format!("{}.png", uuid::Uuid::new_v4()));
        image::RgbImage::new(8193, 1).save(&path).unwrap();
        assert!(Cover::open(&path).is_none());
        fs::write(&path, b"not a picture").unwrap();
        assert!(Cover::open(&path).is_none());
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn repainting_a_custom_cover_reuses_its_texture() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/genre_pop.jpg");
        let cover = Cover::open(&path).unwrap();
        let ctx = Context::default();
        let mut art = Art::new(&ctx, false);
        let mut draw = || {
            let frame = ctx.run(RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let rect = Rect::from_min_size(ui.min_rect().min, Vec2::splat(28.));
                    assert!(art.cover(ui, &cover, rect, 7.));
                });
            });
            frame
                .textures_delta
                .set
                .iter()
                .filter(|(_, delta)| matches!(delta.image, egui::ImageData::Color(_)))
                .count()
        };
        assert_eq!(draw(), 1);
        assert_eq!(draw(), 0);
    }

    #[test]
    fn failed_load_keeps_the_previous_selection() {
        let cover = Cover::Preset("wave.png");
        let mut editor = CoverDraft::new(cover.clone());
        let (sender, receiver) = mpsc::channel();
        editor.pending = Some(receiver);
        sender.send(None).unwrap();
        let mut error = String::new();
        assert!(editor.poll(&mut error));
        assert_eq!(editor.selected, cover);
        assert!(!editor.busy() && !error.is_empty());
    }

    #[test]
    fn choosing_a_preset_restores_name_focus_and_enter_saves_both() {
        let ctx = Context::default();
        let mut radio = Radio::init(&ctx, Library::default(), false);
        radio.add_folder();
        let frame = |app: &mut Radio, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860., 590.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| app.frame(ctx));
        };
        for _ in 0..4 {
            frame(&mut radio, vec![]);
        }
        frame(&mut radio, vec![Event::Text("My".into())]);
        assert_eq!(radio.folder_name, "My");
        let pos = ctx
            .read_response(Id::new(("folder-cover", 1_usize)))
            .unwrap()
            .rect
            .center();
        frame(&mut radio, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                &mut radio,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
        frame(&mut radio, vec![Event::Text(" Radio".into())]);
        frame(
            &mut radio,
            vec![Event::Key {
                key: Key::Enter,
                physical_key: Some(Key::Enter),
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
        );
        assert_eq!(radio.dialog, None);
        let folder = &radio.lib.folders[0];
        assert_eq!(folder.name, "My Radio");
        assert_eq!(folder.cover, Cover::Preset("wave.png"));
        radio.folder_id = folder.id.clone();
        radio.popup(Dialog::Folder);
        assert_eq!(radio.cover_draft.selected, Cover::Preset("wave.png"));
        radio.cover_draft.selected = Cover::Plain;
        radio.dialog = None;
        radio.popup(Dialog::Folder);
        assert_eq!(radio.cover_draft.selected, Cover::Preset("wave.png"));
        radio.add_folder();
        assert!(radio.cover_draft.selected.is_plain());
    }
}
