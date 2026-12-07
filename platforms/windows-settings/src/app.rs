//! The window: plain Win32 controls in a fixed layout, scaled for the
//! monitor's DPI. Tab / Shift+Tab move between controls, Enter is OK and Esc
//! is Cancel.

use std::cell::RefCell;

use burmese_ime_core::userfiles::{CUSTOM_FILE, CUSTOM_HEADER};
use burmese_ime_core::{Settings, Theme, ToggleKey, UserFiles};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontIndirectW, DeleteObject, GetSysColorBrush, COLOR_WINDOW, HFONT, LOGFONTW,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
    OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetMessageW, GetWindowLongPtrW, IsDialogMessageW, LoadIconW, MessageBoxW, PostQuitMessage,
    RegisterClassExW, SendMessageW, SetWindowPos, ShowWindow, SystemParametersInfoW,
    TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_DEFPUSHBUTTON, BS_PUSHBUTTON,
    CBS_DROPDOWNLIST, CB_ADDSTRING, CB_GETCURSEL, CB_SETCURSEL, CW_USEDEFAULT, GWL_STYLE, HMENU,
    IDCANCEL, IDOK, IDYES, MB_DEFBUTTON2, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK,
    MB_YESNO, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MSG, NONCLIENTMETRICSW, SPI_GETNONCLIENTMETRICS,
    SWP_NOMOVE, SWP_NOZORDER, SW_SHOW, SW_SHOWNORMAL, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORSTATIC,
    WM_DESTROY, WM_DPICHANGED, WM_SETFONT, WNDCLASSEXW, WS_CAPTION, WS_CHILD, WS_GROUP,
    WS_MINIMIZEBOX, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

const ID_APPLY: i32 = 100;
const ID_SPACE: i32 = 101;
const ID_TOGGLE: i32 = 102;
const ID_PUNCT: i32 = 103;
const ID_DIGITS: i32 = 104;
const ID_PAGE: i32 = 105;
const ID_LAYOUT: i32 = 106;
const ID_FONT: i32 = 107;
const ID_THEME: i32 = 108;
const ID_LEARN: i32 = 109;
const ID_APP_LEARN: i32 = 110;
const ID_WORDS: i32 = 111;
const ID_EXPORT: i32 = 112;
const ID_IMPORT: i32 = 113;
const ID_RESET: i32 = 114;

const FONT_SIZES: [u32; 9] = [10, 12, 14, 16, 18, 20, 24, 28, 32];
const PAGE_SIZES: [&str; 9] = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];

/// Layout in 96-DPI units.
const WIDTH: i32 = 440;
const MARGIN: i32 = 16;
const ROW: i32 = 32;
const LABEL_W: i32 = 210;
const FIELD_W: i32 = 180;

enum Kind {
    Heading(&'static str),
    Note(&'static str),
    Combo(i32, &'static str, Vec<String>),
    Check(i32, &'static str),
    /// A row of push buttons.
    Buttons(&'static [(i32, &'static str)]),
}

fn form() -> Vec<Kind> {
    let strings = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    vec![
        Kind::Heading("Typing"),
        Kind::Combo(ID_SPACE, "Space key", strings(&["Next candidate", "Commit the word"])),
        Kind::Combo(ID_TOGGLE, "Switch to English (tap)", strings(&["Shift", "Ctrl", "None"])),
        Kind::Check(ID_PUNCT, "Burmese punctuation:  , .  →  ၊ ။"),
        Kind::Check(ID_DIGITS, "Burmese digits:  0–9  →  ၀–၉"),
        Kind::Heading("Candidate list"),
        Kind::Combo(ID_PAGE, "Candidates per page", strings(&PAGE_SIZES)),
        Kind::Combo(ID_LAYOUT, "Layout", strings(&["Vertical", "Horizontal"])),
        Kind::Combo(
            ID_FONT,
            "Text size",
            FONT_SIZES.iter().map(|s| format!("{s} pt")).collect(),
        ),
        Kind::Combo(ID_THEME, "Colours", strings(&["Same as Windows", "Light", "Dark"])),
        Kind::Heading("Learning"),
        Kind::Check(ID_LEARN, "Learn from typing (put words you choose first)"),
        Kind::Check(ID_APP_LEARN, "Also learn separately for each app"),
        Kind::Note("Learned words stay on this PC. Password fields and private windows are never learned from."),
        Kind::Heading("Your words"),
        Kind::Buttons(&[
            (ID_WORDS, "My words…"),
            (ID_EXPORT, "Export…"),
            (ID_IMPORT, "Import…"),
            (ID_RESET, "Reset…"),
        ]),
        Kind::Note("My words: names and terms, one per line, never forgotten. Reset forgets what was learned; your own words stay."),
        Kind::Heading(concat!("About · Version ", env!("CARGO_PKG_VERSION"))),
        Kind::Note("Dictionary: myWord by Sayar Ye Kyaw Thu and its contributors (MIT License). Thank you! github.com/ye-kyaw-thu/myWord"),
    ]
}

struct App {
    hwnd: HWND,
    font: HFONT,
    bold: HFONT,
    /// Every control with its position in 96-DPI units, for DPI changes.
    controls: Vec<(HWND, RECT, bool)>,
    /// Client height in 96-DPI units.
    height: i32,
}

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

pub fn run() {
    unsafe {
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);
        let instance = GetModuleHandleW(None).unwrap_or_default();
        let icon = LoadIconW(Some(instance.into()), PCWSTR(1 as _)).unwrap_or_default();
        let class = w!("BurmesePhoneticSettings");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wndproc),
            hInstance: instance.into(),
            hIcon: icon,
            hIconSm: icon,
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            lpszClassName: class,
            hCursor: windows::Win32::UI::WindowsAndMessaging::LoadCursorW(
                None,
                windows::Win32::UI::WindowsAndMessaging::IDC_ARROW,
            )
            .unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassExW(&wc);
        let Ok(hwnd) = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class,
            w!("Burmese (Phonetic) Settings"),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            100,
            100,
            None,
            None,
            Some(instance.into()),
            None,
        ) else {
            return;
        };
        build(hwnd);
        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if IsDialogMessageW(hwnd, &msg).as_bool() {
                continue;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        APP.with(|a| {
            if let Some(app) = a.borrow_mut().take() {
                let _ = DeleteObject(app.font.into());
                let _ = DeleteObject(app.bold.into());
            }
        });
    }
}

fn scale(v: i32, dpi: u32) -> i32 {
    (v as i64 * dpi as i64 / 96) as i32
}

/// The Windows UI font at `dpi` (and a bold copy for headings).
fn fonts(dpi: u32) -> (HFONT, HFONT) {
    unsafe {
        let mut m = NONCLIENTMETRICSW {
            cbSize: std::mem::size_of::<NONCLIENTMETRICSW>() as u32,
            ..Default::default()
        };
        let _ = SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            m.cbSize,
            Some(&mut m as *mut _ as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
        // The metrics are for the primary monitor's DPI at startup; rescale.
        let mut lf: LOGFONTW = m.lfMessageFont;
        let base = windows::Win32::UI::HiDpi::GetDpiForSystem().max(96);
        lf.lfHeight = (lf.lfHeight as i64 * dpi as i64 / base as i64) as i32;
        let font = CreateFontIndirectW(&lf);
        lf.lfWeight = 600;
        let bold = CreateFontIndirectW(&lf);
        (font, bold)
    }
}

unsafe fn child(parent: HWND, class: PCWSTR, text: &str, style: WINDOW_STYLE, id: i32) -> HWND {
    let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        class,
        PCWSTR(text.as_ptr()),
        WS_CHILD | WS_VISIBLE | style,
        0,
        0,
        0,
        0,
        Some(parent),
        Some(HMENU(id as isize as _)),
        None,
        None,
    )
    .unwrap_or_default()
}

fn build(hwnd: HWND) {
    unsafe {
        let dpi = GetDpiForWindow(hwnd).max(96);
        let (font, bold) = fonts(dpi);
        let mut controls = Vec::new();
        let mut y = MARGIN;
        let field_x = MARGIN + LABEL_W;
        let mut first_in_group = true;
        for kind in form() {
            match kind {
                Kind::Heading(text) => {
                    if y > MARGIN {
                        y += 8;
                    }
                    let h = child(hwnd, w!("STATIC"), text, WINDOW_STYLE(0), -1);
                    controls.push((h, rect(MARGIN, y, WIDTH - 2 * MARGIN, 22), true));
                    y += 26;
                }
                Kind::Note(text) => {
                    let h = child(hwnd, w!("STATIC"), text, WINDOW_STYLE(0), -1);
                    controls.push((h, rect(MARGIN + 4, y, WIDTH - 2 * MARGIN - 4, 36), false));
                    y += 40;
                }
                Kind::Combo(id, label, items) => {
                    let l = child(hwnd, w!("STATIC"), label, WINDOW_STYLE(0), -1);
                    controls.push((l, rect(MARGIN + 4, y + 4, LABEL_W - 8, 20), false));
                    let mut style = WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32);
                    if first_in_group {
                        style |= WS_GROUP;
                    }
                    let c = child(hwnd, w!("COMBOBOX"), "", style, id);
                    for item in &items {
                        let wide: Vec<u16> = item.encode_utf16().chain(Some(0)).collect();
                        SendMessageW(c, CB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize)));
                    }
                    // A combo's height includes its drop-down list.
                    controls.push((c, rect(field_x, y, FIELD_W, 300), false));
                    y += ROW;
                }
                Kind::Buttons(list) => {
                    let gap = 8;
                    let bw = (WIDTH - 2 * MARGIN - 4 - gap * (list.len() as i32 - 1))
                        / list.len() as i32;
                    let mut x = MARGIN + 4;
                    for &(id, text) in list {
                        let b = child(
                            hwnd,
                            w!("BUTTON"),
                            text,
                            WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                            id,
                        );
                        controls.push((b, rect(x, y, bw, 28), false));
                        x += bw + gap;
                    }
                    y += ROW + 4;
                }
                Kind::Check(id, label) => {
                    let c = child(
                        hwnd,
                        w!("BUTTON"),
                        label,
                        WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                        id,
                    );
                    controls.push((
                        c,
                        rect(MARGIN + 4, y + 2, WIDTH - 2 * MARGIN - 4, 24),
                        false,
                    ));
                    y += ROW - 2;
                }
            }
            first_in_group = false;
        }
        y += 12;
        let buttons = [
            (IDOK.0, "OK", BS_DEFPUSHBUTTON),
            (IDCANCEL.0, "Cancel", BS_PUSHBUTTON),
            (ID_APPLY, "Apply", BS_PUSHBUTTON),
        ];
        let (bw, bh, gap) = (84, 28, 8);
        let mut x = WIDTH - MARGIN - 3 * bw - 2 * gap;
        for (id, text, style) in buttons {
            let b = child(
                hwnd,
                w!("BUTTON"),
                text,
                WS_TABSTOP | WINDOW_STYLE(style as u32),
                id,
            );
            controls.push((b, rect(x, y, bw, bh), false));
            x += bw + gap;
        }
        let height = y + bh + MARGIN;

        let app = App {
            hwnd,
            font,
            bold,
            controls,
            height,
        };
        place(&app, dpi);
        APP.with(|a| *a.borrow_mut() = Some(app));
        show_settings(hwnd, &load());
    }
}

fn rect(x: i32, y: i32, w: i32, h: i32) -> RECT {
    RECT {
        left: x,
        top: y,
        right: x + w,
        bottom: y + h,
    }
}

/// Size the window for `dpi` and position every control.
fn place(app: &App, dpi: u32) {
    unsafe {
        for (h, r, heading) in &app.controls {
            let _ = SetWindowPos(
                *h,
                None,
                scale(r.left, dpi),
                scale(r.top, dpi),
                scale(r.right - r.left, dpi),
                scale(r.bottom - r.top, dpi),
                SWP_NOZORDER,
            );
            let f = if *heading { app.bold } else { app.font };
            SendMessageW(*h, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
        }
        let style = WINDOW_STYLE(GetWindowLongPtrW(app.hwnd, GWL_STYLE) as u32);
        let mut outer = rect(0, 0, scale(WIDTH, dpi), scale(app.height, dpi));
        let _ = AdjustWindowRectEx(&mut outer, style, false, WINDOW_EX_STYLE::default());
        let _ = SetWindowPos(
            app.hwnd,
            None,
            0,
            0,
            outer.right - outer.left,
            outer.bottom - outer.top,
            SWP_NOMOVE | SWP_NOZORDER,
        );
    }
}

fn load() -> Settings {
    Settings::default_path()
        .map(|p| Settings::load(&p))
        .unwrap_or_default()
}

fn item(hwnd: HWND, id: i32) -> HWND {
    unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetDlgItem(Some(hwnd), id).unwrap_or_default()
    }
}

fn set_combo(hwnd: HWND, id: i32, index: usize) {
    unsafe {
        SendMessageW(item(hwnd, id), CB_SETCURSEL, Some(WPARAM(index)), None);
    }
}

fn combo(hwnd: HWND, id: i32) -> usize {
    let r = unsafe { SendMessageW(item(hwnd, id), CB_GETCURSEL, None, None) };
    r.0.max(0) as usize
}

fn set_check(hwnd: HWND, id: i32, on: bool) {
    unsafe {
        SendMessageW(item(hwnd, id), BM_SETCHECK, Some(WPARAM(on as usize)), None);
    }
}

fn check(hwnd: HWND, id: i32) -> bool {
    unsafe { SendMessageW(item(hwnd, id), BM_GETCHECK, None, None).0 == 1 }
}

fn show_settings(hwnd: HWND, s: &Settings) {
    set_combo(hwnd, ID_SPACE, s.space_commits as usize);
    set_combo(
        hwnd,
        ID_TOGGLE,
        match s.toggle_key {
            ToggleKey::Shift => 0,
            ToggleKey::Ctrl => 1,
            ToggleKey::None => 2,
        },
    );
    set_check(hwnd, ID_PUNCT, s.burmese_punctuation);
    set_check(hwnd, ID_DIGITS, s.burmese_digits);
    set_combo(hwnd, ID_PAGE, s.page_size.clamp(1, 9) - 1);
    set_combo(hwnd, ID_LAYOUT, s.horizontal as usize);
    // The nearest offered size (a hand-edited file may hold any number).
    let font = FONT_SIZES
        .iter()
        .enumerate()
        .min_by_key(|(_, &f)| f.abs_diff(s.font_size))
        .map_or(2, |(i, _)| i);
    set_combo(hwnd, ID_FONT, font);
    set_combo(
        hwnd,
        ID_THEME,
        match s.theme {
            Theme::System => 0,
            Theme::Light => 1,
            Theme::Dark => 2,
        },
    );
    set_check(hwnd, ID_LEARN, s.learn);
    set_check(hwnd, ID_APP_LEARN, s.app_learning);
}

fn read_settings(hwnd: HWND) -> Settings {
    // Start from the file so values this window doesn't show are kept.
    let mut s = load();
    s.space_commits = combo(hwnd, ID_SPACE) == 1;
    s.toggle_key = match combo(hwnd, ID_TOGGLE) {
        1 => ToggleKey::Ctrl,
        2 => ToggleKey::None,
        _ => ToggleKey::Shift,
    };
    s.burmese_punctuation = check(hwnd, ID_PUNCT);
    s.burmese_digits = check(hwnd, ID_DIGITS);
    s.page_size = combo(hwnd, ID_PAGE) + 1;
    s.horizontal = combo(hwnd, ID_LAYOUT) == 1;
    s.font_size = FONT_SIZES[combo(hwnd, ID_FONT).min(FONT_SIZES.len() - 1)];
    s.theme = match combo(hwnd, ID_THEME) {
        1 => Theme::Light,
        2 => Theme::Dark,
        _ => Theme::System,
    };
    s.learn = check(hwnd, ID_LEARN);
    s.app_learning = check(hwnd, ID_APP_LEARN);
    s
}

fn message(hwnd: HWND, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let text: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
    unsafe {
        MessageBoxW(
            Some(hwnd),
            PCWSTR(text.as_ptr()),
            w!("Burmese (Phonetic) Settings"),
            style,
        )
    }
}

fn user_files() -> Option<UserFiles> {
    UserFiles::default_dir().map(UserFiles::new)
}

/// Open the user's word list in Notepad (created with a short explanation).
fn edit_words(hwnd: HWND) {
    let Some(files) = user_files() else { return };
    let path = files.path(CUSTOM_FILE);
    if !path.exists() {
        let _ = std::fs::create_dir_all(files.dir());
        let _ = std::fs::write(&path, CUSTOM_HEADER);
    }
    let arg: Vec<u16> = format!("\"{}\"", path.display())
        .encode_utf16()
        .chain(Some(0))
        .collect();
    unsafe {
        ShellExecuteW(
            Some(hwnd),
            w!("open"),
            w!("notepad.exe"),
            PCWSTR(arg.as_ptr()),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// A standard Open / Save As dialog for `.tsv` files; the chosen path.
fn file_dialog(hwnd: HWND, save: bool) -> Option<std::path::PathBuf> {
    let mut buf = [0u16; 1024];
    if save {
        for (d, s) in buf
            .iter_mut()
            .zip("burmese-phonetic-learned.tsv".encode_utf16())
        {
            *d = s;
        }
    }
    let filter: Vec<u16> = "Learned words (*.tsv)\0*.tsv;*.txt\0All files\0*.*\0\0"
        .encode_utf16()
        .collect();
    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: hwnd,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        lpstrFile: windows::core::PWSTR(buf.as_mut_ptr()),
        nMaxFile: buf.len() as u32,
        lpstrDefExt: w!("tsv"),
        Flags: if save {
            OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST
        } else {
            OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST
        },
        ..Default::default()
    };
    let ok = unsafe {
        if save {
            GetSaveFileNameW(&mut ofn)
        } else {
            GetOpenFileNameW(&mut ofn)
        }
    };
    if !ok.as_bool() {
        return None;
    }
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    Some(String::from_utf16_lossy(&buf[..len]).into())
}

fn export(hwnd: HWND) {
    let Some(files) = user_files() else { return };
    let Some(path) = file_dialog(hwnd, true) else {
        return;
    };
    match std::fs::write(&path, files.export()) {
        Ok(()) => message(hwnd, "Exported.", MB_OK | MB_ICONINFORMATION),
        Err(e) => message(
            hwnd,
            &format!("Could not export:\n{e}"),
            MB_OK | MB_ICONERROR,
        ),
    };
}

fn import(hwnd: HWND) {
    let Some(files) = user_files() else { return };
    let Some(path) = file_dialog(hwnd, false) else {
        return;
    };
    let result = std::fs::read_to_string(&path).and_then(|t| files.request_import(&t));
    match result {
        Ok(()) => message(
            hwnd,
            "Imported. The words are added the next time you type.",
            MB_OK | MB_ICONINFORMATION,
        ),
        Err(e) => message(
            hwnd,
            &format!("Could not import:\n{e}"),
            MB_OK | MB_ICONERROR,
        ),
    };
}

fn reset(hwnd: HWND) {
    let Some(files) = user_files() else { return };
    let answer = message(
        hwnd,
        "Forget every word the keyboard learned from you?\n\nYour own words stay. Export first if you may want them back.",
        MB_YESNO | MB_ICONWARNING | MB_DEFBUTTON2,
    );
    if answer == IDYES {
        match files.request_reset() {
            Ok(()) => message(
                hwnd,
                "Learning will be reset the next time you type.",
                MB_OK | MB_ICONINFORMATION,
            ),
            Err(e) => message(
                hwnd,
                &format!("Could not reset:\n{e}"),
                MB_OK | MB_ICONERROR,
            ),
        };
    }
}

/// Write the settings; on failure tell the user and return false.
fn save(hwnd: HWND) -> bool {
    let result = match Settings::default_path() {
        Some(path) => read_settings(hwnd).save(&path),
        None => Err(std::io::Error::other("%APPDATA% is not set")),
    };
    match result {
        Ok(()) => true,
        Err(e) => {
            let text: Vec<u16> = format!("Could not save the settings:\n{e}")
                .encode_utf16()
                .chain(Some(0))
                .collect();
            unsafe {
                MessageBoxW(
                    Some(hwnd),
                    PCWSTR(text.as_ptr()),
                    w!("Burmese (Phonetic) Settings"),
                    MB_OK | MB_ICONERROR,
                );
            }
            false
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xffff) as i32;
            match id {
                x if x == IDOK.0 => {
                    if save(hwnd) {
                        let _ = DestroyWindow(hwnd);
                    }
                }
                x if x == IDCANCEL.0 => {
                    let _ = DestroyWindow(hwnd);
                }
                ID_APPLY => {
                    save(hwnd);
                }
                ID_WORDS => edit_words(hwnd),
                ID_EXPORT => export(hwnd),
                ID_IMPORT => import(hwnd),
                ID_RESET => reset(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        // Labels and check boxes on the window background, not grey.
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize),
        WM_DPICHANGED => {
            let dpi = (wparam.0 & 0xffff) as u32;
            let suggested = &*(lparam.0 as *const RECT);
            let _ = SetWindowPos(
                hwnd,
                None,
                suggested.left,
                suggested.top,
                suggested.right - suggested.left,
                suggested.bottom - suggested.top,
                SWP_NOZORDER,
            );
            APP.with(|a| {
                if let Some(app) = a.borrow_mut().as_mut() {
                    let _ = DeleteObject(app.font.into());
                    let _ = DeleteObject(app.bold.into());
                    (app.font, app.bold) = fonts(dpi);
                    place(app, dpi);
                }
            });
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
