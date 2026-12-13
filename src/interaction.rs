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
        let ctx = Context::default();
        let app = Radio::init(&ctx, Library::default(), false);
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
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 884.))),
            events,
            modifiers,
            time: Some(self.time),
            ..Default::default()
        };
        self.ctx.run(raw, |ctx| self.app.frame(ctx))
    }
    fn idle(&mut self) {
        for _ in 0..3 {
            self.input(vec![], Modifiers::NONE)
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
fn style_can_be_previewed_cancelled_and_applied() {
    let mut s = Screen::new();
    s.click(1180., 363.);
    assert_eq!(s.app.dialog, Some(Dialog::Style));
    s.click(592., 305.);
    assert_eq!(s.app.lib.settings.scene, "north");
    s.key(Key::Escape, Modifiers::NONE);
    assert_eq!(s.app.lib.settings.scene, "wave");
    s.click(1115., 45.);
    s.click(733., 310.);
    assert_eq!(s.app.lib.settings.scene, "city");
    s.click(722., 640.);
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
