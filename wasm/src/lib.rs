//! WebAssembly interface for browsers. Dependency-free C-style exports:
//! JS calls `ime_key(code, char)`, then reads the JSON state from
//! `ime_out_ptr()` / the returned length.

use std::cell::RefCell;

use burmese_ime_core::{Engine, Key, KeyResult, Session};

struct State {
    engine: Engine,
    session: Session,
    out: Vec<u8>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|cell| {
        let mut slot = cell.borrow_mut();
        let state = slot.get_or_insert_with(|| State {
            engine: Engine::new(),
            session: Session::default(),
            out: Vec::new(),
        });
        f(state)
    })
}

fn json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Serialise the key result plus the session state into `state.out`; returns its length.
fn emit(state: &mut State, result: KeyResult) -> u32 {
    let s = &state.session;
    let mut j = String::from("{");
    j.push_str(&format!("\"handled\":{},\"commit\":", result.handled));
    match &result.commit {
        Some(c) => json_str(&mut j, c),
        None => j.push_str("null"),
    }
    j.push_str(&format!(",\"composing\":{},\"raw\":", s.is_composing()));
    json_str(&mut j, s.raw_input());
    j.push_str(",\"preedit\":");
    json_str(&mut j, if s.is_composing() { s.preedit() } else { "" });
    match s.focus_range() {
        Some((a, b)) => j.push_str(&format!(",\"focus\":[{a},{b}]")),
        None => j.push_str(",\"focus\":null"),
    }
    j.push_str(&format!(
        ",\"selected\":{},\"pageStart\":{},\"total\":{},\"candidates\":[",
        s.selected(),
        s.page_start(),
        s.candidates().len()
    ));
    for (i, c) in s.page().iter().enumerate() {
        if i > 0 {
            j.push(',');
        }
        json_str(&mut j, &c.text);
    }
    j.push_str("]}");
    state.out = j.into_bytes();
    state.out.len() as u32
}

#[no_mangle]
pub extern "C" fn ime_alloc(len: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(len);
    let p = v.as_mut_ptr();
    std::mem::forget(v);
    p
}

/// # Safety
/// `ptr`/`cap` must come from a previous `ime_alloc(cap)` call.
#[no_mangle]
pub unsafe extern "C" fn ime_free(ptr: *mut u8, cap: usize) {
    drop(Vec::from_raw_parts(ptr, 0, cap));
}

#[no_mangle]
pub extern "C" fn ime_out_ptr() -> *const u8 {
    with_state(|s| s.out.as_ptr())
}

/// Key codes: 0 char, 1 space, 2 enter, 3 backspace, 4 escape, 5 up, 6 down,
/// 7 tab, 8 page up, 9 page down, 10 toggle mode, 11 delete candidate,
/// 12 left, 13 right, 14 shift+left, 15 shift+right (word-by-word editing).
/// `ch` is the Unicode scalar for code 0.
#[no_mangle]
pub extern "C" fn ime_key(code: u32, ch: u32) -> u32 {
    let key = match code {
        0 => match char::from_u32(ch) {
            Some(c) => Key::Char(c),
            None => return with_state(|s| emit(s, KeyResult::default())),
        },
        1 => Key::Space,
        2 => Key::Enter,
        3 => Key::Backspace,
        4 => Key::Escape,
        5 => Key::Up,
        6 => Key::Down,
        7 => Key::Tab,
        8 => Key::PageUp,
        9 => Key::PageDown,
        10 => Key::ToggleMode,
        11 => Key::DeleteCandidate,
        12 => Key::Left,
        13 => Key::Right,
        14 => Key::ShiftLeft,
        15 => Key::ShiftRight,
        _ => return with_state(|s| emit(s, KeyResult::default())),
    };
    with_state(|s| {
        let r = s.session.process_key(&mut s.engine, key);
        emit(s, r)
    })
}

/// Commit candidate `index` (absolute, not page-relative).
#[no_mangle]
pub extern "C" fn ime_select(index: u32) -> u32 {
    with_state(|s| {
        let r = s.session.select(&mut s.engine, index as usize);
        emit(s, r)
    })
}

#[no_mangle]
pub extern "C" fn ime_configure(space_commits: u32, burmese_punctuation: u32, burmese_digits: u32) {
    with_state(|s| {
        s.session.config.space_commits = space_commits != 0;
        s.session.config.burmese_punctuation = burmese_punctuation != 0;
        s.session.config.burmese_digits = burmese_digits != 0;
    })
}

/// # Safety
/// `ptr` must point to `len` readable bytes of UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ime_load_user(ptr: *const u8, len: usize) {
    let bytes = std::slice::from_raw_parts(ptr, len);
    if let Ok(text) = std::str::from_utf8(bytes) {
        with_state(|s| s.engine.load_user_data(text));
    }
}

/// Set the learning clock (hours since 1970): WebAssembly has no system clock.
/// Learned words fade and recent ones rank higher by this time.
#[no_mangle]
pub extern "C" fn ime_set_hour(hour: u32) {
    with_state(|s| s.engine.set_hour(hour))
}

/// Forget everything learned (the user's own words stay).
#[no_mangle]
pub extern "C" fn ime_reset_learning() {
    with_state(|s| s.engine.reset_learning())
}

/// Replace the user's own words (one per line, UTF-8). Returns how many were taken.
///
/// # Safety
/// `ptr` must point to `len` readable bytes of UTF-8.
#[no_mangle]
pub unsafe extern "C" fn ime_set_custom_words(ptr: *const u8, len: usize) -> u32 {
    let bytes = std::slice::from_raw_parts(ptr, len);
    match std::str::from_utf8(bytes) {
        Ok(text) => with_state(|s| s.engine.set_custom_words(text) as u32),
        Err(_) => 0,
    }
}

/// Learned words as TSV in the output buffer; returns its length.
#[no_mangle]
pub extern "C" fn ime_user_data() -> u32 {
    with_state(|s| {
        s.out = s.engine.user_data().into_bytes();
        s.out.len() as u32
    })
}
