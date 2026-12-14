//! The home cards and the collections page share the same local queues.
use super::*;
use crate::recommend::Collection;

const FEATURED: usize = 4;
const CAROUSEL: &str = "collections/featured";

fn cover(tag: &'static str) -> (&'static str, &'static str) {
    let (_, genre, image) = GENRES
        .iter()
        .copied()
        .find(|g| g.0 == tag)
        .unwrap_or((tag, tag, "pop"));
    let label = match tag {
        "game" => "Музыка для игр",
        "soundtrack" => "Кино и музыка",
        _ => TOPICS.iter().find(|t| t.0 == tag).map_or(genre, |t| t.1),
    };
    (label, image)
}

fn search(tag: &str, title: &str) -> Page {
    Page::Search(
        Filters {
            tag: tag.into(),
            ..Default::default()
        },
        title.into(),
    )
}

impl Radio {
    pub(super) fn mixes(&mut self, ui: &mut Ui, x: f32, mut y: f32, w: f32) -> f32 {
        let n = self.picks.collections.len();
        if n > 0 {
            let h = remap_clamp(w, 562.0..=1150.0, 204.0..=252.0);
            let area = r(x, y, w, h);
            if ui.is_rect_visible(area) {
                self.mix_feature(ui, area, n.min(FEATURED));
            }
            y += h + 25.;
        }
        if n > FEATURED {
            y = self.section(ui, x, y, w, tr("Жанры"), Page::Genres);
            y = self.mix_cards(ui, x, y, w, FEATURED..n);
        }
        text(
            ui,
            pos2(x, y + 16.),
            tr("Под настроение"),
            22.,
            true,
            self.p.fg,
            w,
        );
        y = self.tiles(ui, x, y + 47., w, &MOODS, 4);
        y = self.decades(ui, x, y, w);
        y = self.shelf(ui, x, y, w, tr("Золотые хиты"), &self.picks.vintage.clone());
        y = self.shelf(ui, x, y, w, tr("По всему миру"), &self.picks.world.clone());
        self.shelf(
            ui,
            x,
            y,
            w,
            tr("Новые открытия"),
            &self.picks.discoveries.clone(),
        )
    }

    pub(super) fn interests(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        let n = self.picks.collections.len().min(FEATURED);
        if n == 0 {
            return y;
        }
        let y = self.section(ui, x, y, w, tr("По вашим интересам"), Page::Mixes);
        self.mix_cards(ui, x, y, w, 0..n)
    }

    fn same_mix(&self, mix: &Collection) -> bool {
        !self.player.wave
            && self.player.queue.as_slice() == mix.stations.as_ref()
            && self.player.current.id == mix.stations[self.player.index()].id
    }

    fn play_mix(&mut self, mix: &Collection) {
        if self.same_mix(mix) {
            self.player.toggle();
        } else {
            self.player.start(&mix.stations, 0, false);
        }
        self.boost = 1.;
    }

    fn mix_feature(&mut self, ui: &mut Ui, a: Rect, n: usize) {
        let index = self.offsets.get(CAROUSEL).copied().unwrap_or_default() % n;
        let mix = self.picks.collections[index].clone();
        let (title, img) = cover(mix.tag);
        let (w, h) = (a.width(), a.height());
        let pad = remap_clamp(w, 562.0..=1100.0, 20.0..=35.0);
        let left = a.left() + pad;
        let side = (h * 0.52).round();
        let sleeve = square(pos2(a.right() - pad - side, a.top() + h * 0.405), side);
        let room = sleeve.left() - left - 18.;
        fill(ui, a, 20., self.p.card);
        self.art.image(ui, &format!("genre_{img}.jpg"), a, 20.);
        let tone = hex(COLORS[mix.tag.bytes().map(usize::from).sum::<usize>() % COLORS.len()]);
        gradient(ui, a, 20., [5, 3], |u, v| {
            let ink = crate::paint::mix(hex(0x0d1124), tone, 0.5 * (1. - v) * (1. - u));
            fade(ink, 0.86 - 0.44 * u)
        });

        let eyebrow = pos2(left, a.top() + h * 0.16);
        icon(ui, eyebrow + vec2(9., 0.), i::DISC_3, 18., WHITE);
        text(
            ui,
            eyebrow + vec2(26., 0.),
            tr("Музыка для каждого дня"),
            14.,
            true,
            WHITE,
            room - 26.,
        );
        text(
            ui,
            pos2(left, a.top() + h * 0.36),
            tr(title),
            fluid_font(w, 562.0..=1050.0, 26.0..=42.0),
            true,
            WHITE,
            room,
        );
        let sample = mix
            .stations
            .iter()
            .take(3)
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join("   ·   ");
        text(
            ui,
            pos2(left, a.top() + h * 0.545),
            &sample,
            14.,
            false,
            WHITE,
            room,
        );

        // A station sleeve in front of a grooved record previews the first stream.
        let disc = sleeve.center() + vec2(side * 0.51, 0.);
        ui.painter()
            .circle_filled(disc, side * 0.485, hex(0x101118));
        for k in 0..12 {
            ui.painter().circle_stroke(
                disc,
                side * (0.214 + k as f32 * 0.022),
                (0.85, hex(0x303141)),
            );
        }
        ui.painter().circle_filled(disc, side * 0.18, self.p.accent);
        ui.painter().circle_filled(disc, 3.5, hex(0x171724));
        fill(ui, sleeve.expand(2.), 13., fade(WHITE, 0.55));
        self.logo(ui, &mix.stations[0], sleeve, 11.);

        let active = self.same_mix(&mix) && self.player.active();
        let row = a.bottom() - pad - 20.;
        if button(
            ui,
            r(left, row - 20., 124., 40.),
            if active { i::PAUSE } else { i::PLAY },
            if active {
                tr("Пауза")
            } else {
                tr("Слушать")
            },
            WHITE,
            hex(0x151423),
        ) {
            self.play_mix(&mix);
        }
        if button(
            ui,
            r(left + 136., row - 20., 144., 40.),
            i::SEARCH,
            tr("Открыть все"),
            Color32::from_black_alpha(122),
            WHITE,
        ) {
            self.go(search(mix.tag, title));
        }
        if n > 1 {
            let center = pos2(sleeve.center().x + side * 0.25, row);
            for j in 0..n {
                let x = center.x + (j as f32 - (n - 1) as f32 * 0.5) * 15.;
                ui.painter().circle_filled(
                    pos2(x, row),
                    3.5,
                    fade(WHITE, if j == index { 1. } else { 0.45 }),
                );
            }
            for (dx, icon, tip, step) in [
                (-53., i::CHEVRON_LEFT, tr("Назад"), n - 1),
                (53., i::CHEVRON_RIGHT, tr("Дальше"), 1),
            ] {
                let at = center + vec2(dx, 0.);
                fill(ui, square(at, 36.), 18., Color32::from_black_alpha(95));
                if ib(ui, at, icon, tip, WHITE, 36.) {
                    self.offsets.insert(CAROUSEL.into(), (index + step) % n);
                }
            }
        }
    }

    fn mix_cards(
        &mut self,
        ui: &mut Ui,
        x: f32,
        y: f32,
        w: f32,
        range: std::ops::Range<usize>,
    ) -> f32 {
        let (width, gap) = cells(w, 4, 16.);
        let h = (width * 0.66).clamp(124., 174.);
        let rows = range.len().div_ceil(4);
        for (j, index) in range.enumerate() {
            let a = r(
                x + (j % 4) as f32 * (width + gap),
                y + (j / 4) as f32 * (h + 14.),
                width,
                h,
            );
            if !ui.is_rect_visible(a) {
                continue;
            }
            let mix = self.picks.collections[index].clone();
            let (title, img) = cover(mix.tag);
            let active = self.same_mix(&mix) && self.player.active();
            let inset = remap_clamp(width, 130.0..=240.0, 10.0..=15.0);
            let play = square(a.right_top() + vec2(-inset - 17., inset + 17.), 34.);
            // The cover opens the full catalog. Only the round button starts a queue.
            let left = Rect::from_min_max(a.min, play.left_bottom() + vec2(-4., 4.));
            let bottom = Rect::from_min_max(a.left_top() + vec2(0., left.height()), a.max);
            let browse = target(ui, left, tr(title)).union(target(ui, bottom, tr(title)));
            let listen = target(
                ui,
                play,
                if active {
                    tr("Пауза")
                } else {
                    tr("Слушать")
                },
            );
            fill(ui, a, 15., self.p.card);
            self.art.image(ui, &format!("genre_{img}.jpg"), a, 15.);
            fill(
                ui,
                a,
                15.,
                Color32::from_black_alpha(if browse.hovered() { 82 } else { 122 }),
            );
            if active || browse.hovered() {
                border(
                    ui,
                    a,
                    15.,
                    if active {
                        self.p.accent
                    } else {
                        fade(WHITE, 0.68)
                    },
                );
            }
            let count = pos2(a.left() + inset, play.center().y);
            fill(
                ui,
                r(count.x, count.y - 12., 48., 24.),
                12.,
                Color32::from_black_alpha(130),
            );
            icon(ui, count + vec2(13., 0.), i::LIST_MUSIC, 15., WHITE);
            center(
                ui,
                count + vec2(32., 0.),
                &mix.stations.len().to_string(),
                13.,
                true,
                WHITE,
            );
            let accent = active || listen.hovered();
            ui.painter().circle_filled(
                play.center(),
                17.,
                if accent { self.p.accent } else { WHITE },
            );
            icon(
                ui,
                play.center(),
                if active { i::PAUSE } else { i::PLAY },
                18.,
                if accent { self.p.ink } else { hex(0x151423) },
            );

            let font = font(fluid_font(width, 130.0..=250.0, 14.5..=20.0), true);
            let mut job =
                text::LayoutJob::simple(tr(title).into(), font, WHITE, width - inset * 2.);
            job.wrap.max_rows = 2;
            let name = ui.painter().layout_job(job);
            ui.painter().galley(
                a.left_bottom() + vec2(inset, -inset - name.size().y),
                name,
                WHITE,
            );
            if browse.clicked() {
                self.go(search(mix.tag, title));
            } else if listen.clicked() {
                self.play_mix(&mix);
            }
        }
        y + rows as f32 * (h + 14.) + 12.
    }

    pub(super) fn decades(&mut self, ui: &mut Ui, x: f32, y: f32, w: f32) -> f32 {
        text(
            ui,
            pos2(x, y + 16.),
            tr("Хиты десятилетий"),
            22.,
            true,
            self.p.fg,
            w,
        );
        let (width, gap) = cells(w, 6, 14.);
        let h = (width * 0.63).clamp(82., 116.);
        for (j, decade) in ["60", "70", "80", "90", "2000", "2010"].iter().enumerate() {
            let a = r(x + j as f32 * (width + gap), y + 47., width, h);
            if !ui.is_rect_visible(a) {
                continue;
            }
            let label = msg("{}-е", &[&decade]);
            let resp = target(ui, a, &label);
            let tone = hex(COLORS[j]);
            gradient(ui, a, 13., [2, 2], |u, v| {
                mix(
                    tone,
                    hex(0x160d39),
                    0.11 * u + 0.29 * v + if resp.hovered() { 0. } else { 0.16 },
                )
            });
            // Two reels in a recessed tape window distinguish the decades from station art.
            let mid = pos2(a.center().x, a.top() + h * 0.66);
            let window = Rect::from_center_size(mid, vec2((width * 0.72).min(120.), h * 0.34));
            fill(ui, window, h * 0.17, Color32::from_black_alpha(130));
            fill(
                ui,
                Rect::from_center_size(mid, vec2(window.width() * 0.26, 4.)),
                2.,
                fade(WHITE, 0.62),
            );
            for direction in [-1., 1.] {
                let c = mid + vec2(direction * (window.width() * 0.5 - h * 0.17), 0.);
                ui.painter().circle_filled(c, h * 0.108, WHITE);
                ui.painter().circle_filled(c, h * 0.052, hex(0x222334));
            }
            center(
                ui,
                pos2(mid.x, a.top() + h * 0.27),
                &label,
                fluid_font(width, 85.0..=170.0, 17.0..=25.0),
                true,
                WHITE,
            );
            if resp.clicked() {
                self.go(search(&format!("{decade}s"), ""));
            }
        }
        y + 47. + h + 26.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quick_play_pauses_and_resumes_the_same_station_and_search_preserves_the_queue() {
        let ctx = Context::default();
        let mut app = Radio::init(&ctx, crate::model::Library::default(), false);
        let mix = app.picks.collections[0].clone();
        app.play_mix(&mix);
        assert!(app.player.active());
        assert_eq!(app.player.queue.as_slice(), mix.stations.as_ref());
        assert_eq!(app.player.current, mix.stations[0]);
        app.player.step(true);
        let next = app.player.current.clone();
        app.play_mix(&mix);
        assert!(!app.player.active());
        app.play_mix(&mix);
        assert!(app.player.active());
        assert_eq!(app.player.current, next);
        app.go(search(mix.tag, cover(mix.tag).0));
        assert!(mix.stations.iter().all(|s| app.matches.contains(s)));
        assert_eq!(app.player.current, next);
        assert_eq!(app.player.queue.as_slice(), mix.stations.as_ref());
    }
}
