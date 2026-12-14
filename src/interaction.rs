//! Exercise the real painted controls on a virtual screen, without opening the desktop app.
use crate::{
    app::{Dialog, Page, Radio},
    model::Library,
};
use eframe::egui::*;

struct Screen {
    ctx: Context,
    app: Radio,
    time: f64,
}
impl Screen {
    fn new() -> Self {
        Self::with_library(Library::default())
    }
    fn with_library(lib: Library) -> Self {
        let ctx = Context::default();
        let app = Radio::init(&ctx, lib, false);
        let mut s = Self { ctx, app, time: 0. };
        s.idle();
        s
    }
    fn input(&mut self, events: Vec<Event>, modifiers: Modifiers) {
        self.frame(1320., events, modifiers);
    }
    fn frame(&mut self, width: f32, events: Vec<Event>, modifiers: Modifiers) -> FullOutput {
        self.time += 0.04;
        let raw = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Pos2::ZERO,
                vec2(width, 884.) / self.ctx.zoom_factor(),
            )),
            events,
            modifiers,
            time: Some(self.time),
            ..Default::default()
        };
        self.ctx.run(raw, |ctx| self.app.frame(ctx))
    }
    fn at_scale(&mut self, percent: u16) -> FullOutput {
        let out = self.frame(1320., vec![], Modifiers::NONE);
        let expected = f32::from(percent) / 100.;
        assert_eq!(self.app.lib.settings.ui_scale, percent);
        assert!((self.ctx.zoom_factor() - expected).abs() < 0.001);
        assert!((out.pixels_per_point - expected).abs() < 0.001);
        out
    }
    fn idle(&mut self) {
        for _ in 0..3 {
            self.input(vec![], Modifiers::NONE)
        }
    }
    fn scroll_down(&mut self, distance: f32) {
        self.idle();
        self.input(
            vec![
                Event::PointerMoved(pos2(500., 360.)),
                Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., -distance),
                    modifiers: Modifiers::NONE,
                },
            ],
            Modifiers::NONE,
        );
        for _ in 0..24 {
            self.input(vec![], Modifiers::NONE);
        }
    }
    fn click(&mut self, x: f32, y: f32) {
        let pos = pos2(x, y);
        self.input(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        for pressed in [true, false] {
            self.input(
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
                Modifiers::NONE,
            );
        }
        self.idle();
    }
    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.input(
                vec![Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed,
                    repeat: false,
                    modifiers,
                }],
                modifiers,
            )
        }
        self.idle();
    }
}
#[test]
fn wave_playback_navigation_and_favorites() {
    let mut s = Screen::new();
    s.click(360., 323.);
    assert!(s.app.player.wave && s.app.player.active());
    let id = s.app.player.current.id.clone();
    s.key(Key::ArrowRight, Modifiers::CTRL);
    assert_ne!(s.app.player.current.id, id);
    s.key(Key::Space, Modifiers::NONE);
    assert!(!s.app.player.active());
    s.click(660., 839.);
    assert!(s.app.player.active());
    s.key(Key::D, Modifiers::CTRL);
    assert!(s.app.liked(&s.app.player.current));
    s.click(102., 395.);
    assert_eq!(s.app.page, Page::Favorites);
    s.click(326., 49.);
    assert_eq!(s.app.page, Page::Home);
    s.click(354., 49.);
    assert_eq!(s.app.page, Page::Favorites);
    s.click(1114., 49.);
    assert_eq!(s.app.dialog, Some(Dialog::Style));
    s.key(Key::Escape, Modifiers::NONE);
    assert_eq!(s.app.dialog, None);
}
#[test]
fn searching_and_changing_settings() {
    let mut s = Screen::new();
    s.key(Key::K, Modifiers::CTRL);
    s.input(vec![Event::Text("Radio Paradise".into())], Modifiers::NONE);
    s.key(Key::Enter, Modifiers::NONE);
    assert!(
        matches!(s.app.page, Page::Search(..)),
        "search failed: {:?}",
        s.app.page
    );
    assert!(!s.app.matches.is_empty());
    assert!(s
        .app
        .matches
        .iter()
        .all(|e| e.name.contains("Radio Paradise")));
    s.click(90., 757.);
    assert_eq!(s.app.page, Page::Settings);
    s.click(1035., 838.);
    assert_eq!(s.app.dialog, Some(Dialog::Eq));
    s.key(Key::Escape, Modifiers::NONE);
    s.key(Key::M, Modifiers::NONE);
    assert!(s.app.player.muted);
    s.key(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(s.app.lib.settings.volume, 60);
    assert!(!s.app.player.muted);
    s.key(Key::M, Modifiers::CTRL);
    assert!(s.app.mini);
    s.key(Key::Escape, Modifiers::NONE);
    assert!(!s.app.mini);
}
#[test]
fn scroll_content_and_keep_the_player_in_place() {
    let mut s = Screen::new();
    s.input(
        vec![
            Event::PointerMoved(pos2(440., 390.)),
            Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: vec2(0., -430.),
                modifiers: Modifiers::NONE,
            },
        ],
        Modifiers::NONE,
    );
    for _ in 0..18 {
        s.input(vec![], Modifiers::NONE)
    }
    s.click(660., 839.);
    assert!(s.app.player.active());
    s.click(308., 333.);
    assert!(
        matches!(s.app.page,Page::Search(ref f,_) if f.tag=="rock"),
        "genre after scrolling: {:?}",
        s.app.page
    );
}

#[test]
fn drag_recommendation_to_folder() {
    let mut s = Screen::new();
    s.app.lib.folders.push(crate::model::Folder {
        id: "a".into(),
        name: "Work".into(),
        ids: vec![],
        cover: Default::default(),
    });
    s.idle();
    let expected = s.app.picks.personal[0].id.clone();
    let from = pos2(333., 529.);
    let dest = pos2(80., 601.);
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    s.input(
        vec![Event::PointerMoved(from), button(from, true)],
        Modifiers::NONE,
    );
    for pos in [pos2(309., 538.), pos2(244., 559.), dest] {
        s.input(vec![Event::PointerMoved(pos)], Modifiers::NONE);
    }
    s.input(vec![button(dest, false)], Modifiers::NONE);
    s.idle();
    assert_eq!(s.app.lib.folders[0].ids, [expected]);
    assert_eq!(s.app.lib.favorites.len(), 1);
    assert!(!s.app.player.active());
}
#[test]
fn android_mark_is_default_and_the_classic_mark_can_be_previewed_and_saved() {
    // The Android image fills the tile. The classic tile contains a smaller 24 pt glyph.
    let android = |s: &mut Screen| {
        let out = s.frame(1320., vec![], Modifiers::NONE);
        s.ctx.tessellate(out.shapes, out.pixels_per_point).iter().any(|prim| {
            matches!(&prim.primitive, epaint::Primitive::Mesh(mesh)
                if mesh.texture_id != TextureId::default()
                && mesh.calc_bounds().contains_rect(Rect::from_center_size(pos2(59., 49.), Vec2::splat(38.))))
        })
    };
    let choose = |s: &mut Screen, label: &str| {
        s.idle();
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let at = find_label(&out, label).unwrap_or_else(|| panic!("missing {label}"));
        s.click(at.x, at.y);
    };
    let mut s = Screen::with_library(serde_json::from_str(r#"{"settings":{}}"#).unwrap());
    assert!(android(&mut s));
    s.app.popup(Dialog::Style);
    choose(&mut s, "Радиоволны");
    assert!(!android(&mut s));
    s.key(Key::Escape, Modifiers::NONE);
    assert!(android(&mut s));
    s.app.popup(Dialog::Style);
    choose(&mut s, "Радиоволны");
    choose(&mut s, "Готово");
    let json = serde_json::to_string(&s.app.lib).unwrap();
    let mut restored = Screen::with_library(serde_json::from_str(&json).unwrap());
    assert!(!android(&mut restored));
    restored.app.popup(Dialog::Style);
    choose(&mut restored, "Android");
    choose(&mut restored, "Готово");
    assert!(android(&mut restored));
}

#[test]
fn style_can_be_previewed_cancelled_and_applied() {
    let mut s = Screen::new();
    s.click(1180., 363.);
    assert_eq!(s.app.dialog, Some(Dialog::Style));
    let select = |s: &mut Screen, label: &str, y_offset: f32| {
        s.idle();
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let at = find_label(&out, label).unwrap_or_else(|| panic!("missing {label}"));
        s.click(at.x, at.y + y_offset);
    };
    select(&mut s, "Сияние", -50.);
    assert_eq!(s.app.lib.settings.scene, "north");
    s.key(Key::Escape, Modifiers::NONE);
    assert_eq!(s.app.lib.settings.scene, "wave");
    s.click(1115., 45.);
    select(&mut s, "Токио", -50.);
    assert_eq!(s.app.lib.settings.scene, "city");
    select(&mut s, "Готово", 0.);
    assert!(s.app.dialog.is_none());
    assert_eq!(s.app.lib.settings.scene, "city");
    assert_eq!(s.app.lib.settings.wave_hue, 357);
}

#[test]
fn horizontal_resize_keeps_the_feed_continuous() {
    let mut s = Screen::new();
    for widths in [1045..=1090, 1146..=1194] {
        let mut previous: Option<[Pos2; 3]> = None;
        for w in widths.clone().chain(widths.rev()) {
            let out = s.frame(w as f32, vec![], Modifiers::NONE);
            let mut labels = [None; 3];
            for clipped in &out.shapes {
                if let Shape::Text(t) = &clipped.shape {
                    let text = t.galley.text();
                    assert_ne!(text, "Unaligned", "layout at {w} {:?}", t.pos);
                    if t.pos.x > 160. {
                        let slot = match text {
                            "Моя волна" => 0,
                            "Для вас" => 1,
                            "Жанры" => 2,
                            _ => continue,
                        };
                        labels[slot] = Some(t.pos);
                    }
                }
            }
            let positions = labels.map(|pos| pos.expect("missing section"));
            if let Some(last) = previous {
                for (a, b) in last.into_iter().zip(positions) {
                    assert!(a.distance(b) <= 2., "jump at width {w}: {a:?} -> {b:?}");
                }
            }
            previous = Some(positions);
        }
    }
}

#[test]
fn both_horizontal_edges_start_one_native_resize() {
    let mut s = Screen::new();
    for (x, expected) in [(1., ResizeDirection::West), (1319., ResizeDirection::East)] {
        let pos = pos2(x, 400.);
        let button = |pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        let mut directions = Vec::new();
        for event in [
            Event::PointerMoved(pos),
            button(true),
            Event::PointerMoved(pos2(x + 10., 400.)),
            button(false),
        ] {
            let out = s.frame(1320., vec![event], Modifiers::NONE);
            for cmd in &out.viewport_output[&ViewportId::ROOT].commands {
                if let ViewportCommand::BeginResize(direction) = cmd {
                    directions.push(*direction);
                }
            }
        }
        assert_eq!(directions, [expected]);
    }
}

/// CPU-side costs only. Replays the same drag across the former layout
/// thresholds in both directions. Excludes startup, audio, the GPU and DWM.
#[test]
#[ignore = "local resize benchmark"]
fn resize_sweep() {
    let mut s = Screen::new();
    let mut times = Vec::new();
    let mut uploads = 0;
    let mut texels = 0;
    let widths = (860u16..=1460).step_by(10);
    for w in widths.clone().rev().chain(widths.skip(1)) {
        s.time += 1. / 60.;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w as f32, 884.))),
            time: Some(s.time),
            ..Default::default()
        };
        let start = std::time::Instant::now();
        let out = s.ctx.run(input, |ctx| s.app.frame(ctx));
        let layout_ms = start.elapsed().as_secs_f64() * 1000.;
        let _shapes = s.ctx.tessellate(out.shapes, out.pixels_per_point);
        let ms = start.elapsed().as_secs_f64() * 1000.;
        if ms > 16.67 {
            eprintln!(
                "frame {} width={w} layout={layout_ms:.2}ms total={ms:.2}ms textures={:?}",
                times.len(),
                out.textures_delta
                    .set
                    .iter()
                    .map(|(id, delta)| (id, delta.image.size()))
                    .collect::<Vec<_>>()
            );
        }
        times.push(ms);
        for (id, delta) in out.textures_delta.set {
            if id != TextureId::default() {
                uploads += 1;
                texels += delta.image.width() * delta.image.height();
            }
        }
    }
    times.sort_by(f64::total_cmp);
    let count = times.len();
    eprintln!(
        "frames={} median={:.2}ms p95={:.2}ms max={:.2}ms over_16ms={} new_textures={} texels={}",
        count,
        times[count / 2],
        times[count * 95 / 100],
        times[count - 1],
        times.iter().filter(|v| **v > 16.67).count(),
        uploads,
        texels
    );
}

#[test]
fn cancel_filters_keeps_the_current_search_for_the_next_page() {
    let mut s = Screen::new();
    let applied = crate::catalog::Filters {
        name: "Radio".into(),
        tag: "jazz".into(),
        ..Default::default()
    };
    let page = Page::Search(applied.clone(), "Джаз".into());
    s.app.go(page.clone());
    s.app.popup(Dialog::Filters);
    s.idle();
    s.app.filter_draft.tag = "rock".into();
    s.app.filter_draft.name.clear();
    s.key(Key::Escape, Modifiers::NONE);
    assert_eq!(s.app.page, page);
    assert_eq!(s.app.dialog, None);
    // The page toolbar and the header must restore the same applied filters.
    s.app.popup(Dialog::Filters);
    assert_eq!(s.app.filter_draft, applied);
}

// Resolve the real text painted by egui. This also catches empty, clipped or
// stale picker entries when changing language without restarting the player.
fn find_label(output: &FullOutput, label: &str) -> Option<Pos2> {
    output.shapes.iter().find_map(|s| {
        if let Shape::Text(t) = &s.shape {
            let at = t.pos + t.galley.size() * 0.5;
            if t.galley.text() == label && s.clip_rect.contains(at) {
                return Some(at);
            }
        }
        None
    })
}

// On Windows winit sets both flags for Ctrl. A shortcut must be handled only
// once, even when egui also recognizes it as a built-in zoom command.
const WINDOWS_CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

#[test]
fn ui_scale_changes_physical_sizes_and_survives_reload() {
    let mut s = deck_screen();
    s.app.go(Page::Settings);
    s.idle();
    let dimensions = |out: &FullOutput| {
        let ppp = out.pixels_per_point;
        let play = out
            .shapes
            .iter()
            .find_map(|shape| {
                let Shape::Circle(circle) = &shape.shape else {
                    return None;
                };
                ((circle.center.x * ppp - 660.).abs() <= 1. && circle.center.y * ppp > 790.)
                    .then_some(circle.radius * 2. * ppp)
            })
            .expect("missing play button in the center of the physical window");
        [
            text_bounds(out, "Язык интерфейса", false).width() * ppp,
            text_bounds(out, "Deck FM", false).width() * ppp,
            play,
        ]
    };
    let original = dimensions(&s.at_scale(100));
    s.key(Key::Equals, WINDOWS_CTRL);
    s.at_scale(110);
    s.key(Key::Plus, WINDOWS_CTRL);
    let enlarged = dimensions(&s.at_scale(120));
    for (before, after) in original.into_iter().zip(enlarged) {
        assert!(after > before * 1.05, "physical size {before} -> {after}");
    }
    let json = serde_json::to_string(&s.app.lib).unwrap();
    let mut restored = Screen::with_library(serde_json::from_str(&json).unwrap());
    restored.at_scale(120);
    restored.app.popup(Dialog::Filters);
    restored.idle();
    restored.key(Key::Minus, WINDOWS_CTRL);
    restored.at_scale(110);
    assert_eq!(restored.app.dialog, Some(Dialog::Filters));
    restored.key(Key::Num0, WINDOWS_CTRL);
    restored.at_scale(100);
    assert_eq!(restored.app.dialog, Some(Dialog::Filters));
}

#[test]
fn ctrl_wheel_over_volume_only_changes_ui_scale() {
    let mut s = Screen::new();
    let wheel = |s: &mut Screen, dy: f32, modifiers: Modifiers| {
        // Keep the pointer over the slider as the logical viewport changes.
        let view = vec2(1320., 884.) / s.ctx.zoom_factor();
        let at = pos2(view.x - 155., view.y - 45.);
        s.input(vec![Event::PointerMoved(at)], modifiers);
        s.input(
            vec![Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(0., dy),
                modifiers,
            }],
            modifiers,
        );
        s.idle();
    };
    let initial = s.app.lib.settings.volume;
    wheel(&mut s, 1., Modifiers::NONE);
    s.at_scale(100);
    let louder = s.app.lib.settings.volume;
    assert!(louder > initial);
    wheel(&mut s, 1., WINDOWS_CTRL);
    s.at_scale(110);
    assert_eq!(s.app.lib.settings.volume, louder);
    wheel(&mut s, -1., WINDOWS_CTRL);
    s.at_scale(100);
    assert_eq!(s.app.lib.settings.volume, louder);
    wheel(&mut s, -1., Modifiers::NONE);
    s.at_scale(100);
    assert_eq!(s.app.lib.settings.volume, initial);
}

#[test]
fn ui_scale_buttons_adjust_and_reset_the_displayed_percentage() {
    let mut s = Screen::new();
    s.app.go(Page::Settings);
    s.idle();
    for (percent, offset, expected) in [
        (100, 58., 110),
        (110, -58., 100),
        (100, 58., 110),
        (110, 103., 100),
    ] {
        let out = s.at_scale(percent);
        let row = find_label(&out, "Масштаб интерфейса").unwrap();
        let value = find_label(&out, &format!("{percent}%")).unwrap();
        assert!((row.y - value.y).abs() <= 3.);
        s.click(value.x + offset, value.y);
        let changed = s.at_scale(expected);
        assert!(find_label(&changed, &format!("{expected}%")).is_some());
    }
}

#[test]
fn language_picker_changes_live_and_survives_reload() {
    let mut s = Screen::new();
    s.app.go(Page::Settings);
    s.idle();
    let hit = |s: &mut Screen, label: &str| {
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let at = find_label(&out, label).unwrap_or_else(|| panic!("missing {label}"));
        s.click(at.x, at.y);
    };
    let station = s.app.player.current.clone();
    s.app.filter_draft.language = "german".into();
    hit(&mut s, "Русский");
    hit(&mut s, "English");
    assert_eq!(s.app.lib.settings.language, "en");
    assert_eq!(s.app.filter_draft.language, "german");
    assert_eq!(s.app.player.current.id, station.id);
    let frame = s.frame(1320., vec![], Modifiers::NONE);
    assert!(find_label(&frame, "Display language").is_some());
    assert!(find_label(&frame, "Настройки").is_none());
    let json = serde_json::to_string(&s.app.lib).unwrap();
    let lib: Library = serde_json::from_str(&json).unwrap();
    let loaded = Radio::init(&Context::default(), lib, false);
    assert_eq!(loaded.player.status(), "Ready to play");
    hit(&mut s, "English");
    hit(&mut s, "Русский");
    assert_eq!(s.app.lib.settings.language, "ru");
    let frame = s.frame(1320., vec![], Modifiers::NONE);
    assert!(find_label(&frame, "Язык интерфейса").is_some());
}

#[test]
fn folder_name_receives_focus_and_keeps_user_text_in_another_language() {
    let mut s = Screen::new();
    s.app.lib.settings.language = "en".into();
    s.app.add_folder();
    s.idle();
    s.input(vec![Event::Text("Настройки".into())], Modifiers::NONE);
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(s.app.dialog, None);
    assert_eq!(s.app.lib.folders.len(), 1);
    let folder = s.app.lib.folders[0].clone();
    assert_eq!(folder.name, "Настройки");
    s.app.add_folder();
    s.idle();
    s.input(vec![Event::Text("Настройки".into())], Modifiers::NONE);
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(s.app.form_error, "A folder with this name already exists.");
    assert_eq!(s.app.lib.folders.len(), 1);
    s.key(Key::Escape, Modifiers::NONE);
    assert_eq!(s.app.dialog, None);
    s.app.folder_name = folder.name;
    s.app.folder_id = folder.id;
    s.app.popup(Dialog::Folder);
    s.idle();
    let frame = s.frame(1320., vec![], Modifiers::NONE);
    for label in ["Edit folder", "Folder name", "Folder cover"] {
        assert!(find_label(&frame, label).is_some(), "missing {label}");
    }
    s.key(
        Key::A,
        Modifiers {
            command: true,
            ctrl: true,
            ..Default::default()
        },
    );
    s.input(vec![Event::Text("Jazz club".into())], Modifiers::NONE);
    s.key(Key::Enter, Modifiers::NONE);
    assert_eq!(s.app.lib.folders[0].name, "Jazz club");
}

#[test]
fn translated_actions_fit_the_smallest_window() {
    use crate::i18n::{tr, LANGUAGES};
    for language in &LANGUAGES {
        let ctx = Context::default();
        let mut lib = Library::default();
        lib.settings.language = language.code.into();
        let mut a = Radio::init(&ctx, lib, false);
        a.go(Page::Settings);
        let small = |a: &mut Radio| {
            let mut out = FullOutput::default();
            for _ in 0..4 {
                out = ctx.run(
                    RawInput {
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(860., 590.))),
                        ..Default::default()
                    },
                    |ctx| a.frame(ctx),
                );
            }
            out
        };
        let check = |frame: &FullOutput, key: &str| {
            let label = tr(key);
            let visible = frame.shapes.iter().any(|s| {
                if let Shape::Text(t) = &s.shape {
                    if t.galley.text() == label && !t.galley.elided {
                        let bounds = Rect::from_min_size(t.pos, t.galley.size());
                        return s.clip_rect.expand(1.).contains_rect(bounds)
                            && bounds.bottom() <= 590.
                            && bounds.right() <= 860.;
                    }
                }
                false
            });
            assert!(visible, "{} incomplete {label}", language.code);
        };
        let settings = small(&mut a);
        check(&settings, "Язык интерфейса");
        check(&settings, "Поддержать");
        a.popup(Dialog::Style);
        let style = small(&mut a);
        for key in ["Эмблема", "Android", "Радиоволны", "Готово"] {
            check(&style, key);
        }
        a.popup(Dialog::Filters);
        let filters = small(&mut a);
        for key in [
            "Слушатели сейчас",
            "Только с данными",
            "Сбросить фильтры",
            "Искать",
        ] {
            check(&filters, key);
        }
        a.add_folder();
        let folder = small(&mut a);
        for key in [
            "Название папки",
            "Создать папку",
            "Отмена",
            "Например, «Для работы»",
        ] {
            check(&folder, key);
        }
        let mut station = a.player.current.clone();
        station.url = format!("https://example.test/stream?access={}", "x".repeat(1500));
        station.homepage = "https://example.test".into();
        a.lib.favorites.push(station.clone());
        a.station_menu(&station);
        let actions = small(&mut a);
        for key in [
            "Убрать из избранного",
            "Копировать ссылку",
            "Сайт станции",
            "Сейчас в плеере",
            "Готово",
        ] {
            check(&actions, key);
        }
        for shape in &actions.shapes {
            if let Shape::Text(t) = &shape.shape {
                assert!(!t.galley.text().contains("?access="));
            }
        }
    }
}

#[test]
fn station_copy_button_preserves_the_full_stream_url() {
    let mut s = Screen::new();
    let mut station = s.app.player.current.clone();
    station.url = format!(
        "https://example.test/live?channel=42&value={}",
        "x".repeat(1000)
    );
    s.app.station_menu(&station);
    s.idle();
    let frame = s.frame(1320., vec![], Modifiers::NONE);
    assert!(find_label(&frame, "https://example.test").is_some());
    let pos = find_label(&frame, "Копировать ссылку").unwrap();
    s.input(vec![Event::PointerMoved(pos)], Modifiers::NONE);
    let mut copied = false;
    for pressed in [true, false] {
        let out = s.frame(
            1320.,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }],
            Modifiers::NONE,
        );
        copied |= out
            .platform_output
            .commands
            .iter()
            .any(|cmd| matches!(cmd,OutputCommand::CopyText(text) if text == &station.url));
    }
    assert!(copied);
    assert!(s.app.dialog.is_none());
}

#[test]
fn project_buttons_open_only_their_own_browser_page() {
    // Capture platform requests rather than launching a browser during tests.
    let mut s = Screen::new();
    let frame = s.frame(1320., vec![], Modifiers::NONE);
    let add = find_label(&frame, "Добавить станцию").unwrap();
    let links = find_label(&frame, "Поддержать").unwrap();
    let settings = find_label(&frame, "Настройки").unwrap();
    assert!(add.y < links.y && links.y < settings.y);
    for (x, url) in [
        (34., "https://github.com/bboyJohnn/InternetRadio-Desktop"),
        (140., "https://dalink.to/bboy_johnnlii"),
    ] {
        let pos = pos2(x, 710.);
        let mut requests = Vec::new();
        for event in [
            Event::PointerMoved(pos),
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: true,
                modifiers: Modifiers::NONE,
            },
            Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed: false,
                modifiers: Modifiers::NONE,
            },
        ] {
            let frame = s.frame(1320., vec![event], Modifiers::NONE);
            for command in frame.platform_output.commands {
                if let OutputCommand::OpenUrl(request) = command {
                    assert!(request.new_tab);
                    requests.push(request.url);
                }
            }
        }
        assert_eq!(requests, [url]);
        assert_eq!(s.app.page, Page::Home);
        assert!(s.app.dialog.is_none());
    }
}

#[test]
fn sidebar_queue_button_can_be_hidden_without_disabling_the_player_queue() {
    let toggle = |s: &mut Screen| {
        s.app.go(Page::Settings);
        s.scroll_down(1400.);
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let at = find_label(&out, "Кнопка очереди в боковом меню").unwrap();
        s.click(at.x, at.y);
    };
    let click_sidebar = |s: &mut Screen| {
        s.app.go(Page::Home);
        s.idle();
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let library = find_label(&out, "Медиатека").unwrap();
        s.click(193., library.y);
    };

    let mut s = Screen::with_library(serde_json::from_str(r#"{"settings":{}}"#).unwrap());
    s.app.lib.settings.menu_counts.enabled = false;
    click_sidebar(&mut s);
    assert_eq!(s.app.page, Page::Queue);
    toggle(&mut s);
    click_sidebar(&mut s);
    assert_eq!(s.app.page, Page::Home);
    let json = serde_json::to_string(&s.app.lib).unwrap();
    let mut restored = Screen::with_library(serde_json::from_str(&json).unwrap());
    click_sidebar(&mut restored);
    assert_eq!(restored.app.page, Page::Home);
    restored.click(1007., 839.);
    assert_eq!(restored.app.page, Page::Queue);
    toggle(&mut restored);
    click_sidebar(&mut restored);
    assert_eq!(restored.app.page, Page::Queue);
    assert!(!restored.app.lib.settings.menu_counts.enabled);
}

#[test]
fn home_shortcuts_open_the_corresponding_library_pages() {
    let mut s = Screen::new();
    let output = s.frame(1320., vec![], Modifiers::NONE);
    let at = find_label(&output, "Медиатека").unwrap();
    s.click(193., at.y);
    assert_eq!(s.app.page, Page::Queue);
    for (x, expected) in [
        (1147., Page::Favorites),
        (1190., Page::History),
        (1233., Page::Queue),
    ] {
        s.app.go(Page::Home);
        s.idle();
        s.click(x, 161.);
        assert_eq!(s.app.page, expected);
    }
}

#[test]
fn discovery_search_opens_genre_and_country_filters() {
    let mut s = Screen::new();
    s.app.go(Page::Genres);
    s.app.list_query = "драм-н-бейс".into();
    s.idle();
    let out = s.frame(1320., vec![], Modifiers::NONE);
    assert!(find_label(&out, "Джаз").is_none());
    let genre = find_label(&out, "Драм-н-бейс").unwrap();
    s.click(genre.x, genre.y);
    assert!(matches!(&s.app.page, Page::Search(f, _) if f.tag == "drum and bass"));
    assert!(!s.app.matches.is_empty());
    s.app.go(Page::World);
    s.app.country_query = "ru".into();
    s.idle();
    let out = s.frame(1320., vec![], Modifiers::NONE);
    let country = find_label(&out, "Россия").unwrap();
    s.click(country.x, country.y);
    assert!(matches!(&s.app.page, Page::Search(f, _) if f.countrycode == "RU"));
    assert!(!s.app.matches.is_empty());
    assert!(s.app.matches.iter().all(|station| station.code == "RU"));
}

#[test]
fn search_grid_preserves_station_order_actions_and_column_preference() {
    let mut s = Screen::new();
    let stations =
        ["GridA", "GridB", "GridC", "GridD", "GridE"].map(|name| crate::model::Station {
            id: name.into(),
            name: name.into(),
            url: format!("https://example.test/{name}"),
            ..Default::default()
        });
    s.app.search();
    s.app.matches = stations.to_vec();
    s.app.audience.seed(&stations[1], 743);
    s.idle();

    let out = s.frame(1320., vec![], Modifiers::NONE);
    let label = find_label(&out, "Фильтры").unwrap();
    let filters = out
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            Shape::Rect(r) if r.rect.contains(label) && r.rect.size() == vec2(175., 36.) => {
                Some(r.rect.left_center())
            }
            _ => None,
        })
        .unwrap();
    assert!(!s.app.lib.settings.station_grid);
    s.click(filters.x - 35., filters.y);
    assert!(s.app.lib.settings.station_grid);
    for label in ["Авто · 5", "3"] {
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let at = find_label(&out, label).unwrap_or_else(|| panic!("missing {label}"));
        s.click(at.x, at.y);
    }
    let saved: Library = serde_json::from_str(&serde_json::to_string(&s.app.lib).unwrap()).unwrap();
    assert!(saved.settings.station_grid);
    assert_eq!(saved.settings.grid_columns, 3);

    let out = s.frame(1320., vec![], Modifiers::NONE);
    let cards = stations
        .each_ref()
        .map(|st| text_bounds(&out, &st.name, false));
    for pair in cards[..3].windows(2) {
        assert!(pair[0].right() < pair[1].left());
        assert!((pair[0].top() - pair[1].top()).abs() < 1.);
    }
    for j in 0..2 {
        assert!(cards[j].bottom() < cards[j + 3].top());
        assert!((cards[j].left() - cards[j + 3].left()).abs() < 1.);
    }
    let badge = text_bounds(&out, "743", false);
    assert!(badge.bottom() < cards[1].top());
    assert!(badge.left() > cards[1].right() && badge.right() < cards[2].left());
    // The heart sits above the listener badge on the second card.
    s.click(badge.right() - 40., badge.center().y - 60.);
    assert!(s.app.liked(&stations[1]));
    assert!(!s.app.player.active());
    let play = cards[4].center();
    s.click(play.x, play.y);
    assert!(s.app.player.active());
    assert_eq!(s.app.player.current, stations[4]);
    assert_eq!(s.app.player.queue, stations);

    s.click(filters.x - 75., filters.y);
    assert!(!s.app.lib.settings.station_grid);
    assert_eq!(s.app.lib.settings.grid_columns, 3);
    let out = s.frame(1320., vec![], Modifiers::NONE);
    let a = text_bounds(&out, "GridA", false);
    let b = text_bounds(&out, "GridB", false);
    assert!((a.left() - b.left()).abs() < 1. && a.bottom() < b.top());
    assert_eq!(s.app.player.current, stations[4]);
}

#[test]
fn listener_filters_sort_play_paginate_and_clear() {
    let mut s = Screen::new();
    let raw = ["One", "Two", "Three"].map(|name| crate::model::Station {
        name: name.into(),
        id: name.into(),
        url: format!("https://example.test/{name}"),
        ..Default::default()
    });
    let click = |s: &mut Screen, label: &str| {
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let at = find_label(&out, label).unwrap_or_else(|| panic!("missing {label}"));
        s.click(at.x, at.y)
    };
    s.app.popup(Dialog::Filters);
    s.idle();
    click(&mut s, "Только с данными");
    assert!(s.app.filter_draft.known_listeners);
    click(&mut s, "По популярности");
    click(&mut s, "По числу слушателей");
    s.app.filter_draft.listeners_min = 9;
    s.app.filter_draft.listeners_max = 8;
    click(&mut s, "Искать");
    assert_eq!(
        s.app.form_error,
        "Минимум слушателей не должен превышать максимум"
    );
    s.app.filter_draft.listeners_max = 0;
    click(&mut s, "Искать");
    assert!(
        matches!(&s.app.page,Page::Search(f,_) if f.listeners_min == 9 && f.order=="listeners")
    );
    s.app.matches = raw.to_vec();
    s.app.audience.seed(&raw[0], 12);
    s.app.audience.seed(&raw[1], 42);
    s.app.more = true;
    s.idle();
    let out = s.frame(1320., vec![], Modifiers::NONE);
    assert!(find_label(&out, "Three").is_none());
    assert!(find_label(&out, "Two").unwrap().y < find_label(&out, "One").unwrap().y);
    let badge = find_label(&out, "42").unwrap();
    s.input(vec![Event::PointerMoved(badge)], Modifiers::NONE);
    s.time += 1.;
    s.idle();
    let hover = s.frame(1320., vec![], Modifiers::NONE);
    assert!(hover.shapes.iter().any(|shape| matches!(&shape.shape,Shape::Text(t) if t.galley.text().contains("Число подключений к этому потоку"))));
    click(&mut s, "Two");
    assert_eq!(s.app.player.current.id, "Two");
    assert_eq!(s.app.player.queue, vec![raw[1].clone(), raw[0].clone()]);
    if let Page::Search(filters, _) = &mut s.app.page {
        filters.listeners_min = 100;
    }
    s.idle();
    let out = s.frame(1320., vec![], Modifiers::NONE);
    assert!(find_label(&out, "Показать ещё").is_some());
    assert!(find_label(&out, "Нет станций с подходящим числом слушателей").is_some());
    click(&mut s, "Показывать все станции");
    assert_eq!(s.app.matches, raw);
    assert!(matches!(&s.app.page,Page::Search(f,_) if !f.needs_listeners()));
    let out = s.frame(1320., vec![], Modifiers::NONE);
    assert!(find_label(&out, "Three").is_some());
}

fn deck_screen() -> Screen {
    let mut s = Screen::new();
    s.app.player.queue.clear();
    s.app.go(Page::Queue);
    s.app.player.current = crate::model::Station {
        id: "deck-test".into(),
        name: "Deck FM".into(),
        url: "https://example.test/deck".into(),
        ..Default::default()
    };
    s.app.player.phase = crate::player::Phase::Live;
    s.app.player.title = "Track Q7".into();
    s.app.lib.favorites.push(s.app.player.current.clone());
    s
}

fn text_bounds(out: &FullOutput, label: &str, allow_elision: bool) -> Rect {
    out.shapes
        .iter()
        .find_map(|shape| {
            let Shape::Text(t) = &shape.shape else {
                return None;
            };
            if t.galley.text() != label || (t.galley.elided && !allow_elision) {
                return None;
            }
            let rect = Rect::from_min_size(t.pos, t.galley.size());
            shape
                .clip_rect
                .expand(1.)
                .contains_rect(rect)
                .then_some(rect)
        })
        .unwrap_or_else(|| panic!("missing or clipped label {label}"))
}

#[test]
fn deck_listener_count_precedes_status_below_station_name() {
    let mut s = deck_screen();
    s.app.lib.settings.listener_position = crate::model::ListenerPosition::BelowName;

    for width in [860., 1100., 1320., 1920.] {
        s.app.lib.settings.show_listeners = true;
        s.app.listeners_changed();
        s.app.audience.seed(&s.app.player.current, 743);
        let shown = s.frame(width, vec![], Modifiers::NONE);
        let name = text_bounds(&shown, "Deck FM", false);
        let count = text_bounds(&shown, "743", false);
        let status = text_bounds(&shown, "Track Q7", false);
        let offset = count.left_center() - name.left_center();
        assert!(
            (16.0..=32.0).contains(&offset.x) && (18.0..=30.0).contains(&offset.y),
            "width {width}, name {name:?}, count {count:?}"
        );
        assert!(
            status.left() > count.right() && (status.center().y - count.center().y).abs() <= 3.,
            "width {width}, count {count:?}, status {status:?}"
        );

        s.app.lib.settings.show_listeners = false;
        s.app.listeners_changed();
        let hidden = s.frame(width, vec![], Modifiers::NONE);
        assert!(find_label(&hidden, "743").is_none(), "width {width}");
        let shifted = text_bounds(&hidden, "Track Q7", false);
        assert!(
            shifted.left() < status.left(),
            "width {width}, shown {status:?}, hidden {shifted:?}"
        );
    }
}

#[test]
fn deck_listener_positions_fit_short_and_long_station_names() {
    use crate::model::ListenerPosition::*;
    let mut s = deck_screen();
    s.app.audience.seed(&s.app.player.current, 743);
    for width in [860., 1920.] {
        for position in [BesideName, BelowName, AfterHeart] {
            s.app.lib.settings.listener_position = position;
            let mut normal = Vec2::ZERO;
            for large in [false, true] {
                s.app.player.current.name = "Deck FM".repeat(if large { 20 } else { 1 });
                s.app.lib.settings.listener_size = if large { 18 } else { 13 };
                s.app.lib.settings.player_text_size = if large { 20 } else { 15 };
                let out = s.frame(width, vec![], Modifiers::NONE);
                let name = text_bounds(&out, &s.app.player.current.name, large);
                let count = text_bounds(&out, "743", false);
                let status = text_bounds(&out, "Track Q7", false);
                let heights = vec2(name.height(), count.height());
                if large {
                    assert!(
                        heights.x > normal.x && heights.y > normal.y,
                        "{position:?} at {width}"
                    );
                } else {
                    normal = heights;
                }

                // The liked station has a filled accent-colored heart. Locate the
                // actual icon and reserve its full clickable area, not just its glyph.
                let middle = (name.center().y + status.center().y) * 0.5;
                let heart = out
                    .shapes
                    .iter()
                    .find_map(|shape| {
                        let Shape::Mesh(mesh) = &shape.shape else {
                            return None;
                        };
                        let center = mesh.calc_bounds().center();
                        (mesh.vertices.first()?.color == s.app.p.accent
                            && center.x > name.left()
                            && (center.y - middle).abs() <= 3.)
                            .then(|| Rect::from_center_size(center, Vec2::splat(34.)))
                    })
                    .expect("missing deck heart");
                let placed = match position {
                    BesideName => {
                        count.left() > name.right()
                            && (count.center().y - name.center().y).abs() <= 3.
                            && count.right() < heart.left()
                    }
                    BelowName => {
                        count.left() > name.left()
                            && (count.center().y - status.center().y).abs() <= 3.
                            && count.right() < status.left()
                    }
                    AfterHeart => {
                        count.left() > heart.right()
                            && (count.center().y - heart.center().y).abs() <= 3.
                    }
                };
                assert!(
                    placed && name.right() <= heart.left() && status.right() <= heart.left()
                        && name.center().y < status.center().y,
                    "{position:?}, width {width}, large {large}, name {name:?}, count {count:?}, status {status:?}, heart {heart:?}"
                );
            }
        }
    }
}

#[test]
fn sidebar_counts_toggle_individually_and_survive_the_master_switch_and_reload() {
    let mut s = Screen::new();
    s.app.lib.favorites = s.app.all[..7].to_vec();
    s.app.lib.history = s.app.all[..5]
        .iter()
        .map(|station| crate::model::Entry {
            station: station.clone(),
            at: 1,
        })
        .collect();
    s.app.lib.custom = s.app.all[..3].to_vec();
    s.app.lib.folders.push(crate::model::Folder {
        id: "test".into(),
        name: "Jazz".into(),
        ids: s.app.lib.favorites[..2]
            .iter()
            .map(|station| station.id.clone())
            .collect(),
        ..Default::default()
    });
    let items = [
        ("Жанры", crate::feed::GENRES.len()),
        ("Страны", s.app.countries.len()),
        ("Подборки", s.app.picks.collections.len()),
        ("Избранное", 7),
        ("История", 5),
        ("Мои станции", 3),
        ("Папки", 2),
    ];
    let counts = |s: &mut Screen| {
        let out = s.frame(1320., vec![], Modifiers::NONE);
        out.shapes
            .iter()
            .filter_map(|shape| {
                let Shape::Text(t) = &shape.shape else {
                    return None;
                };
                (t.pos.x < 225. && shape.clip_rect.contains(t.pos))
                    .then(|| t.galley.text().parse::<usize>().ok())
                    .flatten()
            })
            .collect::<Vec<_>>()
    };
    let settings = |s: &mut Screen| {
        s.app.go(Page::Settings);
        s.scroll_down(490.);
    };
    let toggle = |s: &mut Screen, label: &str| {
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let at = out
            .shapes
            .iter()
            .find_map(|shape| {
                let Shape::Text(t) = &shape.shape else {
                    return None;
                };
                let at = t.pos + t.galley.size() * 0.5;
                (at.x > 240. && t.galley.text() == label && shape.clip_rect.contains(at))
                    .then_some(at)
            })
            .unwrap_or_else(|| panic!("missing switch {label}"));
        s.click(at.x, at.y);
    };
    settings(&mut s);
    let all = items.map(|(_, n)| n);
    assert_eq!(counts(&mut s), all);
    for (index, (label, _)) in items.iter().enumerate() {
        toggle(&mut s, label);
        let mut expected = all.to_vec();
        expected.remove(index);
        assert_eq!(counts(&mut s), expected, "{label}");
        toggle(&mut s, label);
        assert_eq!(counts(&mut s), all);
    }
    toggle(&mut s, "История");
    toggle(&mut s, "Показывать счётчики");
    assert!(counts(&mut s).is_empty());
    toggle(&mut s, "Жанры");
    let profile = serde_json::to_string(&s.app.lib).unwrap();
    let mut restored = Screen::with_library(serde_json::from_str(&profile).unwrap());
    settings(&mut restored);
    assert!(counts(&mut restored).is_empty());
    toggle(&mut restored, "Показывать счётчики");
    let mut expected = all.to_vec();
    expected.remove(4);
    assert_eq!(counts(&mut restored), expected);
    assert!(restored.app.lib.settings.show_listeners);
    assert_eq!(restored.app.lib.history.len(), 5);
}

#[test]
fn listener_settings_change_position_and_lock_controls_when_hidden() {
    use crate::model::ListenerPosition::*;
    let mut s = Screen::new();
    s.app.go(Page::Settings);
    s.idle();
    let click = |s: &mut Screen, label: &str| {
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let at = find_label(&out, label).unwrap_or_else(|| panic!("missing {label}"));
        s.click(at.x, at.y);
    };
    let increase = |s: &mut Screen, value: &str| {
        let out = s.frame(1320., vec![], Modifiers::NONE);
        let label = find_label(&out, "Размер счётчика").unwrap();
        let number = find_label(&out, value).unwrap();
        assert!((number.y - label.y).abs() <= 3.);
        s.click(number.x - 34., label.y);
    };
    assert_eq!(s.app.lib.settings.listener_position, BesideName);
    assert_eq!(s.app.lib.settings.listener_size, 13);
    assert_eq!(s.app.lib.settings.player_text_size, 15);
    for (label, position) in [
        ("Под названием", BelowName),
        ("После сердечка", AfterHeart),
        ("Справа от названия", BesideName),
    ] {
        click(&mut s, label);
        assert_eq!(s.app.lib.settings.listener_position, position);
    }
    increase(&mut s, "13");
    assert_eq!(s.app.lib.settings.listener_size, 14);
    let toggle = "Показывать число слушателей в эфире";
    click(&mut s, toggle);
    assert!(!s.app.lib.settings.show_listeners);
    click(&mut s, "После сердечка");
    increase(&mut s, "14");
    let out = s.frame(1320., vec![], Modifiers::NONE);
    let at = find_label(&out, "14").unwrap();
    s.click(at.x - 100., at.y);
    s.click(at.x + 44., at.y);
    assert_eq!(s.app.lib.settings.listener_position, BesideName);
    assert_eq!(s.app.lib.settings.listener_size, 14);
    click(&mut s, toggle);
    s.click(at.x - 100., at.y);
    assert!(s.app.lib.settings.listener_size > 14);
    s.click(at.x + 44., at.y);
    assert_eq!(s.app.lib.settings.listener_size, 13);
    click(&mut s, "После сердечка");
    assert_eq!(s.app.lib.settings.listener_position, AfterHeart);
}

#[test]
fn player_text_size_is_independent_of_the_counter() {
    let mut s = deck_screen();
    s.app.go(Page::Settings);
    s.app.lib.settings.show_listeners = false;
    s.app.listeners_changed();
    s.scroll_down(590.);
    let before = s.frame(1320., vec![], Modifiers::NONE);
    let at = find_label(&before, "15").expect("player text size");
    s.click(at.x - 34., at.y);
    assert_eq!(s.app.lib.settings.player_text_size, 16);
    let after = s.frame(1320., vec![], Modifiers::NONE);
    assert!(
        text_bounds(&after, "Deck FM", false).height()
            > text_bounds(&before, "Deck FM", false).height()
    );
    s.click(at.x + 44., at.y);
    assert_eq!(s.app.lib.settings.player_text_size, 15);
}

#[test]
fn switching_counts_off_survives_reload_and_restores_search() {
    let mut s = Screen::new();
    let filters = crate::catalog::Filters {
        order: "listeners".into(),
        known_listeners: true,
        tag: "rock".into(),
        ..Default::default()
    };
    s.app.go(Page::Search(filters, "Рок".into()));
    s.app.query = "test".into();
    s.app.search();
    assert!(matches!(&s.app.page,Page::Search(f,_) if f.needs_listeners() && f.name=="test"));
    s.app.go(Page::Settings);
    s.idle();
    let out = s.frame(1320., vec![], Modifiers::NONE);
    let at = find_label(&out, "Показывать число слушателей в эфире").unwrap();
    s.click(at.x, at.y);
    assert!(!s.app.lib.settings.show_listeners);
    let json = serde_json::to_string(&s.app.lib).unwrap();
    let after: Library = serde_json::from_str(&json).unwrap();
    assert!(!after.settings.show_listeners);
    assert!(
        serde_json::from_str::<crate::model::Settings>("{}")
            .unwrap()
            .show_listeners
    );
    s.app.nav(false);
    assert!(matches!(&s.app.page,Page::Search(f,_) if !f.needs_listeners() && f.tag=="rock"));
    s.app.popup(Dialog::Filters);
    s.idle();
    let out = s.frame(1320., vec![], Modifiers::NONE);
    assert!(find_label(&out, "Только с данными").is_none());
}
