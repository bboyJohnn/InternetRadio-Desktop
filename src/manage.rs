use crate::i18n::{msg, tr};
use crate::{
    app::{Dialog, Page, Radio},
    covers::Cover,
    icons,
    model::{clean, web_url, Folder},
    paint::{self, action},
    player::Phase,
    playlists,
};
use eframe::egui::{self, Key, Label, RichText, ScrollArea, TextEdit, Ui};
use rfd::FileDialog;
use std::collections::HashSet;
use uuid::Uuid;

fn music_search(title: &str) -> [(&'static str, String); 2] {
    // Keep the search on the intended service even when an ICY title includes
    // slashes, ampersands, a query string, or a fragment.
    let encoded = url::form_urlencoded::byte_serialize(title.trim().as_bytes())
        .collect::<String>()
        .replace('+', "%20");
    [
        (
            "Spotify",
            format!("https://open.spotify.com/search/{encoded}"),
        ),
        (
            "YouTube Music",
            format!("https://music.youtube.com/search?q={encoded}"),
        ),
    ]
}

// TextEdit's default frame is barely visible against the modal in dark mode.
// Draw the outline behind the text and reserve the full field as a click target.
fn input(ui: &mut Ui, value: &mut String, hint: &str, max: usize, width: f32) -> egui::Response {
    let edge = ui.painter().add(egui::Shape::Noop);
    let margin = egui::Margin::symmetric(13, 10);
    let hint_color = if ui.visuals().dark_mode {
        paint::hex(0xa6abc1)
    } else {
        paint::hex(0x656b80)
    };
    let response = ui.add_sized(
        [width, 42.],
        TextEdit::singleline(value)
            .char_limit(max)
            .hint_text(RichText::new(hint).color(hint_color))
            .margin(margin)
            .frame(false)
            .vertical_align(egui::Align::Center)
            .desired_width(width),
    );
    let visuals = ui.visuals();
    let stroke = if response.has_focus() {
        visuals.selection.stroke
    } else if response.hovered() {
        visuals.widgets.hovered.bg_stroke
    } else {
        visuals.widgets.inactive.bg_stroke
    };
    ui.painter().set(
        edge,
        egui::epaint::RectShape::new(
            (response.rect + margin).shrink(1.),
            11,
            visuals.extreme_bg_color,
            stroke,
            egui::StrokeKind::Inside,
        ),
    );
    response
}

fn submitted(ui: &Ui, response: &egui::Response) -> bool {
    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str, max: usize) -> bool {
    ui.label(RichText::new(label).size(14.).strong());
    let response = input(ui, value, hint, max, ui.available_width());
    submitted(ui, &response)
}

fn stream_preview(url: &str) -> String {
    // Even the path may carry a short-lived access code. Show only the
    // origin and let the user copy the complete URL with a single click.
    url::Url::parse(url)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https"))
        .map(|u| u.origin().unicode_serialization())
        .unwrap_or_default()
}

fn optional_link(address: &str, label: &str) -> Result<String, String> {
    if address.trim().is_empty() {
        Ok(String::new())
    } else {
        web_url(address).ok_or_else(|| {
            format!(
                "{label} · {}",
                tr("Укажите ссылку HTTP или HTTPS без логина и пароля")
            )
        })
    }
}

impl Radio {
    pub fn manage(&mut self, ui: &mut Ui, dialog: Dialog) {
        match dialog {
            Dialog::Actions => self.station_actions(ui),
            Dialog::Station => self.station_form(ui),
            Dialog::Folder => self.folder_dialog(ui),
            Dialog::ClearHistory => {
                ui.label(tr(
                    "Все записи о прослушивании будут удалены. Избранное сохранится.",
                ));
                if self.manage_button(ui, tr("Очистить историю")) {
                    self.lib.history.clear();
                    self.refresh(false);
                    self.changed();
                    self.dialog = None;
                    self.say(tr("История очищена"));
                }
            }
            Dialog::DeleteStation => {
                ui.label(msg(
                    "«{}» исчезнет из ваших станций, избранного, папок, истории и очереди.",
                    &[&self.draft.name],
                ));
                if self.manage_button(ui, tr("Удалить станцию")) {
                    self.remove_custom();
                }
            }
            Dialog::DeleteFolder => {
                let Some(folder) = self.lib.folders.iter().find(|f| f.id == self.folder_id) else {
                    self.dialog = None;
                    return;
                };
                ui.label(msg(
                    "Папка «{}» будет удалена. Станции останутся в избранном.",
                    &[&folder.name],
                ));
                if self.manage_button(ui, tr("Удалить папку")) {
                    let page = Page::Folder(self.folder_id.clone());
                    self.lib.folders.retain(|f| f.id != self.folder_id);
                    if self.page == page {
                        self.go(Page::Favorites);
                    }
                    self.back.retain(|p| p != &page);
                    self.ahead.retain(|p| p != &page);
                    self.changed();
                    self.dialog = None;
                    self.say(tr("Папка удалена"));
                }
            }
            _ => {}
        }
    }

    fn folder_dialog(&mut self, ui: &mut Ui) {
        let p = self.p;
        let new = self.folder_id.is_empty();
        let label = tr("Название папки");
        let count = self.folder_name.chars().count();
        ui.horizontal(|ui| {
            ui.label(RichText::new(label).size(15.).strong().color(p.fg));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("{count} / 60"))
                        .size(13.)
                        .color(p.dim),
                );
            });
        });
        let response = input(
            ui,
            &mut self.folder_name,
            tr("Например, «Для работы»"),
            60,
            ui.available_width(),
        );
        if std::mem::take(&mut self.focus_folder) {
            response.request_focus();
        }
        if response.changed() {
            self.form_error.clear();
        }
        ui.add_space(4.);
        if self
            .cover_draft
            .show(ui, &mut self.art, p, &mut self.form_error)
        {
            response.request_focus();
        }
        let busy = self.cover_draft.busy();
        ui.add_space(9.);
        let width = (ui.available_width() - ui.spacing().item_spacing.x) * 0.5;
        let save = ui
            .horizontal(|ui| {
                if action(ui, width, "", tr("Отмена"), p.tint, p.fg) {
                    self.dialog = None;
                }
                ui.add_enabled_ui(!busy, |ui| {
                    action(
                        ui,
                        width,
                        if new {
                            icons::FOLDER_PLUS
                        } else {
                            icons::CHECK
                        },
                        if new {
                            tr("Создать папку")
                        } else {
                            tr("Сохранить")
                        },
                        p.accent,
                        p.ink,
                    )
                })
                .inner
            })
            .inner;
        if !busy && (save || submitted(ui, &response)) {
            match self.store_folder(
                &self.folder_id.clone(),
                &self.folder_name.clone(),
                self.cover_draft.selected.clone(),
            ) {
                Ok(_) => self.dialog = None,
                Err(msg) => {
                    self.form_error = msg;
                    response.request_focus();
                }
            }
        }
    }

    fn manage_button(&self, ui: &mut Ui, label: &str) -> bool {
        action(
            ui,
            ui.available_width(),
            "",
            label,
            self.p.accent,
            self.p.ink,
        )
    }

    fn station_actions(&mut self, ui: &mut Ui) {
        let s = self.draft.clone();
        let own = self.lib.custom.iter().any(|item| item.id == s.id);
        let current = self.player.current.id == s.id;
        let liked = self.liked(&s);
        let p = self.p;
        let origin = stream_preview(&s.url);
        let country = if s.code.is_empty() {
            s.country.clone()
        } else {
            crate::catalog::country(&s.code)
        };
        let mut details = vec![country, s.codec.clone()];
        if s.hls {
            details.push("HLS".into());
        }
        if s.bitrate > 0 {
            details.push(msg("{} кбит/с", &[&s.bitrate]));
        }
        details.retain(|v| !v.is_empty());
        let meta = if details.is_empty() {
            origin.clone()
        } else {
            details.join("   ·   ")
        };
        let (card, hover) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 88.), egui::Sense::hover());
        paint::fill(ui, card, 15., paint::mix(p.side, p.accent, 0.095));
        paint::border(ui, card, 15., paint::mix(p.line, p.accent, 0.23));
        let logo = paint::square(card.left_center() + egui::vec2(44., 0.), 62.);
        self.logo(ui, &s, logo, 12.);
        let position = card.left_center() + egui::vec2(91., 0.);
        let reserve = if self.lib.settings.show_listeners {
            let reading = self.audience.reading(&s, true);
            paint::listener_badge(
                ui,
                paint::ListenerBadge::Right(card.right_center() - egui::vec2(12., 0.)),
                reading,
                p,
            )
        } else {
            0.
        };
        paint::text(
            ui,
            position - egui::vec2(0., 12.),
            &s.name,
            20.,
            true,
            p.fg,
            card.width() - 103. - reserve,
        );
        paint::text(
            ui,
            position + egui::vec2(0., 15.),
            &meta,
            14.,
            false,
            p.dim,
            card.width() - 103. - reserve,
        );
        hover.on_hover_text(&s.name);
        ui.add_space(4.);
        let w = (ui.available_width() - ui.spacing().item_spacing.x) / 2.;
        ui.horizontal(|ui| {
            let favorite = if liked {
                tr("Убрать из избранного")
            } else {
                tr("В избранное")
            };
            if action(ui, w, icons::HEART, favorite, p.accent, p.ink) {
                self.favorite(&s);
                self.dialog = None;
            }
            let in_queue = self.player.queue.iter().any(|item| item.id == s.id);
            if current {
                let (badge, _) = ui.allocate_exact_size(egui::vec2(w, 42.), egui::Sense::hover());
                paint::fill(ui, badge, 21., p.tint);
                paint::icon(
                    ui,
                    badge.left_center() + egui::vec2(25., 0.),
                    icons::RADIO,
                    18.,
                    p.accent,
                );
                paint::text(
                    ui,
                    badge.left_center() + egui::vec2(43., 0.),
                    tr("Сейчас в плеере"),
                    14.,
                    true,
                    p.accent,
                    w - 52.,
                );
            } else if action(
                ui,
                w,
                icons::LIST_MUSIC,
                if in_queue {
                    tr("Слушать следующей")
                } else {
                    tr("В очередь")
                },
                p.tint,
                p.fg,
            ) {
                if in_queue {
                    self.player.queue.retain(|item| item.id != s.id);
                    let next = (self.player.index() + 1).min(self.player.queue.len());
                    self.player.queue.insert(next, s.clone());
                    self.player.shuffle = false;
                    self.say(tr("Станция будет следующей"));
                } else {
                    self.player.queue.push(s.clone());
                    self.say(tr("Станция добавлена в очередь"));
                }
                self.dialog = None;
            }
        });
        let homepage = web_url(&s.homepage);
        ui.horizontal(|ui| {
            let width = if homepage.is_none() {
                ui.available_width()
            } else {
                w
            };
            if action(
                ui,
                width,
                icons::COPY,
                tr("Копировать ссылку"),
                p.tint,
                p.fg,
            ) {
                ui.ctx().copy_text(s.url.clone());
                self.dialog = None;
                self.say(tr("Ссылка на поток скопирована"));
            }
            if let Some(url) = homepage {
                if action(ui, w, icons::EARTH, tr("Сайт станции"), p.tint, p.fg) {
                    if open::that(url).is_ok() {
                        self.dialog = None;
                    } else {
                        self.form_error = tr("Не удалось открыть сайт станции.").into();
                    }
                }
            }
        });
        ui.add_space(3.);
        egui::CollapsingHeader::new(
            RichText::new(tr("Сведения о станции"))
                .size(15.)
                .strong()
                .color(p.fg),
        )
        .id_salt(("station-info", &s.id))
        .default_open(ui.ctx().screen_rect().height() >= 700.)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 3.;
            let mut row = |label: &str, value: &str| {
                ui.horizontal(|ui| {
                    let (key, hint) =
                        ui.allocate_exact_size(egui::vec2(180., 26.), egui::Sense::hover());
                    paint::text(ui, key.left_center(), label, 14., false, p.dim, key.width());
                    hint.on_hover_text(label);
                    ui.add(
                        Label::new(RichText::new(value).color(p.fg).size(14.))
                            .selectable(true)
                            .truncate(),
                    )
                    .on_hover_text(value);
                });
            };
            if !s.tags.is_empty() {
                row(tr("Жанры и теги"), &s.tags.join(", "));
            }
            if s.votes > 0 || s.clicks > 0 {
                row(
                    tr("Голоса"),
                    &format!("{}       {}   {}", s.votes, tr("Переходы"), s.clicks),
                );
            }
            row(tr("Адрес аудиопотока"), &origin);
        });
        if current && !self.player.title.trim().is_empty() {
            ui.add(Label::new(RichText::new(&self.player.title).color(self.p.accent)).truncate())
                .on_hover_text(&self.player.title);
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Копировать трек")).clicked() {
                    ui.ctx().copy_text(self.player.title.clone());
                    self.dialog = None;
                    self.say(tr("Название трека скопировано"));
                }
                for (service, url) in music_search(&self.player.title) {
                    if ui
                        .button(service)
                        .on_hover_text(msg("Найти трек в {}", &[&service]))
                        .clicked()
                    {
                        if open::that(url).is_ok() {
                            self.dialog = None;
                        } else {
                            self.form_error = msg("Не удалось открыть {}.", &[&service]);
                        }
                    }
                }
            });
        }

        if own {
            ui.horizontal_wrapped(|ui| {
                if ui.button(tr("Изменить станцию")).clicked() {
                    self.popup(Dialog::Station);
                }
                if ui.button(tr("Удалить станцию")).clicked() {
                    self.popup(Dialog::DeleteStation);
                }
            });
        }
        ui.separator();
        ui.label(RichText::new(tr("Папки избранного")).strong());
        let mut selected = None;
        if !self.lib.folders.is_empty() {
            ui.scope(|ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                for (i, folder) in self.lib.folders.iter().enumerate() {
                    let mut checked = folder.ids.contains(&s.id);
                    if ui.checkbox(&mut checked, &folder.name).changed() {
                        selected = Some((i, checked));
                    }
                }
            });
        }
        if let Some((index, add)) = selected {
            if add {
                self.lib.folders[index].ids.push(s.id.clone());
                if !liked {
                    self.lib.favorites.insert(0, s.clone());
                }
            } else {
                self.lib.folders[index].ids.retain(|id| id != &s.id);
            }
            self.form_error.clear();
            self.changed();
        }

        // Folder creation from a station is independent of the sidebar's rename dialog.
        let key = ui.id().with(("new-folder", &s.id));
        let mut name = ui
            .data_mut(|d| d.remove_temp::<String>(key))
            .unwrap_or_default();
        let create = ui
            .horizontal(|ui| {
                let edit = input(
                    ui,
                    &mut name,
                    tr("Новая папка"),
                    60,
                    ui.available_width() - 166.,
                );
                if edit.changed() {
                    self.form_error.clear()
                }
                action(
                    ui,
                    158.,
                    icons::FOLDER_PLUS,
                    tr("Создать"),
                    p.tint,
                    p.accent,
                ) || submitted(ui, &edit)
            })
            .inner;
        if create {
            match self.store_folder("", &name, Cover::Plain) {
                Ok(i) => {
                    self.lib.folders[i].ids.push(s.id.clone());
                    if !self.liked(&s) {
                        self.lib.favorites.insert(0, s.clone());
                    }
                    name.clear();
                    self.dialog = None;
                    self.say(tr("Станция добавлена в новую папку"));
                }
                Err(msg) => self.form_error = msg,
            }
        }
        if action(
            ui,
            ui.available_width(),
            icons::CHECK,
            tr("Готово"),
            p.accent,
            p.ink,
        ) {
            self.dialog = None;
        }
        if !name.is_empty() && self.dialog == Some(Dialog::Actions) {
            ui.data_mut(|d| d.insert_temp(key, name));
        }
    }

    pub fn fill_folder(&mut self, ui: &mut Ui) {
        let Some(folder) = self.lib.folders.iter_mut().find(|f| f.id == self.folder_id) else {
            self.dialog = None;
            return;
        };
        ui.add(Label::new(RichText::new(&folder.name).strong()).truncate())
            .on_hover_text(&folder.name);
        let key = ui.id().with(("folder-filter", &folder.id));
        let mut query = ui
            .data_mut(|d| d.remove_temp::<String>(key))
            .unwrap_or_default();
        if self.lib.favorites.len() > 6 {
            ui.add(
                TextEdit::singleline(&mut query)
                    .desired_width(f32::INFINITY)
                    .char_limit(120)
                    .hint_text(tr("Найти станцию в избранном")),
            );
        } else {
            query.clear();
        }
        let needle = query.trim().to_lowercase();
        let stations: Vec<_> = self
            .lib
            .favorites
            .iter()
            .filter(|s| needle.is_empty() || s.name.to_lowercase().contains(&needle))
            .collect();
        let mut toggle = None;
        if self.lib.favorites.is_empty() {
            ui.label(tr(
                "Добавьте станцию в избранное, нажав на сердце рядом с её названием.",
            ));
        } else if stations.is_empty() {
            ui.label(tr("Нет совпадений. Попробуйте другое название."));
        } else {
            let members: HashSet<_> = folder.ids.iter().map(String::as_str).collect();
            let row_height = ui.spacing().interact_size.y;
            ScrollArea::vertical()
                .id_salt(("folder-stations", &folder.id, &needle))
                .max_height(240.)
                .auto_shrink([false, true])
                .show_rows(ui, row_height, stations.len(), |ui, rows| {
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    for i in rows {
                        let station = stations[i];
                        let mut checked = members.contains(station.id.as_str());
                        if ui
                            .checkbox(&mut checked, &station.name)
                            .on_hover_text(&station.name)
                            .changed()
                        {
                            toggle = Some((station.id.clone(), checked));
                        }
                    }
                });
        }
        if let Some((id, add)) = toggle {
            if add {
                folder.ids.push(id);
            } else {
                folder.ids.retain(|key| key != &id);
            }
            self.changed();
        }
        if self.manage_button(ui, tr("Готово")) {
            self.dialog = None;
        } else if !query.is_empty() {
            ui.data_mut(|d| d.insert_temp(key, query));
        }
    }

    fn store_folder(&mut self, id: &str, name: &str, cover: Cover) -> Result<usize, String> {
        let name = clean(name, 60);
        if name.is_empty() {
            return Err(tr("Введите название папки.").into());
        }
        let lower = name.to_lowercase();
        if self
            .lib
            .folders
            .iter()
            .any(|f| f.id != id && f.name.to_lowercase() == lower)
        {
            return Err(tr("Папка с таким названием уже есть.").into());
        }
        let index = if id.is_empty() {
            self.lib.folders.push(Folder {
                id: Uuid::new_v4().to_string(),
                name,
                ids: Vec::new(),
                cover,
            });
            self.lib.folders.len() - 1
        } else {
            let i = self
                .lib
                .folders
                .iter()
                .position(|f| f.id == id)
                .ok_or(tr("Папка уже удалена."))?;
            self.lib.folders[i].name = name;
            self.lib.folders[i].cover = cover;
            i
        };
        self.changed();
        Ok(index)
    }

    fn station_form(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 5.;
        let item = &mut self.draft;
        let new = item.id.is_empty();
        let mut enter = field(ui, tr("Название"), &mut item.name, tr("Моя станция"), 120);
        enter |= field(
            ui,
            tr("Ссылка на аудиопоток"),
            &mut item.url,
            "https://…/stream.mp3",
            4096,
        );
        enter |= field(
            ui,
            tr("Ссылка на логотип"),
            &mut item.logo,
            tr("Необязательно"),
            4096,
        );
        enter |= field(
            ui,
            tr("Сайт станции"),
            &mut item.homepage,
            tr("Необязательно"),
            4096,
        );
        if item.tags.is_empty() {
            item.tags.push(String::new());
        }
        enter |= field(ui, tr("Жанр"), &mut item.tags[0], tr("Например, jazz"), 80);
        ui.add_space(5.);
        if self.manage_button(
            ui,
            if new {
                tr("Добавить станцию")
            } else {
                tr("Сохранить")
            },
        ) || enter
        {
            if let Err(msg) = self.store_custom() {
                self.form_error = msg;
            }
        }
    }

    fn store_custom(&mut self) -> Result<(), String> {
        let mut s = self.draft.clone();
        let new = s.id.is_empty();
        s.name = clean(&s.name, 120);
        if s.name.is_empty() {
            return Err(tr("Введите название станции.").into());
        }
        s.url = web_url(&s.url).ok_or(tr(
            "Укажите ссылку на поток HTTP или HTTPS без логина и пароля.",
        ))?;
        s.logo = optional_link(&s.logo, tr("Адрес логотипа"))?;
        s.homepage = optional_link(&s.homepage, tr("Адрес сайта"))?;
        s.hls = false;
        s.sanitize();
        if self
            .lib
            .custom
            .iter()
            .chain(&self.lib.favorites)
            .any(|c| c.id != s.id && c.url == s.url)
        {
            return Err(tr("Этот аудиопоток уже есть в вашей медиатеке.").into());
        }
        if new {
            s.id = format!("custom-{}", Uuid::new_v4());
            self.lib.custom.insert(0, s.clone());
            self.lib.favorites.insert(0, s);
            self.go(Page::Custom);
            self.say(tr("Станция добавлена в избранное и в «Мои станции»"));
        } else {
            let own = self
                .lib
                .custom
                .iter_mut()
                .find(|c| c.id == s.id)
                .ok_or(tr("Станция уже удалена."))?;
            *own = s.clone();
            for entry in self
                .lib
                .favorites
                .iter_mut()
                .chain(self.lib.history.iter_mut().map(|h| &mut h.station))
                .chain(&mut self.lib.last)
                .chain(&mut self.player.queue)
                .chain(&mut self.matches)
            {
                if entry.id == s.id {
                    entry.clone_from(&s);
                }
            }
            if self.player.current.id == s.id {
                let changed = self.player.current.url != s.url;
                let active = self.player.active();
                self.player.current = s;
                if changed {
                    self.player.stop();
                    self.player.title.clear();
                    self.player.error.clear();
                    if active {
                        self.player.toggle();
                    }
                }
            }
            self.say(tr("Изменения сохранены"));
        }
        self.dialog = None;
        self.changed();
        self.refresh(false);
        Ok(())
    }

    fn remove_custom(&mut self) {
        let id = &self.draft.id;
        if !self.lib.custom.iter().any(|s| &s.id == id) {
            return;
        }
        self.lib.custom.retain(|s| &s.id != id);
        self.lib.favorites.retain(|s| &s.id != id);
        self.lib.history.retain(|e| &e.station.id != id);
        self.matches.retain(|s| &s.id != id);
        if self.lib.last.as_ref().is_some_and(|s| &s.id == id) {
            self.lib.last = None;
        }
        for f in &mut self.lib.folders {
            f.ids.retain(|key| key != id);
        }
        let index = self.player.index();
        self.player.queue.retain(|s| &s.id != id);
        if self.player.queue.is_empty() {
            self.player.queue.clone_from(&self.all);
        }
        if &self.player.current.id == id {
            self.player.stop();
            self.player.phase = Phase::Idle;
            self.player.wave = false;
            self.player.title.clear();
            self.player.error.clear();
            self.player.current = self
                .player
                .queue
                .get(index)
                .or_else(|| self.player.queue.first())
                .cloned()
                .unwrap_or_default();
        }
        self.dialog = None;
        self.changed();
        self.refresh(false);
        self.say(tr("Станция удалена"));
    }

    pub fn file_dialog(&mut self, export: Option<bool>) {
        if let Some(json) = export {
            if self.lib.favorites.is_empty() && (!json || self.lib.folders.is_empty()) {
                self.say(tr("В избранном пока нет станций"));
                return;
            }
            let (label, ext) = if json {
                (crate::i18n::native("Медиатека с папками"), "json")
            } else {
                (crate::i18n::native("Плейлист M3U"), "m3u")
            };
            let Some(path) = FileDialog::new()
                .set_title(crate::i18n::native("Сохранить избранное"))
                .add_filter(label, &[ext])
                .set_file_name(format!("Internet Radio.{ext}"))
                .save_file()
            else {
                return;
            };
            match playlists::export(&path, &self.lib, json) {
                Ok(()) => self.say(tr("Избранное сохранено в файл")),
                Err(msg) => self.say(msg),
            }
        } else {
            let Some(path) = FileDialog::new()
                .set_title(crate::i18n::native("Импорт станций"))
                .add_filter(
                    crate::i18n::native("Плейлисты и медиатека"),
                    &["m3u", "m3u8", "pls", "json", "txt"],
                )
                .pick_file()
            else {
                return;
            };
            match playlists::import(&path) {
                Ok(mut imported) => {
                    // Plain M3U links receive synthetic ids. Reuse catalog ids when the
                    // same stream is already bundled so its heart and artwork stay in sync.
                    let mut aliases = std::collections::HashMap::new();
                    for s in &mut imported.favorites {
                        if let Some(known) = self.all.iter().find(|row| row.url == s.url) {
                            aliases.insert(s.id.clone(), known.id.clone());
                            s.id.clone_from(&known.id);
                            s.local_logo.clone_from(&known.local_logo);
                        } else if self.all.iter().any(|row| row.id == s.id) {
                            let id = format!("custom-{}", Uuid::new_v4());
                            aliases.insert(s.id.clone(), id.clone());
                            s.id = id;
                        }
                    }
                    for id in imported.folders.iter_mut().flat_map(|f| f.ids.iter_mut()) {
                        if let Some(alias) = aliases.get(id) {
                            id.clone_from(alias);
                        }
                    }
                    let n = self.lib.merge(imported);
                    self.changed();
                    self.refresh(false);
                    self.go(Page::Favorites);
                    self.say(msg("Новых станций в избранном — {}", &[&n]));
                }
                Err(msg) => self.say(msg),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Entry, Library};

    #[test]
    fn preview_shows_origin_only_even_with_long_stream_parameters() {
        let url = format!(
            "https://example.test:8080/private/stream?access={}#frag",
            "x".repeat(1500)
        );
        assert_eq!(stream_preview(&url), "https://example.test:8080");
        assert_eq!(stream_preview("invalid"), "");
    }

    fn offline() -> Radio {
        Radio::init(&egui::Context::default(), Library::default(), false)
    }

    #[test]
    fn editing_live_custom_station_replaces_every_copy_and_reconnects() {
        let mut a = offline();
        a.add_station();
        a.draft.name = "Первая".into();
        a.draft.url = "https://radio.example/test".into();
        a.store_custom().unwrap();
        let initial = a.lib.custom[0].clone();
        a.lib.last = Some(initial.clone());
        a.lib.history.push(Entry {
            station: initial.clone(),
            at: 123,
        });
        a.matches.push(initial.clone());
        a.player.start(&a.matches, 0, false);
        a.player.phase = Phase::Live;
        a.player.title = "Old".into();
        let i = a.store_folder("", "Джаз", Cover::Plain).unwrap();
        a.lib.folders[i].ids.push(initial.id.clone());
        a.draft = initial.clone();
        a.draft.name = "Обновлённая".into();
        a.draft.url = "https://radio.example/stream.m3u8".into();
        a.store_custom().unwrap();

        let changed = &a.lib.custom[0];
        assert_eq!(changed.id, initial.id);
        assert!(changed.hls);
        assert_eq!(a.lib.favorites.first(), Some(changed));
        assert_eq!(a.lib.last.as_ref(), Some(changed));
        assert_eq!(a.lib.history[0].station, *changed);
        assert_eq!(a.matches.first(), Some(changed));
        assert_eq!(a.player.queue.first(), Some(changed));
        assert_eq!(&a.player.current, changed);
        assert_eq!(a.player.phase, Phase::Connecting);
        assert!(a.player.title.is_empty());
        assert_eq!(a.lib.folders[0].ids, std::slice::from_ref(&initial.id));

        a.remove_custom();
        assert!(a.lib.custom.is_empty() && a.lib.favorites.is_empty());
        assert!(a.lib.history.is_empty() && a.lib.last.is_none());
        assert!(a.matches.is_empty() && a.lib.folders[0].ids.is_empty());
        assert!(!a.player.active() && !a.player.queue.is_empty());
        assert_ne!(a.player.current.id, initial.id);
    }

    #[test]
    fn invalid_changes_leave_library_intact() {
        let mut a = offline();
        a.draft.name = "Моё радио".into();
        a.draft.url = "file:///test.wav".into();
        assert!(a.store_custom().is_err());
        assert!(a.lib.custom.is_empty());
        a.draft.url = "https://radio.example/live".into();
        a.store_custom().unwrap();
        let original = a.lib.clone();
        assert!(a.store_custom().is_err());
        a.draft = a.lib.custom[0].clone();
        a.draft.logo = "ftp://radio.example/icon".into();
        assert!(a.store_custom().is_err());
        assert_eq!(a.lib, original);

        let i = a
            .store_folder("", "Утро", Cover::Preset("wave.png"))
            .unwrap();
        assert!(a.store_folder("", " утро ", Cover::Plain).is_err());
        assert_eq!(a.lib.folders[i].cover, Cover::Preset("wave.png"));
        let id = a.lib.folders[i].id.clone();
        a.store_folder(&id, "Вечер", Cover::Plain).unwrap();
        assert!(a.lib.folders[i].cover.is_plain());
        assert_eq!(a.lib.folders.len(), 1);
        assert_eq!(a.lib.folders[i].id, id);
        assert_eq!(a.lib.folders[i].name, "Вечер");
    }

    #[test]
    fn music_search_encodes_special_characters_and_cyrillic() {
        let title = "Музыка + A/B & C?#50%";
        let [(_, spotify), (_, youtube)] = music_search(title);
        let spotify = url::Url::parse(&spotify).unwrap();
        assert_eq!(spotify.host_str(), Some("open.spotify.com"));
        assert!(spotify
            .path()
            .ends_with("%20%2B%20A%2FB%20%26%20C%3F%2350%25"));
        assert!(spotify.query().is_none() && spotify.fragment().is_none());
        let youtube = url::Url::parse(&youtube).unwrap();
        assert_eq!(youtube.host_str(), Some("music.youtube.com"));
        assert_eq!(youtube.query_pairs().count(), 1);
        assert_eq!(youtube.query_pairs().next().unwrap().1, title);
    }
}
