//! Windows input method (TSF text service) for Burmify.
//!
//! Windows loads this DLL into every app that receives text. It translates
//! TSF key events into calls to `burmify_core::Session`, shows the
//! highlighted candidate as an inline composition, and draws a candidate
//! window. All input behaviour lives in `core`.
//!
//! Layout:
//! * `dll`        – DLL entry points, class factory, (un)registration
//! * `service`    – the text service: activation, key handling, composition
//! * `candidates` – the candidate popup window
//! * `keys`       – virtual-key → engine key translation
//! * `display`    – display attributes (how the unfinished text is underlined)
//!
//! On non-Windows targets this crate is empty, so `cargo test --workspace`
//! still works on Linux.
#![cfg(windows)]
#![allow(non_snake_case)]

mod candidates;
mod display;
mod dll;
mod keys;
mod purpose;
mod service;

use std::sync::Mutex;

use burmify_core::{Engine, Settings, UserFiles};
use windows::core::GUID;

/// COM class of the text service.
pub const CLSID_TEXT_SERVICE: GUID = GUID::from_u128(0x4B12B5DC_EA9E_49DD_91E4_B503FBA309BD);
/// TSF language profile under Burmese.
pub const GUID_PROFILE: GUID = GUID::from_u128(0x8BF9E0DA_8649_4EC8_B421_D9DFDCD593F2);
/// Burmese (Myanmar): MAKELANGID(LANG_BURMESE, SUBLANG_DEFAULT).
pub const LANGID_BURMESE: u16 = 0x0455;
pub const DESCRIPTION: &str = "Burmese (Burmify)";

/// One engine (dictionary + learned words) per process, shared by every text
/// field, with the user's files in `%APPDATA%\Burmify`.
struct Store {
    engine: Engine,
    files: Option<UserFiles>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let store = guard.get_or_insert_with(|| {
        let mut engine = Engine::new();
        let mut files = UserFiles::default_dir().map(UserFiles::new);
        if let Some(f) = files.as_mut() {
            f.refresh(&mut engine);
        }
        Store { engine, files }
    });
    f(store)
}

pub(crate) fn with_engine<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    with_store(|s| f(&mut s.engine))
}

/// The settings file, re-read whenever its modification time changes.
static SETTINGS: Mutex<Option<(Option<std::time::SystemTime>, Settings)>> = Mutex::new(None);

/// Current settings (`%APPDATA%\Burmify\settings.toml`). Cheap: one file
/// stat, and a read only after the settings app saved a change.
pub(crate) fn settings() -> Settings {
    let path = Settings::default_path();
    let stamp = path
        .as_ref()
        .and_then(|p| std::fs::metadata(p).ok())
        .and_then(|m| m.modified().ok());
    let mut cache = SETTINGS.lock().unwrap_or_else(|e| e.into_inner());
    match &*cache {
        Some((seen, s)) if *seen == stamp => s.clone(),
        _ => {
            let s = path.map(|p| Settings::load(&p)).unwrap_or_default();
            *cache = Some((stamp, s.clone()));
            s
        }
    }
}

/// Persist learned words. Fails silently in sandboxed apps that can't write %APPDATA%.
pub(crate) fn save_engine() {
    with_store(|s| {
        if let Some(f) = s.files.as_mut() {
            f.save(&mut s.engine);
        }
    });
}

/// Pick up the user's word list, imports / resets from the settings app, and
/// words learned in other apps (each app has its own engine; they share one
/// learned-data file, merged on every save).
pub(crate) fn refresh_engine() {
    with_store(|s| {
        if let Some(f) = s.files.as_mut() {
            f.refresh(&mut s.engine);
        }
    });
}

/// The host program's name (e.g. "notepad"), for per-app learning.
pub(crate) fn app_name() -> Option<String> {
    std::env::current_exe()
        .ok()?
        .file_stem()
        .map(|s| s.to_string_lossy().to_lowercase())
}

/// Run `f`, turning a panic into `fallback`. A panic must never unwind into
/// the host application.
pub(crate) fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or(fallback)
}

/// Marks state owned by an apartment-threaded (STA) COM object. TSF creates
/// text services, edit sessions and sinks on an app's UI thread and only ever
/// calls them on that thread, so this state is never actually shared across
/// threads. `windows` requires `Send + Sync` for every COM object, which plain
/// `Rc`/`RefCell` can't provide; this wrapper states the STA guarantee instead.
pub(crate) struct Sta<T>(pub T);
unsafe impl<T> Send for Sta<T> {}
unsafe impl<T> Sync for Sta<T> {}

pub(crate) fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

pub(crate) fn wide_z(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}
