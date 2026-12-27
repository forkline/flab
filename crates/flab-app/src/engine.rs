//! WebKit as this app needs it: a tool that Flab shows can send nothing out, and its process has a
//! sandbox. If one of the settings can't be made, there is no window.
//!
//! What each of them closes was measured in `docs/experiments/0081-can-flab-be-a-desktop-app-with-tauri.md`.

use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use webkit2gtk::{
    MemoryPressureSettings, NetworkProxyMode, NetworkProxySettings, SettingsExt,
    UserContentManagerExt, WebContext, WebContextExt, WebView, WebViewExt, WebsiteDataManager,
    WebsiteDataManagerExt,
};

use crate::memory::{Process, started};
use crate::{download, features, memory};

/// All of them are in WebKitGTK 2.42 and later.
const HAS_TO_BE_OFF: [&str; 4] = [
    "PeerConnection",
    "LinkPreconnect",
    "LinkPreconnectEarlyHints",
    "LinkPreload",
];
/// Some versions have these.
const OFF_WHERE_IT_IS: [&str; 4] = [
    "LinkPrefetch",
    "LinkDNSPrefetch",
    "SpeculationRulesPrefetch",
    "WebTransport",
];

/// WebKit's network process ends when it has more than this, and a new one takes its place. Every
/// second WebKit looks.
const NETWORK_MB: u32 = 1024;

pub struct Engine {
    context: WebContext,
    manager: WebsiteDataManager,
    port: SharedPort,
}

/// Flab's port, for those that ask on another thread or later.
#[derive(Clone)]
pub struct SharedPort(Arc<AtomicU16>);

impl SharedPort {
    pub fn get(&self) -> u16 {
        self.0.load(Ordering::Relaxed)
    }
}

impl Engine {
    /// `storage` is where WebKit keeps the key of the page. Only this user can look into it.
    pub fn new(storage: &Path, port: u16) -> Result<Self, String> {
        let mut private = DirBuilder::new();
        let made = private.recursive(true).mode(0o700).create(storage);
        made.map_err(|error| format!("{}: {error}", storage.display()))?;
        let mut memory = MemoryPressureSettings::new();
        memory.set_memory_limit(network_mb());
        memory.set_kill_threshold(1.0);
        memory.set_poll_interval(1.0);
        WebsiteDataManager::set_memory_pressure_settings(&mut memory);
        let storage = storage.to_string_lossy();
        let manager = WebsiteDataManager::builder()
            .base_data_directory(&*storage)
            .base_cache_directory(&*storage)
            .build();
        // A context of the app's own, because the sandbox has to be on before anything runs in it, and
        // Tauri gives its context only afterwards.
        let context = WebContext::builder().website_data_manager(&manager).build();
        context.set_sandbox_enabled(true);
        if !context.is_sandbox_enabled() {
            return Err("WebKit doesn't switch its sandbox on".to_owned());
        }
        download::ask_where(&context);
        let engine = Self {
            context,
            manager,
            port: SharedPort(Arc::new(AtomicU16::new(port))),
        };
        engine.only_reach(port);
        #[cfg(feature = "automation")]
        automation::allow(&engine.context);
        Ok(engine)
    }

    /// Everything but Flab's own port goes to a proxy that isn't there. Names aren't looked up either.
    pub fn only_reach(&self, port: u16) {
        self.port.0.store(port, Ordering::Relaxed);
        let hosts = ["localhost", "127.0.0.1", "[::1]"].map(|host| format!("{host}:{port}"));
        self.reach(&[&*hosts[0], &*hosts[1], &*hosts[2]]);
    }

    /// For as long as there is no Flab: another program can have its port. See
    /// `docs/decisions/0027-signing-in-a-page.md`.
    pub fn reach_nothing(&self) {
        self.reach(&[]);
    }

    /// WebKit ends every connection that it has with this, also those that it keeps for later.
    fn reach(&self, hosts: &[&str]) {
        let mut proxy = NetworkProxySettings::new(Some("http://127.0.0.1:9"), hosts);
        self.manager
            .set_network_proxy_settings(NetworkProxyMode::Custom, Some(&mut proxy));
    }

    pub fn port(&self) -> SharedPort {
        self.port.clone()
    }

    /// A view for Tauri to relate the one of a window to, which brings it into this context. Each
    /// window gets another one, so that each has a process of its own.
    pub fn relative(&self) -> WebView {
        #[cfg(feature = "automation")]
        return automation::relative(&self.context);
        #[cfg(not(feature = "automation"))]
        WebView::with_context(&self.context)
    }

    /// Makes the settings of one window, before it shows anything.
    pub fn harden(&self, view: &WebView) -> Result<(), String> {
        let context = view.context();
        if context.as_ref() != Some(&self.context) {
            return Err("the window has another WebKit context".to_owned());
        }
        let settings = WebViewExt::settings(view).ok_or("WebKit has no settings")?;
        settings.set_enable_webrtc(false);
        settings.set_enable_media_stream(false);
        #[allow(deprecated)]
        settings.set_enable_dns_prefetching(false);
        settings.set_enable_developer_extras(false);
        settings.set_user_agent_with_application_details(
            Some("FlabApp"),
            Some(env!("CARGO_PKG_VERSION")),
        );
        if settings.enables_webrtc() || settings.enables_media_stream() {
            return Err("this WebKit doesn't switch WebRTC off".to_owned());
        }
        for name in HAS_TO_BE_OFF {
            if features::switch_off(&settings, name) != Some(true) {
                return Err(format!("this WebKit has no switch to turn {name} off"));
            }
        }
        for name in OFF_WHERE_IT_IS {
            if features::switch_off(&settings, name) == Some(false) {
                return Err(format!("this WebKit doesn't switch {name} off"));
            }
        }
        // Tauri's way from a page to its commands. WebKit gives the handler to every frame, so a tool
        // would have it too. The page needs no script of Tauri.
        let manager = view.user_content_manager();
        let manager = manager.ok_or("WebKit has no content manager")?;
        manager.unregister_script_message_handler("ipc");
        manager.remove_all_scripts();
        Ok(())
    }
}

fn network_mb() -> u32 {
    let given = memory::given("FLAB_APP_NETWORK_MB");
    given
        .and_then(|limit| limit.try_into().ok())
        .unwrap_or(NETWORK_MB)
}

/// Every process that runs a page of this app. It is an error if one isn't in WebKit's sandbox. In
/// some containers WebKit leaves it out without a word, so this looks at the processes themselves.
pub fn pages() -> Result<Vec<Process>, String> {
    let missing = "WebKit's sandbox doesn't work here";
    let read = |pid: u32, name: &str| fs::read_to_string(format!("/proc/{pid}/{name}")).ok();
    let files = |pid: u32| fs::read_link(format!("/proc/{pid}/ns/mnt")).ok();
    let mut all = Vec::new();
    for entry in fs::read_dir("/proc").into_iter().flatten().flatten() {
        let pid = entry.file_name().to_str().and_then(|pid| pid.parse().ok());
        // The name is in parentheses and can have any character. The parent is the second after it.
        let Some((pid, stat)) = pid.and_then(|pid| Some((pid, read(pid, "stat")?))) else {
            continue;
        };
        let Some((start, rest)) = stat.rsplit_once(") ") else {
            continue;
        };
        let parent = rest.split(' ').nth(1).and_then(|pid| pid.parse().ok());
        let is_page = start.contains("(WebKitWebProces");
        all.push((
            pid,
            parent.unwrap_or(0),
            is_page,
            started(&stat).unwrap_or(0),
        ));
    }
    let own: Option<PathBuf> = files(std::process::id());
    let is_mine = |mut pid: u32| {
        // As many steps as there are processes, in case the list changed while it was read.
        for _ in 0..all.len() {
            match all.iter().find(|(one, ..)| *one == pid) {
                Some((_, parent, ..)) if *parent == std::process::id() => return true,
                Some((_, parent, ..)) => pid = *parent,
                None => return false,
            }
        }
        false
    };
    let mut pages = Vec::new();
    for (pid, .., started) in all
        .iter()
        .filter(|(pid, _, is_page, _)| *is_page && is_mine(*pid))
    {
        let Some(status) = read(*pid, "status") else {
            // It ended meanwhile.
            continue;
        };
        if status.contains("\nState:\tZ") {
            continue;
        }
        let has_filter = status
            .lines()
            .any(|line| line.split_whitespace().eq(["Seccomp:", "2"]));
        let own_files = files(*pid).is_some_and(|files| Some(files) != own);
        if !has_filter || !own_files {
            return Err(missing.to_owned());
        }
        pages.push(Process {
            pid: *pid,
            started: *started,
        });
    }
    if pages.is_empty() {
        return Err(format!("{missing}: its process isn't there"));
    }
    Ok(pages)
}

/// For the checks of what a tool can send out. See the feature in `Cargo.toml`.
#[cfg(feature = "automation")]
pub mod automation {
    use std::cell::RefCell;

    use gtk::glib::MainContext;
    use webkit2gtk::{ApplicationInfo, AutomationSessionExt, WebContext, WebContextExt, WebView};

    thread_local!(static VIEW: RefCell<Option<WebView>> = const { RefCell::new(None) });

    /// The driver only sees what is allowed as soon as WebKit runs, and asks for the window at once.
    pub fn allow(context: &WebContext) {
        context.set_automation_allowed(true);
        context.connect_automation_started(|_, session| {
            session.set_application_info(&ApplicationInfo::new());
            session.connect_create_web_view(None, |_| {
                loop {
                    if let Some(view) = VIEW.with_borrow(Clone::clone) {
                        return view;
                    }
                    MainContext::default().iteration(true);
                }
            });
        });
    }

    pub fn relative(context: &WebContext) -> WebView {
        WebView::builder()
            .web_context(context)
            .is_controlled_by_automation(true)
            .build()
    }

    pub fn steer(view: &WebView) {
        VIEW.with_borrow_mut(|steered| {
            steered.get_or_insert_with(|| view.clone());
        });
    }
}
