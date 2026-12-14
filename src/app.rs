use crate::i18n::tr;
use crate::{
    art::Art,
    catalog::{self, Filters},
    desktop::{Command, Desktop},
    model::{Library, Station},
    paint::*,
    player::{Phase, Player},
    recommend::{self, Picks},
};
use chrono::{Datelike, Local, Timelike};
use eframe::egui::*;
use rand::Rng;
use std::{
    collections::HashMap,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Genres,
    World,
    Mixes,
    Favorites,
    History,
    Custom,
    Folder(String),
    Search(Filters, String),
    Queue,
    Settings,
    Playing,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    FillFolder,
    Style,
    Tune,
    Filters,
    Eq,
    Timer,
    Station,
    Folder,
    Actions,
    ClearHistory,
    DeleteFolder,
    DeleteStation,
    Keys,
}

pub const TOPICS: [(&str, &str); 8] = [
    ("jazz", "Джаз-клуб"),
    ("electronic", "Электронная сцена"),
    ("rock", "Гитарный звук"),
    ("lofi", "Lo-Fi для работы"),
    ("pop", "Поп-хиты"),
    ("ambient", "Глубокий эмбиент"),
    ("dance", "Танцпол"),
    ("classical", "Время классики"),
];
enum Reply {
    Stations(usize, Result<(Vec<Station>, bool), String>),
    Countries(Result<Vec<(String, u32)>, String>),
    Topic(usize, Vec<Station>),
}
pub struct Radio {
    pub lib: Library,
    pub p: Palette,
    pub player: Player,
    pub art: Art,
    pub audience: crate::audience::Audience,
    pub desktop: Option<Desktop>,
    pub slide: usize,
    pub list_query: String,
    pub all: Vec<Station>,
    pub picks: Picks,
    pub hour: u32,
    pub offsets: HashMap<String, usize>,
    pub page: Page,
    pub back: Vec<Page>,
    pub ahead: Vec<Page>,
    pub reset_scroll: bool,
    pub dialog: Option<Dialog>,
    pub focus_folder: bool,
    pub before: crate::model::Settings,
    pub draft: Station,
    pub folder_id: String,
    pub folder_name: String,
    pub cover_draft: crate::covers::CoverDraft,
    pub form_error: String,
    pub query: String,
    pub focus_search: bool,
    pub search_at: Option<Instant>,
    pub filter_draft: Filters,
    pub countries: Vec<(String, u32)>,
    pub country_query: String,
    pub loading: bool,
    pub more: bool,
    pub matches: Vec<Station>,
    pub failure: String,
    pub topics: Vec<Vec<Station>>,
    pub loading_topic: bool,
    pub mini: bool,
    pub normal_size: Vec2,
    pub zoom_wheel: f32,
    pub maximized: bool,
    pub quit: bool,
    pub t: f32,
    pub boost: f32,
    pub toast: Option<(String, Instant)>,
    pub notice: String,
    tx: mpsc::Sender<Reply>,
    rx: mpsc::Receiver<Reply>,
    ctx: Context,
    online: bool,
    save_at: Option<Instant>,
    request: usize,
    offset: usize,
    day: u64,
    seed: u64,
    tick: Instant,
    load_world: bool,
}
impl Radio {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let (lib, msg) = match Library::load() {
            Ok(lib) => (lib, String::new()),
            Err(e) => (Library::default(), e),
        };
        let mut a = Self::init(&cc.egui_ctx, lib, true);
        a.notice = msg;
        if !a.notice.is_empty() {
            a.say(tr("Ошибка чтения медиатеки. Подробности в настройках."))
        }
        a.desktop = Some(Desktop::new(cc));
        a
    }
    pub fn init(ctx: &Context, lib: Library, online: bool) -> Self {
        crate::i18n::select(&lib.settings.language);
        // Use the same persisted scale and limits for mouse, keys and buttons.
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        fonts(ctx);
        let all: Vec<Station> = serde_json::from_slice(include_bytes!("../assets/stations.json"))
            .expect("bundled stations");
        let p = Palette::from(&lib.settings, true);
        let player = Player::new(&lib, &all, online);
        let (tx, rx) = mpsc::channel();
        let mut count = HashMap::new();
        for s in &all {
            if !s.code.is_empty() {
                *count.entry(s.code.clone()).or_insert(0) += 1
            }
        }
        let mut countries: Vec<_> = count.into_iter().collect();
        countries.sort_by_key(|e| std::cmp::Reverse(e.1));
        let mut a = Self {
            lib,
            p,
            player,
            slide: 0,
            list_query: String::new(),
            all,
            art: Art::new(ctx, online),
            audience: crate::audience::Audience::new(ctx, online),
            desktop: None,
            page: Page::Home,
            picks: Default::default(),
            offsets: Default::default(),
            back: vec![],
            ahead: vec![],
            reset_scroll: false,
            dialog: None,
            focus_folder: false,
            before: Default::default(),
            draft: Station::default(),
            folder_id: String::new(),
            folder_name: String::new(),
            cover_draft: Default::default(),
            form_error: String::new(),
            query: String::new(),
            focus_search: false,
            search_at: None,
            filter_draft: Filters::default(),
            countries,
            country_query: String::new(),
            loading: false,
            more: false,
            matches: vec![],
            failure: String::new(),
            topics: vec![],
            loading_topic: false,
            mini: false,
            normal_size: vec2(1320., 884.),
            zoom_wheel: 0.,
            maximized: false,
            quit: false,
            t: 0.,
            boost: 0.,
            toast: None,
            notice: String::new(),
            tx,
            rx,
            ctx: ctx.clone(),
            online,
            save_at: None,
            request: 0,
            offset: 0,
            day: 0,
            hour: 0,
            seed: 0,
            tick: Instant::now(),
            load_world: true,
        };
        a.refresh(false);
        a
    }
    pub fn refresh(&mut self, new: bool) {
        let now = Local::now();
        self.day = now.num_days_from_ce() as u64;
        self.hour = now.hour();
        if new {
            self.seed = rand::random()
        }
        self.picks = recommend::daily_picks(
            &self.all,
            &self.lib.favorites,
            &self.lib.history,
            self.day ^ self.seed,
            self.hour,
        );
    }
    pub fn wave(&mut self, force: bool) {
        if self.player.wave && !force {
            self.player.toggle();
            return;
        }
        let s = &self.lib.settings;
        let generate = |exclude: &str| {
            recommend::make_wave(
                &self.all,
                &self.lib.favorites,
                &self.lib.history,
                &s.wave_mood,
                &s.wave_genre,
                rand::random(),
                exclude,
            )
        };
        let mut items = generate(if self.player.active() {
            &self.player.current.id
        } else {
            ""
        });
        if items.is_empty() {
            items = generate("")
        }
        if items.is_empty() {
            self.say(tr("Нет совпадений. Попробуйте другой жанр."));
            return;
        }
        self.player.start(&items, 0, true);
        self.boost = 1.;
    }
    pub fn lucky(&mut self) {
        let n = self.all.len();
        let mut idx = rand::thread_rng().gen_range(0..n);
        if self.player.current.id == self.all[idx].id {
            idx = (idx + 1) % n
        }
        self.player.start(&self.all, idx, false);
        self.boost = 1.;
    }
    pub fn listen(&mut self, list: &[Station], i: usize) {
        if list[i].id == self.player.current.id && self.player.active() {
            self.player.stop()
        } else {
            self.player.start(list, i, false);
            self.boost = 1.
        }
    }
    pub fn volume(&mut self, v: i32) {
        self.lib.settings.volume = v.clamp(0, 100) as u8;
        self.player.muted = false;
        self.player
            .audio
            .volume(self.lib.settings.volume as f32 / 100.);
        self.changed()
    }
    pub fn mute(&mut self) {
        if self.lib.settings.volume == 0 {
            self.volume(35);
            return;
        }
        self.player.muted = !self.player.muted;
        self.player.audio.volume(if self.player.muted {
            0.
        } else {
            self.lib.settings.volume as f32 / 100.
        })
    }
    pub fn changed(&mut self) {
        self.save_at = Some(Instant::now() + Duration::from_millis(450));
    }
    fn flush(&mut self) {
        if self.save_at.take().is_some() && self.online && self.notice.is_empty() {
            if let Err(e) = self.lib.save() {
                self.say(e)
            }
        }
    }
    pub fn say(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now() + Duration::from_secs(4)));
    }
    pub fn liked(&self, s: &Station) -> bool {
        self.lib.favorites.iter().any(|f| f.id == s.id)
    }
    pub fn favorite(&mut self, s: &Station) {
        if self.liked(s) {
            self.lib.favorites.retain(|f| f.id != s.id);
            for f in &mut self.lib.folders {
                f.ids.retain(|id| *id != s.id);
            }
            self.say(tr("Удалено из избранного"));
        } else {
            self.lib.favorites.insert(0, s.clone());
            self.say(tr("Добавлено в избранное"));
        }
        self.changed()
    }
    pub fn listeners_changed(&mut self) {
        self.audience.enable(self.lib.settings.show_listeners);
        if !self.lib.settings.show_listeners {
            self.filter_draft.clear_listeners();
            for page in self
                .back
                .iter_mut()
                .chain(&mut self.ahead)
                .chain(std::iter::once(&mut self.page))
            {
                if let Page::Search(filters, _) = page {
                    filters.clear_listeners();
                }
            }
        }
        self.changed();
    }

    pub fn popup(&mut self, d: Dialog) {
        if d == Dialog::Filters {
            self.filter_draft = match &self.page {
                Page::Search(f, _) => f.clone(),
                _ => Filters::default(),
            };
            self.filter_draft.name.clone_from(&self.query);
        }
        self.before = self.lib.settings.clone();
        self.search_at = None;
        self.focus_folder = d == Dialog::Folder;
        if self.focus_folder {
            let cover = self
                .lib
                .folders
                .iter()
                .find(|f| !self.folder_id.is_empty() && f.id == self.folder_id)
                .map(|f| f.cover.clone())
                .unwrap_or_default();
            self.cover_draft = crate::covers::CoverDraft::new(cover);
        }
        self.dialog = Some(d);
        self.form_error.clear()
    }
    pub fn station_menu(&mut self, s: &Station) {
        self.draft = s.clone();
        self.popup(Dialog::Actions)
    }
    pub fn add_station(&mut self) {
        self.draft = Station::default();
        self.popup(Dialog::Station)
    }
    pub fn add_folder(&mut self) {
        self.folder_id.clear();
        self.folder_name.clear();
        self.popup(Dialog::Folder)
    }
    pub fn go(&mut self, page: Page) {
        if self.page != page {
            if self.back.len() >= 60 {
                self.back.remove(0);
            }
            self.back.push(self.page.clone());
            self.ahead.clear();
        }
        self.open_page(page)
    }
    pub fn nav(&mut self, forward: bool) {
        let (from, to) = if forward {
            (&mut self.ahead, &mut self.back)
        } else {
            (&mut self.back, &mut self.ahead)
        };
        if let Some(page) = from.pop() {
            to.push(self.page.clone());
            self.open_page(page)
        }
    }
    fn open_page(&mut self, page: Page) {
        self.audience.page_changed();
        self.request += 1;
        self.reset_scroll = true;
        self.dialog = None;
        self.search_at = None;
        self.list_query.clear();
        self.page = page.clone();
        self.query.clear();
        self.failure.clear();
        self.loading = false;
        self.more = false;
        if let Page::Search(f, _) = page {
            self.query = f.name.clone();
            self.offset = 0;
            self.matches = self.local_results(&f);
            self.request_stations();
        } else if page == Page::World && self.load_world && self.online {
            self.load_world = false;
            self.loading = true;
            self.spawn(|| Reply::Countries(catalog::countries()))
        } else if matches!(page, Page::Home | Page::Mixes) {
            self.refresh(false)
        }
    }
    pub fn search(&mut self) {
        let mut filters = match &self.page {
            Page::Search(f, _) if f.needs_listeners() => f.clone(),
            _ => Filters::default(),
        };
        filters.name = self.query.trim().to_owned();
        let page = Page::Search(filters, "Результаты поиска".into());
        if matches!(self.page, Page::Search(..)) {
            self.open_page(page)
        } else {
            self.go(page)
        }
    }
    fn local_results(&self, f: &Filters) -> Vec<Station> {
        let name = f.name.to_lowercase();
        let mut items = Vec::new();
        for s in self
            .lib
            .custom
            .iter()
            .chain(&self.lib.favorites)
            .chain(&self.all)
        {
            if (name.is_empty() || s.name.to_lowercase().contains(&name))
                && (f.tag.is_empty() || s.tags.iter().any(|t| t.eq_ignore_ascii_case(&f.tag)))
                && (f.countrycode.is_empty() || s.code.eq_ignore_ascii_case(&f.countrycode))
                && (f.codec.is_empty() || s.codec.eq_ignore_ascii_case(&f.codec))
                && f.language.is_empty()
                && s.bitrate >= f.bitrate_min
                && (f.bitrate_max == 0 || s.bitrate <= f.bitrate_max)
                && !items
                    .iter()
                    .any(|other: &Station| other.id == s.id || other.url == s.url)
            {
                items.push(s.clone())
            }
        }
        items
    }
    fn spawn(&self, task: impl FnOnce() -> Reply + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let language = crate::i18n::current().code;
        std::thread::spawn(move || {
            crate::i18n::select(language);
            let _ = tx.send(task());
            ctx.request_repaint();
        });
    }
    pub fn request_stations(&mut self) {
        if self.loading || !self.online {
            return;
        }
        // Retries and pagination must always use the applied query, even
        // while a different one is being edited in the dialog.
        let Page::Search(filters, _) = &self.page else {
            return;
        };
        let filters = filters.clone();
        self.loading = true;
        self.failure.clear();
        let offset = self.offset;
        let request = self.request;
        self.spawn(move || Reply::Stations(request, catalog::search(&filters, offset)))
    }
    pub fn request_topic(&mut self) {
        let i = self.topics.len();
        if self.loading_topic || i >= TOPICS.len() || !self.online {
            return;
        }
        self.loading_topic = true;
        self.spawn(move || {
            Reply::Topic(
                i,
                catalog::search(
                    &Filters {
                        tag: TOPICS[i].0.into(),
                        ..Default::default()
                    },
                    0,
                )
                .map(|p| p.0)
                .unwrap_or_default(),
            )
        })
    }
    fn replies(&mut self) {
        while let Ok(reply) = self.rx.try_recv() {
            match reply {
                Reply::Stations(request, data) if self.request == request => {
                    self.loading = false;
                    match data {
                        Err(e) => self.failure = e,
                        Ok((list, more)) => {
                            if self.offset == 0 {
                                self.matches
                                    .retain(|s| self.lib.custom.iter().any(|c| c.id == s.id));
                            }
                            for mut s in list {
                                if let Some(local) = self.all.iter().find(|t| t.id == s.id) {
                                    s.local_logo.clone_from(&local.local_logo)
                                }
                                if !self.matches.iter().any(|t| t.id == s.id || t.url == s.url) {
                                    self.matches.push(s)
                                }
                            }
                            self.offset += catalog::PAGE_SIZE;
                            self.more = more;
                        }
                    }
                }
                Reply::Topic(i, mut list) => {
                    if list.is_empty() {
                        list = self
                            .all
                            .iter()
                            .filter(|s| s.tags.iter().any(|t| t == TOPICS[i].0))
                            .cloned()
                            .collect()
                    }
                    list.truncate(12);
                    self.topics.push(list);
                    self.loading_topic = false;
                }
                Reply::Countries(result) => {
                    if self.page == Page::World {
                        self.loading = false
                    }
                    if let Ok(rows) = result {
                        self.countries = rows
                    } else {
                        self.load_world = true;
                        self.say(tr("Показаны страны из встроенного каталога"))
                    }
                }
                _ => {}
            }
        }
    }
    fn update_state(&mut self, ctx: &Context) {
        let now = Instant::now();
        let resizing = self.art.begin_frame(ctx.screen_rect().size(), now);
        let dt = now.duration_since(self.tick).as_secs_f32().min(0.1);
        self.tick = now;
        if self.lib.settings.wave_motion && !self.mini {
            self.t += dt * (1. + 2. * self.boost);
            self.boost *= 0.94_f32.powf(dt * 25.)
        }
        if self.save_at.is_some_and(|t| t <= now)
            && !matches!(self.dialog, Some(Dialog::Tune | Dialog::Style))
        {
            self.flush()
        }
        if self.search_at.is_some_and(|t| t <= now) {
            self.search()
        }
        self.audience.enable(self.lib.settings.show_listeners);
        // Keep the row under a pressed pointer stable until click/drag ends.
        if !matches!(self.page, Page::Search(..))
            || !ctx.input(|i| i.pointer.any_down() || i.pointer.any_released())
        {
            self.replies();
            self.audience.advance(now);
        }
        if self.lib.settings.show_listeners && (self.player.active() || self.page == Page::Playing)
        {
            self.audience.reading(&self.player.current, true);
        }
        let date = Local::now();
        if date.hour() != self.hour || date.num_days_from_ce() as u64 != self.day {
            self.refresh(false)
        }
        let old_phase = self.player.phase;
        if self.player.tick(&mut self.lib, now) {
            self.changed();
            self.boost = 1.
        }
        if self.player.phase == Phase::Failed && old_phase != Phase::Failed {
            self.say(self.player.error.clone())
        }
        while let Some(c) = self.desktop.as_ref().and_then(Desktop::poll) {
            match c {
                Command::Show => self.desktop.as_ref().unwrap().show(),
                Command::Toggle => self.player.toggle(),
                Command::Play if !self.player.active() => self.player.toggle(),
                Command::Stop => self.player.stop(),
                Command::Next => self.player.step(true),
                Command::Prev => self.player.step(false),
                Command::Lucky => self.lucky(),
                Command::Quit => {
                    self.quit = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close)
                }
                _ => {}
            }
        }
        if let Some(d) = &mut self.desktop {
            d.metadata(
                &self.player.current.name,
                &self.player.title,
                self.player.active(),
            );
            if !self.quit
                && ctx.input(|i| i.viewport().close_requested())
                && self.lib.settings.close_to_tray
                && d.has_tray()
            {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                d.hide();
            }
        }
        let theme = match self.lib.settings.theme.as_str() {
            "light" => ThemePreference::Light,
            "system" => ThemePreference::System,
            _ => ThemePreference::Dark,
        };
        ctx.set_theme(theme);
        self.p = Palette::from(&self.lib.settings, ctx.theme() == Theme::Dark);
        let p = self.p;
        ctx.style_mut(|s| {
            s.spacing.scroll.floating_width = 4.;
            s.spacing.scroll.dormant_handle_opacity = 0.45;
            s.visuals.window_fill = p.side;
            s.visuals.panel_fill = p.side;
            s.visuals.override_text_color = None;
            let widgets = &mut s.visuals.widgets;
            for look in [
                &mut widgets.noninteractive,
                &mut widgets.inactive,
                &mut widgets.hovered,
                &mut widgets.active,
                &mut widgets.open,
            ] {
                look.fg_stroke.color = p.fg;
                look.corner_radius = 9.into();
            }
            widgets.inactive.bg_stroke = Stroke::new(1_f32, mix(p.line, p.dim, 0.38));
            widgets.hovered.bg_stroke = Stroke::new(1_f32, p.accent);
            widgets.hovered.bg_fill = p.tint;
            widgets.active.bg_stroke = Stroke::new(1_f32, p.accent);
            widgets.open.bg_fill = p.tint;
            widgets.open.weak_bg_fill = p.tint;
            widgets.open.bg_stroke = Stroke::new(1_f32, p.accent);
            s.visuals.selection.stroke = Stroke::new(1.5_f32, p.accent);
            s.visuals.selection.bg_fill = p.tint;
            s.visuals.widgets.active.bg_fill = p.accent;
            s.visuals.widgets.inactive.bg_fill = p.card;
            s.visuals.widgets.inactive.weak_bg_fill = p.card;
            s.visuals.widgets.hovered.weak_bg_fill = p.tint;
            s.visuals.extreme_bg_color = p.bg;
            s.visuals.hyperlink_color = p.accent;
        });
        let repaint_ms = if resizing {
            16
        } else if self.mini {
            150
        } else if self.lib.settings.wave_motion
            || (self.lib.settings.animate && self.page == Page::Playing)
        {
            40
        } else {
            200
        };
        ctx.request_repaint_after(Duration::from_millis(repaint_ms));
    }
    pub fn frame(&mut self, ctx: &Context) {
        crate::i18n::select(&self.lib.settings.language);
        let was_mini = self.mini;
        self.handle_zoom(ctx);
        self.update_state(ctx);
        self.shortcuts(ctx);
        CentralPanel::default()
            .frame(Frame::NONE.fill(self.p.bg))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                if self.mini {
                    self.mini_ui(ui, rect);
                    return;
                }
                self.chrome(ui, rect);
            });
        if !self.mini {
            self.dialogs(ctx)
        }
        self.apply_zoom(ctx, was_mini);
        if let Some((msg, end)) = &self.toast {
            if Instant::now() < *end && !self.mini {
                Area::new("notice".into())
                    .anchor(Align2::CENTER_BOTTOM, [0., -103.])
                    .order(Order::Tooltip)
                    .interactable(false)
                    .show(ctx, |ui| {
                        Frame::NONE
                            .fill(self.p.fg)
                            .corner_radius(16)
                            .inner_margin(Margin::symmetric(20, 12))
                            .show(ui, |ui| {
                                ui.set_max_width(580.);
                                ui.colored_label(self.p.bg, msg);
                            });
                    });
            } else if Instant::now() >= *end {
                self.toast = None
            }
        }
    }
}
impl eframe::App for Radio {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.frame(ctx)
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.player.stop();
        if matches!(self.dialog, Some(Dialog::Tune | Dialog::Style)) {
            self.lib.settings = self.before.clone()
        }
        self.flush()
    }
}
