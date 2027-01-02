mod deck;
mod gmail_theme;
pub mod mail;
pub mod mail_accounts;
pub mod mail_client;
pub mod mail_credentials;
#[cfg(test)]
mod mail_mock;
pub mod mail_storage;
pub mod mail_workspace;
mod manager;
mod memory;
mod model;
mod native;
mod notifications;
mod scheduling;
mod settings;
mod shared_env;
#[cfg(feature = "smoke")]
mod smoke;
mod snippets;
mod storage;
mod transfers;
mod transition;
mod workspace;

use model::{local, Layout, Site, Snapshot};
use settings::{Preferences, SettingsStore};
use std::{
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
    Browser(workspace::WorkspaceId, Site, u64, native::Signal),
    RestorePeer(workspace::WorkspaceId, Site, u64),
    WebNotice(
        workspace::WorkspaceId,
        Site,
        u64,
        notifications::web::Notice,
    ),
    MailProgress(notifications::Progress),
    Notifications(
        workspace::WorkspaceId,
        notifications::Action,
        Sender<Result<notifications::Status, &'static str>>,
    ),
    MailAccounts(
        workspace::WorkspaceId,
        Box<mail_accounts::Action>,
        Sender<Result<mail_accounts::State, &'static str>>,
    ),
    MailResult(
        workspace::WorkspaceId,
        u64,
        Box<Result<mail_accounts::State, &'static str>>,
        Sender<Result<mail_accounts::State, &'static str>>,
    ),
    MailWorkspace(
        workspace::WorkspaceId,
        Box<mail_workspace::Action>,
        Sender<Result<mail_workspace::Response, &'static str>>,
    ),
    MailWorkspaceResult(
        workspace::WorkspaceId,
        u64,
        Box<Result<mail_workspace::Response, &'static str>>,
        Sender<Result<mail_workspace::Response, &'static str>>,
    ),
    RefreshGmailTheme,
    WebmailShortcut(Site),
    WebmailExternal(tauri::Url),
    WebmailSignal(workspace::WorkspaceId, u64, native::Signal),
    ExternalLink(tauri::Url),
    Deck(
        workspace::WorkspaceId,
        Option<Site>,
        deck::Action,
        Sender<Result<(), &'static str>>,
    ),
    Workspace(
        workspace::Action,
        Sender<Result<workspace::State, &'static str>>,
    ),
    Snippets(
        workspace::WorkspaceId,
        snippets::Action,
        Sender<Result<snippets::State, &'static str>>,
    ),
    OpenSettings(Sender<Result<(), &'static str>>),
    CloseSettings(Sender<Result<(), &'static str>>),
    OpenMail(Sender<Result<(), &'static str>>),
    CloseMail(Sender<Result<(), &'static str>>),
    #[cfg(feature = "smoke")]
    Inspect(Sender<smoke::Report>),
}

#[derive(Default)]
struct Pending {
    switching: AtomicBool,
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
        if self.pending.switching.load(Ordering::Acquire) {
            return Err("switching");
        }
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

fn external_link_url(raw: &str) -> Option<tauri::Url> {
    if raw.chars().any(char::is_control) {
        return None;
    }
    let url = tauri::Url::parse(raw.trim()).ok()?;
    (url.scheme() == "https"
        && url.domain().is_some_and(|domain| domain.contains('.'))
        && url.username().is_empty()
        && url.password().is_none())
    .then_some(url)
}

// The view manager owns native state. Never block a Tauri async worker on its replies.
impl Control {
    async fn request<T: Send + 'static>(
        &self,
        event: impl FnOnce(Sender<Result<T, &'static str>>) -> Event,
    ) -> Result<T, &'static str> {
        let (reply, answer) = mpsc::channel();
        self.send(event(reply))?;
        tauri::async_runtime::spawn_blocking(move || answer.recv().unwrap_or(Err("closed")))
            .await
            .map_err(|_| "closed")?
    }

    async fn panel(
        &self,
        event: fn(Sender<Result<(), &'static str>>) -> Event,
        timeout: &'static str,
    ) -> Result<(), &'static str> {
        let (reply, answer) = mpsc::channel();
        self.send(event(reply))?;
        let deadline = std::time::Instant::now() + Duration::from_secs(4);
        tauri::async_runtime::spawn_blocking(move || {
            answer
                .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                .map_err(|_| timeout)?
        })
        .await
        .map_err(|_| "closed")?
    }
}

#[tauri::command]
async fn deck_action(
    webview: View,
    control: State<'_, Control>,
    workspace: workspace::WorkspaceId,
    active: Option<Site>,
    action: deck::Action,
) -> Result<(), &'static str> {
    authorize(&webview)?;
    control
        .request(|reply| Event::Deck(workspace, active, action, reply))
        .await
}
#[tauri::command]
async fn snippets_action(
    webview: View,
    control: State<'_, Control>,
    workspace: workspace::WorkspaceId,
    action: snippets::Action,
) -> Result<snippets::State, &'static str> {
    authorize(&webview)?;
    control
        .request(|reply| Event::Snippets(workspace, action, reply))
        .await
}

#[tauri::command]
fn copy_text(webview: View, text: String) -> Result<(), &'static str> {
    authorize(&webview)?;
    snippets::copy_text(&text)
}
#[tauri::command]
async fn mail_accounts_action(
    webview: View,
    control: State<'_, Control>,
    workspace: workspace::WorkspaceId,
    action: mail_accounts::Action,
) -> Result<mail_accounts::State, &'static str> {
    authorize(&webview)?;
    control
        .request(|reply| Event::MailAccounts(workspace, Box::new(action), reply))
        .await
}
#[tauri::command]
async fn notification_action(
    webview: View,
    control: State<'_, Control>,
    workspace: workspace::WorkspaceId,
    action: notifications::Action,
) -> Result<notifications::Status, &'static str> {
    authorize(&webview)?;
    control
        .request(|reply| Event::Notifications(workspace, action, reply))
        .await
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
async fn mail_workspace_action(
    webview: View,
    control: State<'_, Control>,
    workspace: workspace::WorkspaceId,
    action: mail_workspace::Action,
) -> Result<mail_workspace::Response, &'static str> {
    authorize(&webview)?;
    control
        .request(|reply| Event::MailWorkspace(workspace, Box::new(action), reply))
        .await
}
#[tauri::command]
async fn open_settings(webview: View, control: State<'_, Control>) -> Result<(), &'static str> {
    authorize(&webview)?;
    control.panel(Event::OpenSettings, "settings_timeout").await
}
#[tauri::command]
async fn close_settings(webview: View, control: State<'_, Control>) -> Result<(), &'static str> {
    authorize(&webview)?;
    control
        .panel(Event::CloseSettings, "settings_timeout")
        .await
}
#[tauri::command]
async fn open_mail(
    webview: View,
    control: State<'_, Control>,
    wait_for_view: Option<bool>,
) -> Result<(), &'static str> {
    authorize(&webview)?;
    // Switching within the Mail panel produces no panel change in the snapshot.
    // Wait for the manager's actual result, not a timeout that leaves it running.
    if wait_for_view == Some(true) {
        return control.request(Event::OpenMail).await;
    }
    control.panel(Event::OpenMail, "mail_timeout").await
}
#[tauri::command]
async fn close_mail(webview: View, control: State<'_, Control>) -> Result<(), &'static str> {
    authorize(&webview)?;
    control.panel(Event::CloseMail, "mail_timeout").await
}
#[tauri::command]
async fn open_external_link(
    webview: View,
    control: State<'_, Control>,
    url: String,
) -> Result<(), &'static str> {
    authorize(&webview)?;
    let url = external_link_url(&url).ok_or("invalid_url")?;
    control.send(Event::ExternalLink(url))?;
    Ok(())
}
#[tauri::command]
async fn get_preferences(
    webview: View,
    store: State<'_, SettingsStore>,
) -> Result<Preferences, &'static str> {
    authorize(&webview)?;
    let prefs = store.reload()?;
    let _ = webview.state::<Control>().send(Event::RefreshGmailTheme);
    Ok(prefs)
}
#[tauri::command]
async fn save_preferences(
    webview: View,
    store: State<'_, SettingsStore>,
    preferences: Preferences,
) -> Result<Preferences, &'static str> {
    authorize(&webview)?;
    let saved = store.change(|current| current.theme = preferences.theme)?;
    let _ = webview.state::<Control>().send(Event::RefreshGmailTheme);
    Ok(saved)
}

#[tauri::command]
async fn workspace_action(
    webview: View,
    control: State<'_, Control>,
    action: workspace::Action,
) -> Result<workspace::State, &'static str> {
    authorize(&webview)?;
    let control = control.inner().clone();
    tauri::async_runtime::spawn_blocking(move || control.workspace(action))
        .await
        .map_err(|_| "closed")?
}
impl Control {
    fn workspace(&self, action: workspace::Action) -> Result<workspace::State, &'static str> {
        let (reply, answer) = mpsc::channel();
        self.send(Event::Workspace(action, reply))?;
        answer.recv().map_err(|_| "closed")?
    }
}

fn confirm_recovery() -> bool {
    #[cfg(feature = "smoke")]
    {
        false
    }
    #[cfg(not(feature = "smoke"))]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONWARNING, MB_YESNO,
        };
        let message = windows_core::w!("空间索引损坏或缺失。是否保留损坏文件并恢复上一份有效索引？最近的变更可能不可见。选择否将退出。");
        MessageBoxW(
            std::ptr::null_mut(),
            message.as_ptr(),
            windows_core::w!("SocialDeck").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_ICONWARNING,
        ) == IDYES
    }
}

fn startup_error(message: &str) -> ! {
    #[cfg(not(feature = "smoke"))]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
        let text: Vec<_> = message.encode_utf16().chain([0]).collect();
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            windows_core::w!("SocialDeck").as_ptr(),
            MB_ICONERROR,
        );
    }
    #[cfg(feature = "smoke")]
    eprintln!("{message}");
    std::process::exit(2)
}

pub fn run() {
    let context = tauri::generate_context!();
    native::set_shell_identity(&context.config().identifier);
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            connect,
            select_site,
            retry_site,
            open_settings,
            close_settings,
            open_mail,
            close_mail,
            open_external_link,
            get_preferences,
            save_preferences,
            deck_action,
            snippets_action,
            copy_text,
            mail_accounts_action,
            mail_workspace_action,
            notification_action,
            workspace_action
        ])
        .setup(|app| {
            #[cfg(not(feature = "smoke"))]
            let root = app.path().app_local_data_dir()?;
            #[cfg(feature = "smoke")]
            let root = smoke::profile_root()?;
            let instance = match storage::Instance::claim(&root) {
                Ok(Some(instance)) => instance,
                Ok(None) => std::process::exit(0),
                Err(_) => startup_error("无法独占或写入数据目录。请检查权限和目录位置，再重新启动。"),
            };
            let legacy = ["last-site", "settings.json", "profiles"].iter().any(|name| root.join(name).exists());
            let shell_dir = storage::preflight(&root).unwrap_or_else(|_| {
                startup_error("数据目录存在冲突、联接或不可写。已停止加载，请检查目录后重试。")
            });
            // Opt-in: one shared WebView2 environment + a Named Profile per
            // workspace × site. Default remains one environment per profile.
            if shared_env::enabled() {
                let shared = storage::verified_dir(&root, &["shared-env"]).unwrap_or_else(|_| {
                    startup_error("共享 WebView2 数据目录存在冲突、联接或不可写。已停止加载。")
                });
                shared_env::init(shared);
            }
            let index = workspace::Index::open(&root, legacy).or_else(|error| {
                if error.kind() == std::io::ErrorKind::InvalidData {
                    workspace::Index::recover(&root, confirm_recovery)
                } else { Err(error) }
            }).unwrap_or_else(|_| startup_error("空间索引无法安全打开。已停止加载，请检查目录权限或从备份恢复索引。"));
            let (tx, rx) = mpsc::channel();
            let control = Control {
                tx,
                pending: Arc::default(),
            };
            let store = SettingsStore::open(root.clone(), index.legacy);
            let theme = store.current().unwrap_or_default().theme;
            #[cfg(feature = "smoke")]
            smoke::mark_startup("preflight_done");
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
            native::set_taskbar_icon(&host);
            let bounds = Layout::new(host.inner_size()?, host.scale_factor()?)
                .ok_or("invalid size")?
                .full();
            let events = control.clone();
            let tray_host = host.clone();
            host.on_window_event(move |event| match event {
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    transition::cancel();
                    if std::env::var("SOCIALDECK_TRAY").as_deref() == Ok("1") {
                        let _ = tray_host.hide();
                        return;
                    }
                    events.quit();
                }
                WindowEvent::ThemeChanged(_) => {
                    let _ = events.send(Event::RefreshGmailTheme);
                }
                WindowEvent::Moved(_) => transition::follow_owner(),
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
            let shell_path = shell_dir.path.clone();
            #[cfg(feature = "smoke")]
            let shell_path = if std::env::args().any(|s| s == "bad-shell") {
                root.join("deliberate-shell-mismatch")
            } else { shell_path };
            let rail = WebviewBuilder::new("shell", WebviewUrl::App("index.html".into()))
                .data_directory(shell_path)
                .additional_browser_args(&memory::shell_args())
                .background_color(background)
                .on_navigation(local)
                .on_new_window(|_, _| NewWindowResponse::Deny);
            let shell = host.add_child(rail, bounds.position, bounds.size).unwrap_or_else(|_| {
                startup_error("侧栏无法启动，请检查 WebView2 与目录权限后重试。")
            });
            if !native::verified(&shell, shell_dir.id, true) {
                startup_error("侧栏实际数据目录核验失败，已禁止所有站点联网。请检查 WebView2 数据目录设置后重试。")
            }
            #[cfg(feature = "smoke")]
            smoke::mark_startup("shell_ready");
            app.manage(shell_dir);
            instance.listen(host.clone());
            host.set_title("SocialDeck")?;
            #[cfg(feature = "smoke")]
            smoke::start(host.clone(), control.clone());
            std::thread::Builder::new()
                .name("view-manager".into())
                .spawn(move || {
                    manager::Manager::new(host, shell, root, control, index).run(rx);
                })?;
            Ok(())
        })
        .run(context)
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
            Site::Muse
        );
        ctl.quit();
        ctl.quit();
        assert!(ctl.choose(Site::X, false).is_err());
        assert!(matches!(rx.try_recv(), Ok(Event::Quit)));
        assert!(rx.try_recv().is_err());
    }
    #[test]
    fn external_link_url_only_accepts_https_without_credentials() {
        assert!(external_link_url("https://example.org/mail?q=1").is_some());
        for bad in [
            "http://example.org/",
            "javascript:alert(1)",
            "https://user@example.org/",
            "https://user:pass@example.org/",
            "https://example.org/\n",
            "https:///missing-host",
        ] {
            assert!(external_link_url(bad).is_none(), "{bad}");
        }
    }
}
