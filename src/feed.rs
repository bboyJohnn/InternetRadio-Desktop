use crate::i18n::{msg, tr};
use crate::{
    app::{Dialog, Page, Radio, TOPICS},
    catalog::{self, Filters},
    icons as i,
    model::Station,
    paint::*,
};
use eframe::egui::*;

pub const GENRES: [(&str, &str, &str); 20] = [
    ("rock", "Рок", "rock"),
    ("pop", "Поп", "pop"),
    ("electronic", "Электроника", "electronic"),
    ("jazz", "Джаз", "jazz"),
    ("chillout", "Чилаут", "chillout"),
    ("hip hop", "Хип-хоп", "hiphop"),
    ("classical", "Классика", "classical"),
    ("dance", "Дэнс", "dance"),
    ("lofi", "Lo-Fi", "lofi"),
    ("ambient", "Эмбиент", "ambient"),
    ("lounge", "Лаунж", "lounge"),
    ("blues", "Блюз", "blues"),
    ("80s", "80-е", "eighties"),
    ("game", "Игры", "game"),
    ("metal", "Метал", "metal"),
    ("reggae", "Регги", "reggae"),
    ("country", "Кантри", "country"),
    ("news", "Новости", "news"),
    ("soundtrack", "Саундтреки", "soundtrack"),
    ("anime", "Аниме", "anime"),
];
const MOODS: [(&str, &str, &str); 8] = [
    ("relax", "Отдых", "chillout"),
    ("party", "Вечеринка", "dance"),
    ("meditation", "Медитация", "ambient"),
    ("workout", "Тренировка", "electronic"),
    ("romantic", "Романтика", "lounge"),
    ("sleep", "Перед сном", "lofi"),
    ("instrumental", "Для работы", "classical"),
    ("chill", "Лёгкое утро", "reggae"),
];
const COLORS: [u32; 8] = [
    0x7560cf, 0xbd534b, 0x259c95, 0xb3367b, 0xe68c43, 0x325dc1, 0x844c8c, 0x2a8799,
];
fn station_target(ui: &mut Ui, a: Rect, s: &Station) -> Response {
    let response = ui
        .allocate_rect(a, Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::PointingHand)
        .on_hover_text(&s.name);
    if response.drag_started() {
        response.dnd_set_drag_payload(s.clone())
    }
    response
}
fn matches_term(s: &Station, q: &str) -> bool {
    s.name.to_lowercase().contains(q)
        || country(s).to_lowercase().contains(q)
        || crate::i18n::matches_arabic_region(&s.code, q)
        || genre_key(s).is_some_and(|key| crate::i18n::native(key).to_lowercase().contains(q))
        || s.tags.iter().any(|tag| tag.to_lowercase().contains(q))
}
fn country(s: &Station) -> String {
    let code = catalog::country(&s.code);
    if code.is_empty() {
        s.country.clone()
    } else {
        code
    }
}
fn genre(s: &Station) -> String {
    genre_key(s).map_or_else(|| country(s), |key| tr(key).to_string())
}

fn genre_key(s: &Station) -> Option<&'static str> {
    for tag in &s.tags {
        if let Some((_, name, _)) = GENRES.iter().find(|g| g.0.eq_ignore_ascii_case(tag)) {
            return Some(*name);
        }
        if let Some(v) = match tag.as_str() {
            "hits" | "top 40" => Some("Хиты"),
            "retro" | "oldies" => Some("Ретро"),
            "relax" => Some("Релакс"),
            "90s" => Some("90-е"),
            "house" => Some("Хаус"),
            "indie" => Some("Инди"),
            "techno" => Some("Техно"),
            _ => None,
        } {
            return Some(v);
        }
    }
    None
}
fn info(s: &Station) -> String {
    let mut list = vec![country(s)];
    let style = genre(s);
    if style != list[0] {
        list.push(style)
    }
    let mut codec = s.codec.clone();
    if s.bitrate > 0 {
        codec.push(' ');
        codec.push_str(&msg("{} кбит/с", &[&s.bitrate]))
    }
    if s.hls {
        codec.push_str(" HLS")
    }
    list.push(codec);
    list.retain(|v| !v.is_empty());
    list.join("   ·   ")
}
fn popular() -> Page {
    Page::Search(Filters::default(), "Популярные станции".into())
}
// Keep the row count stable while dragging either edge. A disappearing
// row above the viewport also moves the user's current scroll position.
fn cells(width: f32, count: usize, max_gap: f32) -> (f32, f32) {
    let gap = remap_clamp(width, 640.0..=1020.0, 9.0..=max_gap);
    ((width + gap) / count as f32 - gap, gap)
}
fn fluid_font(
    width: f32,
    range: std::ops::RangeInclusive<f32>,
    sizes: std::ops::RangeInclusive<f32>,
) -> f32 {
    // Use a finite set of glyph sizes to avoid filling the font atlas.
    (remap_clamp(width, range, sizes) * 2.).round() * 0.5
}
impl Radio {
    pub fn logo(&mut self, ui: &Ui, s: &Station, area: Rect, radius: f32) {
        if !ui.is_rect_visible(area) {
            return;
        }
        fill(ui, area, radius, hex(0x282933));
        if !self.art.logo(ui, s, area, radius) {
            let tone = COLORS[s.name.bytes().map(usize::from).sum::<usize>() % COLORS.len()];
            fill(ui, area, radius, mix(hex(tone), hex(0x191426), 0.38));
            let letters = s
                .name
                .split_whitespace()
                .filter_map(|v| v.chars().next())
                .take(2)
                .collect::<String>()
                .to_uppercase();
            center(
                ui,
                area.center(),
                &letters,
                area.width() * 0.31,
                true,
                WHITE,
            )
        }
    }
    pub fn page_ui(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let p = self.p;
        let page = self.page.clone();
        let dynamic_title;
        let name = match &page {
            Page::Home => return self.home(ui, x, y, w),
            Page::Genres => tr("Жанры"),
            Page::World => tr("Страны"),
            Page::Mixes => tr("Подборки"),
            Page::Favorites => tr("Избранное"),
            Page::History => tr("История"),
            Page::Custom => tr("Мои станции"),
            Page::Settings => tr("Настройки"),
            Page::Playing => tr("Сейчас в эфире"),
            Page::Queue => {
                if self.player.wave {
                    tr("Очередь волны")
                } else {
                    tr("Очередь")
                }
            }
            Page::Folder(id) => self
                .lib
                .folders
                .iter()
                .find(|f| f.id == *id)
                .map_or(tr("Папка"), |f| &f.name),
            Page::Search(f, title) if title.is_empty() => {
                dynamic_title = if !f.countrycode.is_empty() {
                    catalog::country(&f.countrycode)
                } else {
                    let decade = f.tag.trim_end_matches('s');
                    msg("{}-е", &[&decade])
                };
                &dynamic_title
            }
            Page::Search(_, title) => tr(title),
        };
        y += 34.;
        let reserve = match page {
            Page::Favorites => 356.,
            Page::Folder(_) | Page::History | Page::Custom | Page::Queue | Page::Search(..) => 196.,
            _ => 8.,
        };
        text(ui, pos2(x, y), name, 32., true, p.fg, w - reserve);
        let tools = r(x + w - 175., y - 17., 175., 36.);
        y += 45.;
        match page {
            Page::Genres => self.tiles(ui, x, y, w, &GENRES, 5),
            Page::Mixes => {
                y = self.tiles(ui, x, y, w, &MOODS, 4);
                text(
                    ui,
                    pos2(x, y + 15.),
                    tr("Хиты десятилетий"),
                    22.,
                    true,
                    p.fg,
                    w,
                );
                y += 48.;
                let cw = (w + 12.) / 6.;
                for (j, decade) in ["60", "70", "80", "90", "2000", "2010"].iter().enumerate() {
                    let tile = r(x + j as f32 * cw, y, cw - 12., 80.);
                    let resp = target(ui, tile, "");
                    fill(
                        ui,
                        tile,
                        14.,
                        mix(
                            hex(COLORS[j]),
                            hex(0x160d39),
                            if resp.hovered() { 0.13 } else { 0.36 },
                        ),
                    );
                    let label = msg("{}-е", &[&decade]);
                    center(
                        ui,
                        tile.center(),
                        &label,
                        fluid_font(cw, 108.0..=150.0, 21.0..=27.0),
                        true,
                        WHITE,
                    );
                    if resp.clicked() {
                        self.go(Page::Search(
                            Filters {
                                tag: format!("{decade}s"),
                                ..Default::default()
                            },
                            String::new(),
                        ))
                    }
                }
                y += 108.;
                y = self.shelf(ui, x, y, w, tr("По всему миру"), &self.picks.world.clone());
                y = self.shelf(ui, x, y, w, tr("Золотые хиты"), &self.picks.vintage.clone());
                self.shelf(
                    ui,
                    x,
                    y,
                    w,
                    tr("Новые открытия"),
                    &self.picks.discoveries.clone(),
                )
            }
            Page::World => self.world(ui, x, y, w),
            Page::Settings => self.settings(ui, x, y, w),
            Page::Playing => self.expanded(ui, x, y, w),
            _ => {
                let mut items = match &page {
                    Page::Search(_, _) => {
                        if button(
                            ui,
                            tools,
                            i::SLIDERS_HORIZONTAL,
                            tr("Фильтры"),
                            p.card,
                            p.fg,
                        ) {
                            self.popup(Dialog::Filters)
                        }
                        if self.loading {
                            text(
                                ui,
                                pos2(x, y + 12.),
                                tr("Поиск в Radio Browser…"),
                                14.,
                                false,
                                p.dim,
                                w,
                            );
                            y += 32.
                        }
                        if !self.failure.is_empty() {
                            text(
                                ui,
                                pos2(x, y + 16.),
                                &self.failure,
                                14.,
                                false,
                                p.dim,
                                w - 150.,
                            );
                            if button(
                                ui,
                                r(x + w - 135., y, 135., 32.),
                                i::REFRESH_CW,
                                tr("Повторить"),
                                p.card,
                                p.fg,
                            ) {
                                self.request_stations()
                            }
                            y += 40.;
                        }
                        self.matches.clone()
                    }
                    Page::Folder(id) => {
                        let Some(f) = self.lib.folders.iter().find(|f| f.id == *id).cloned() else {
                            return y;
                        };
                        if ib(
                            ui,
                            tools.right_center() - vec2(102., 0.),
                            i::PLUS,
                            tr("Добавить из избранного"),
                            p.accent,
                            34.,
                        ) {
                            self.folder_id = id.clone();
                            self.popup(Dialog::FillFolder)
                        }
                        if ib(
                            ui,
                            tools.right_center() - vec2(60., 0.),
                            i::PENCIL,
                            tr("Переименовать"),
                            p.dim,
                            34.,
                        ) {
                            self.folder_name = f.name;
                            self.folder_id = id.clone();
                            self.popup(Dialog::Folder)
                        }
                        if ib(
                            ui,
                            tools.right_center() - vec2(18., 0.),
                            i::TRASH_2,
                            tr("Удалить папку"),
                            p.dim,
                            34.,
                        ) {
                            self.folder_id = id.clone();
                            self.popup(Dialog::DeleteFolder)
                        }
                        f.ids
                            .iter()
                            .filter_map(|id| {
                                self.lib.favorites.iter().find(|s| &s.id == id).cloned()
                            })
                            .collect()
                    }
                    Page::History => {
                        if !self.lib.history.is_empty()
                            && button(ui, tools, i::TRASH_2, tr("Очистить"), p.card, p.fg)
                        {
                            self.popup(Dialog::ClearHistory)
                        }
                        self.lib.history.iter().map(|e| e.station.clone()).collect()
                    }
                    Page::Custom => {
                        if button(ui, tools, i::PLUS, tr("Добавить станцию"), p.accent, p.ink)
                        {
                            self.add_station()
                        }
                        self.lib.custom.clone()
                    }
                    Page::Favorites => {
                        if button(
                            ui,
                            r(x + w - 343., tools.top(), 127., 36.),
                            i::UPLOAD,
                            tr("Импорт"),
                            p.card,
                            p.fg,
                        ) {
                            self.file_dialog(None)
                        }
                        if button(
                            ui,
                            r(x + w - 205., tools.top(), 98., 36.),
                            "",
                            "M3U ↓",
                            p.card,
                            p.fg,
                        ) {
                            self.file_dialog(Some(false))
                        }
                        if button(
                            ui,
                            r(x + w - 97., tools.top(), 97., 36.),
                            "",
                            "JSON ↓",
                            p.card,
                            p.fg,
                        ) {
                            self.file_dialog(Some(true))
                        }
                        self.lib.favorites.clone()
                    }
                    Page::Queue => {
                        if button(ui, tools, i::SHUFFLE, tr("Перемешать"), p.card, p.fg) {
                            use rand::seq::SliceRandom;
                            self.player.queue.shuffle(&mut rand::thread_rng());
                        }
                        self.player.queue.clone()
                    }
                    _ => vec![],
                };
                if matches!(
                    page,
                    Page::Favorites | Page::Custom | Page::History | Page::Folder(_)
                ) && !items.is_empty()
                {
                    ui.put(
                        r(x, y, w.min(450.), 38.),
                        TextEdit::singleline(&mut self.list_query)
                            .hint_text(tr("Поиск в списке"))
                            .desired_width(w.min(450.)),
                    );
                    y += 52.;
                    let q = self.list_query.to_lowercase();
                    if !q.is_empty() {
                        items.retain(|s| matches_term(s, &q));
                    }
                }
                if items.is_empty() && !self.loading {
                    let msg = if !self.list_query.is_empty() {
                        tr("В этом списке совпадений нет")
                    } else {
                        match page {
                            Page::History => tr("Здесь появятся станции, которые вы слушали"),
                            Page::Favorites => tr("Нажмите на сердце рядом с любимой станцией"),
                            Page::Folder(_) => tr("Добавьте станцию в папку через меню «…»"),
                            Page::Custom => tr("Добавьте прямую ссылку на радиопоток"),
                            _ => tr("Станций не найдено. Попробуйте изменить фильтры."),
                        }
                    };
                    let at = pos2(x + w / 2., y + 92.);
                    icon(ui, at, i::RADIO, 48., p.accent);
                    center(ui, at + vec2(0., 54.), msg, 17., false, p.dim);
                    return y + 180.;
                }
                y = self.rows(ui, x, y, w, &items, 1);
                if matches!(page, Page::Search(..)) && self.more && !self.loading {
                    if button(
                        ui,
                        r(x + w / 2. - 96., y + 12., 192., 40.),
                        i::PLUS,
                        tr("Показать ещё"),
                        p.card,
                        p.fg,
                    ) {
                        self.request_stations()
                    }
                    y += 64.;
                }
                y
            }
        }
    }
    fn home(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let p = self.p;
        let k = remap_clamp(w, 642.0..=950.0, 0.0..=1.0);
        let height = (w * 0.279).clamp(238., 342.);
        let hero = r(x, y, w, height);
        if ui.is_rect_visible(hero) {
            let scene = &self.lib.settings.scene;
            self.art.image(ui, &format!("{scene}.png"), hero, 22.);
            fill(
                ui,
                hero,
                22.,
                Color32::from_black_alpha(if scene == "wave" { 12 } else { 63 }),
            );
            let left = x + lerp(27.0..=44.0, k);
            text(
                ui,
                pos2(left, y + height * 0.29),
                tr("Моя волна"),
                fluid_font(w, 642.0..=950.0, 48.0..=61.0),
                true,
                WHITE,
                w - 70.,
            );
            let active = self.player.wave && self.player.active();
            let subtitle = if active {
                msg("Сейчас играет  ·  {}", &[&self.player.current.name])
            } else {
                tr("Персональная подборка станций").into()
            };
            text(
                ui,
                pos2(left, y + height * 0.495),
                &subtitle,
                17.,
                false,
                WHITE,
                w - 100.,
            );
            let top = y + height * 0.65;
            if button(
                ui,
                r(left, top, 137., 44.),
                if active { i::PAUSE } else { i::PLAY },
                if active {
                    tr("Пауза")
                } else {
                    tr("Слушать")
                },
                WHITE,
                hex(0x151422),
            ) {
                self.wave(false)
            }
            if button(
                ui,
                r(left + 149., top, 143., 44.),
                i::SLIDERS_HORIZONTAL,
                tr("Настроить"),
                Color32::from_rgba_premultiplied(35, 32, 63, 208),
                WHITE,
            ) {
                self.popup(Dialog::Tune)
            }
            if button(
                ui,
                r(x + w - 170., y + height - 57., 146., 36.),
                i::PALETTE,
                tr("Оформление"),
                Color32::from_black_alpha(123),
                WHITE,
            ) {
                self.popup(Dialog::Style)
            }
        }
        y += height + 26.;
        y = self.shelf(ui, x, y, w, tr("Для вас"), &self.picks.personal.clone());
        y = self.section(ui, x, y, w, tr("Жанры"), Page::Genres);
        y = self.tiles(ui, x, y, w, &GENRES[..6], 6);
        if !self.lib.history.is_empty() {
            let mut recent = vec![];
            for e in &self.lib.history {
                if !recent.iter().any(|s: &Station| s.id == e.station.id) {
                    recent.push(e.station.clone())
                }
                if recent.len() == 6 {
                    break;
                }
            }
            y = self.section(ui, x, y, w, tr("Недавно слушали"), Page::History);
            y = self.rows(ui, x, y, w, &recent, 2) + 25.;
        }
        let (period, img) = match self.hour {
            5..=10 => (tr("Бодрое утро"), "ether"),
            11..=16 => (tr("Для работы"), "wave"),
            17..=21 => (tr("Вечерний драйв"), "city"),
            _ => (tr("Тихая ночь"), "north"),
        };
        let block = r(x, y, (w * 0.3).max(204.), 207.);
        let moment = self.picks.moment.clone();
        if ui.is_rect_visible(block) {
            self.art.image(ui, &format!("{img}.png"), block, 18.);
            fill(ui, block, 18., Color32::from_black_alpha(88));
            text(
                ui,
                pos2(x + 20., y + 104.),
                period,
                fluid_font(block.width(), 204.0..=286.0, 18.0..=27.0),
                true,
                WHITE,
                block.width() - 36.,
            );
            if button(
                ui,
                r(x + 20., y + 142., 125., 39.),
                i::PLAY,
                tr("Слушать"),
                WHITE,
                hex(0x151321),
            ) {
                self.player.start(&moment, 0, false)
            }
        }
        let cols = 2;
        self.rows(
            ui,
            block.right() + 24.,
            y,
            w - block.width() - 24.,
            &moment[..moment.len().min(cols * 3)],
            cols,
        );
        y += 235.;
        y = self.section(ui, x, y, w, tr("Популярные станции"), popular());
        let hits = [2, 5, 3, 4, 8, 9, 10, 1, 6, 7].map(|i| self.all[i].clone());
        y = self.rows(ui, x, y, w, &hits, 2) + 26.;
        y = self.section(ui, x, y, w, tr("Под настроение"), Page::Mixes);
        y = self.tiles(ui, x, y, w, &MOODS[..4], 4);
        y = self.shelf(ui, x, y, w, tr("Вокруг света"), &self.picks.world.clone());
        y = self.feature(ui, x, y, w);
        y = self.shelf(ui, x, y, w, tr("Золотые хиты"), &self.picks.vintage.clone());
        y = self.shelf(
            ui,
            x,
            y,
            w,
            tr("Новые открытия"),
            &self.picks.discoveries.clone(),
        );
        for (index, (tag, title)) in TOPICS.iter().enumerate().take(self.topics.len()) {
            let list = self.topics[index].clone();
            if list.is_empty() {
                continue;
            }
            y = self.section(
                ui,
                x,
                y,
                w,
                tr(title),
                Page::Search(
                    Filters {
                        tag: tag.to_string(),
                        ..Default::default()
                    },
                    title.to_string(),
                ),
            );
            y = self.rows(ui, x, y, w, &list[..list.len().min(6)], 2) + 26.;
        }
        if y < ui.clip_rect().bottom() + 350. {
            self.request_topic()
        }
        if self.loading_topic {
            text(
                ui,
                pos2(x, y + 16.),
                tr("Ищем новые станции…"),
                14.,
                false,
                p.dim,
                w,
            )
        } else if button(
            ui,
            r(x + w / 2. - 109., y, 218., 40.),
            i::EARTH,
            tr("Все радиостанции"),
            p.tint,
            p.accent,
        ) {
            self.go(popular())
        }
        y + 54.
    }
    fn feature(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let a = r(x, y, w, 208.);
        if ui.is_rect_visible(a) {
            let records = [0, 1, 4, 5].map(|j| self.all[j].clone());
            let j = self.slide;
            let s = &records[j];
            self.art.image(
                ui,
                ["ether.png", "north.png", "city.png", "wave.png"][j],
                a,
                20.,
            );
            fill(ui, a, 20., Color32::from_black_alpha(120));
            let x = x + 29.;
            icon(ui, pos2(x + 9., y + 35.), i::RADIO, 18., WHITE);
            text(
                ui,
                pos2(x + 28., y + 35.),
                tr("Выбор дня"),
                14.,
                true,
                WHITE,
                200.,
            );
            text(ui, pos2(x, y + 74.), &s.name, 30., true, WHITE, w - 200.);
            text(ui, pos2(x, y + 110.), &info(s), 15., false, WHITE, w - 90.);
            let active = self.player.active() && self.player.current.id == s.id;
            if button(
                ui,
                r(x, y + 142., 134., 41.),
                if active { i::PAUSE } else { i::PLAY },
                if active {
                    tr("Пауза")
                } else {
                    tr("Слушать")
                },
                WHITE,
                hex(0x151423),
            ) {
                self.listen(&records, j)
            }
            let heart = pos2(x + 167., y + 162.);
            fill(ui, square(heart, 39.), 20., hex(0x242336));
            self.heart(ui, s, heart, 34.);
            let end = a.right_bottom() - vec2(42., 43.);
            for k in 0..4 {
                let c = end - vec2(75. + k as f32 * 14., 0.);
                ui.painter()
                    .circle_filled(c, 3.8, fade(WHITE, if 3 - k == j { 1. } else { 0.45 }));
                if target(ui, square(c, 14.), "").clicked() {
                    self.slide = 3 - k
                }
            }
            if ib(
                ui,
                end - vec2(39., 0.),
                i::CHEVRON_LEFT,
                tr("Предыдущая"),
                WHITE,
                36.,
            ) {
                self.slide = (j + 3) % 4
            }
            if ib(ui, end, i::CHEVRON_RIGHT, tr("Следующая"), WHITE, 36.) {
                self.slide = (j + 1) % 4
            }
        }
        y + 235.
    }
    fn section(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, name: &str, page: Page) -> f32 {
        let p = self.p;
        let all = tr("Все");
        let label_width = ui
            .painter()
            .layout_no_wrap(all.into(), font(13.5, true), p.accent)
            .size()
            .x;
        let right = (label_width + 36.).max(70.);
        text(ui, pos2(x, y + 16.), name, 22., true, p.fg, w - right - 16.);
        if target(ui, r(x + w - right, y, right, 32.), tr("Открыть все")).clicked() {
            self.go(page)
        }
        text(
            ui,
            pos2(x + w - label_width - 25., y + 16.),
            all,
            13.5,
            true,
            p.accent,
            label_width + 2.,
        );
        icon(
            ui,
            pos2(x + w - 10., y + 16.),
            i::CHEVRON_RIGHT,
            15.,
            p.accent,
        );
        y + 47.
    }
    fn shelf(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, title: &str, list: &[Station]) -> f32 {
        let n = list.len();
        if n == 0 {
            return y;
        }
        let p = self.p;
        let cols = 6;
        let (cw, gap) = cells(w, cols, 18.);
        let h = (cw * 0.74).clamp(80., 168.);
        let height = h + 122.;
        if !ui.is_rect_visible(r(x, y, w, height)) {
            return y + height;
        }
        text(ui, pos2(x, y + 16.), title, 22., true, p.fg, w - 220.);
        let end = pos2(x + w, y + 16.);
        if title == tr("Для вас") {
            let at = end - vec2(171., 0.);
            icon(ui, at, i::REFRESH_CW, 15., p.accent);
            text(
                ui,
                at + vec2(15., 0.),
                tr("Обновить"),
                13.5,
                true,
                p.accent,
                80.,
            );
            if target(ui, r(at.x - 12., y, 105., 33.), tr("Новая подборка")).clicked()
            {
                self.refresh(true);
                self.boost = 1.
            }
        }
        let offset = self.offsets.entry(title.into()).or_default();
        for (j, name) in [i::CHEVRON_LEFT, i::CHEVRON_RIGHT].iter().enumerate() {
            let at = end - vec2(52. - j as f32 * 37., 0.);
            border(ui, square(at, 30.), 15., p.line);
            if ib(
                ui,
                at,
                name,
                if j == 0 {
                    tr("Назад")
                } else {
                    tr("Дальше")
                },
                p.dim,
                30.,
            ) {
                *offset = (*offset + if j == 0 { n - 1 } else { 1 }) % n
            }
        }
        let offset = *offset;
        for col in 0..cols.min(n) {
            let idx = (col + offset) % n;
            let s = &list[idx];
            let a = r(x + col as f32 * (cw + gap), y + 47., cw, h);
            let resp = station_target(ui, a, s);
            let tone = hex(COLORS[idx % COLORS.len()]);
            gradient(ui, a, 15., [2, 2], |u, v| {
                let left = mix(mix(tone, WHITE, 0.28), tone, v);
                let right = mix(tone, hex(0x101324), 0.38 * v);
                mix(left, right, u)
            });
            let radius = h * 0.37;
            let c = a.center() + vec2(cw * 0.12 + if resp.hovered() { 4. } else { 0. }, 0.);
            ui.painter().circle_filled(c, radius, hex(0x10111b));
            for k in 0..11 {
                ui.painter().circle_stroke(
                    c,
                    radius * (0.43 + k as f32 * 0.054),
                    (0.65, hex(0x252535)),
                );
            }
            ui.painter().circle_filled(c, radius * 0.34, tone);
            let cover = square(a.center() - vec2(cw * 0.12, 0.), h * 0.755);
            for d in 1..=5 {
                fill(
                    ui,
                    cover.translate(vec2(1., 4.)).expand(d as f32),
                    7.,
                    Color32::from_black_alpha(22),
                )
            }
            self.logo(ui, s, cover, 6.);
            if resp.hovered() || self.player.active() && self.player.current.id == s.id {
                let pos = a.right_bottom() - vec2(25., 25.);
                ui.painter().circle_filled(pos, 17., p.accent);
                icon(
                    ui,
                    pos,
                    if self.player.active() && self.player.current.id == s.id {
                        i::PAUSE
                    } else {
                        i::PLAY
                    },
                    18.,
                    p.ink,
                );
            }
            let name = station_target(ui, r(a.left(), a.bottom(), cw, 51.), s);
            text(
                ui,
                a.left_bottom() + vec2(0., 19.),
                &s.name,
                fluid_font(cw, 98.0..=142.0, 13.0..=15.0),
                true,
                p.fg,
                cw,
            );
            text(
                ui,
                a.left_bottom() + vec2(0., 41.),
                &genre(s),
                13.,
                false,
                p.dim,
                cw,
            );
            if resp.clicked() || name.clicked() {
                self.listen(list, idx)
            }
            if resp.secondary_clicked() || name.secondary_clicked() {
                self.station_menu(s)
            }
        }
        y + height
    }
    fn tiles(
        &mut self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        w: f32,
        items: &[(&str, &str, &str)],
        n: usize,
    ) -> f32 {
        let (cw, gap) = cells(w, n, 14.);
        let h = (cw * 0.68).clamp(74., 154.);
        let pad = remap_clamp(cw, 98.0..=150.0, 6.0..=13.0);
        for (j, (tag, title, img)) in items.iter().enumerate() {
            let a = r(
                x + (j % n) as f32 * (cw + gap),
                y + (j / n) as f32 * (h + 14.),
                cw,
                h,
            );
            if !ui.is_rect_visible(a) {
                continue;
            }
            let resp = target(ui, a, "");
            self.art.image(ui, &format!("genre_{img}.jpg"), a, 14.);
            fill(
                ui,
                a,
                14.,
                Color32::from_black_alpha(if resp.hovered() { 32 } else { 69 }),
            );
            text(
                ui,
                a.left_bottom() + vec2(pad, -23.),
                tr(title),
                fluid_font(cw, 98.0..=154.0, 12.5..=18.0),
                true,
                WHITE,
                cw - pad - 3.,
            );
            if resp.clicked() {
                self.go(Page::Search(
                    Filters {
                        tag: tag.to_string(),
                        ..Default::default()
                    },
                    title.to_string(),
                ))
            }
        }
        y + items.len().div_ceil(n) as f32 * (h + 14.) + 12.
    }
    fn rows(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32, list: &[Station], cols: usize) -> f32 {
        let gap = remap_clamp(w, 414.0..=960.0, 12.0..=42.0);
        let width = (w + gap) / cols as f32 - gap;
        let density = remap_clamp(width, 200.0..=295.0, 0.0..=1.0);
        let side = lerp(36.0..=50.0, density);
        let start = side + lerp(7.0..=12.0, density);
        let tool = lerp(25.0..=31.0, density);
        let actions = tool * 2. + 3.;
        let p = self.p;
        for (j, s) in list.iter().enumerate() {
            let a = r(
                x + (j % cols) as f32 * (width + gap),
                y + (j / cols) as f32 * 69.,
                width,
                64.,
            );
            if !ui.is_rect_visible(a) {
                continue;
            }
            let current = self.player.active() && s.id == self.player.current.id;
            let resp = station_target(ui, r(a.left(), a.top(), width - actions, 64.), s);
            if resp.hovered() || current {
                fill(
                    ui,
                    a.expand2(vec2(6., 0.)),
                    12.,
                    if current { p.tint } else { p.card },
                )
            }
            let c = a.left_center();
            let logo = square(c + vec2(side / 2., 0.), side);
            self.logo(ui, s, logo, 11.);
            if resp.hovered() || current {
                fill(ui, logo, 11., Color32::from_black_alpha(142));
                icon(
                    ui,
                    logo.center(),
                    if current { i::PAUSE } else { i::PLAY },
                    22.,
                    WHITE,
                )
            }
            let mut detail = info(s);
            if self.page == Page::History {
                let entry = if self.list_query.is_empty() {
                    self.lib.history.get(j)
                } else {
                    let q = self.list_query.to_lowercase();
                    self.lib
                        .history
                        .iter()
                        .filter(|e| matches_term(&e.station, &q))
                        .nth(j)
                };
                if let Some(time) =
                    entry.and_then(|e| chrono::DateTime::from_timestamp_millis(e.at))
                {
                    detail = format!(
                        "{}   ·   {detail}",
                        time.with_timezone(&chrono::Local).format("%d.%m.%Y  %H:%M")
                    );
                }
            }
            text(
                ui,
                c + vec2(start, -12.),
                &s.name,
                fluid_font(width, 200.0..=295.0, 13.0..=15.0),
                true,
                if current { p.accent } else { p.fg },
                width - start - actions - 2.,
            );
            text(
                ui,
                c + vec2(start, 11.),
                &detail,
                12.,
                false,
                p.dim,
                width - start - actions - 2.,
            );
            self.heart(ui, s, a.right_center() - vec2(tool * 1.5 + 2., 0.), tool);
            if resp.secondary_clicked()
                || ib(
                    ui,
                    a.right_center() - vec2(tool / 2., 0.),
                    i::ELLIPSIS,
                    tr("Ещё"),
                    p.dim,
                    tool,
                )
            {
                self.station_menu(s)
            }
            if resp.clicked() {
                if self.page == Page::Queue && !current {
                    self.player.start(list, j, self.player.wave)
                } else {
                    self.listen(list, j)
                }
            }
        }
        y + list.len().div_ceil(cols) as f32 * 69.
    }
    fn world(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let p = self.p;
        ui.put(
            r(x, y, w.min(450.), 38.),
            TextEdit::singleline(&mut self.country_query)
                .hint_text(tr("Найти страну"))
                .desired_width(w.min(450.)),
        );
        y += 56.;
        let q = self.country_query.to_lowercase();
        let n = 4;
        let (cw, gap) = cells(w, n, 14.);
        let badge = remap_clamp(cw, 150.0..=240.0, 30.0..=43.0);
        let pad = remap_clamp(cw, 150.0..=240.0, 7.0..=14.0);
        let label = badge + pad * 2.;
        let mut j = 0;
        for (code, count) in self.countries.clone() {
            let name = catalog::country(&code);
            if !name.to_lowercase().contains(&q)
                && !code.to_lowercase().contains(&q)
                && !crate::i18n::matches_arabic_region(&code, &q)
            {
                continue;
            }
            let a = r(
                x + (j % n) as f32 * (cw + gap),
                y + (j / n) as f32 * 84.,
                cw,
                70.,
            );
            j += 1;
            if !ui.is_rect_visible(a) {
                continue;
            }
            let resp = target(ui, a, &name);
            fill(ui, a, 13., if resp.hovered() { p.tint } else { p.side });
            let c = a.left_center() + vec2(badge / 2. + pad, 0.);
            fill(
                ui,
                square(c, badge),
                12.,
                mix(p.side, hex(COLORS[j % 8]), 0.34),
            );
            let font_size = fluid_font(cw, 150.0..=240.0, 12.5..=15.0);
            center(ui, c, &code, font_size, true, p.fg);
            text(
                ui,
                a.left_center() + vec2(label, -10.),
                &name,
                font_size,
                true,
                p.fg,
                cw - label - pad,
            );
            text(
                ui,
                a.left_center() + vec2(label, 12.),
                &msg("Станций   {}", &[&count]),
                12.,
                false,
                p.dim,
                cw - label - pad,
            );
            if resp.clicked() {
                self.go(Page::Search(
                    Filters {
                        countrycode: code,
                        ..Default::default()
                    },
                    String::new(),
                ))
            }
        }
        y + j.div_ceil(n) as f32 * 84.
    }
    fn expanded(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let s = self.player.current.clone();
        let p = self.p;
        let h = (ui.clip_rect().height() - 110.).clamp(360., 670.);
        let a = r(x, y, w, h);
        self.art
            .image(ui, &format!("{}.png", self.lib.settings.scene), a, 24.);
        fill(ui, a, 24., Color32::from_black_alpha(138));
        let c = a.center();
        let d = (h * 0.37).min(w * 0.3);
        let logo = pos2(c.x, y + h * 0.285);
        ui.painter().circle_filled(logo, d * 0.65, hex(0x0d0e18));
        for j in 0..17 {
            ui.painter()
                .circle_stroke(logo, d * (0.43 + j as f32 * 0.012), (1., hex(0x2b2838)));
        }
        self.logo(ui, &s, square(logo, d), d * 0.5);
        let angle = if self.lib.settings.animate && self.player.active() {
            ui.input(|i| i.time) as f32 * 0.8
        } else {
            0.6
        };
        for phase in [angle, angle + std::f32::consts::PI] {
            let points = (0..=22)
                .map(|k| logo + Vec2::angled(phase + 0.02 * k as f32) * (d * 0.577))
                .collect();
            ui.painter().add(Shape::line(
                points,
                (d * 0.091, Color32::from_rgba_premultiplied(26, 25, 40, 44)),
            ));
        }
        if ib(
            ui,
            pos2(x + 44., y + 42.),
            i::CHEVRON_LEFT,
            tr("Свернуть плеер"),
            WHITE,
            38.,
        ) {
            self.nav(false)
        }
        text(
            ui,
            pos2(x + 72., y + 42.),
            &info(&s),
            14.,
            false,
            WHITE,
            w * 0.3,
        );
        let size = fluid_font(w, 642.0..=900.0, 24.0..=32.0);
        let tx = x + 0.07 * w;
        text(
            ui,
            pos2(tx, y + h * 0.615),
            &s.name,
            size,
            true,
            WHITE,
            w * 0.86,
        );
        text(
            ui,
            pos2(tx, y + h * 0.705),
            self.player.status(),
            16.,
            false,
            WHITE,
            w * 0.77,
        );
        let c = pos2(x + w - 52., y + 46.);
        if ib(ui, c, i::ELLIPSIS, tr("Действия"), WHITE, 38.) {
            self.station_menu(&s)
        }
        if ib(
            ui,
            c - vec2(42., 0.),
            i::COPY,
            tr("Скопировать название трека"),
            WHITE,
            36.,
        ) {
            ui.ctx().copy_text(if self.player.title.is_empty() {
                s.name.clone()
            } else {
                self.player.title.clone()
            });
            self.say(tr("Скопировано"))
        }
        let levels = self.player.audio.spectrum();
        let step = w * 0.86 / 64.;
        for (k, v) in levels.iter().enumerate() {
            let height = if self.lib.settings.animate && self.player.active() {
                4. + v * h * 0.158
            } else {
                3.
            };
            fill(
                ui,
                r(
                    tx + k as f32 * step,
                    y + h * 0.936 - height,
                    step - 3.,
                    height,
                ),
                5.,
                mix(p.accent, WHITE, k as f32 / 100.),
            );
        }
        a.bottom() + 22.
    }
}
