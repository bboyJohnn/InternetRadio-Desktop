//! Windows shell integration. All menu and tray objects stay on the winit thread.
use eframe::egui;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use souvlaki::{MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, PlatformConfig};
use std::os::windows::io::{FromRawHandle, OwnedHandle};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::Duration;
use tray_icon::{
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
};
use windows_sys::{
    w,
    Win32::{
        Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HWND},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{
            FindWindowW, IsIconic, IsWindowVisible, KillTimer, PostMessageW, SetForegroundWindow,
            SetTimer, ShowWindow, ShowWindowAsync, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW,
            WM_PAINT,
        },
    },
};

const NAME: &str = "Internet Radio";
const BACKGROUND_TIMER: usize = 0x495252;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Show,
    Toggle,
    Play,
    Stop,
    Next,
    Prev,
    Lucky,
    Quit,
}

/// Called before opening the library, so a second launch cannot overwrite the running session.
pub fn single_instance(title: &str, portable: bool) -> bool {
    static INSTANCE: OnceLock<OwnedHandle> = OnceLock::new();
    let mutex = if portable {
        w!("Local\\com.tohn95.internetradio.desktop.rust.portable")
    } else {
        w!("Local\\com.tohn95.internetradio.desktop.rust")
    };
    // SAFETY: CreateMutexW returns either null or an owned kernel object handle.
    // The Local namespace is per interactive Windows session, with default ACLs.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, mutex) };
    if handle.is_null() {
        return true;
    }
    let already_open = unsafe { GetLastError() == ERROR_ALREADY_EXISTS };
    let guard = unsafe { OwnedHandle::from_raw_handle(handle) };
    if !already_open {
        let _ = INSTANCE.set(guard);
        return true;
    }

    // The first instance may still be creating its window. Use winit's class as
    // well as the caption so the older Electron app cannot intercept activation.
    let caption: Vec<u16> = title.encode_utf16().chain([0]).collect();
    for _ in 0..40 {
        let window = unsafe { FindWindowW(w!("Window Class"), caption.as_ptr()) };
        if !window.is_null() {
            restore(window);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn restore(hwnd: HWND) {
    if hwnd.is_null() {
        return;
    }
    // SAFETY: Win32 validates the opaque HWND. Asynchronous presentation also
    // works when asked to activate a window owned by the first process.
    unsafe {
        let mode = if IsIconic(hwnd) != 0 {
            SW_RESTORE
        } else {
            SW_SHOW
        };
        ShowWindowAsync(hwnd, mode);
        SetForegroundWindow(hwnd);
        PostMessageW(hwnd, WM_PAINT, 0, 0);
    }
}

// Hidden windows do not receive ordinary invalidation paints. Keep the sleep
// timer and reconnect logic running at a much lower rate than foreground UI.
unsafe extern "system" fn background_tick(hwnd: HWND, _: u32, timer: usize, _: u32) {
    // SAFETY: Windows supplies the timer's owning window on its UI thread.
    unsafe {
        if IsWindowVisible(hwnd) != 0 {
            KillTimer(hwnd, timer);
        } else {
            PostMessageW(hwnd, WM_PAINT, 0, 0);
        }
    }
}

struct Events {
    ctx: egui::Context,
    tx: mpsc::Sender<Command>,
    // Store the integer value from raw-window-handle. No pointer is dereferenced.
    window: isize,
}

impl Events {
    fn send(&self, command: Command) {
        if self.tx.send(command).is_err() {
            return;
        }
        let hwnd = self.window as HWND;
        if command == Command::Show {
            // Do not wait for poll() to make a hidden window visible.
            restore(hwnd);
        } else if !hwnd.is_null() {
            // SAFETY: queue a paint on the UI thread, never render in the callback.
            unsafe {
                PostMessageW(hwnd, WM_PAINT, 0, 0);
            }
        }
        self.ctx.request_repaint();
    }
}

struct Tray {
    icon: TrayIcon,
    status: MenuItem,
    toggle: MenuItem,
    commands: [(MenuItem, &'static str); 5],
}

impl Tray {
    fn new(events: &Arc<Events>) -> Option<Self> {
        let pixels = image::load_from_memory(include_bytes!("../assets/icon.png"))
            .ok()?
            .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
            .into_rgba8();
        let icon = Icon::from_rgba(pixels.into_raw(), 32, 32).ok()?;
        let status = MenuItem::new(NAME, false, None);
        let toggle = MenuItem::with_id("toggle", crate::i18n::native("Слушать"), true, None);
        let commands = [
            ("prev", "Предыдущая станция"),
            ("next", "Следующая станция"),
            ("lucky", "Случайная станция"),
            ("show", "Открыть Internet Radio"),
            ("quit", "Выход"),
        ]
        .map(|(id, key)| {
            (
                MenuItem::with_id(id, crate::i18n::native(key), true, None),
                key,
            )
        });
        let menu = Menu::with_items(&[
            &status,
            &PredefinedMenuItem::separator(),
            &toggle,
            &commands[0].0,
            &commands[1].0,
            &commands[2].0,
            &PredefinedMenuItem::separator(),
            &commands[3].0,
            &commands[4].0,
        ])
        .ok()?;

        // tray-icon stores its callbacks globally. Weak references prevent them
        // from keeping the egui context and a stale window alive after shutdown.
        let menu_events = Arc::downgrade(events);
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            let Some(events) = menu_events.upgrade() else {
                return;
            };
            let command = match event.id.as_ref() {
                "show" => Command::Show,
                "toggle" => Command::Toggle,
                "prev" => Command::Prev,
                "next" => Command::Next,
                "lucky" => Command::Lucky,
                "quit" => Command::Quit,
                _ => return,
            };
            events.send(command);
        }));
        let tray_events = Arc::downgrade(events);
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                if let Some(events) = tray_events.upgrade() {
                    match button {
                        MouseButton::Left => events.send(Command::Show),
                        MouseButton::Middle => events.send(Command::Toggle),
                        MouseButton::Right => {}
                    }
                }
            }
        }));
        let icon = TrayIconBuilder::new()
            .with_tooltip(NAME)
            .with_menu_on_left_click(false)
            .with_icon(icon)
            .with_menu(Box::new(menu))
            .build()
            .ok()?;
        Some(Self {
            icon,
            status,
            toggle,
            commands,
        })
    }

    fn update(&self, station: &str, title: &str, playing: bool) {
        let text = if title.is_empty() {
            station.to_owned()
        } else {
            format!("{station} — {title}")
        };
        // NOTIFYICONDATAW::szTip has room for 127 UTF-16 code units plus NUL.
        let mut units = 0;
        let tip: String = text
            .chars()
            .filter(|c| !c.is_control())
            .take_while(|c| {
                units += c.len_utf16();
                units <= 127
            })
            .collect();
        let _ = self.icon.set_tooltip(Some(&tip));
        self.status.set_text(tip.replace('&', "&&"));
        for (item, key) in &self.commands {
            item.set_text(crate::i18n::native(key));
        }
        self.toggle.set_text(crate::i18n::native(if playing {
            "Пауза"
        } else {
            "Слушать"
        }));
    }
}

fn media_controls(events: &Arc<Events>) -> Option<MediaControls> {
    let mut media = MediaControls::new(PlatformConfig {
        display_name: NAME,
        dbus_name: "InternetRadio",
        hwnd: Some(events.window as HWND),
    })
    .ok()?;
    let weak = Arc::downgrade(events);
    media
        .attach(move |event| {
            let Some(events) = weak.upgrade() else { return };
            let command = match event {
                MediaControlEvent::Play => Command::Play,
                MediaControlEvent::Pause | MediaControlEvent::Stop => Command::Stop,
                MediaControlEvent::Toggle => Command::Toggle,
                MediaControlEvent::Previous => Command::Prev,
                MediaControlEvent::Next => Command::Next,
                MediaControlEvent::Raise => Command::Show,
                MediaControlEvent::Quit => Command::Quit,
                _ => return,
            };
            events.send(command);
        })
        .ok()?;
    Some(media)
}

pub struct Desktop {
    events: Arc<Events>,
    rx: mpsc::Receiver<Command>,
    tray: Option<Tray>,
    media: Option<MediaControls>,
    last: Option<(String, String, bool, &'static str)>,
}

impl Desktop {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let window = match cc.window_handle().map(|h| h.as_raw()) {
            Ok(RawWindowHandle::Win32(handle)) => handle.hwnd.get(),
            _ => 0,
        };
        let (tx, rx) = mpsc::channel();
        let events = Arc::new(Events {
            ctx: cc.egui_ctx.clone(),
            tx,
            window,
        });
        let (tray, media) = if window == 0 {
            (None, None)
        } else {
            (Tray::new(&events), media_controls(&events))
        };
        Self {
            events,
            rx,
            tray,
            media,
            last: None,
        }
    }

    pub fn poll(&self) -> Option<Command> {
        self.rx.try_recv().ok()
    }

    pub fn has_tray(&self) -> bool {
        self.tray.is_some()
    }

    pub fn hide(&self) {
        let hwnd = self.events.window as HWND;
        if hwnd.is_null() {
            return;
        }
        // SAFETY: called on the window thread. Never hide without a working
        // tray icon or a background timer to keep playback controls available.
        unsafe {
            if self.has_tray() && SetTimer(hwnd, BACKGROUND_TIMER, 250, Some(background_tick)) != 0
            {
                ShowWindow(hwnd, SW_HIDE);
            } else {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
        }
    }

    pub fn show(&self) {
        restore(self.events.window as HWND);
        self.events.ctx.request_repaint();
    }

    pub fn metadata(&mut self, station: &str, title: &str, playing: bool) {
        let station = if station.is_empty() { NAME } else { station };
        if self.last.as_ref().is_some_and(|(s, t, p, l)| {
            s == station && t == title && *p == playing && *l == crate::i18n::current().code
        }) {
            return;
        }
        if let Some(tray) = &self.tray {
            tray.update(station, title, playing);
        }
        if let Some(media) = &mut self.media {
            let _ = media.set_metadata(MediaMetadata {
                title: Some(if title.is_empty() { station } else { title }),
                artist: Some(if title.is_empty() { NAME } else { station }),
                album: Some(NAME),
                ..MediaMetadata::default()
            });
            let _ = media.set_playback(if playing {
                MediaPlayback::Playing { progress: None }
            } else {
                MediaPlayback::Paused { progress: None }
            });
        }
        self.last = Some((
            station.to_owned(),
            title.to_owned(),
            playing,
            crate::i18n::current().code,
        ));
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        if self.events.window != 0 {
            // SAFETY: the timer belongs to the eframe window, not the tray's HWND.
            unsafe {
                KillTimer(self.events.window as HWND, BACKGROUND_TIMER);
            }
        }
    }
}
