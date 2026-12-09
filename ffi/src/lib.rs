//! C ABI over the Burmify engine, shared by every native frontend.
//! The matching header is `ffi/include/burmify.h`.
//!
//! Model: one `BurmifyEngine` per process (dictionary + learned words), one
//! `BurmifySession` per text field / input context. Strings returned to C are
//! UTF-8, NUL-terminated, and must be released with `burmify_string_free`.
//! No function panics across the boundary: on internal error it returns
//! 0 / NULL.

use std::ffi::{c_char, CStr, CString};
use std::fs;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::PathBuf;

use burmify_core::{Engine, Key, Purpose, Session, Settings, ToggleKey, UserFiles};

pub const BURMIFY_KEY_CHAR: u32 = 0;
pub const BURMIFY_KEY_SPACE: u32 = 1;
pub const BURMIFY_KEY_ENTER: u32 = 2;
pub const BURMIFY_KEY_BACKSPACE: u32 = 3;
pub const BURMIFY_KEY_ESCAPE: u32 = 4;
pub const BURMIFY_KEY_UP: u32 = 5;
pub const BURMIFY_KEY_DOWN: u32 = 6;
pub const BURMIFY_KEY_TAB: u32 = 7;
pub const BURMIFY_KEY_PAGE_UP: u32 = 8;
pub const BURMIFY_KEY_PAGE_DOWN: u32 = 9;
pub const BURMIFY_KEY_TOGGLE_MODE: u32 = 10;
pub const BURMIFY_KEY_DELETE_CANDIDATE: u32 = 11;
pub const BURMIFY_KEY_LEFT: u32 = 12;
pub const BURMIFY_KEY_RIGHT: u32 = 13;
pub const BURMIFY_KEY_SHIFT_LEFT: u32 = 14;
pub const BURMIFY_KEY_SHIFT_RIGHT: u32 = 15;

pub const BURMIFY_HANDLED: u32 = 1;
pub const BURMIFY_HAS_COMMIT: u32 = 2;
pub const BURMIFY_COMPOSING: u32 = 4;
pub const BURMIFY_ENGLISH: u32 = 8;

pub struct BurmifyEngine {
    engine: Engine,
    /// The folder of the learned-data file (custom words, import/reset requests).
    files: Option<UserFiles>,
}

pub struct BurmifySession {
    session: Session,
    commit: Option<String>,
}

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

unsafe fn path_arg(p: *const c_char) -> Option<PathBuf> {
    if p.is_null() {
        return None;
    }
    CStr::from_ptr(p)
        .to_str()
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn c_string(s: &str) -> *mut c_char {
    CString::new(s.replace('\0', "")).map_or(std::ptr::null_mut(), CString::into_raw)
}

fn flags(s: &BurmifySession, handled: bool) -> u32 {
    let mut f = 0;
    if handled {
        f |= BURMIFY_HANDLED;
    }
    if s.commit.is_some() {
        f |= BURMIFY_HAS_COMMIT;
    }
    if s.session.is_composing() {
        f |= BURMIFY_COMPOSING;
    }
    if s.session.is_english() {
        f |= BURMIFY_ENGLISH;
    }
    f
}

/// Create the engine with the built-in dictionary. `user_path` (may be NULL)
/// is the learned-data file (`…/user.tsv`): it and the other user files in its
/// folder (custom words, import / reset requests) are loaded now, and
/// `burmify_engine_save` writes it.
///
/// # Safety
/// `user_path` must be NULL or a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn burmify_engine_new(user_path: *const c_char) -> *mut BurmifyEngine {
    let user_path = path_arg(user_path);
    guard(std::ptr::null_mut(), || {
        let mut engine = Engine::new();
        let mut files = user_path
            .as_ref()
            .and_then(|p| p.parent())
            .map(UserFiles::new);
        if let Some(f) = files.as_mut() {
            f.refresh(&mut engine);
        }
        Box::into_raw(Box::new(BurmifyEngine { engine, files }))
    })
}

/// Pick up changes to the user files made elsewhere: the user's word list,
/// an import or reset requested from the settings window, learned data saved
/// by another process. Cheap; call when a text field gets focus. Returns true
/// if anything changed.
///
/// # Safety
/// `e` must be a live engine.
#[no_mangle]
pub unsafe extern "C" fn burmify_engine_refresh(e: *mut BurmifyEngine) -> bool {
    let Some(e) = e.as_mut() else { return false };
    guard(false, || match e.files.as_mut() {
        Some(f) => f.refresh(&mut e.engine),
        None => {
            e.engine.tick();
            false
        }
    })
}

/// # Safety
/// `e` must come from `burmify_engine_new` (or be NULL) and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn burmify_engine_free(e: *mut BurmifyEngine) {
    if !e.is_null() {
        drop(Box::from_raw(e));
    }
}

/// Add words from a `word<TAB>frequency` file. Returns the number added, or -1.
///
/// # Safety
/// `e` must be a live engine; `path` a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn burmify_engine_load_dictionary(
    e: *mut BurmifyEngine,
    path: *const c_char,
) -> i32 {
    let (Some(e), Some(path)) = (e.as_mut(), path_arg(path)) else {
        return -1;
    };
    guard(-1, || match fs::read_to_string(&path) {
        Ok(text) => e.engine.dictionary_mut().load_tsv(&text).added as i32,
        Err(_) => -1,
    })
}

/// Queue learned data in the current user's shared storage.
///
/// # Safety
/// `text` must be a valid NUL-terminated UTF-8 string.
#[no_mangle]
pub unsafe extern "C" fn burmify_request_import(text: *const c_char) -> bool {
    if text.is_null() {
        return false;
    }
    guard(false, || {
        let Ok(text) = CStr::from_ptr(text).to_str() else {
            return false;
        };
        UserFiles::default_dir().is_some_and(|dir| UserFiles::new(dir).request_import(text).is_ok())
    })
}

#[no_mangle]
pub extern "C" fn burmify_request_reset() -> bool {
    guard(false, || {
        UserFiles::default_dir().is_some_and(|dir| UserFiles::new(dir).request_reset().is_ok())
    })
}

/// Write learned words to the user file. Returns true on success.
///
/// # Safety
/// `e` must be a live engine.
#[no_mangle]
pub unsafe extern "C" fn burmify_engine_save(e: *mut BurmifyEngine) -> bool {
    let Some(e) = e.as_mut() else { return false };
    guard(false, || match e.files.as_mut() {
        Some(f) => f.save(&mut e.engine),
        None => false,
    })
}

#[no_mangle]
pub extern "C" fn burmify_session_new() -> *mut BurmifySession {
    guard(std::ptr::null_mut(), || {
        Box::into_raw(Box::new(BurmifySession {
            session: Session::default(),
            commit: None,
        }))
    })
}

/// # Safety
/// `s` must come from `burmify_session_new` (or be NULL) and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_free(s: *mut BurmifySession) {
    if !s.is_null() {
        drop(Box::from_raw(s));
    }
}

/// Feed one key. `codepoint` is used with `BURMIFY_KEY_CHAR`.
/// Returns `BURMIFY_*` flags. If `BURMIFY_HAS_COMMIT` is set, insert the text from
/// `burmify_session_take_commit`. If `BURMIFY_HANDLED` is clear, also pass the key to the app.
///
/// # Safety
/// `e` and `s` must be live handles.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_key(
    e: *mut BurmifyEngine,
    s: *mut BurmifySession,
    key: u32,
    codepoint: u32,
) -> u32 {
    let (Some(e), Some(s)) = (e.as_mut(), s.as_mut()) else {
        return 0;
    };
    let key = match key {
        BURMIFY_KEY_CHAR => match char::from_u32(codepoint) {
            Some(c) => Key::Char(c),
            None => return flags(s, false),
        },
        BURMIFY_KEY_SPACE => Key::Space,
        BURMIFY_KEY_ENTER => Key::Enter,
        BURMIFY_KEY_BACKSPACE => Key::Backspace,
        BURMIFY_KEY_ESCAPE => Key::Escape,
        BURMIFY_KEY_UP => Key::Up,
        BURMIFY_KEY_DOWN => Key::Down,
        BURMIFY_KEY_TAB => Key::Tab,
        BURMIFY_KEY_PAGE_UP => Key::PageUp,
        BURMIFY_KEY_PAGE_DOWN => Key::PageDown,
        BURMIFY_KEY_TOGGLE_MODE => Key::ToggleMode,
        BURMIFY_KEY_DELETE_CANDIDATE => Key::DeleteCandidate,
        BURMIFY_KEY_LEFT => Key::Left,
        BURMIFY_KEY_RIGHT => Key::Right,
        BURMIFY_KEY_SHIFT_LEFT => Key::ShiftLeft,
        BURMIFY_KEY_SHIFT_RIGHT => Key::ShiftRight,
        _ => return flags(s, false),
    };
    guard(0, || {
        let r = s.session.process_key(&mut e.engine, key);
        s.commit = r.commit;
        flags(s, r.handled)
    })
}

/// Commit candidate `index` (absolute index into the candidate list). Returns flags.
///
/// # Safety
/// `e` and `s` must be live handles.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_select(
    e: *mut BurmifyEngine,
    s: *mut BurmifySession,
    index: u32,
) -> u32 {
    let (Some(e), Some(s)) = (e.as_mut(), s.as_mut()) else {
        return 0;
    };
    guard(0, || {
        let r = s.session.select(&mut e.engine, index as usize);
        s.commit = r.commit;
        flags(s, r.handled)
    })
}

/// Drop any composition without committing.
///
/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_reset(s: *mut BurmifySession) {
    if let Some(s) = s.as_mut() {
        s.session.reset();
        s.commit = None;
    }
}

/// Result bits of `burmify_session_apply_settings`: the parts the frontend draws itself.
pub const BURMIFY_SETTINGS_TOGGLE_SHIFT: u32 = 1;
pub const BURMIFY_SETTINGS_TOGGLE_CTRL: u32 = 2;
pub const BURMIFY_SETTINGS_HORIZONTAL: u32 = 4;

/// Load the settings file at `path` (NULL: the default location) and apply it
/// to the session. A missing file means defaults. Returns `BURMIFY_SETTINGS_*`
/// bits for the toggle key and candidate list layout; the page size is then
/// available from `burmify_session_page_size`.
///
/// # Safety
/// `s` must be a live session; `path` NULL or a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_apply_settings(
    s: *mut BurmifySession,
    path: *const c_char,
) -> u32 {
    let path = path_arg(path).or_else(Settings::default_path);
    let Some(s) = s.as_mut() else { return 0 };
    guard(0, || {
        let settings = path.map(|p| Settings::load(&p)).unwrap_or_default();
        s.session.config = settings.config();
        let mut bits = match settings.toggle_key {
            ToggleKey::Shift => BURMIFY_SETTINGS_TOGGLE_SHIFT,
            ToggleKey::Ctrl => BURMIFY_SETTINGS_TOGGLE_CTRL,
            ToggleKey::None => 0,
        };
        if settings.horizontal {
            bits |= BURMIFY_SETTINGS_HORIZONTAL;
        }
        bits
    })
}

/// What kind of field has focus: 0 normal, 1 private (convert, learn nothing),
/// 2 password (every key passes through untouched). Unknown values mean normal.
///
/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_set_purpose(s: *mut BurmifySession, purpose: u32) {
    if let Some(s) = s.as_mut() {
        s.session.set_purpose(match purpose {
            1 => Purpose::Private,
            2 => Purpose::Password,
            _ => Purpose::Normal,
        });
    }
}

/// Set the host app (program name, NULL if unknown). When it changes, the
/// session clears its preceding-word context.
///
/// # Safety
/// `s` must be a live session; `app` NULL or a valid NUL-terminated string.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_set_app(s: *mut BurmifySession, app: *const c_char) {
    let Some(s) = s.as_mut() else { return };
    let app = (!app.is_null()).then(|| CStr::from_ptr(app).to_string_lossy().into_owned());
    s.session.set_app(app.as_deref());
}

/// Text to commit after the last call, or NULL. Free with `burmify_string_free`.
///
/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_take_commit(s: *mut BurmifySession) -> *mut c_char {
    s.as_mut()
        .and_then(|s| s.commit.take())
        .map_or(std::ptr::null_mut(), |t| c_string(&t))
}

/// Inline preedit (the highlighted candidate). Free with `burmify_string_free`.
///
/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_preedit(s: *const BurmifySession) -> *mut c_char {
    s.as_ref().map_or(std::ptr::null_mut(), |s| {
        c_string(if s.session.is_composing() {
            s.session.preedit()
        } else {
            ""
        })
    })
}

/// The romanized text typed so far. Free with `burmify_string_free`.
///
/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_raw(s: *const BurmifySession) -> *mut c_char {
    s.as_ref()
        .map_or(std::ptr::null_mut(), |s| c_string(s.session.raw_input()))
}

/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_candidate_count(s: *const BurmifySession) -> u32 {
    s.as_ref()
        .map_or(0, |s| s.session.candidates().len() as u32)
}

/// Candidate `index`, or NULL. Free with `burmify_string_free`.
///
/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_candidate(
    s: *const BurmifySession,
    index: u32,
) -> *mut c_char {
    s.as_ref()
        .and_then(|s| s.session.candidates().get(index as usize))
        .map_or(std::ptr::null_mut(), |c| c_string(&c.text))
}

/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_selected(s: *const BurmifySession) -> u32 {
    s.as_ref().map_or(0, |s| s.session.selected() as u32)
}

/// While editing word by word: the focused word's range in the preedit, in
/// Unicode code points, as `start` and `end`. Returns 0 (and leaves them
/// alone) in normal mode.
///
/// # Safety
/// `s` must be a live session; `start` / `end` valid pointers or NULL.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_focus(
    s: *const BurmifySession,
    start: *mut u32,
    end: *mut u32,
) -> u32 {
    let Some((a, b)) = s.as_ref().and_then(|s| s.session.focus_range()) else {
        return 0;
    };
    if let Some(p) = start.as_mut() {
        *p = a as u32;
    }
    if let Some(p) = end.as_mut() {
        *p = b as u32;
    }
    1
}

/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_page_size(s: *const BurmifySession) -> u32 {
    s.as_ref().map_or(9, |s| s.session.config.page_size as u32)
}

/// Options: Space commits (else cycles), Burmese punctuation, Burmese digits.
///
/// # Safety
/// `s` must be a live session.
#[no_mangle]
pub unsafe extern "C" fn burmify_session_configure(
    s: *mut BurmifySession,
    space_commits: bool,
    punctuation: bool,
    digits: bool,
) {
    if let Some(s) = s.as_mut() {
        s.session.config.space_commits = space_commits;
        s.session.config.burmese_punctuation = punctuation;
        s.session.config.burmese_digits = digits;
    }
}

/// The learned-data file (`…/burmify/user.tsv`) for `burmify_engine_new`,
/// after moving an older version's folder into place; NULL if there is no
/// home folder. Free with `burmify_string_free`.
#[no_mangle]
pub extern "C" fn burmify_user_data_path() -> *mut c_char {
    guard(std::ptr::null_mut(), || {
        UserFiles::default_dir().map_or(std::ptr::null_mut(), |d| {
            c_string(&d.join(burmify_core::userfiles::USER_FILE).to_string_lossy())
        })
    })
}

/// The settings file (`…/burmify/settings.toml`), after moving an older
/// version's folder into place; NULL if there is no home folder. Free with
/// `burmify_string_free`.
#[no_mangle]
pub extern "C" fn burmify_settings_path() -> *mut c_char {
    guard(std::ptr::null_mut(), || {
        Settings::default_path().map_or(std::ptr::null_mut(), |p| c_string(&p.to_string_lossy()))
    })
}

/// # Safety
/// `p` must come from this library (or be NULL) and not be used afterwards.
#[no_mangle]
pub unsafe extern "C" fn burmify_string_free(p: *mut c_char) {
    if !p.is_null() {
        drop(CString::from_raw(p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    unsafe fn take(p: *mut c_char) -> String {
        let s = CStr::from_ptr(p).to_string_lossy().into_owned();
        burmify_string_free(p);
        s
    }

    #[test]
    fn round_trip_through_c_api() {
        unsafe {
            let e = burmify_engine_new(std::ptr::null());
            let s = burmify_session_new();
            for c in "mingalarpar".chars() {
                assert_ne!(
                    burmify_session_key(e, s, BURMIFY_KEY_CHAR, c as u32) & BURMIFY_HANDLED,
                    0
                );
            }
            assert_eq!(take(burmify_session_preedit(s)), "မင်္ဂလာပါ");
            assert!(burmify_session_candidate_count(s) > 1);
            let f = burmify_session_key(e, s, BURMIFY_KEY_ENTER, 0);
            assert_ne!(f & BURMIFY_HAS_COMMIT, 0);
            assert_eq!(take(burmify_session_take_commit(s)), "မင်္ဂလာပါ");
            assert!(burmify_session_take_commit(s).is_null());
            burmify_session_free(s);
            burmify_engine_free(e);
        }
    }
}
