use crate::{
    app::{Dialog, Page, Radio},
    icons,
    model::{clean, web_url, Folder},
    paint,
    player::Phase,
    playlists,
};
use eframe::egui::{self, Button, Key, Label, RichText, ScrollArea, TextEdit, Ui};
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

fn field(ui: &mut Ui, label: &str, value: &mut String, hint: &str, max: usize) -> bool {
    ui.label(label);
    let response = ui.add(
        TextEdit::singleline(value)
            .char_limit(max)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
}

fn optional_link(address: &str, label: &str) -> Result<String, String> {
    if address.trim().is_empty() {
        Ok(String::new())
    } else {
        web_url(address).ok_or_else(|| {
            format!(
                "{label} должен начинаться с http:// или https:// и не содержать логин и пароль."
            )
        })
    }
}

impl Radio {
    pub fn manage(&mut self, ui: &mut Ui, dialog: Dialog) {
        match dialog {
            Dialog::Actions => {
                ScrollArea::vertical()
                    .id_salt(("station-actions", &self.draft.id))
                    .max_height(385.)
                    .auto_shrink([false, true])
                    .show(ui, |ui| self.station_actions(ui));
            }
            Dialog::Station => self.station_form(ui),
            Dialog::Folder => {
                let enter = field(
                    ui,
                    "Название папки",
                    &mut self.folder_name,
                    "Например, Для работы",
                    60,
                );
                if self.manage_button(ui, "Сохранить") || enter {
                    match self.store_folder(&self.folder_id.clone(), &self.folder_name.clone()) {
                        Ok(_) => self.dialog = None,
                        Err(msg) => self.form_error = msg,
                    }
                }
            }
            Dialog::ClearHistory => {
                ui.label("Все записи о прослушивании будут удалены. Избранное сохранится.");
                if self.manage_button(ui, "Очистить историю") {
                    self.lib.history.clear();
                    self.refresh(false);
                    self.changed();
                    self.dialog = None;
                    self.say("История очищена");
                }
            }
            Dialog::DeleteStation => {
                ui.label(format!(
                    "«{}» исчезнет из ваших станций, избранного, папок, истории и очереди.",
                    self.draft.name
                ));
                if self.manage_button(ui, "Удалить станцию") {
                    self.remove_custom();
                }
            }
            Dialog::DeleteFolder => {
                let Some(folder) = self.lib.folders.iter().find(|f| f.id == self.folder_id) else {
                    self.dialog = None;
                    return;
                };
                ui.label(format!(
                    "Папка «{}» будет удалена. Станции останутся в избранном.",
                    folder.name
                ));
                if self.manage_button(ui, "Удалить папку") {
                    let page = Page::Folder(self.folder_id.clone());
                    self.lib.folders.retain(|f| f.id != self.folder_id);
                    if self.page == page {
                        self.go(Page::Favorites);
                    }
                    self.back.retain(|p| p != &page);
                    self.ahead.retain(|p| p != &page);
                    self.changed();
                    self.dialog = None;
                    self.say("Папка удалена");
                }
            }
            _ => {}
        }
    }

    fn manage_button(&self, ui: &mut Ui, label: &str) -> bool {
        ui.add(Button::new(RichText::new(label).color(self.p.ink).strong()).fill(self.p.accent))
            .clicked()
    }

    fn station_actions(&mut self, ui: &mut Ui) {
        let s = self.draft.clone();
        let own = self.lib.custom.iter().any(|item| item.id == s.id);
        let current = self.player.current.id == s.id;
        let liked = self.liked(&s);
        ui.horizontal(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::Vec2::splat(52.), egui::Sense::hover());
            if !self.art.logo(ui, &s, rect, 9.) {
                paint::fill(ui, rect, 9., self.p.tint);
                paint::icon(ui, rect.center(), icons::RADIO, 26., self.p.accent);
            }
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.;
                ui.add(Label::new(RichText::new(&s.name).size(18.).strong()).truncate())
                    .on_hover_text(&s.name);
                let country = if s.code.is_empty() {
                    s.country.clone()
                } else {
                    crate::catalog::country(&s.code).to_string()
                };
                let mut details = vec![country, s.codec.clone()];
                if s.hls {
                    details.push("HLS".into());
                }
                if s.bitrate > 0 {
                    details.push(format!("{} кбит/с", s.bitrate));
                }
                details.extend(s.tags.iter().take(2).cloned());
                details.retain(|s| !s.is_empty());
                let detail = if details.is_empty() {
                    s.url.clone()
                } else {
                    details.join(" · ")
                };
                ui.add(Label::new(RichText::new(detail).color(self.p.dim)).truncate())
                    .on_hover_text(&s.url);
            });
        });
        egui::CollapsingHeader::new("Сведения о станции")
            .id_salt(("station-info", &s.id))
            .show(ui, |ui| {
                if !s.tags.is_empty() {
                    ui.label(format!("Жанры и теги — {}", s.tags.join(", ")));
                }
                if s.votes > 0 || s.clicks > 0 {
                    ui.label(format!("Голосов — {}    Переходов — {}", s.votes, s.clicks));
                }
                ui.label(RichText::new("Адрес аудиопотока").color(self.p.dim));
                ui.add(Label::new(&s.url).selectable(true).wrap());
            });
        ui.horizontal(|ui| {
            let favorite = if liked {
                "Убрать из избранного"
            } else {
                "В избранное"
            };
            if self.manage_button(ui, favorite) {
                self.favorite(&s);
                self.dialog = None;
            }
            let in_queue = self.player.queue.iter().any(|item| item.id == s.id);
            let label = if current {
                "Сейчас в плеере"
            } else if in_queue {
                "Слушать следующей"
            } else {
                "В очередь"
            };
            if ui.add_enabled(!current, Button::new(label)).clicked() {
                if in_queue {
                    self.player.queue.retain(|item| item.id != s.id);
                    let next = (self.player.index() + 1).min(self.player.queue.len());
                    self.player.queue.insert(next, s.clone());
                    self.player.shuffle = false;
                    self.say("Станция будет следующей");
                } else {
                    self.player.queue.push(s.clone());
                    self.say("Станция добавлена в очередь");
                }
                self.dialog = None;
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui
                .button("Копировать ссылку")
                .on_hover_text(&s.url)
                .clicked()
            {
                ui.ctx().copy_text(s.url.clone());
                self.dialog = None;
                self.say("Ссылка на поток скопирована");
            }
            if let Some(url) = web_url(&s.homepage) {
                if ui.button("Сайт станции").on_hover_text(&url).clicked() {
                    if open::that(url).is_ok() {
                        self.dialog = None;
                    } else {
                        self.form_error = "Не удалось открыть сайт станции.".into();
                    }
                }
            }
        });
        if current && !self.player.title.trim().is_empty() {
            ui.add(Label::new(RichText::new(&self.player.title).color(self.p.accent)).truncate())
                .on_hover_text(&self.player.title);
            ui.horizontal_wrapped(|ui| {
                if ui.button("Копировать трек").clicked() {
                    ui.ctx().copy_text(self.player.title.clone());
                    self.dialog = None;
                    self.say("Название трека скопировано");
                }
                for (service, url) in music_search(&self.player.title) {
                    if ui
                        .button(service)
                        .on_hover_text(format!("Найти трек в {service}"))
                        .clicked()
                    {
                        if open::that(url).is_ok() {
                            self.dialog = None;
                        } else {
                            self.form_error = format!("Не удалось открыть {service}.");
                        }
                    }
                }
            });
        }

        if own {
            ui.horizontal(|ui| {
                if ui.button("Изменить станцию").clicked() {
                    self.popup(Dialog::Station);
                }
                if ui.button("Удалить станцию").clicked() {
                    self.popup(Dialog::DeleteStation);
                }
            });
        }
        ui.separator();
        ui.label(RichText::new("Папки избранного").strong());
        let mut selected = None;
        ScrollArea::vertical()
            .id_salt(("folders", &s.id))
            .max_height(90.)
            .show(ui, |ui| {
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                for (i, folder) in self.lib.folders.iter().enumerate() {
                    let mut checked = folder.ids.contains(&s.id);
                    if ui.checkbox(&mut checked, &folder.name).changed() {
                        selected = Some((i, checked));
                    }
                }
            });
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
        ui.horizontal(|ui| {
            let edit = ui.add(
                TextEdit::singleline(&mut name)
                    .desired_width(ui.available_width() - 195.)
                    .hint_text("Новая папка")
                    .char_limit(60),
            );
            if ui.button("Создать").clicked()
                || (edit.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
            {
                match self.store_folder("", &name) {
                    Ok(i) => {
                        self.lib.folders[i].ids.push(s.id.clone());
                        if !self.liked(&s) {
                            self.lib.favorites.insert(0, s.clone());
                        }
                        name.clear();
                        self.dialog = None;
                        self.say("Станция добавлена в новую папку");
                    }
                    Err(msg) => self.form_error = msg,
                }
            }
            if self.manage_button(ui, "Готово") {
                self.dialog = None;
            }
        });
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
                    .hint_text("Найти станцию в избранном"),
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
            ui.label("Добавьте станцию в избранное, нажав на сердце рядом с её названием.");
        } else if stations.is_empty() {
            ui.label("Нет совпадений. Попробуйте другое название.");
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
        if self.manage_button(ui, "Готово") {
            self.dialog = None;
        } else if !query.is_empty() {
            ui.data_mut(|d| d.insert_temp(key, query));
        }
    }

    fn store_folder(&mut self, id: &str, name: &str) -> Result<usize, String> {
        let name = clean(name, 60);
        if name.is_empty() {
            return Err("Введите название папки.".into());
        }
        let lower = name.to_lowercase();
        if self
            .lib
            .folders
            .iter()
            .any(|f| f.id != id && f.name.to_lowercase() == lower)
        {
            return Err("Папка с таким названием уже есть.".into());
        }
        let index = if id.is_empty() {
            self.lib.folders.push(Folder {
                id: Uuid::new_v4().to_string(),
                name,
                ids: Vec::new(),
            });
            self.lib.folders.len() - 1
        } else {
            let i = self
                .lib
                .folders
                .iter()
                .position(|f| f.id == id)
                .ok_or("Папка уже удалена.")?;
            self.lib.folders[i].name = name;
            i
        };
        self.changed();
        Ok(index)
    }

    fn station_form(&mut self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 5.;
        let item = &mut self.draft;
        let new = item.id.is_empty();
        let mut enter = field(ui, "Название", &mut item.name, "Моя станция", 120);
        enter |= field(
            ui,
            "Ссылка на аудиопоток",
            &mut item.url,
            "https://…/stream.mp3",
            4096,
        );
        enter |= field(
            ui,
            "Ссылка на логотип",
            &mut item.logo,
            "Необязательно",
            4096,
        );
        enter |= field(
            ui,
            "Сайт станции",
            &mut item.homepage,
            "Необязательно",
            4096,
        );
        if item.tags.is_empty() {
            item.tags.push(String::new());
        }
        enter |= field(ui, "Жанр", &mut item.tags[0], "Например, jazz", 80);
        ui.add_space(5.);
        if self.manage_button(
            ui,
            if new {
                "Добавить станцию"
            } else {
                "Сохранить"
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
            return Err("Введите название станции.".into());
        }
        s.url =
            web_url(&s.url).ok_or("Укажите ссылку на поток HTTP или HTTPS без логина и пароля.")?;
        s.logo = optional_link(&s.logo, "Адрес логотипа")?;
        s.homepage = optional_link(&s.homepage, "Адрес сайта")?;
        s.hls = false;
        s.sanitize();
        if self
            .lib
            .custom
            .iter()
            .chain(&self.lib.favorites)
            .any(|c| c.id != s.id && c.url == s.url)
        {
            return Err("Этот аудиопоток уже есть в вашей медиатеке.".into());
        }
        if new {
            s.id = format!("custom-{}", Uuid::new_v4());
            self.lib.custom.insert(0, s.clone());
            self.lib.favorites.insert(0, s);
            self.go(Page::Custom);
            self.say("Станция добавлена в избранное и в «Мои станции»");
        } else {
            let own = self
                .lib
                .custom
                .iter_mut()
                .find(|c| c.id == s.id)
                .ok_or("Станция уже удалена.")?;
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
            self.say("Изменения сохранены");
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
        self.say("Станция удалена");
    }

    pub fn file_dialog(&mut self, export: Option<bool>) {
        if let Some(json) = export {
            if self.lib.favorites.is_empty() && (!json || self.lib.folders.is_empty()) {
                self.say("В избранном пока нет станций");
                return;
            }
            let (label, ext) = if json {
                ("Медиатека с папками", "json")
            } else {
                ("Плейлист M3U", "m3u")
            };
            let Some(path) = FileDialog::new()
                .set_title("Сохранить избранное")
                .add_filter(label, &[ext])
                .set_file_name(format!("Internet Radio.{ext}"))
                .save_file()
            else {
                return;
            };
            match playlists::export(&path, &self.lib, json) {
                Ok(()) => self.say("Избранное сохранено в файл"),
                Err(msg) => self.say(msg),
            }
        } else {
            let Some(path) = FileDialog::new()
                .set_title("Импорт станций")
                .add_filter(
                    "Плейлисты и медиатека",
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
                    self.say(format!("Новых станций в избранном — {n}"));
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
        let i = a.store_folder("", "Джаз").unwrap();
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

        let i = a.store_folder("", "Утро").unwrap();
        assert!(a.store_folder("", " утро ").is_err());
        let id = a.lib.folders[i].id.clone();
        a.store_folder(&id, "Вечер").unwrap();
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
