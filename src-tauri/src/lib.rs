mod manager;
mod model;
mod native;
mod scheduling;
mod settings;
#[cfg(feature = "smoke")]
mod smoke;

use model::{local, Layout, Site, Snapshot};
use settings::{Preferences, SettingsStore};
use std::{
    fs,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Sender},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{
    ipc::Channel,
    webview::{NewWindowResponse, WebviewBuilder},
    window::WindowBuilder,
    Manager, State, WebviewUrl, WindowEvent, Wry,
};

type View = tauri::Webview<Wry>;
type Host = tauri::Window<Wry>;
type Updates = Channel<Snapshot>;
#[derive(Clone, Copy, Debug, PartialEq)]
struct Choice {
    site: Site,
    retry: bool,
}
enum Event {
    Connect(Updates),
    Select,
    Resize,
    Quit,
    Browser(Site, u64, native::Signal),
    OpenSettings(Sender<Result<(), &'static str>>),
    CloseSettings(Sender<Result<(), &'static str>>),
    #[cfg(feature = "smoke")]
    Inspect(Sender<smoke::Report>),
}

#[derive(Default)]
struct Pending {
    choice: Mutex<Option<Choice>>,
    resizing: AtomicBool,
    closing: AtomicBool,
}
#[derive(Clone)]
struct Control {
    tx: Sender<Event>,
    pending: Arc<Pending>,
}
impl Control {
    fn send(&self, event: Event) -> Result<(), &'static str> {
        if self.closed() {
            return Err("closing");
        }
        self.tx.send(event).map_err(|_| "closed")
    }
    fn choose(&self, site: Site, retry: bool) -> Result<(), &'static str> {
        let mut pending = self.pending.choice.lock().unwrap();
        if self.closed() {
            return Err("closing");
        }
        let wake = pending.is_none();
        *pending = Some(Choice {
            site,
            retry: retry || pending.is_some_and(|p| p.site == site && p.retry),
        });
        if wake {
            self.send(Event::Select)?;
        }
        Ok(())
    }
    fn closed(&self) -> bool {
        self.pending.closing.load(Ordering::Acquire)
    }
    fn superseded(&self, site: Site) -> bool {
        self.closed()
            || self
                .pending
                .choice
                .lock()
                .unwrap()
                .is_some_and(|c| c.site != site || c.retry)
    }
    fn quit(&self) {
        if !self.pending.closing.swap(true, Ordering::AcqRel) {
            let _ = self.tx.send(Event::Quit);
        }
    }
}

fn authorize(view: &View) -> Result<(), &'static str> {
    if view.label() == "shell" && view.url().is_ok_and(|url| local(&url)) {
        Ok(())
    } else {
        Err("denied")
    }
}
#[tauri::command]
async fn connect(
    webview: View,
    control: State<'_, Control>,
    store: State<'_, SettingsStore>,
    updates: Updates,
) -> Result<Preferences, &'static str> {
    authorize(&webview)?;
    #[cfg(feature = "smoke")]
    smoke::mark_startup("shell");
    control.send(Event::Connect(updates))?;
    Ok(store.current().unwrap_or_default())
}
#[tauri::command]
async fn select_site(
    webview: View,
    control: State<'_, Control>,
    site: Site,
) -> Result<(), &'static str> {
    authorize(&webview)?;
    control.choose(site, false)
}
#[tauri::command]
async fn retry_site(
    webview: View,
    control: State<'_, Control>,
    site: Site,
) -> Result<(), &'static str> {
    authorize(&webview)?;
    control.choose(site, true)
}
#[tauri::command]
async fn open_settings(webview: View, control: State<'_, Control>) -> Result<(), &'static str> {
    authorize(&webview)?;
    let (reply, answer) = mpsc::channel();
    control.send(Event::OpenSettings(reply))?;
    answer
        .recv_timeout(Duration::from_secs(4))
        .map_err(|_| "settings_timeout")?
}
#[tauri::command]
async fn close_settings(webview: View, control: State<'_, Control>) -> Result<(), &'static str> {
    authorize(&webview)?;
    let (reply, answer) = mpsc::channel();
    control.send(Event::CloseSettings(reply))?;
    answer
        .recv_timeout(Duration::from_secs(4))
        .map_err(|_| "settings_timeout")?
}
#[tauri::command]
async fn get_preferences(
    webview: View,
    store: State<'_, SettingsStore>,
) -> Result<Preferences, &'static str> {
    authorize(&webview)?;
    store.current()
}
#[tauri::command]
async fn save_preferences(
    webview: View,
    store: State<'_, SettingsStore>,
    preferences: Preferences,
) -> Result<Preferences, &'static str> {
    authorize(&webview)?;
    store.update(preferences)
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            connect,
            select_site,
            retry_site,
            open_settings,
            close_settings,
            get_preferences,
            save_preferences
        ])
        .setup(|app| {
            #[cfg(not(feature = "smoke"))]
            let root = app.path().app_local_data_dir()?;
            #[cfg(feature = "smoke")]
            let root = smoke::profile_root()?;
            let shell_dir = root.join("profiles/shell");
            fs::create_dir_all(&shell_dir)?;
            let (tx, rx) = mpsc::channel();
            let control = Control {
                tx,
                pending: Arc::default(),
            };
            let store = SettingsStore::new(root.clone());
            let theme = store.current().unwrap_or_default().theme;
            app.manage(store);
            app.manage(control.clone());
            let host = WindowBuilder::new(app, "host")
                .title("SocialDeck · 正在启动…")
                .inner_size(1440., 900.)
                .min_inner_size(960., 640.)
                .prevent_overflow()
                .center()
                .visible(false)
                .build()?;
            let bounds = Layout::new(host.inner_size()?, host.scale_factor()?)
                .ok_or("invalid size")?
                .bounds(true);
            let events = control.clone();
            host.on_window_event(move |event| match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    events.quit();
                }
                WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
                    if !events.pending.resizing.swap(true, Ordering::AcqRel) =>
                {
                    let _ = events.send(Event::Resize);
                }
                _ => {}
            });
            // Give the user a native frame while WebView2 initializes its first environment.
            let light = match theme {
                settings::Theme::Light => true,
                settings::Theme::Dark => false,
                settings::Theme::System => matches!(host.theme(), Ok(tauri::Theme::Light)),
            };
            let background = if light {
                tauri::window::Color(249, 251, 252, 255)
            } else {
                tauri::window::Color(20, 38, 55, 255)
            };
            let _ = host.set_background_color(Some(background));
            #[cfg(not(feature = "smoke"))]
            host.show()?;
            #[cfg(feature = "smoke")]
            smoke::mark_startup("frame");
            let rail = WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()))
                .data_directory(shell_dir)
                .background_color(background)
                .on_navigation(local)
                .on_new_window(|_, _| NewWindowResponse::Deny);
            let shell = host.add_child(rail, bounds.position, bounds.size)?;
            host.set_title("SocialDeck")?;
            #[cfg(feature = "smoke")]
            smoke::start(host.clone(), control.clone());
            std::thread::Builder::new()
                .name("view-manager".into())
                .spawn(move || {
                    manager::Manager::new(host, shell, root, control).run(rx);
                })?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("SocialDeck setup");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stale_views_never_win_over_retry_or_newer_request() {
        let (tx, _rx) = mpsc::channel();
        let ctl = Control {
            tx,
            pending: Arc::default(),
        };
        ctl.choose(Site::X, false).unwrap();
        assert!(!ctl.superseded(Site::X));
        assert!(ctl.superseded(Site::Whatsapp));
        ctl.choose(Site::X, true).unwrap();
        assert!(ctl.superseded(Site::X));
        ctl.quit();
        assert!(ctl.superseded(Site::Telegram));
    }
    #[test]
    fn coalesces_choices_and_stops_on_exit() {
        let (tx, rx) = mpsc::channel();
        let ctl = Control {
            tx,
            pending: Arc::default(),
        };
        for _ in 0..50 {
            for site in Site::ALL {
                ctl.choose(site, false).unwrap();
            }
        }
        assert!(matches!(rx.try_recv(), Ok(Event::Select)));
        assert!(rx.try_recv().is_err());
        assert_eq!(
            ctl.pending.choice.lock().unwrap().take().unwrap().site,
            Site::Telegram
        );
        ctl.quit();
        ctl.quit();
        assert!(ctl.choose(Site::X, false).is_err());
        assert!(matches!(rx.try_recv(), Ok(Event::Quit)));
        assert!(rx.try_recv().is_err());
    }
}
