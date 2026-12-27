//! WebKit as this app needs it: a tool that Flab shows can send nothing out, and its process has a
//! sandbox. If one of the settings can't be made, there is no window.
//!
//! What each of them closes was measured in `docs/experiments/0081-can-flab-be-a-desktop-app-with-tauri.md`.

use std::fs::{self, DirBuilder};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};

use javascriptcore::ValueExt;
use webkit2gtk::{
    MemoryPressureSettings, NetworkProxyMode, NetworkProxySettings, SettingsExt,
    UserContentManagerExt, WebContext, WebContextExt, WebView, WebViewExt, WebsiteDataManager,
    WebsiteDataManagerExt,
};

use crate::features::Filter;
use crate::memory::{Process, started};
use crate::{download, features, memory};

/// Something of WebKit that a tool could send data out with, past the page's policy.
struct Feature {
    /// Of its switch. Not every version has it, and the next one can have another name for it.
    name: &'static str,
    proof: Proof,
}

/// How the app knows that a feature is off where it has no switch.
#[derive(Clone, Copy)]
enum Proof {
    /// This is true in a page that has it, and never when it is switched off. So it is asked with a
    /// switch too, and shows that the switch works.
    Page(&'static str),
    /// The same, but some versions say that they have it also when it is switched off.
    PageWithoutSwitch(&'static str),
    /// No page can tell, but the filter stops it in the versions without a switch.
    Filter,
    /// Nothing tells. So without a switch there is no window.
    Nothing,
}

/// Which versions have which switch is in
/// `docs/experiments/0083-is-a-tool-contained-in-flabs-window.md`.
const FEATURES: &[Feature] = &[
    Feature {
        // Most distributions build WebKit without it, and then it has no switch either.
        name: "PeerConnection",
        proof: Proof::Page(
            "'RTCPeerConnection' in self || 'webkitRTCPeerConnection' in self || 'RTCDataChannel' in self",
        ),
    },
    Feature {
        name: "LinkPreconnect",
        proof: Proof::Page("document.createElement('link').relList.supports('preconnect')"),
    },
    Feature {
        // The answer of a server asks for it, so no page can see it.
        name: "LinkPreconnectEarlyHints",
        proof: Proof::Nothing,
    },
    Feature {
        name: "LinkPreload",
        proof: Proof::Page("document.createElement('link').relList.supports('preload')"),
    },
    Feature {
        name: "LinkPrefetch",
        proof: Proof::Page("document.createElement('link').relList.supports('prefetch')"),
    },
    Feature {
        name: "LinkDNSPrefetch",
        proof: Proof::Filter,
    },
    Feature {
        name: "SpeculationRulesPrefetch",
        proof: Proof::PageWithoutSwitch("HTMLScriptElement.supports('speculationrules')"),
    },
    Feature {
        name: "WebTransport",
        proof: Proof::Page("'WebTransport' in self"),
    },
    // What a tool keeps on a graphics card isn't in the size of its process, and not every driver
    // tells how much it is.
    Feature {
        // This one has a setting of its own instead.
        name: "WebGL",
        proof: Proof::Page(
            "['webgl', 'webgl2'].some((kind) => document.createElement('canvas').getContext(kind))",
        ),
    },
    Feature {
        name: "WebGPU",
        proof: Proof::Page("'gpu' in navigator"),
    },
];

/// A thing that every page has, under a name that no switch has: as if WebKit had renamed one.
#[cfg(feature = "automation")]
const RENAMED: Feature = Feature {
    name: "Renamed",
    proof: Proof::Page("'fetch' in self"),
};

fn features() -> impl Iterator<Item = &'static Feature> {
    #[cfg(feature = "automation")]
    let renamed = std::env::var_os("FLAB_APP_RENAMED").map(|_| &RENAMED);
    #[cfg(not(feature = "automation"))]
    let renamed = None;
    FEATURES.iter().chain(renamed)
}

/// WebKit looks a name up for a link with `rel=dns-prefetch`, whatever proxy a window has. For its
/// filter that is a ping, and no page or tool of Flab needs one.
const NO_PINGS: &str = r#"[
  {"trigger": {"url-filter": ".*", "resource-type": ["ping"]}, "action": {"type": "block"}}
]"#;

/// WebKit's network process ends when it has more than this, and a new one takes its place. Every
/// second WebKit looks.
const NETWORK_MB: u32 = 1024;

pub struct Engine {
    context: WebContext,
    filter: Filter,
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
    pub async fn new(storage: &Path, port: u16) -> Result<Self, String> {
        let mut private = DirBuilder::new();
        let made = private.recursive(true).mode(0o700).create(storage);
        made.map_err(|error| format!("{}: {error}", storage.display()))?;
        let filter = Filter::new(&storage.join("filter"), NO_PINGS).await?;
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
            filter,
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
    pub fn harden(&self, view: &WebView) -> Result<Questions, String> {
        let context = view.context();
        if context.as_ref() != Some(&self.context) {
            return Err("the window has another WebKit context".to_owned());
        }
        let settings = WebViewExt::settings(view).ok_or("WebKit has no settings")?;
        settings.set_enable_webrtc(false);
        settings.set_enable_media_stream(false);
        settings.set_enable_webgl(false);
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
        let mut questions = Vec::new();
        for feature in features() {
            let is_off = features::switch_off(&settings, feature.name);
            questions.extend(question(feature, is_off)?.map(|question| (feature, question)));
        }
        // Tauri's way from a page to its commands. WebKit gives the handler to every frame, so a tool
        // would have it too. The page needs no script of Tauri.
        let manager = view.user_content_manager();
        let manager = manager.ok_or("WebKit has no content manager")?;
        manager.unregister_script_message_handler("ipc");
        manager.remove_all_scripts();
        self.filter.add_to(&manager);
        Ok(Questions(questions))
    }
}

/// What a page of the window has to say no to, before anything of Flab is in it.
pub struct Questions(Vec<(&'static Feature, &'static str)>);

impl Questions {
    /// `view` shows a page of Flab's address with nothing in it.
    pub async fn ask(self, view: &WebView) -> Result<(), String> {
        for (feature, question) in self.0 {
            let name = feature.name;
            // Only a page that counts as secure has some of them.
            let question = format!("return isSecureContext ? {question} : null");
            let answer = view.call_async_javascript_function_future(&question, None, None, None);
            let answer = answer.await.map_err(|error| format!("{name}: {error}"))?;
            if !answer.is_boolean() {
                return Err(format!("nobody knows whether this WebKit has {name}"));
            }
            if answer.to_boolean() {
                return Err(format!(
                    "this WebKit has {name}, and it can't be turned off"
                ));
            }
        }
        Ok(())
    }
}

/// What to ask a page about a feature, if anything. `is_off` is what its switch says, if it has one.
fn question(feature: &Feature, is_off: Option<bool>) -> Result<Option<&'static str>, String> {
    let name = feature.name;
    match (is_off, feature.proof) {
        (Some(false), _) => Err(format!("this WebKit doesn't switch {name} off")),
        (_, Proof::Page(question)) | (None, Proof::PageWithoutSwitch(question)) => {
            Ok(Some(question))
        }
        (Some(true), _) | (None, Proof::Filter) => Ok(None),
        (None, Proof::Nothing) => Err(format!("this WebKit has no switch to turn {name} off")),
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
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_feature_without_a_switch_needs_a_proof_that_it_is_not_there() {
        let of = |proof| Feature { name: "It", proof };
        let page = of(Proof::Page("is it there"));
        let only = of(Proof::PageWithoutSwitch("is it there"));
        assert_eq!(question(&page, Some(true)), Ok(Some("is it there")));
        assert_eq!(question(&page, None), Ok(Some("is it there")));
        assert_eq!(question(&only, Some(true)), Ok(None));
        assert_eq!(question(&only, None), Ok(Some("is it there")));
        assert_eq!(question(&of(Proof::Filter), None), Ok(None));
        assert_eq!(question(&of(Proof::Nothing), Some(true)), Ok(None));
        assert!(question(&of(Proof::Nothing), None).is_err());
        for proof in [page.proof, only.proof, Proof::Filter, Proof::Nothing] {
            assert!(question(&of(proof), Some(false)).is_err());
        }
    }
}

#[cfg(feature = "automation")]
pub mod automation {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::time::Duration;

    use gtk::glib::{self, MainContext};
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

    /// For the tests, which can't know where a button is: the first one of each bar is pressed after a
    /// second.
    pub fn press(buttons: usize, pressed: impl Fn(usize) + 'static) -> impl Fn(usize) {
        let pressed = Rc::new(pressed);
        if buttons > 0 && std::env::var_os("FLAB_APP_PRESS").is_some() {
            let pressed = pressed.clone();
            glib::timeout_add_local_once(Duration::from_secs(1), move || pressed(0));
        }
        move |button| pressed(button)
    }

    pub fn steer(view: &WebView) {
        VIEW.with_borrow_mut(|steered| {
            steered.get_or_insert_with(|| view.clone());
        });
    }
}
