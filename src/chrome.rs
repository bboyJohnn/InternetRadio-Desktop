use crate::i18n::{msg, tr};
use crate::{
    app::{Dialog, Page, Radio},
    icons as i,
    model::Station,
    paint::*,
    player::Phase,
};
use eframe::egui::{emath::GuiRounding, *};
use std::time::{Duration, Instant};

pub(crate) const PROJECT_URL: &str = "https://github.com/bboyJohnn/InternetRadio-Desktop";
pub(crate) const SUPPORT_URL: &str = "https://dalink.to/bboy_johnnlii";

// Keep external links outside the scrolling station list. Only an explicit
// activation hands the constant URL to the default browser.
fn project_links(ui: &mut Ui, row: Rect, p: Palette) {
    let mark = square(row.left_center() + vec2(19., 0.), 38.);
    let support = Rect::from_min_max(pos2(mark.right() + 8., row.top()), row.max);
    let pink = if p.dark { hex(0xffa3bf) } else { hex(0xa41f51) };
    for (area, title, url) in [
        (mark, "GitHub", PROJECT_URL),
        (support, tr("Поддержать автора"), SUPPORT_URL),
    ] {
        let response = target(ui, area, &format!("{title}\n{url}"));
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Link, true, title));
        let active = response.hovered() || response.has_focus();
        if url == PROJECT_URL {
            fill(ui, area, 19., if active { p.tint } else { p.card });
            border(
                ui,
                area,
                19.,
                if active {
                    p.accent
                } else {
                    mix(p.line, p.dim, 0.28)
                },
            );
            icon(
                ui,
                area.center(),
                i::GITHUB,
                21.,
                if p.dark { WHITE } else { Color32::BLACK },
            );
        } else {
            button_face(
                ui,
                &response,
                "♥",
                tr("Поддержать"),
                mix(p.side, pink, 0.13),
                pink,
            );
            border(
                ui,
                area,
                19.,
                if active {
                    pink
                } else {
                    mix(p.side, pink, 0.30)
                },
            );
        }
        if response.clicked() {
            ui.ctx().open_url(OpenUrl::new_tab(url));
        }
    }
}

// Share one continuous range across the header, navigation and player.
fn wide(width: f32) -> f32 {
    remap_clamp(width, 860.0..=1150.0, 0.0..=1.0)
}

fn maximize(ctx: &Context) {
    ctx.send_viewport_cmd(ViewportCommand::Maximized(
        !ctx.input(|i| i.viewport().maximized.unwrap_or(false)),
    ));
}
fn drag(ui: &mut Ui, area: Rect, allow_max: bool) {
    let resp = ui.allocate_rect(area, Sense::click_and_drag());
    if resp.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag)
    }
    if allow_max && resp.double_clicked() {
        maximize(ui.ctx())
    }
}
impl Radio {
    pub fn shortcuts(&mut self, ctx: &Context) {
        let key = |key| ctx.input(|i| i.key_pressed(key));
        let m = ctx.input(|i| i.modifiers);
        if key(Key::Escape) {
            if self.dialog.is_some() {
                return;
            } else if ctx.wants_keyboard_input() {
                ctx.memory_mut(|m| m.surrender_focus(Id::new("search")))
            } else if self.mini {
                self.switch_mini(ctx)
            } else if self.page == Page::Playing {
                self.nav(false)
            }
            return;
        }
        if self.dialog.is_some() {
            return;
        }
        if m.ctrl && key(Key::K) && !self.mini {
            self.focus_search = true;
            return;
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        if m.alt && (key(Key::ArrowLeft) || key(Key::ArrowRight)) {
            self.nav(key(Key::ArrowRight))
        } else if m.ctrl && key(Key::M) {
            self.switch_mini(ctx)
        } else if m.ctrl && key(Key::D) {
            self.favorite(&self.player.current.clone())
        } else if m.ctrl && (key(Key::ArrowLeft) || key(Key::ArrowRight)) {
            self.player.step(key(Key::ArrowRight))
        } else if key(Key::ArrowUp) {
            self.volume(self.lib.settings.volume as i32 + 5)
        } else if key(Key::ArrowDown) {
            self.volume(self.lib.settings.volume as i32 - 5)
        } else if key(Key::M) {
            self.mute()
        } else if ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Space,
                        pressed: true,
                        repeat: false,
                        ..
                    }
                )
            })
        }) {
            self.player.toggle()
        }
    }
    fn switch_mini(&mut self, ctx: &Context) {
        use ViewportCommand as V;
        self.mini = !self.mini;
        if self.mini {
            self.maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
            if !self.maximized {
                self.normal_size = ctx.screen_rect().size()
            }
            ctx.send_viewport_cmd(V::Maximized(false));
            ctx.send_viewport_cmd(V::MinInnerSize(vec2(420., 94.)));
            ctx.send_viewport_cmd(V::InnerSize(vec2(460., 104.)));
            ctx.send_viewport_cmd(V::WindowLevel(WindowLevel::AlwaysOnTop));
        } else {
            ctx.send_viewport_cmd(V::WindowLevel(WindowLevel::Normal));
            ctx.send_viewport_cmd(V::MinInnerSize(vec2(860., 590.)));
            ctx.send_viewport_cmd(V::InnerSize(self.normal_size));
            if self.maximized {
                ctx.send_viewport_cmd(V::Maximized(true))
            }
        }
    }
    pub fn mini_ui(&mut self, ui: &mut Ui, a: Rect) {
        let (p, w) = (self.p, a.width());
        fill(ui, a, 0., p.side);
        fill(ui, r(0., 0., w, 3.), 0., p.accent);
        drag(ui, a, false);
        let s = self.player.current.clone();
        self.logo(ui, &s, r(14., 17., 68., 68.), 11.);
        text(ui, pos2(96., 25.), &s.name, 16., true, p.fg, w - 194.);
        text(
            ui,
            pos2(96., 47.),
            self.player.status(),
            13.,
            false,
            p.dim,
            w - 130.,
        );
        if ib(
            ui,
            pos2(w - 54., 21.),
            i::MAXIMIZE_2,
            tr("Полный размер"),
            p.dim,
            30.,
        ) {
            self.switch_mini(ui.ctx())
        }
        if ib(ui, pos2(w - 21., 21.), i::X, tr("Закрыть"), p.dim, 30.) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close)
        }
        self.controls(ui, pos2(155., 76.), 34.);
        self.heart(ui, &s, pos2(236., 76.), 30.);
        self.volume_ui(ui, pos2(w - 143., 76.), 112.);
    }
    pub fn chrome(&mut self, ui: &mut Ui, rect: Rect) {
        let (w, h) = (rect.width(), rect.height());
        let k = wide(w);
        let tall = remap_clamp(h, 590.0..=755.0, 0.0..=1.0);
        let deck = lerp(76.0..=90.0, tall).round_ui();
        let side = lerp(178.0..=230.0, k).round_ui();
        let head = lerp(96.0..=116.0, tall).round_ui();
        self.header(ui, r(14., 12., w - 28., head - 20.));
        self.sidebar(ui, r(0., head, side, h - head - deck));
        let area = r(side, head, w - side, h - head - deck).round_ui();
        let mut content = ui.new_child(UiBuilder::new().id_salt("content").max_rect(area));
        content.set_clip_rect(area);
        let mut scroll = ScrollArea::vertical()
            .id_salt(format!("{:?}", self.page))
            .auto_shrink([false, false]);
        if std::mem::take(&mut self.reset_scroll) {
            scroll = scroll.vertical_scroll_offset(0.)
        }
        scroll.show(&mut content, |ui| {
            let x = lerp(20.0..=35.0, k);
            let start = ui.max_rect().min;
            let width = ui.max_rect().width() - 2. * x;
            let end = self.page_ui(ui, start.x + x, start.y + 4., width);
            ui.expand_to_include_rect(r(start.x, start.y, 1., end - start.y + 34.).round_ui());
        });
        self.deck(ui, r(0., h - deck, w, deck));
        if let (Some(s), Some(at)) = (
            DragAndDrop::payload::<Station>(ui.ctx()),
            ui.ctx().pointer_hover_pos(),
        ) {
            let painter = ui
                .ctx()
                .layer_painter(LayerId::new(Order::Tooltip, Id::new("dragging-station")));
            let galley = painter.layout_no_wrap(
                s.name.chars().take(35).collect::<String>(),
                font(14., true),
                self.p.ink,
            );
            let area = Rect::from_min_size(at + vec2(16., 12.), galley.size() + vec2(24., 14.));
            painter.rect_filled(area, 12., self.p.accent);
            painter.galley(area.min + vec2(12., 7.), galley, self.p.ink);
        }
        if !ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false)) {
            use ResizeDirection as D;
            let edges = [
                (r(0., 0., w, 4.), D::North),
                (r(0., h - 4., w, 4.), D::South),
                (r(0., 0., 4., h), D::West),
                (r(w - 4., 0., 4., h), D::East),
                (r(0., 0., 10., 10.), D::NorthWest),
                (r(w - 10., 0., 10., 10.), D::NorthEast),
                (r(0., h - 10., 10., 10.), D::SouthWest),
                (r(w - 10., h - 10., 10., 10.), D::SouthEast),
            ];
            for (a, d) in edges {
                let c = match d {
                    D::North | D::South => CursorIcon::ResizeVertical,
                    D::West | D::East => CursorIcon::ResizeHorizontal,
                    D::NorthWest | D::SouthEast => CursorIcon::ResizeNwSe,
                    _ => CursorIcon::ResizeNeSw,
                };
                if ui
                    .allocate_rect(a, Sense::drag())
                    .on_hover_cursor(c)
                    .drag_started()
                {
                    ui.ctx().send_viewport_cmd(ViewportCommand::BeginResize(d))
                }
            }
        }
    }
    fn header(&mut self, ui: &mut Ui, a: Rect) {
        banner(ui, a, &self.lib.settings, self.p, self.t, self.boost);
        drag(ui, a, true);
        let w = a.right();
        let y = remap_clamp(a.height(), 76.0..=96.0, 43.0..=49.0);
        let k = wide(w + a.left());
        let glass = fade(WHITE, 0.16);
        let edge = fade(WHITE, 0.3);
        let mark = square(pos2(59., y), 42.);
        fill(ui, mark, 13., glass);
        border(ui, mark, 13., edge);
        icon(ui, mark.center(), i::RADIO, 24., WHITE);
        text(
            ui,
            pos2(94., y - 11.),
            "Internet Radio",
            22.,
            true,
            WHITE,
            160.,
        );
        text(
            ui,
            pos2(94., y + 14.),
            tr("Радиостанции со всего мира"),
            13.,
            false,
            WHITE,
            195.,
        );
        let sx = lerp(285.0..=326.0, k);
        let badge_alpha = remap_clamp(sx, 318.0..=326.0, 0.0..=1.0);
        if badge_alpha > 0. {
            let badge = r(246., y - 19., 60., 19.);
            fill(ui, badge, 10., fade(glass, badge_alpha));
            border(ui, badge, 10., fade(edge, badge_alpha));
            center(
                ui,
                badge.center(),
                concat!("v", env!("CARGO_PKG_VERSION")),
                10.,
                true,
                fade(WHITE, badge_alpha),
            )
        }
        for (f, n, t, x, off) in [
            (
                false,
                i::CHEVRON_LEFT,
                tr("Назад"),
                sx,
                self.back.is_empty(),
            ),
            (
                true,
                i::CHEVRON_RIGHT,
                tr("Вперёд"),
                sx + 32.,
                self.ahead.is_empty(),
            ),
        ] {
            if ib(
                ui,
                pos2(x, y),
                n,
                t,
                fade(WHITE, if off { 0.52 } else { 1. }),
                31.,
            ) {
                self.nav(f)
            }
        }
        let pal = pos2(w - 192., y);
        fill(ui, square(pal, 37.), 19., glass);
        border(ui, square(pal, 37.), 19., edge);
        if ib(ui, pal, i::PALETTE, tr("Оформление"), WHITE, 36.) {
            self.popup(Dialog::Style)
        }
        let lucky = r(
            pal.x - lerp(70.0..=212.0, k),
            y - 18.,
            lerp(40.0..=185.0, k),
            36.,
        );
        let resp = target(ui, lucky, tr("Случайная станция"));
        if resp.hovered() {
            fill(ui, lucky, 19., glass)
        }
        icon(ui, pos2(lucky.left() + 20., y), i::DICE_5, 18., WHITE);
        // Treat the translated label as one unit. Partial words can change
        // the meaning, especially for right-to-left labels.
        let title = tr("Случайная станция");
        let left = lucky.left() + 37.;
        let space = lucky.right() - left;
        let width = ui
            .painter()
            .layout_no_wrap(title.into(), font(14., true), WHITE)
            .size()
            .x;
        let opacity = remap_clamp(space / width.max(1.), 0.83..=0.96, 0.0..=1.0);
        if opacity > 0. {
            let size = (14. * (space - 2.) / width.max(1.)).clamp(11.5, 14.);
            text(
                ui,
                pos2(left, y),
                title,
                size,
                true,
                fade(WHITE, opacity),
                space + 2.,
            );
        }
        if resp.clicked() {
            self.lucky()
        }
        let search = r(sx + 65., y - 19., lucky.left() - sx - 79., 39.);
        fill(ui, search, 14., Color32::from_black_alpha(43));
        border(ui, search, 14., edge);
        icon(ui, pos2(search.left() + 24., y), i::SEARCH, 17., WHITE);
        let hint = if self.query.is_empty() {
            remap_clamp(search.width(), 320.0..=385.0, 0.0..=1.0)
        } else {
            0.
        };
        if hint > 0. {
            let tag = r(search.right() - 90., y - 10., 42., 20.);
            border(ui, tag, 5., fade(edge, hint));
            center(ui, tag.center(), "Ctrl K", 11., false, fade(WHITE, hint))
        }
        let field = r(
            search.left() + 42.,
            y - 16.,
            search.width() - 90. - 50. * hint,
            32.,
        );
        let id = Id::new("search");
        let resp = ui.put(
            field,
            TextEdit::singleline(&mut self.query)
                .id(id)
                .frame(false)
                .vertical_align(Align::Center)
                .hint_text(RichText::new(tr("Поиск станций")).color(fade(WHITE, 0.88)))
                .text_color(WHITE)
                .char_limit(180)
                .font(font(15., false))
                .desired_width(field.width()),
        );
        if std::mem::take(&mut self.focus_search) {
            resp.request_focus()
        }
        if resp.changed() {
            self.search_at = Some(Instant::now() + Duration::from_millis(450))
        }
        if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            self.search()
        }
        if ib(
            ui,
            pos2(search.right() - 23., y),
            i::SLIDERS_HORIZONTAL,
            tr("Фильтры"),
            WHITE,
            31.,
        ) {
            self.popup(Dialog::Filters)
        }
        for (j, (n, t)) in [
            (i::X, tr("Закрыть")),
            (i::SQUARE, tr("Развернуть")),
            (i::MINUS, tr("Свернуть")),
            (i::MONITOR_DOWN, tr("Скрыть в трей")),
        ]
        .iter()
        .enumerate()
        {
            let c = pos2(w - 19. - j as f32 * 39., 30.);
            let rect = square(c, 32.);
            let resp = target(ui, rect, t);
            if resp.hovered() {
                fill(ui, rect, 10., if j == 0 { hex(0xd73552) } else { glass })
            }
            icon(ui, c, n, 14., WHITE);
            if resp.clicked() {
                match j {
                    0 => ui.ctx().send_viewport_cmd(ViewportCommand::Close),
                    1 => maximize(ui.ctx()),
                    2 => ui.ctx().send_viewport_cmd(ViewportCommand::Minimized(true)),
                    _ => {
                        if let Some(d) = &self.desktop {
                            d.hide()
                        }
                    }
                }
            }
        }
    }
    fn sidebar(&mut self, ui: &mut Ui, a: Rect) {
        let p = self.p;
        let k = remap_clamp(a.width(), 178.0..=230.0, 0.0..=1.0);
        ui.painter().rect_filled(
            a,
            CornerRadius {
                ne: 18,
                ..Default::default()
            },
            p.side,
        );
        let gap = lerp(8.0..=15.0, k);
        let x = gap;
        let w = a.width() - 2. * x;
        let h = remap_clamp(a.height(), 482.0..=630.0, 37.0..=47.0);
        let settings = r(x, a.bottom() - h - 12., w, h - 3.).round_ui();
        let links = r(x, settings.top() - 44., w, 38.).round_ui();
        let add_station = r(x, links.top() - h - 3., w, h - 3.).round_ui();
        let list = r(
            0.,
            a.top() + 9.,
            a.width(),
            add_station.top() - a.top() - 17.,
        )
        .round_ui();
        let mut child = ui.new_child(UiBuilder::new().id_salt("menu").max_rect(list));
        child.set_clip_rect(list);
        ScrollArea::vertical()
            .id_salt("menu")
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                let mut y = ui.max_rect().top();
                for (j, (page, n, t)) in [
                    (Page::Home, i::HOUSE, tr("Главная")),
                    (Page::Genres, i::DISC_3, tr("Жанры")),
                    (Page::World, i::EARTH, tr("Страны")),
                    (Page::Mixes, i::LIBRARY, tr("Подборки")),
                    (Page::Favorites, i::HEART, tr("Избранное")),
                    (Page::History, i::HISTORY, tr("История")),
                    (Page::Custom, i::RADIO_TOWER, tr("Мои станции")),
                ]
                .into_iter()
                .enumerate()
                {
                    if j == 4 {
                        y += h * 0.42;
                        text(
                            ui,
                            pos2(x + 14., y + h * 0.45),
                            tr("Медиатека"),
                            12.5,
                            false,
                            p.dim,
                            w,
                        );
                        y += h * 0.93;
                    }
                    if self.nav_item(ui, r(x, y, w, h - 3.), n, t, page == self.page, false) {
                        self.go(page)
                    }
                    y += h;
                }
                y += h * 0.42;
                text(
                    ui,
                    pos2(x + 14., y + h * 0.45),
                    tr("Папки"),
                    12.5,
                    false,
                    p.dim,
                    w,
                );
                if ib(
                    ui,
                    pos2(x + w - 22., y + h * 0.45),
                    i::PLUS,
                    tr("Создать папку"),
                    p.dim,
                    29.,
                ) {
                    self.add_folder()
                }
                y += h * 0.93;
                if self.lib.folders.is_empty()
                    && self.nav_item(
                        ui,
                        r(x, y, w, h - 3.),
                        i::FOLDER_PLUS,
                        tr("Создать папку"),
                        false,
                        false,
                    )
                {
                    self.add_folder()
                }
                for folder in self.lib.folders.clone() {
                    let page = Page::Folder(folder.id.clone());
                    let area = r(x, y, w, h - 3.);
                    if self.nav_item(ui, area, i::FOLDER, &folder.name, page == self.page, false) {
                        self.go(page)
                    }
                    if ui.rect_contains_pointer(area)
                        && DragAndDrop::has_payload_of_type::<Station>(ui.ctx())
                    {
                        border(ui, area, 11., p.accent);
                        if ui.input(|i| i.pointer.any_released()) {
                            if let Some(s) = DragAndDrop::take_payload::<Station>(ui.ctx()) {
                                if !self.liked(&s) {
                                    self.lib.favorites.insert(0, (*s).clone())
                                }
                                if let Some(dest) =
                                    self.lib.folders.iter_mut().find(|f| f.id == folder.id)
                                {
                                    if !dest.ids.contains(&s.id) {
                                        dest.ids.push(s.id.clone())
                                    }
                                }
                                self.changed();
                                self.say(msg("Станция в папке «{}»", &[&folder.name]));
                            }
                        }
                    }
                    y += h;
                }
            });
        if self.nav_item(
            ui,
            add_station,
            i::CIRCLE_PLUS,
            tr("Добавить станцию"),
            false,
            true,
        ) {
            self.add_station()
        }
        project_links(ui, links, p);
        if self.nav_item(
            ui,
            settings,
            i::SETTINGS,
            tr("Настройки"),
            self.page == Page::Settings,
            false,
        ) {
            self.go(Page::Settings)
        }
    }
    fn nav_item(&self, ui: &mut Ui, a: Rect, n: &str, t: &str, active: bool, action: bool) -> bool {
        let p = self.p;
        let resp = target(ui, a, "");
        let y = a.center().y;
        let fg = if active || action {
            p.accent
        } else if resp.hovered() {
            p.fg
        } else {
            p.dim
        };
        if active || resp.hovered() {
            fill(ui, a, 11., if active { p.tint } else { p.card })
        }
        let k = remap_clamp(a.width(), 162.0..=200.0, 0.0..=1.0);
        let gap = lerp(36.0..=49.0, k);
        icon(ui, pos2(a.left() + gap / 2., y), n, 18., fg);
        text(
            ui,
            pos2(a.left() + gap, y),
            t,
            (26.0 + 3.0 * k).round() * 0.5,
            active,
            fg,
            a.width() - gap - 3.,
        );
        resp.clicked()
    }
    pub fn heart(&mut self, ui: &mut Ui, s: &Station, at: Pos2, w: f32) {
        let liked = self.liked(s);
        let resp = target(
            ui,
            square(at, w),
            if liked {
                tr("Убрать из избранного")
            } else {
                tr("В избранное")
            },
        );
        if resp.hovered() {
            fill(ui, square(at, w), w / 2., self.p.tint)
        }
        if liked {
            icon(ui, at, "♥", w * 0.55, self.p.accent)
        } else {
            icon(ui, at, i::HEART, w * 0.51, self.p.dim)
        }
        if resp.clicked() {
            self.favorite(s)
        }
    }
    fn deck(&mut self, ui: &mut Ui, a: Rect) {
        let (p, w, y) = (self.p, a.width(), a.center().y);
        let k = wide(w);
        let gap = lerp(14.0..=26.0, k);
        fill(ui, a, 0., p.player);
        fill(ui, r(0., a.top(), w, 1.), 0., p.line);
        let s = self.player.current.clone();
        let size = lerp(48.0..=57.0, k);
        let x = gap + size + 13.;
        let end = (w * 0.5 - lerp(130.0..=176.0, k)).min(x + 222.);
        let label = target(
            ui,
            r(gap, a.top() + 6., end - gap - 28., a.height() - 12.),
            if self.player.error.is_empty() {
                tr("Открыть плеер")
            } else {
                &self.player.error
            },
        );
        self.logo(ui, &s, square(pos2(gap + size / 2., y), size), 12.);
        text(
            ui,
            pos2(x, y - 12.),
            &s.name,
            15.,
            true,
            p.fg,
            end - x - 30.,
        );
        text(
            ui,
            pos2(x, y + 12.),
            self.player.status(),
            12.5,
            false,
            if self.player.phase == Phase::Failed {
                hex(0xf58383)
            } else {
                p.dim
            },
            end - x - 30.,
        );
        self.heart(ui, &s, pos2(end - 8., y), 34.);
        if label.clicked() {
            self.toggle_page(Page::Playing)
        }
        if label.secondary_clicked() {
            self.station_menu(&s)
        }
        let c = a.center();
        let gap = lerp(92.0..=112.0, k);
        self.controls(ui, c, lerp(45.0..=53.0, k));
        if ib(
            ui,
            pos2(c.x - gap, y),
            i::SHUFFLE,
            tr("В случайном порядке"),
            if self.player.shuffle { p.accent } else { p.dim },
            34.,
        ) {
            self.player.shuffle = !self.player.shuffle
        }
        let sleep = self
            .player
            .deadline
            .map(|d| d.saturating_duration_since(Instant::now()).as_secs());
        let tip = if let Some(s) = sleep {
            msg(
                "Осталось {}:{}",
                &[&(s / 60), &format_args!("{:02}", s % 60)],
            )
        } else {
            tr("Таймер сна").into()
        };
        if ib(
            ui,
            pos2(c.x + gap, y),
            i::MOON,
            &tip,
            if sleep.is_some() { p.accent } else { p.dim },
            34.,
        ) {
            self.popup(Dialog::Timer)
        }
        if let Some(sec) = sleep {
            center(
                ui,
                pos2(c.x + gap, y + 23.),
                &format!("{}:{:02}", sec / 60, sec % 60),
                11.,
                false,
                p.accent,
            )
        }
        let mut bx = w - 32.;
        let step = lerp(33.0..=41.0, k);
        if ib(
            ui,
            pos2(bx, y),
            if self.page == Page::Playing {
                i::MINIMIZE_2
            } else {
                i::MAXIMIZE_2
            },
            tr("Плеер"),
            p.dim,
            32.,
        ) {
            self.toggle_page(Page::Playing)
        }
        bx -= step;
        if ib(
            ui,
            pos2(bx, y),
            i::PICTURE_IN_PICTURE_2,
            tr("Мини-плеер · Ctrl M"),
            p.dim,
            33.,
        ) {
            self.switch_mini(ui.ctx())
        }
        bx -= lerp(110.0..=158.0, k);
        self.volume_ui(ui, pos2(bx, y), lerp(65.0..=105.0, k));
        bx -= step;
        if ib(ui, pos2(bx, y), i::SETTINGS_2, tr("Эквалайзер"), p.dim, 33.) {
            self.popup(Dialog::Eq)
        }
        if ib(
            ui,
            pos2(bx - step, y),
            i::LIST_MUSIC,
            tr("Очередь"),
            if self.page == Page::Queue {
                p.accent
            } else {
                p.dim
            },
            33.,
        ) {
            self.toggle_page(Page::Queue)
        }
    }
    fn toggle_page(&mut self, page: Page) {
        if self.page == page {
            self.nav(false)
        } else {
            self.go(page)
        }
    }
    pub fn controls(&mut self, ui: &mut Ui, c: Pos2, d: f32) {
        let p = self.p;
        let gap = d * 0.95 + 10.;
        if ib(
            ui,
            c - vec2(gap, 0.),
            i::SKIP_BACK,
            tr("Предыдущая станция"),
            p.fg,
            37.,
        ) {
            self.player.step(false)
        }
        if ib(
            ui,
            c + vec2(gap, 0.),
            i::SKIP_FORWARD,
            tr("Следующая станция"),
            p.fg,
            37.,
        ) {
            self.player.step(true)
        }
        let active = self.player.active();
        let resp = target(
            ui,
            square(c, d),
            if active {
                tr("Пауза")
            } else {
                tr("Слушать")
            },
        );
        ui.painter()
            .circle_filled(c, d / 2. + if resp.hovered() { 2. } else { 0. }, p.accent);
        if active {
            for x in [-0.11, 0.025] {
                fill(
                    ui,
                    r(c.x + d * x, c.y - d * 0.17, d * 0.085, d * 0.34),
                    2.,
                    p.ink,
                )
            }
        } else {
            icon(ui, c, "▶", d * 0.46, p.ink);
        }
        if resp.clicked() {
            self.player.toggle()
        }
    }
    fn volume_ui(&mut self, ui: &mut Ui, c: Pos2, w: f32) {
        let p = self.p;
        if ib(
            ui,
            c,
            if self.player.muted || self.lib.settings.volume == 0 {
                i::VOLUME_X
            } else {
                i::VOLUME_2
            },
            tr("Звук · M"),
            p.dim,
            31.,
        ) {
            self.mute()
        }
        let x = c.x + 22.;
        let resp = ui
            .allocate_rect(r(x - 4., c.y - 14., w + 8., 28.), Sense::click_and_drag())
            .on_hover_cursor(CursorIcon::PointingHand);
        if let Some(pos) = resp.interact_pointer_pos() {
            self.volume(((pos.x - x) / w * 100.).round() as i32)
        }
        if resp.hovered() {
            let delta = ui.input(|i| i.raw_scroll_delta.y.signum());
            if ui.input(|i| i.raw_scroll_delta.y != 0.) {
                self.volume(self.lib.settings.volume as i32 + delta as i32 * 3)
            }
        }
        let val = if self.player.muted {
            0.
        } else {
            self.lib.settings.volume as f32 * w / 100.
        };
        fill(ui, r(x, c.y - 2., w, 4.), 2., p.line);
        fill(ui, r(x, c.y - 2., val, 4.), 2., p.accent);
        ui.painter().circle_filled(pos2(x + val, c.y), 6., p.accent);
        resp.on_hover_text(format!("{} %", self.lib.settings.volume));
    }
}
