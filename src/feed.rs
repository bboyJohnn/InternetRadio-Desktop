use crate::i18n::{msg, tr};
use crate::{
    app::{Dialog, Page, Radio, TOPICS},
    catalog::{self, Filters},
    icons as i,
    model::Station,
    paint::*,
};
use eframe::egui::*;

pub const GENRES: [(&str, &str, &str); 100] = [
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
    ("hits", "Хиты", "pop"),
    ("top 40", "Топ-40", "dance"),
    ("adult contemporary", "Поп для взрослых", "lounge"),
    ("classic hits", "Вечные хиты", "rock"),
    ("oldies", "Старые хиты", "jazz"),
    ("retro", "Ретро", "eighties"),
    ("60s", "60-е", "blues"),
    ("70s", "70-е", "rock"),
    ("90s", "90-е", "dance"),
    ("2000s", "2000-е", "pop"),
    ("classic rock", "Классический рок", "rock"),
    ("hard rock", "Хард-рок", "metal"),
    ("alternative rock", "Альт-рок", "rock"),
    ("indie rock", "Инди-рок", "lofi"),
    ("pop rock", "Поп-рок", "pop"),
    ("soft rock", "Софт-рок", "chillout"),
    ("punk rock", "Панк-рок", "metal"),
    ("russian rock", "Русский рок", "blues"),
    ("indie", "Инди", "lofi"),
    ("alternative", "Альтернатива", "electronic"),
    ("house", "Хаус", "dance"),
    ("deep house", "Дип-хаус", "ambient"),
    ("techno", "Техно", "electronic"),
    ("melodic techno", "Мелодик-техно", "game"),
    ("trance", "Транс", "soundtrack"),
    ("edm", "EDM", "electronic"),
    ("electro", "Электро", "dance"),
    ("synthwave", "Синтвейв", "eighties"),
    ("eurodance", "Евродэнс", "pop"),
    ("hardstyle", "Хардстайл", "metal"),
    ("drum and bass", "Драм-н-бейс", "game"),
    ("jungle", "Джангл", "reggae"),
    ("garage", "Гэридж", "electronic"),
    ("trap", "Трэп", "dance"),
    ("rap", "Рэп", "hiphop"),
    ("disco", "Диско", "eighties"),
    ("italo disco", "Итало-диско", "pop"),
    ("italo dance", "Итало-дэнс", "dance"),
    ("progressive", "Прогрессив", "ambient"),
    ("mashup", "Мэшапы", "electronic"),
    ("funk", "Фанк", "hiphop"),
    ("soul", "Соул", "blues"),
    ("swing", "Свинг", "jazz"),
    ("smooth jazz", "Смуз-джаз", "lounge"),
    ("instrumental", "Инструментал", "classical"),
    ("downtempo", "Даунтемпо", "lofi"),
    ("easy listening", "Лёгкая музыка", "lounge"),
    ("relax", "Релакс", "chillout"),
    ("meditation", "Медитация", "classical"),
    ("sleep", "Сон", "lofi"),
    ("russian pop", "Русский поп", "pop"),
    ("chanson", "Шансон", "blues"),
    ("folk", "Фолк", "country"),
    ("world music", "Музыка мира", "reggae"),
    ("middle eastern music", "Ближний Восток", "soundtrack"),
    ("k-pop", "K-Pop", "anime"),
    ("j-pop", "J-Pop", "game"),
    ("bollywood", "Болливуд", "soundtrack"),
    ("anime openings", "Аниме-опенинги", "anime"),
    ("culture", "Культура", "classical"),
    ("latin", "Латино", "dance"),
    ("pop latino", "Латино-поп", "pop"),
    ("reggaeton", "Реггетон", "hiphop"),
    ("samba", "Самба", "jazz"),
    ("sertanejo", "Сертанежу", "country"),
    ("ska", "Ска", "rock"),
    ("roots reggae", "Рутс-регги", "reggae"),
    ("rocksteady", "Рокстеди", "blues"),
    ("old skool", "Олдскул", "eighties"),
    ("eclectic", "Эклектика", "lounge"),
    ("psychedelic", "Психоделика", "rock"),
    ("experimental", "Экспериментал", "electronic"),
    ("space music", "Космическая музыка", "ambient"),
    ("choral", "Хоровая музыка", "classical"),
    ("musical", "Мюзиклы", "soundtrack"),
    ("christian", "Христианская", "classical"),
    ("christmas", "Рождество", "chillout"),
    ("audiobooks", "Аудиокниги", "lofi"),
    ("comedy", "Юмор", "dance"),
    ("talk", "Разговорное", "news"),
];
mod mixes;

const MOODS: [(&str, &str, &str); 8] = [
    ("relax", "Отдых", "chillout"),
    ("dance", "Вечеринка", "dance"),
    ("meditation", "Медитация", "ambient"),
    ("electronic", "Тренировка", "electronic"),
    ("smooth jazz", "Романтика", "lounge"),
    ("sleep", "Перед сном", "lofi"),
    ("instrumental", "Для работы", "classical"),
    ("chillout", "Лёгкое утро", "reggae"),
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
fn search_box(ui: &mut Ui, area: Rect, value: &mut String, hint: &str, p: Palette) {
    let field = ui.put(
        area,
        TextEdit::singleline(value)
            .hint_text(RichText::new(hint).color(p.dim))
            .text_color(p.fg)
            .margin(Margin::symmetric(38, 7))
            .vertical_align(Align::Center)
            .desired_width(area.width())
            .char_limit(160),
    );
    icon(
        ui,
        area.left_center() + vec2(19., 0.),
        i::SEARCH,
        17.,
        p.dim,
    );
    if !value.is_empty()
        && ib(
            ui,
            area.right_center() - vec2(19., 0.),
            i::X,
            tr("Очистить"),
            p.dim,
            28.,
        )
    {
        value.clear();
        field.request_focus();
    }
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
    s.tags.iter().find_map(|tag| {
        let tag = match tag.trim() {
            "hip-hop" | "hiphop" => "hip hop",
            "lo-fi" | "lo fi" => "lofi",
            "chill-out" | "chill out" => "chillout",
            "drum & bass" | "drum'n'bass" | "dnb" => "drum and bass",
            "kpop" | "korean pop" => "k-pop",
            "jpop" | "japanese pop" => "j-pop",
            "old school" => "old skool",
            "latino" | "latin music" => "latin",
            "talk radio" => "talk",
            tag => tag,
        };
        GENRES
            .iter()
            .find_map(|&(id, name, _)| id.eq_ignore_ascii_case(tag).then_some(name))
    })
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
        let with_view = matches!(page, Page::Search(..) | Page::Queue);
        let action_width = if w < 760. && matches!(page, Page::Search(..)) {
            128.
        } else {
            175.
        };
        let row_width = self.view_width() + action_width + 30.;
        let compact = with_view && w - row_width < 275.;
        let available = if with_view {
            if compact {
                w
            } else {
                w - row_width
            }
        } else {
            w - reserve
        };
        let mut title_x = x;
        let mut edit_cover = false;
        if let Page::Folder(id) = &page {
            if let Some(folder) = self.lib.folders.iter().find(|f| f.id == *id) {
                let area = square(pos2(x + 27., y), 54.);
                let edit = target(ui, area, tr("Обложка папки"));
                if !self.art.cover(ui, &folder.cover, area, 12.) {
                    fill(ui, area, 12., p.tint);
                    icon(ui, area.center(), i::FOLDER, 26., p.accent);
                }
                title_x += 68.;
                if edit.hovered() {
                    border(ui, area, 12., p.accent);
                }
                if edit.clicked() {
                    self.folder_id = id.clone();
                    self.folder_name = folder.name.clone();
                    edit_cover = true;
                }
            }
        }
        let title_width = available - (title_x - x);
        let full_width = ui
            .painter()
            .layout_no_wrap(name.into(), font(32., true), p.fg)
            .size()
            .x;
        let size = (32. * (title_width - 4.) / full_width.max(1.))
            .clamp(23., 32.)
            .floor();
        text(ui, pos2(title_x, y), name, size, true, p.fg, title_width);
        if edit_cover {
            self.popup(Dialog::Folder);
        }
        if compact {
            y += 48.;
        }
        let tools = r(x + w - action_width, y - 17., action_width, 36.);
        if with_view {
            self.view_switch(ui, tools.left_center() - vec2(12., 0.), w);
        }
        y += 45.;
        match page {
            Page::Genres => {
                let input = r(x, y, w.min(450.), 38.);
                search_box(ui, input, &mut self.list_query, tr("Найти жанр"), p);
                let q = self.list_query.trim().to_lowercase();
                let selected: Vec<_> = GENRES
                    .iter()
                    .copied()
                    .filter(|(tag, label, _)| {
                        q.is_empty()
                            || tag.contains(&q)
                            || crate::i18n::native(label).to_lowercase().contains(&q)
                    })
                    .collect();
                y += 56.;
                if selected.is_empty() {
                    text(
                        ui,
                        pos2(x, y + 24.),
                        tr("В этом списке совпадений нет"),
                        16.,
                        false,
                        p.dim,
                        w,
                    );
                    return y + 60.;
                }
                let cols = ((w + 14.) / 184.).floor().clamp(3., 7.) as usize;
                self.tiles(ui, x, y, w, &selected, cols)
            }
            Page::Mixes => self.mixes(ui, x, y, w),
            Page::World => self.world(ui, x, y, w),
            Page::Settings => self.settings(ui, x, y, w),
            Page::Playing => self.expanded(ui, x, y, w),
            _ => {
                let mut pending = false;
                let mut by_listeners = false;
                let mut items = match &page {
                    Page::Search(filters, _) => {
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
                        if self.lib.settings.show_listeners && filters.needs_listeners() {
                            if self.loading && !self.more {
                                return y;
                            }
                            let result = self.audience.filter(filters, &self.matches);
                            pending = result.checked < self.matches.len();
                            by_listeners = !self.matches.is_empty();
                            let range = match (filters.listeners_min, filters.listeners_max) {
                                (0, 0) if filters.known_listeners => {
                                    tr("Только с данными").to_owned()
                                }
                                (0, 0) => String::new(),
                                (lo, 0) => format!("{lo}+"),
                                (lo, hi) => format!("{lo}–{hi}"),
                            };
                            let label = if filters.order == "listeners" {
                                tr("По числу слушателей")
                            } else {
                                tr("Слушатели сейчас")
                            };
                            let title = if range.is_empty() {
                                label.to_owned()
                            } else {
                                format!("{label}  ·  {range}")
                            };
                            let progress = msg(
                                "Проверено {} из {}",
                                &[&result.checked, &self.matches.len()],
                            );
                            fill(ui, r(x, y, w, 62.), 14., p.tint);
                            text(
                                ui,
                                pos2(x + 16., y + 20.),
                                &title,
                                15.,
                                true,
                                p.accent,
                                w - 270.,
                            );
                            text(
                                ui,
                                pos2(x + 16., y + 42.),
                                &progress,
                                13.,
                                false,
                                p.dim,
                                w - 270.,
                            );
                            if button(
                                ui,
                                r(x + w - 235., y + 13., 222., 36.),
                                i::X,
                                tr("Показывать все станции"),
                                p.card,
                                p.fg,
                            ) {
                                if let Page::Search(applied, _) = &mut self.page {
                                    applied.clear_listeners();
                                }
                                self.filter_draft.clear_listeners();
                                ui.ctx().request_repaint();
                            }
                            y += 72.;
                            result.stations
                        } else {
                            self.matches.clone()
                        }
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
                            &format!("{} · {}", tr("Переименовать"), tr("Обложка папки")),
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
                    let search_width = (w - self.view_width() - 16.).min(450.);
                    search_box(
                        ui,
                        r(x, y, search_width, 38.),
                        &mut self.list_query,
                        tr("Поиск в списке"),
                        p,
                    );
                    self.view_switch(ui, pos2(x + w, y + 19.), w);
                    y += 52.;
                    let q = self.list_query.to_lowercase();
                    if !q.is_empty() {
                        items.retain(|s| matches_term(s, &q));
                    }
                }
                if items.is_empty() && !self.loading && !pending {
                    let msg = if by_listeners {
                        tr("Нет станций с подходящим числом слушателей")
                    } else if !self.list_query.is_empty() {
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
                    y += 180.;
                }
                y = if self.lib.settings.station_grid {
                    let cols = crate::layout::columns(w, self.lib.settings.grid_columns);
                    self.station_grid(ui, x, y, w, &items, cols)
                } else {
                    self.rows(ui, x, y, w, &items, 1)
                };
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
            // Quick access remains reachable even with a long sidebar of folders.
            let shortcuts = r(hero.right() - 166., hero.top() + 20., 142., 42.);
            let heading_size = fluid_font(w, 642.0..=950.0, 48.0..=61.0);
            let heading = tr("Моя волна");
            if ui
                .painter()
                .layout_no_wrap(heading.into(), font(heading_size, true), WHITE)
                .size()
                .x
                + left
                + 10.
                < shortcuts.left()
            {
                fill(ui, shortcuts, 21., Color32::from_black_alpha(128));
                border(ui, shortcuts, 21., fade(WHITE, 0.22));
                for (idx, (glyph, tip, page)) in [
                    (i::HEART, tr("Избранное"), Page::Favorites),
                    (i::HISTORY, tr("История"), Page::History),
                    (i::LIST_MUSIC, tr("Очередь"), Page::Queue),
                ]
                .into_iter()
                .enumerate()
                {
                    let at = shortcuts.center() + vec2((idx as f32 - 1.) * 43., 0.);
                    if ib(ui, at, glyph, tip, WHITE, 36.) {
                        self.go(page);
                    }
                }
            }
            text(
                ui,
                pos2(left, y + height * 0.29),
                heading,
                heading_size,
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
        y = self.interests(ui, x, y, w);
        if !self.countries.is_empty() {
            y = self.section(ui, x, y, w, tr("Страны"), Page::World);
            y = self.country_cards(ui, x, y, w, "", true) + 14.;
        }
        if !self.picks.popular.is_empty() {
            y = self.section(ui, x, y, w, tr("Популярные станции"), popular());
            y = self.rows(ui, x, y, w, &self.picks.popular.clone(), 2) + 26.;
        }
        y = self.section(ui, x, y, w, tr("Под настроение"), Page::Mixes);
        y = self.tiles(ui, x, y, w, &MOODS[..4], 4);
        y = self.shelf(ui, x, y, w, tr("Вокруг света"), &self.picks.world.clone());
        y = self.feature(ui, x, y, w);
        y = self.decades(ui, x, y, w);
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
        let count = self.picks.spotlight.len();
        if count == 0 {
            return y;
        }
        let a = r(x, y, w, 208.);
        if ui.is_rect_visible(a) {
            let records = self.picks.spotlight.clone();
            let j = self.slide % count;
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
            if count == 1 {
                return y + 235.;
            }
            for k in 0..count {
                let c = end - vec2(75. + k as f32 * 14., 0.);
                ui.painter().circle_filled(
                    c,
                    3.8,
                    fade(WHITE, if count - 1 - k == j { 1. } else { 0.45 }),
                );
                if target(ui, square(c, 14.), "").clicked() {
                    self.slide = count - 1 - k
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
                self.slide = (j + count - 1) % count
            }
            if ib(ui, end, i::CHEVRON_RIGHT, tr("Следующая"), WHITE, 36.) {
                self.slide = (j + 1) % count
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
            let label = tr(title);
            let resp = target(ui, a, label);
            self.art.image(ui, &format!("genre_{img}.jpg"), a, 14.);
            let tone = hex(COLORS[tag
                .bytes()
                .fold(0usize, |v, b| v.wrapping_mul(31).wrapping_add(b as usize))
                % COLORS.len()]);
            gradient(ui, a, 14., [3, 4], |u, v| {
                let alpha = if resp.hovered() { 0.08 } else { 0.25 };
                fade(mix(tone, hex(0x090916), v), alpha * (1. - u) + 0.73 * v * v)
            });
            if resp.hovered() {
                border(ui, a, 14., fade(WHITE, 0.64));
            }
            let font_size = fluid_font(cw, 98.0..=154.0, 12.5..=18.0);
            let label_width = ui
                .painter()
                .layout_no_wrap(label.to_string(), font(font_size, true), WHITE)
                .size()
                .x;
            let fit = (font_size * (cw - 2. * pad) / label_width.max(1.)).clamp(12., font_size);
            text(
                ui,
                a.left_bottom() + vec2(pad, -23.),
                label,
                (fit * 2.).floor() / 2.,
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
    fn station_detail(&self, s: &Station, j: usize) -> String {
        let detail = info(s);
        if self.page != Page::History {
            return detail;
        }
        // Repeated visits to the same station each have their own timestamp.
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
        let Some(time) = entry.and_then(|e| chrono::DateTime::from_timestamp_millis(e.at)) else {
            return detail;
        };
        let local = time.with_timezone(&chrono::Local);
        let date = local.format("%d.%m.%Y  %H:%M");
        if detail.is_empty() {
            date.to_string()
        } else {
            format!("{date}   ·   {detail}")
        }
    }

    fn show_search_listeners(&self) -> bool {
        self.lib.settings.show_listeners
            && matches!(self.page, Page::Search(..))
            && (!self.loading || self.more)
    }

    fn station_playing(&self, s: &Station, j: usize) -> bool {
        self.player.active()
            && s.id == self.player.current.id
            && (self.page != Page::Queue || self.player.index() == j)
    }

    fn station_row_actions(
        &mut self,
        ui: &mut Ui,
        list: &[Station],
        j: usize,
        resp: Response,
        menu: Pos2,
        tool: f32,
    ) {
        let s = &list[j];
        self.heart(ui, s, menu - vec2(tool + 2., 0.), tool);
        if ib(ui, menu, i::ELLIPSIS, tr("Ещё"), self.p.dim, tool) || resp.secondary_clicked() {
            self.station_menu(s)
        }
        if resp.clicked() {
            if self.page == Page::Queue && !self.station_playing(s, j) {
                self.player.start(list, j, self.player.wave)
            } else {
                self.listen(list, j)
            }
        }
    }

    fn station_grid(
        &mut self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        w: f32,
        list: &[Station],
        cols: usize,
    ) -> f32 {
        const GAP: f32 = 14.;
        let p = self.p;
        let width = (w + GAP) / cols as f32 - GAP;
        let side = remap_clamp(width, 160.0..=360.0, 60.0..=88.0).round();
        let pad = remap_clamp(width, 160.0..=360.0, 12.0..=16.0);
        let height = pad + side + 62.;
        let title = fluid_font(width, 160.0..=310.0, 14.5..=17.0);
        let counts = self.show_search_listeners();
        let tools = (width - 2. * pad - side - 6.).min(if counts { 110. } else { 68. });

        for (j, s) in list.iter().enumerate() {
            let a = r(
                x + (j % cols) as f32 * (width + GAP),
                y + (j / cols) as f32 * (height + GAP),
                width,
                height,
            );
            if !ui.is_rect_visible(a) {
                continue;
            }

            // The sleeve and the whole caption support clicks and dragging.
            // Keep the action buttons and the counter outside both targets.
            let logo = Rect::from_min_size(a.min + Vec2::splat(pad), Vec2::splat(side));
            let split = if counts {
                logo.bottom() + 6.
            } else {
                logo.top() + 34.
            };
            let right = a.right() - pad;
            let art = Rect::from_min_max(a.min, pos2(right - tools - 3., split));
            let caption = Rect::from_min_max(pos2(a.left(), split), a.max);
            let resp = station_target(ui, art, s).union(station_target(ui, caption, s));
            let current = self.station_playing(s, j);
            let tone = hex(COLORS[s.name.bytes().map(usize::from).sum::<usize>() % COLORS.len()]);
            let bg = if current {
                p.tint
            } else if resp.hovered() {
                p.card
            } else {
                p.side
            };
            gradient(ui, a, 16., [3, 3], |u, v| {
                mix(bg, tone, 0.23 * (1. - u) * (1. - v))
            });
            if current || resp.hovered() {
                border(ui, a, 16., fade(p.accent, if current { 0.9 } else { 0.42 }));
            }

            // Echo the records on the home shelves where there is room.
            let peek = (art.right() - logo.right()).min(side * 0.62);
            if peek > 8. {
                let c = logo.center() + vec2(peek, 0.);
                ui.painter().circle_filled(c, side * 0.47, hex(0x10111b));
                for k in 0..5 {
                    ui.painter().circle_stroke(
                        c,
                        side * (0.24 + k as f32 * 0.05),
                        (0.8, hex(0x303141)),
                    );
                }
                ui.painter().circle_filled(c, side * 0.18, tone);
            }
            self.logo(ui, s, logo, 12.);
            if current || resp.hovered() {
                fill(ui, logo, 12., Color32::from_black_alpha(134));
                icon(
                    ui,
                    logo.center(),
                    if current { i::PAUSE } else { i::PLAY },
                    26.,
                    WHITE,
                );
            }
            let name = logo.left_bottom() + vec2(0., 20.);
            text(
                ui,
                name,
                &s.name,
                title,
                true,
                if current { p.accent } else { p.fg },
                width - pad * 2.,
            );
            text(
                ui,
                name + vec2(0., 23.),
                &self.station_detail(s, j),
                12.,
                false,
                p.dim,
                width - pad * 2.,
            );

            let badge = r(right - tools, logo.bottom() - 22., tools, 22.);
            if counts && ui.is_rect_visible(badge) {
                let reading = self.audience.reading(s, false);
                let mut size = 13.;
                let mut width = player_badge_width(ui, reading, size);
                while width > tools && size > 8. {
                    size -= 1.;
                    width = player_badge_width(ui, reading, size);
                }
                let left = badge.right_center() - vec2(width, 0.);
                listener_badge(ui, ListenerBadge::Player { left, size }, reading, p);
            }
            let menu = pos2(right - 14., logo.top() + 14.);
            self.station_row_actions(ui, list, j, resp, menu, 32.);
        }
        y + list.len().div_ceil(cols) as f32 * (height + GAP)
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
            let current = self.station_playing(s, j);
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
            let detail = self.station_detail(s, j);
            let reserve = if self.show_search_listeners() {
                let reading = self.audience.reading(s, false);
                listener_badge(
                    ui,
                    ListenerBadge::Right(a.right_center() - vec2(actions + 10., 0.)),
                    reading,
                    p,
                )
            } else {
                0.
            };
            text(
                ui,
                c + vec2(start, -12.),
                &s.name,
                fluid_font(width, 200.0..=295.0, 13.0..=15.0),
                true,
                if current { p.accent } else { p.fg },
                width - start - actions - reserve - 2.,
            );
            text(
                ui,
                c + vec2(start, 11.),
                &detail,
                12.,
                false,
                p.dim,
                width - start - actions - reserve - 2.,
            );
            let menu = a.right_center() - vec2(tool / 2., 0.);
            self.station_row_actions(ui, list, j, resp, menu, tool);
        }
        y + list.len().div_ceil(cols) as f32 * 69.
    }
    fn world(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let p = self.p;
        search_box(
            ui,
            r(x, y, w.min(450.), 38.),
            &mut self.country_query,
            tr("Найти страну"),
            p,
        );
        y += 56.;
        let q = self.country_query.trim().to_lowercase();
        self.country_cards(ui, x, y, w, &q, false)
    }
    fn country_cards(
        &mut self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        w: f32,
        q: &str,
        preview: bool,
    ) -> f32 {
        let p = self.p;
        let n = ((w + 14.) / 212.).floor().clamp(2., 6.) as usize;
        let (cw, gap) = cells(w, n, 14.);
        let badge = remap_clamp(cw, 170.0..=260.0, 38.0..=51.0);
        let pad = remap_clamp(cw, 150.0..=240.0, 7.0..=14.0);
        let label = badge + pad * 2.;
        let mut j = 0;
        let limit = if preview {
            n.min(self.countries.len())
        } else {
            self.countries.len()
        };
        for idx in 0..limit {
            let (code, count) = self.countries[idx].clone();
            let name = catalog::country(&code);
            if !name.to_lowercase().contains(q)
                && !code.to_lowercase().contains(q)
                && !crate::i18n::matches_arabic_region(&code, q)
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
            let font_size = fluid_font(cw, 150.0..=240.0, 12.5..=15.0);
            let flag = Rect::from_center_size(c, vec2(badge, badge * 0.8));
            if !self.art.flag(ui, &code, flag) {
                fill(ui, flag, 8., mix(p.side, hex(COLORS[j % 8]), 0.34));
                center(ui, c, &code, font_size, true, p.fg);
            }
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
        let reserve = if self.lib.settings.show_listeners {
            let reading = self.audience.reading(&s, true);
            listener_badge(
                ui,
                ListenerBadge::OnArt(pos2(x + w * 0.93, y + h * 0.615)),
                reading,
                p,
            )
        } else {
            0.
        };
        text(
            ui,
            pos2(tx, y + h * 0.615),
            &s.name,
            size,
            true,
            WHITE,
            w * 0.86 - reserve,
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
