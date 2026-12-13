use crate::i18n::{msg, tr};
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
fn language_name(ui: &Ui, language: &crate::i18n::Language) -> String {
    // When the current font doesn't have a different script, the selector
    // remains legible until we switch to the chosen language's Windows font.
    if language.code == "ar" {
        crate::i18n::arabic(language.native)
    } else if ui.fonts(|f| f.has_glyphs(&font(15., false), language.native)) {
        language.native.to_owned()
    } else {
        language.english.to_owned()
    }
}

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
            Dialog::FillFolder => (tr("Станции в папке"), 450.),
            Dialog::Style => (tr("Оформление"), 550.),
            Dialog::Tune => (tr("Настроить волну"), 460.),
            Dialog::Filters => (tr("Поиск по параметрам"), 480.),
            Dialog::Eq => (tr("Эквалайзер"), 540.),
            Dialog::Timer => (tr("Таймер сна"), 440.),
            Dialog::Keys => (tr("Сочетания клавиш"), 440.),
            Dialog::Station => (
                if self.draft.id.is_empty() {
                    tr("Добавить станцию")
                } else {
                    tr("Изменить станцию")
                },
                450.,
            ),
            Dialog::Folder => (
                if self.folder_id.is_empty() {
                    tr("Создать папку")
                } else {
                    tr("Переименовать папку")
                },
                450.,
            ),
            Dialog::Actions => (tr("Радиостанция"), 536.),
            Dialog::ClearHistory => (tr("Очистить историю?"), 450.),
            Dialog::DeleteFolder => (tr("Удалить папку?"), 450.),
            Dialog::DeleteStation => (tr("Удалить станцию?"), 450.),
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
                    .stroke((1., mix(p.line, p.accent, 0.26)))
                    .inner_margin(24)
                    .corner_radius(21),
            )
            .show(ctx, |ui| {
                ui.set_width(w);
                ui.set_max_height(ctx.screen_rect().height() - 88.);
                let (title, _) = ui.allocate_exact_size(vec2(w, 34.), Sense::hover());
                let symbol = match d {
                    Dialog::Folder if self.folder_id.is_empty() => i::FOLDER_PLUS,
                    Dialog::Folder | Dialog::FillFolder => i::FOLDER,
                    Dialog::Actions | Dialog::Station => i::RADIO,
                    _ => "",
                };
                let inset = if symbol.is_empty() {
                    0.
                } else {
                    let center = title.left_center() + vec2(18., 0.);
                    fill(ui, square(center, 36.), 11., p.tint);
                    icon(ui, center, symbol, 20., p.accent);
                    48.
                };
                text(
                    ui,
                    title.left_center() + vec2(inset, 0.),
                    heading,
                    23.,
                    true,
                    p.fg,
                    w - inset - 40.,
                );
                if ib(
                    ui,
                    title.right_center() - vec2(15., 0.),
                    i::X,
                    tr("Закрыть"),
                    p.dim,
                    30.,
                ) {
                    cancel = true
                }
                ui.add_space(5.);

                ui.spacing_mut().scroll.floating_width = 5.;
                ui.spacing_mut().scroll.dormant_handle_opacity = 0.65;
                ScrollArea::vertical()
                    .max_height((ctx.screen_rect().height() - 138.).max(200.))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        let gutter = if matches!(
                            d,
                            Dialog::Folder
                                | Dialog::ClearHistory
                                | Dialog::DeleteFolder
                                | Dialog::DeleteStation
                        ) {
                            0.
                        } else {
                            10.
                        };
                        ui.set_width(w - gutter);
                        if matches!(d, Dialog::Actions | Dialog::Folder) {
                            ui.spacing_mut().item_spacing.y = 9.;
                        }
                        match d {
                            Dialog::FillFolder => self.fill_folder(ui),
                            Dialog::Style => self.style_panel(ui),
                            Dialog::Tune => self.tune(ui),
                            Dialog::Eq => self.equalizer(ui),
                            Dialog::Filters => self.filter_ui(ui),
                            Dialog::Timer => self.timer(ui),
                            Dialog::Keys => {
                                for (label, k) in [
                                    (tr("Пауза или эфир"), tr("Пробел")),
                                    (tr("Найти станцию"), "Ctrl K"),
                                    (tr("Переключать станции"), "Ctrl ← / →"),
                                    (tr("Громкость"), "↑ / ↓"),
                                    (tr("Выключить звук"), "M"),
                                    (tr("В избранное"), "Ctrl D"),
                                    (tr("Мини-плеер"), "Ctrl M"),
                                    (tr("Назад и вперёд"), "Alt ← / →"),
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
                            ui.colored_label(
                                if p.dark { hex(0xff9ca7) } else { hex(0xaa2040) },
                                &self.form_error,
                            );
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
                tr(title),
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
            tr("Тема"),
            &mut s.theme,
            &[
                ("dark", tr("Тёмная")),
                ("light", tr("Светлая")),
                ("system", tr("Как в Windows")),
            ],
        );
        ui.horizontal(|ui| {
            ui.add_sized(
                [144., 38.],
                Label::new(tr("Цвет волны")).halign(Align::LEFT),
            );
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
            (&mut s.wave_hue, 0, 360, tr("Оттенок"), "°"),
            (&mut s.wave_saturation, 50, 160, tr("Насыщенность"), " %"),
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
        ui.checkbox(&mut s.wave_motion, tr("Анимация верхней волны"));
        if *s != before {
            self.boost = 1.
        }
        ui.add_space(4.);
        ui.horizontal(|ui| {
            if ui.button(tr("Сбросить")).clicked() {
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
                    Button::new(RichText::new(tr("Готово")).strong().color(p.ink))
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
            tr("Волна учитывает ваше избранное и историю прослушивания на этом компьютере."),
        );
        ui.add_space(5.);
        let s = &mut self.lib.settings;
        choose(
            ui,
            tr("Настроение"),
            &mut s.wave_mood,
            &[
                ("any", tr("Любое настроение")),
                ("calm", tr("Отдых")),
                ("energy", tr("Энергия")),
                ("focus", tr("Для работы")),
                ("hits", tr("Хиты")),
            ],
        );
        let genres: Vec<_> = std::iter::once(("", tr("Все жанры")))
            .chain(GENRES.iter().map(|g| (g.0, tr(g.1))))
            .collect();
        choose(ui, tr("Жанр"), &mut s.wave_genre, &genres);
        let mut interval = s.wave_interval.to_string();
        choose(
            ui,
            tr("Смена станций"),
            &mut interval,
            &[
                ("0", tr("Вручную")),
                ("5", tr("Каждые 5 минут")),
                ("15", tr("Каждые 15 минут")),
                ("30", tr("Каждые 30 минут")),
                ("60", tr("Каждый час")),
            ],
        );
        s.wave_interval = interval.parse().unwrap_or_default();
        if accept(ui, p, tr("Включить волну")) {
            self.changed();
            self.wave(true);
            self.dialog = None;
        }
    }
    fn filter_ui(&mut self, ui: &mut Ui) {
        let f = &mut self.filter_draft;
        for (label, val, hint) in [
            (tr("Станция"), &mut f.name, tr("Название")),
            (tr("Жанр"), &mut f.tag, "rock, jazz, pop"),
            (tr("Код страны"), &mut f.countrycode, "RU, US, DE"),
            (tr("Язык"), &mut f.language, "russian, english"),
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
            tr("Кодек"),
            &mut f.codec,
            &[
                ("", tr("Любой")),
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
                Label::new(tr("Битрейт, кбит/с")).halign(Align::LEFT),
            );
            ui.label(tr("от"));
            ui.add(DragValue::new(&mut f.bitrate_min).range(0..=10000));
            ui.label(tr("до"));
            ui.add(DragValue::new(&mut f.bitrate_max).range(0..=10000));
            ui.weak(tr("0 — любой"));
        });
        choose(
            ui,
            tr("Сортировка"),
            &mut f.order,
            &[
                ("", tr("По популярности")),
                ("votes", tr("По оценке")),
                ("name", tr("По названию")),
                ("bitrate", tr("По битрейту")),
                ("clicktrend", tr("В тренде")),
                ("random", tr("Вперемешку")),
            ],
        );
        if ui.button(tr("Сбросить фильтры")).clicked() {
            *f = Filters::default()
        }
        if accept(ui, self.p, tr("Искать")) {
            f.countrycode = f.countrycode.trim().to_ascii_uppercase();
            f.name = f.name.trim().to_string();
            f.tag = f.tag.trim().to_string();
            f.language = f.language.trim().to_string();
            if !f.countrycode.is_empty()
                && (f.countrycode.len() != 2
                    || !f.countrycode.bytes().all(|c| c.is_ascii_alphabetic()))
            {
                self.form_error = tr("Укажите двухбуквенный код страны").into();
                return;
            }
            if f.bitrate_max > 0 && f.bitrate_min > f.bitrate_max {
                self.form_error = tr("Проверьте диапазон битрейта").into();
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
                if ui.selectable_label(*eq == values, tr(name)).clicked() {
                    *eq = values
                }
            }
        });
        ui.add_space(10.);
        let w = (ui.available_width() - 50.) / 6.;
        ui.horizontal(|ui| {
            for (j, freq) in [
                tr("60 Гц"),
                tr("170 Гц"),
                tr("400 Гц"),
                tr("1 кГц"),
                tr("3,5 кГц"),
                tr("10 кГц"),
            ]
            .iter()
            .enumerate()
            {
                ui.allocate_ui_with_layout(vec2(w, 218.), Layout::top_down(Align::Center), |ui| {
                    ui.colored_label(p.accent, msg("{} дБ", &[&format_args!("{:+.0}", eq[j])]));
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
        if accept(ui, p, tr("Готово")) {
            self.dialog = None
        }
    }
    fn timer(&mut self, ui: &mut Ui) {
        let p = self.p;
        if let Some(t) = self.player.deadline {
            let s = t.saturating_duration_since(Instant::now()).as_secs();
            ui.colored_label(
                p.accent,
                msg(
                    "До остановки эфира   {}:{}",
                    &[&(s / 60), &format_args!("{:02}", s % 60)],
                ),
            );
        } else {
            ui.colored_label(p.dim, tr("Через сколько минут остановить эфир?"));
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
                    self.say(msg("Таймер сна включён на {} мин", &[&minutes]))
                }
            }
        });
        if self.player.deadline.is_some() && accept(ui, p, tr("Выключить таймер")) {
            self.player.deadline = None;
            self.dialog = None
        }
    }
    pub fn settings(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let p = self.p;
        let mut panel = ui.new_child(UiBuilder::new().id_salt("settings").max_rect(r(
            x,
            y,
            w.min(920.),
            1040.,
        )));
        let ui = &mut panel;
        let old = self.lib.settings.clone();
        let group = Frame::new()
            .fill(p.side)
            .stroke((1., p.line))
            .inner_margin(Margin::symmetric(18, 12))
            .corner_radius(17);
        let heading = |ui: &mut Ui, label: &str| {
            ui.add_space(9.);
            ui.label(RichText::new(label).font(font(18., true)).color(p.fg));
        };
        if !self.notice.is_empty() {
            ui.colored_label(
                if p.dark { hex(0xffbb83) } else { hex(0x9e4420) },
                msg(
                    "{} Изменения в этом сеансе не сохраняются.",
                    &[&self.notice],
                ),
            );
        }
        group
            .fill(mix(p.side, p.accent, 0.07))
            .stroke((1., mix(p.line, p.accent, 0.35)))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().interact_size.y = 40.;
                ui.horizontal(|ui| {
                    let (badge, _) = ui.allocate_exact_size(Vec2::splat(40.), Sense::hover());
                    fill(ui, badge, 13., p.tint);
                    icon(ui, badge.center(), i::EARTH, 22., p.accent);
                    ui.add_space(4.);
                    ui.label(
                        RichText::new(tr("Язык интерфейса"))
                            .font(font(17., true))
                            .color(p.fg),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let selected = language_name(ui, crate::i18n::current());
                        ui.visuals_mut().widgets.inactive.weak_bg_fill = p.bg;
                        ComboBox::from_id_salt("ui-language")
                            .width(246.)
                            .height(336.)
                            .selected_text(RichText::new(selected).size(16.).color(p.fg))
                            .show_ui(ui, |ui| {
                                ui.spacing_mut().interact_size.y = 32.;
                                ui.spacing_mut().item_spacing.y = 2.;
                                for language in &crate::i18n::LANGUAGES {
                                    let code = language.code;
                                    let name = language_name(ui, language);
                                    if ui
                                        .selectable_label(
                                            code == self.lib.settings.language,
                                            RichText::new(name).size(15.),
                                        )
                                        .clicked()
                                    {
                                        self.lib.settings.language = code.into();
                                    }
                                }
                            });
                    });
                });
            });
        heading(ui, tr("Интерфейс и звук"));
        group.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            for (glyph, name, description, d) in [
                (
                    i::PALETTE,
                    tr("Оформление"),
                    tr("Цвета, фон и верхняя волна"),
                    Dialog::Style,
                ),
                (
                    i::RADIO,
                    tr("Моя волна"),
                    tr("Настроение и смена станций"),
                    Dialog::Tune,
                ),
                (
                    i::SLIDERS_HORIZONTAL,
                    tr("Эквалайзер"),
                    tr("Шесть полос и пресеты"),
                    Dialog::Eq,
                ),
                (
                    i::SETTINGS_2,
                    tr("Сочетания клавиш"),
                    tr("Управление с клавиатуры"),
                    Dialog::Keys,
                ),
            ] {
                let (row, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::click());
                let response = response.on_hover_cursor(CursorIcon::PointingHand);
                if response.hovered() || response.has_focus() {
                    fill(ui, row, 11., p.tint);
                }
                let left = row.left_center();
                let split = row.width() * 0.44;
                icon(ui, left + vec2(20., 0.), glyph, 19., p.accent);
                text(ui, left + vec2(43., 0.), name, 15., true, p.fg, split - 48.);
                text(
                    ui,
                    left + vec2(split, 0.),
                    description,
                    14.,
                    false,
                    p.dim,
                    row.width() - split - 37.,
                );
                icon(
                    ui,
                    row.right_center() - vec2(16., 0.),
                    i::CHEVRON_RIGHT,
                    17.,
                    p.accent,
                );
                if response.clicked() {
                    self.popup(d)
                }
            }
        });
        heading(ui, tr("Воспроизведение"));
        group.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.;
            let s = &mut self.lib.settings;
            for (state, label) in [
                (
                    &mut s.autoplay,
                    tr("Включать последнюю станцию при запуске"),
                ),
                (
                    &mut s.reconnect,
                    tr("Восстанавливать соединение при обрыве"),
                ),
                (&mut s.animate, tr("Показывать спектр звука в плеере")),
                (
                    &mut s.close_to_tray,
                    tr("При закрытии оставлять радио в системном трее"),
                ),
            ] {
                let (row, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 38.), Sense::click());
                let mut response = response
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .on_hover_text(label);
                if response.clicked() {
                    *state = !*state;
                    response.mark_changed();
                }
                response.widget_info(|| {
                    WidgetInfo::selected(WidgetType::Checkbox, true, *state, label)
                });
                if response.hovered() || response.has_focus() {
                    fill(ui, row, 10., p.tint);
                }
                text(
                    ui,
                    row.left_center() + vec2(6., 0.),
                    label,
                    15.,
                    false,
                    p.fg,
                    row.width() - 77.,
                );
                let track =
                    Rect::from_center_size(row.right_center() - vec2(29., 0.), vec2(44., 24.));
                fill(
                    ui,
                    track,
                    12.,
                    if *state {
                        p.accent
                    } else {
                        mix(p.card, p.dim, 0.35)
                    },
                );
                let step = ui.ctx().animate_bool(response.id, *state);
                ui.painter().circle_filled(
                    track.center() + vec2(-10. + 20. * step, 0.),
                    8.,
                    if *state { p.ink } else { p.fg },
                );
            }
        });
        heading(ui, tr("Медиатека"));
        group.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.colored_label(
                p.dim,
                tr("Импорт из M3U, M3U8, PLS и JSON. Папки сохраняются в JSON."),
            );
            ui.horizontal_wrapped(|ui| {
                for (name, action) in [
                    (tr("Импортировать"), None),
                    (tr("Экспорт M3U"), Some(false)),
                    (tr("Экспорт JSON"), Some(true)),
                ] {
                    if ui
                        .add(
                            Button::new(RichText::new(name).color(p.fg))
                                .fill(p.tint)
                                .corner_radius(10)
                                .min_size(vec2(144., 38.)),
                        )
                        .clicked()
                    {
                        self.file_dialog(action)
                    }
                }
            });
        });
        ui.add_space(8.);
        ui.colored_label(
            p.dim,
            msg(
                "Internet Radio   ·   {}   ·   Rust   ·   Каталог Radio Browser",
                &[&env!("CARGO_PKG_VERSION")],
            ),
        );
        if old.language != self.lib.settings.language {
            crate::i18n::select(&self.lib.settings.language);
            fonts(ui.ctx());
            ui.ctx().request_repaint();
        }
        if old != self.lib.settings {
            self.changed()
        }
        ui.min_rect().bottom()
    }
}
