//! Translate Windows virtual keys into engine keys.

use burmese_ime_core::{Key, ToggleKey};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, GetKeyboardState, ToUnicode, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_CONTROL,
    VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LCONTROL, VK_LEFT, VK_LMENU, VK_LSHIFT, VK_LWIN, VK_MENU,
    VK_NEXT, VK_PRIOR, VK_RCONTROL, VK_RETURN, VK_RIGHT, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT,
    VK_SPACE, VK_TAB, VK_UP,
};

pub enum Translated {
    /// A key the engine understands.
    Key(Key),
    /// Shift or Ctrl on its own (a lone tap of the chosen one toggles
    /// Burmese/English).
    Modifier(ToggleKey),
    /// Anything else (modifiers, navigation, shortcuts, function keys):
    /// never eaten, the app handles it.
    Pass,
}

fn down(vk: VIRTUAL_KEY) -> bool {
    let state = unsafe { GetKeyState(vk.0 as i32) };
    state < 0
}

pub fn translate(vk: u32, lparam: isize) -> Translated {
    let vk = VIRTUAL_KEY(vk as u16);
    if matches!(vk, VK_SHIFT | VK_LSHIFT | VK_RSHIFT) {
        return Translated::Modifier(ToggleKey::Shift);
    }
    if matches!(vk, VK_CONTROL | VK_LCONTROL | VK_RCONTROL) {
        return Translated::Modifier(ToggleKey::Ctrl);
    }
    if matches!(
        vk,
        VK_MENU | VK_LMENU | VK_RMENU | VK_LWIN | VK_RWIN | VK_CAPITAL
    ) {
        return Translated::Pass;
    }
    // Ctrl+Delete: forget the highlighted candidate (only taken while composing).
    if vk == VK_DELETE && down(VK_CONTROL) && !down(VK_MENU) {
        return Translated::Key(Key::DeleteCandidate);
    }
    // Shortcuts (Ctrl+S, Alt+Tab…) always belong to the app.
    if down(VK_CONTROL) || down(VK_MENU) {
        return Translated::Pass;
    }
    let key = match vk {
        VK_SPACE => Key::Space,
        VK_RETURN => Key::Enter,
        VK_BACK => Key::Backspace,
        VK_ESCAPE => Key::Escape,
        VK_UP => Key::Up,
        VK_DOWN => Key::Down,
        VK_TAB => Key::Tab,
        VK_PRIOR => Key::PageUp,
        VK_NEXT => Key::PageDown,
        // Word-by-word editing (only taken while composing).
        VK_LEFT if down(VK_SHIFT) => Key::ShiftLeft,
        VK_RIGHT if down(VK_SHIFT) => Key::ShiftRight,
        VK_LEFT => Key::Left,
        VK_RIGHT => Key::Right,
        _ => match to_char(vk, lparam) {
            Some(c) => Key::Char(c),
            None => return Translated::Pass,
        },
    };
    Translated::Key(key)
}

/// The character this key produces on the user's current layout.
fn to_char(vk: VIRTUAL_KEY, lparam: isize) -> Option<char> {
    let mut state = [0u8; 256];
    unsafe { GetKeyboardState(&mut state).ok()? };
    let scan = ((lparam >> 16) & 0xff) as u32;
    let mut buf = [0u16; 4];
    // Flag 0x4: don't change the keyboard state (keeps dead keys intact).
    let n = unsafe { ToUnicode(vk.0 as u32, scan, Some(&state), &mut buf, 0x4) };
    if n != 1 {
        return None;
    }
    char::from_u32(buf[0] as u32).filter(|c| !c.is_control())
}
