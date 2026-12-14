pub const NAME: &str = "Internet Radio";
mod app;
mod art;
mod audience;
mod audio;
mod catalog;
mod chrome;
mod covers;
mod desktop;
mod dialogs;
mod feed;
mod glyphs;
mod i18n;
mod icons;
#[cfg(test)]
mod interaction;
mod layout;
mod manage;
mod model;
mod paint;
mod player;
mod playlists;
mod recommend;
#[cfg(test)]
mod snapshot;
mod zoom;

use eframe::egui;
pub fn run() -> eframe::Result<()> {
    let portable = model::is_portable();
    let title = if portable {
        "Internet Radio Portable"
    } else {
        NAME
    };
    if !desktop::single_instance(title, portable) {
        return Ok(());
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1320., 884.])
            .with_min_inner_size([860., 590.])
            .with_decorations(false)
            .with_icon(
                eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).unwrap(),
            ),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        title,
        options,
        Box::new(|cc| Ok(Box::new(app::Radio::new(cc)))),
    )
}
