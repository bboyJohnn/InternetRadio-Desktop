use crate::{
    app::{Dialog, Page, Radio},
    catalog::Filters,
    feed::GENRES,
    icons as i,
    paint::*,
};
use eframe::egui::*;
use std::time::{Duration, Instant};
const ACCENTS: [(&str, u16); 6] = [
    ("#b29aff", 296),
    ("#83c2ff", 248),
    ("#64ddc1", 169),
    ("#ff9fb7", 357),
    ("#ffc077", 65),
    ("#cedb78", 123),
];
const SCENES: [(&str, &str, usize); 4] = [
    ("wave", "Неон", 0),
    ("north", "Сияние", 2),
    ("city", "Токио", 3),
    ("ether", "Закат", 4),
];
const PRESETS: [(&str, [f32; 6]); 6] = [
    ("Ровный", [0.; 6]),
    ("Бас", [5., 3., 1., 0., 0., 0.]),
    ("Речь", [-5., -3., 0., 3., 4., 0.]),
    ("Рок", [4., 2., -2., -1., 2., 4.]),
    ("Джаз", [2., 1., -1., 2., 1., 3.]),
    ("Электроника", [4., 2., 0., -1., 1., 3.]),
];
fn choose(ui: &mut Ui, name: &str, val: &mut String, choices: &[(&str, &str)]) {
    ui.horizontal(|ui| {
        ui.add_sized([144., 32.], Label::new(name).halign(Align::LEFT));
        ComboBox::from_id_salt(name)
            .width(ui.available_width() - 2.)
            .selected_text(
                choices
                    .iter()
                    .find(|e| e.0 == val)
                    .map_or(val.as_str(), |v| v.1),
            )
            .show_ui(ui, |ui| {
                for &(id, label) in choices {
                    ui.selectable_value(val, id.to_owned(), label);
                }
            });
    });
}
fn accept(ui: &mut Ui, p: Palette, t: &str) -> bool {
    ui.add_space(6.);
    ui.add_sized(
        [ui.available_width(), 40.],
        Button::new(RichText::new(t).size(15.).strong().color(p.ink))
            .fill(p.accent)
            .corner_radius(18),
    )
    .clicked()
}
impl Radio {
    pub fn dialogs(&mut self, ctx: &Context) {
        let Some(d) = self.dialog.clone() else { return };
        let p = self.p;
        let mut cancel = false;
        let (heading, w) = match &d {
            Dialog::FillFolder => ("Станции в папке", 450.),
            Dialog::Style => ("Оформление", 550.),
            Dialog::Tune => ("Настроить волну", 460.),
            Dialog::Filters => ("Поиск по параметрам", 480.),
            Dialog::Eq => ("Эквалайзер", 540.),
            Dialog::Timer => ("Таймер сна", 440.),
            Dialog::Keys => ("Сочетания клавиш", 440.),
            Dialog::Station => (
                if self.draft.id.is_empty() {
                    "Добавить станцию"
                } else {
                    "Изменить станцию"
                },
                450.,
            ),
            Dialog::Folder => (
                if self.folder_id.is_empty() {
                    "Создать папку"
                } else {
                    "Переименовать папку"
                },
                450.,
            ),
            Dialog::Actions => ("Радиостанция", 450.),
            Dialog::ClearHistory => ("Очистить историю?", 450.),
            Dialog::DeleteFolder => ("Удалить папку?", 450.),
            Dialog::DeleteStation => ("Удалить станцию?", 450.),
        };
        let id = Id::new(format!("dialog-{d:?}"));
        let mut modal = Modal::new(id);
        modal.area = Modal::default_area(id)
            .default_size(vec2(w + 48., ctx.screen_rect().height() - 28.))
            .fade_in(false);
        let response = modal
            .backdrop_color(Color32::from_black_alpha(148))
            .frame(
                Frame::window(&ctx.style())
                    .fill(p.side)
                    .stroke((1., p.line))
                    .inner_margin(24)
                    .corner_radius(21),
            )
            .show(ctx, |ui| {
                ui.set_width(w);
                ui.set_max_height(ctx.screen_rect().height() - 88.);
                let (title, _) = ui.allocate_exact_size(vec2(w, 34.), Sense::hover());
                text(ui, title.left_center(), heading, 23., true, p.fg, w - 40.);
                if ib(
                    ui,
                    title.right_center() - vec2(15., 0.),
                    i::X,
                    "Закрыть",
                    p.dim,
                    30.,
                ) {
                    cancel = true
                }
                ui.add_space(5.);

                ScrollArea::vertical()
                    .max_height((ctx.screen_rect().height() - 138.).max(200.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        ui.set_min_width(w - 12.);
                        match d {
                            Dialog::FillFolder => self.fill_folder(ui),
                            Dialog::Style => self.style_panel(ui),
                            Dialog::Tune => self.tune(ui),
                            Dialog::Eq => self.equalizer(ui),
                            Dialog::Filters => self.filter_ui(ui),
                            Dialog::Timer => self.timer(ui),
                            Dialog::Keys => {
                                for (label, k) in [
                                    ("Пауза или эфир", "Пробел"),
                                    ("Найти станцию", "Ctrl K"),
                                    ("Переключать станции", "Ctrl ← / →"),
                                    ("Громкость", "↑ / ↓"),
                                    ("Выключить звук", "M"),
                                    ("В избранное", "Ctrl D"),
                                    ("Мини-плеер", "Ctrl M"),
                                    ("Назад и вперёд", "Alt ← / →"),
                                ] {
                                    ui.horizontal(|ui| {
                                        ui.label(label);
                                        ui.with_layout(
                                            Layout::right_to_left(Align::Center),
                                            |ui| ui.colored_label(p.accent, k),
                                        );
                                    });
                                    ui.separator();
                                }
                            }
                            _ => self.manage(ui, d.clone()),
                        }
                        if !self.form_error.is_empty() {
                            ui.colored_label(hex(0xe7717e), &self.form_error);
                        }
                        ui.add_space(5.);
                    });
            });
        if cancel || response.should_close() {
            if matches!(d, Dialog::Style | Dialog::Tune) {
                self.lib.settings = self.before.clone();
                self.changed()
            }
            self.dialog = None;
        }
    }
    fn style_panel(&mut self, ui: &mut Ui) {
        let p = self.p;
        let s = &mut self.lib.settings;
        let before = s.clone();
        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 104.), Sense::hover());
        let w = (a.width() - 36.) / 4.;
        for (j, (path, title, index)) in SCENES.into_iter().enumerate() {
            let area = r(a.left() + j as f32 * (w + 12.), a.top() + 3., w, 76.);
            self.art.image(ui, &format!("{path}.png"), area, 11.);
            let active = s.scene == path;
            if active {
                border(ui, area.expand(2.), 12., p.accent)
            }
            center(
                ui,
                area.center_bottom() + vec2(0., 15.),
                title,
                14.,
                active,
                if active { p.accent } else { p.dim },
            );
            if ui
                .interact(area, ui.id().with(("scene", j)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                s.scene = path.into();
                s.accent = ACCENTS[index].0.into();
                s.wave_hue = ACCENTS[index].1;
                s.wave_saturation = 100;
            }
        }
        ui.add_space(5.);
        choose(
            ui,
            "Тема",
            &mut s.theme,
            &[
                ("dark", "Тёмная"),
                ("light", "Светлая"),
                ("system", "Как в Windows"),
            ],
        );
        ui.horizontal(|ui| {
            ui.add_sized([144., 38.], Label::new("Цвет волны").halign(Align::LEFT));
            for (color, h) in ACCENTS {
                let (a, resp) = ui.allocate_exact_size(Vec2::splat(35.), Sense::click());
                let col = hex(u32::from_str_radix(&color[1..], 16).unwrap());
                fill(ui, a.shrink(2.), 18., col);
                if s.accent == color {
                    icon(ui, a.center(), i::CHECK, 19., hex(0x161426))
                }
                if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                    s.wave_hue = h;
                    s.accent = color.into();
                    s.wave_saturation = 100;
                }
            }
        });
        ui.spacing_mut().slider_width = ui.available_width() - 240.;
        for (v, start, end, label, unit) in [
            (&mut s.wave_hue, 0, 360, "Оттенок", "°"),
            (&mut s.wave_saturation, 50, 160, "Насыщенность", " %"),
        ] {
            ui.horizontal(|ui| {
                ui.add_sized([144., 32.], Label::new(label).halign(Align::LEFT));
                if ui.add(Slider::new(v, start..=end).suffix(unit)).changed() {
                    s.accent.clear()
                }
            });
        }
        let (a, _) = ui.allocate_exact_size(vec2(ui.available_width(), 36.), Sense::hover());
        banner(ui, a, s, Palette { bg: p.side, ..p }, self.t, 0.);
        ui.checkbox(&mut s.wave_motion, "Анимация верхней волны");
        if *s != before {
            self.boost = 1.
        }
        ui.add_space(4.);
        ui.horizontal(|ui| {
            if ui.button("Сбросить").clicked() {
                let current = self.lib.settings.clone();
                self.lib.settings = crate::model::Settings {
                    theme: "dark".into(),
                    scene: "wave".into(),
                    accent: "#b29aff".into(),
                    wave_hue: 258,
                    wave_saturation: 100,
                    wave_motion: true,
                    ..current
                };
            }
            if ui
                .add_sized(
                    [ui.available_width(), 37.],
                    Button::new(RichText::new("Готово").strong().color(p.ink))
                        .fill(p.accent)
                        .corner_radius(17),
                )
                .clicked()
            {
                self.changed();
                self.dialog = None;
            }
        });
    }
    fn tune(&mut self, ui: &mut Ui) {
        let p = self.p;
        ui.colored_label(
            p.dim,
            "Волна учитывает ваше избранное и историю прослушивания на этом компьютере.",
        );
        ui.add_space(5.);
        let s = &mut self.lib.settings;
        choose(
            ui,
            "Настроение",
            &mut s.wave_mood,
            &[
                ("any", "Любое настроение"),
                ("calm", "Отдых"),
                ("energy", "Энергия"),
                ("focus", "Для работы"),
                ("hits", "Хиты"),
            ],
        );
        let genres: Vec<_> = std::iter::once(("", "Все жанры"))
            .chain(GENRES.iter().map(|g| (g.0, g.1)))
            .collect();
        choose(ui, "Жанр", &mut s.wave_genre, &genres);
        let mut interval = s.wave_interval.to_string();
        choose(
            ui,
            "Смена станций",
            &mut interval,
            &[
                ("0", "Вручную"),
                ("5", "Каждые 5 минут"),
                ("15", "Каждые 15 минут"),
                ("30", "Каждые 30 минут"),
                ("60", "Каждый час"),
            ],
        );
        s.wave_interval = interval.parse().unwrap_or_default();
        if accept(ui, p, "Включить волну") {
            self.changed();
            self.wave(true);
            self.dialog = None;
        }
    }
    fn filter_ui(&mut self, ui: &mut Ui) {
        let f = &mut self.filter_draft;
        for (label, val, hint) in [
            ("Станция", &mut f.name, "Название"),
            ("Жанр", &mut f.tag, "rock, jazz, pop"),
            ("Код страны", &mut f.countrycode, "RU, US, DE"),
            ("Язык", &mut f.language, "russian, english"),
        ] {
            ui.horizontal(|ui| {
                ui.add_sized([144., 33.], Label::new(label).halign(Align::LEFT));
                ui.add_sized(
                    [ui.available_width(), 33.],
                    TextEdit::singleline(val).hint_text(hint).char_limit(160),
                );
            });
        }
        choose(
            ui,
            "Кодек",
            &mut f.codec,
            &[
                ("", "Любой"),
                ("MP3", "MP3"),
                ("AAC", "AAC"),
                ("AAC+", "AAC+"),
                ("OGG", "OGG"),
                ("FLAC", "FLAC"),
                ("OPUS", "Opus"),
            ],
        );
        ui.horizontal(|ui| {
            ui.add_sized(
                [144., 32.],
                Label::new("Битрейт, кбит/с").halign(Align::LEFT),
            );
            ui.label("от");
            ui.add(DragValue::new(&mut f.bitrate_min).range(0..=10000));
            ui.label("до");
            ui.add(DragValue::new(&mut f.bitrate_max).range(0..=10000));
            ui.weak("0 — любой");
        });
        choose(
            ui,
            "Сортировка",
            &mut f.order,
            &[
                ("", "По популярности"),
                ("votes", "По оценке"),
                ("name", "По названию"),
                ("bitrate", "По битрейту"),
                ("clicktrend", "В тренде"),
                ("random", "Вперемешку"),
            ],
        );
        if ui.button("Сбросить фильтры").clicked() {
            *f = Filters::default()
        }
        if accept(ui, self.p, "Искать") {
            f.countrycode = f.countrycode.trim().to_ascii_uppercase();
            f.name = f.name.trim().to_string();
            f.tag = f.tag.trim().to_string();
            f.language = f.language.trim().to_string();
            if !f.countrycode.is_empty()
                && (f.countrycode.len() != 2
                    || !f.countrycode.bytes().all(|c| c.is_ascii_alphabetic()))
            {
                self.form_error = "Укажите двухбуквенный код страны".into();
                return;
            }
            if f.bitrate_max > 0 && f.bitrate_min > f.bitrate_max {
                self.form_error = "Проверьте диапазон битрейта".into();
                return;
            }
            let filters = f.clone();
            self.go(Page::Search(filters, "Результаты поиска".into()))
        }
    }
    fn equalizer(&mut self, ui: &mut Ui) {
        let p = self.p;
        let eq = &mut self.lib.settings.eq;
        let before = *eq;
        ui.horizontal_wrapped(|ui| {
            for (name, values) in PRESETS {
                if ui.selectable_label(*eq == values, name).clicked() {
                    *eq = values
                }
            }
        });
        ui.add_space(10.);
        let w = (ui.available_width() - 50.) / 6.;
        ui.horizontal(|ui| {
            for (j, freq) in ["60 Гц", "170 Гц", "400 Гц", "1 кГц", "3,5 кГц", "10 кГц"]
                .iter()
                .enumerate()
            {
                ui.allocate_ui_with_layout(vec2(w, 218.), Layout::top_down(Align::Center), |ui| {
                    ui.colored_label(p.accent, format!("{:+.0} дБ", eq[j]));
                    ui.spacing_mut().slider_width = 155.;
                    let (track, resp) =
                        ui.allocate_exact_size(vec2(w - 5., 155.), Sense::click_and_drag());
                    if let Some(pos) = resp.interact_pointer_pos() {
                        eq[j] = (9. - 18. * (pos.y - track.top()) / track.height())
                            .round()
                            .clamp(-9., 9.);
                    }
                    let x = track.center().x;
                    let y = track.center().y - eq[j] * track.height() / 18.;
                    fill(ui, r(x - 3., track.top(), 6., track.height()), 3., p.line);
                    fill(ui, r(x - 3., y, 6., track.bottom() - y), 3., p.accent);
                    ui.painter().circle_filled(
                        pos2(x, y),
                        if resp.hovered() { 10. } else { 8. },
                        p.accent,
                    );
                    if resp.double_clicked() {
                        eq[j] = 0.
                    }
                    ui.label(*freq);
                });
            }
        });
        if before != *eq {
            self.player.audio.equalizer(*eq);
            self.changed()
        }
        if accept(ui, p, "Готово") {
            self.dialog = None
        }
    }
    fn timer(&mut self, ui: &mut Ui) {
        let p = self.p;
        if let Some(t) = self.player.deadline {
            let s = t.saturating_duration_since(Instant::now()).as_secs();
            ui.colored_label(
                p.accent,
                format!("До остановки эфира   {}:{:02}", s / 60, s % 60),
            );
        } else {
            ui.colored_label(p.dim, "Через сколько минут остановить эфир?");
        }
        ui.horizontal(|ui| {
            for minutes in [5, 15, 30, 45, 60, 90, 120] {
                if ui
                    .add_sized(
                        [54., 40.],
                        Button::new(minutes.to_string()).corner_radius(18),
                    )
                    .clicked()
                {
                    self.player.deadline = Some(Instant::now() + Duration::from_secs(minutes * 60));
                    self.dialog = None;
                    self.say(format!("Таймер сна включён на {minutes} мин"))
                }
            }
        });
        if self.player.deadline.is_some() && accept(ui, p, "Выключить таймер") {
            self.player.deadline = None;
            self.dialog = None
        }
    }
    pub fn settings(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let p = self.p;
        let mut panel = ui.new_child(UiBuilder::new().id_salt("settings").max_rect(r(
            x,
            y,
            w.min(860.),
            900.,
        )));
        let ui = &mut panel;
        let old = self.lib.settings.clone();
        if !self.notice.is_empty() {
            ui.colored_label(
                hex(0xf19a69),
                format!("{} Изменения в этом сеансе не сохраняются.", self.notice),
            );
        }
        {
            let items = [
                ("Цвета, фон и верхняя волна", "Оформление", Dialog::Style),
                ("Настроение и смена станций", "Моя волна", Dialog::Tune),
                ("Шесть полос и пресеты", "Эквалайзер", Dialog::Eq),
                ("Управление с клавиатуры", "Сочетания", Dialog::Keys),
            ];
            ui.heading("Интерфейс и звук");
            for (label, b, d) in items {
                let (a, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
                text(
                    ui,
                    a.left_center(),
                    label,
                    15.,
                    false,
                    p.fg,
                    a.width() - 180.,
                );
                if button(
                    ui,
                    r(a.right() - 166., a.top() + 4., 166., 37.),
                    "",
                    b,
                    p.card,
                    p.accent,
                ) {
                    self.popup(d)
                }
            }
        }
        ui.add_space(6.);
        ui.separator();
        ui.add_space(6.);
        ui.heading("Воспроизведение");
        let s = &mut self.lib.settings;
        ui.checkbox(&mut s.autoplay, "Включать последнюю станцию при запуске");
        ui.checkbox(&mut s.reconnect, "Восстанавливать соединение при обрыве");
        ui.checkbox(&mut s.animate, "Показывать спектр звука в плеере");
        ui.checkbox(
            &mut s.close_to_tray,
            "При закрытии оставлять радио в системном трее",
        );
        ui.add_space(5.);
        ui.separator();
        ui.add_space(6.);
        ui.heading("Медиатека");
        ui.colored_label(
            p.dim,
            "Импорт из M3U, M3U8, PLS и JSON. Папки сохраняются в JSON.",
        );
        ui.horizontal_wrapped(|ui| {
            for (name, action) in [
                ("Импортировать", None),
                ("Экспорт M3U", Some(false)),
                ("Экспорт JSON", Some(true)),
            ] {
                if ui.button(name).clicked() {
                    self.file_dialog(action)
                }
            }
        });
        ui.add_space(12.);
        ui.colored_label(
            p.dim,
            format!(
                "Internet Radio   ·   {}   ·   Rust   ·   Каталог Radio Browser",
                env!("CARGO_PKG_VERSION")
            ),
        );
        if old != self.lib.settings {
            self.changed()
        }
        ui.min_rect().bottom()
    }
}
