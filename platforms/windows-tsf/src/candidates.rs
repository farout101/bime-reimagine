//! Candidate popup: a top-most window that never takes focus, drawn with GDI
//! (which shapes Burmese correctly through Uniscribe with the "Myanmar Text" font).

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use burmese_ime_core::{Settings, Theme};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetDC, GetDeviceCaps, GetTextExtentPoint32W, InvalidateRect, Rectangle, ReleaseDC,
    SelectObject, SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DT_LEFT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_NORMAL, HDC, HFONT, LOGPIXELSY,
    OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
};
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, RegisterClassExW,
    SetWindowPos, ShowWindow, CS_DROPSHADOW, HWND_TOPMOST, MA_NOACTIVATE, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSEXW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CLASS_NAME: PCWSTR = w!("BurmesePhoneticCandidates");
const PAD: i32 = 6;
const ROW_GAP: i32 = 2;
/// Space between candidates in the horizontal layout.
const COL_GAP: i32 = 14;

static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);

#[derive(Default, Clone)]
pub struct View {
    pub raw: String,
    pub items: Vec<String>,
    /// Index into `items` of the highlighted row.
    pub selected: usize,
}

/// How the list looks (from the settings file).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Style {
    /// Candidate text size in points.
    pub font_pt: u32,
    pub dark: bool,
    pub horizontal: bool,
}

impl Default for Style {
    fn default() -> Self {
        Style::from_settings(&Settings::default())
    }
}

impl Style {
    pub fn from_settings(s: &Settings) -> Self {
        Style {
            font_pt: s.font_size,
            dark: match s.theme {
                Theme::Dark => true,
                Theme::Light => false,
                Theme::System => system_dark(),
            },
            horizontal: s.horizontal,
        }
    }
}

/// Windows' "app mode" colour setting (Settings > Personalization > Colors).
fn system_dark() -> bool {
    let mut value = 1u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let found = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    found.is_ok() && value == 0
}

struct Colors {
    bg: COLORREF,
    border: COLORREF,
    label: COLORREF,
    text: COLORREF,
    highlight: COLORREF,
}

impl Colors {
    fn of(style: &Style) -> Self {
        if style.dark {
            Colors {
                bg: rgb(0x2b, 0x2d, 0x2c),
                border: rgb(0x4a, 0x50, 0x4d),
                label: rgb(0xa0, 0xaa, 0xa5),
                text: rgb(0xf2, 0xf4, 0xf3),
                highlight: rgb(0x55, 0x4a, 0x2a),
            }
        } else {
            Colors {
                bg: rgb(0xff, 0xff, 0xff),
                border: rgb(0xc8, 0xd2, 0xce),
                label: rgb(0x5b, 0x6b, 0x65),
                text: rgb(0x14, 0x20, 0x1c),
                highlight: rgb(0xff, 0xf1, 0xc2),
            }
        }
    }
}

thread_local! {
    static VIEW: RefCell<(View, Style)> = RefCell::new(Default::default());
}

pub struct CandidateWindow {
    hwnd: HWND,
}

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(r as u32 | (g as u32) << 8 | (b as u32) << 16)
}

fn font(px: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -px,
            0,
            0,
            0,
            FW_NORMAL.0 as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET,
            OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS,
            CLEARTYPE_QUALITY,
            0,
            w!("Myanmar Text"),
        )
    }
}

fn text_size(hdc: HDC, text: &[u16]) -> SIZE {
    let mut size = SIZE::default();
    unsafe {
        let _ = GetTextExtentPoint32W(hdc, text, &mut size);
    }
    size
}

impl CandidateWindow {
    pub fn new(hinstance: HINSTANCE) -> Option<Self> {
        unsafe {
            if !CLASS_REGISTERED.swap(true, Ordering::SeqCst) {
                let wc = WNDCLASSEXW {
                    cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                    style: CS_DROPSHADOW,
                    lpfnWndProc: Some(wndproc),
                    hInstance: hinstance,
                    lpszClassName: CLASS_NAME,
                    ..Default::default()
                };
                RegisterClassExW(&wc);
            }
            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS_NAME,
                w!(""),
                WS_POPUP,
                0,
                0,
                10,
                10,
                None,
                None,
                Some(hinstance),
                None,
            )
            .ok()?;
            Some(CandidateWindow { hwnd })
        }
    }

    /// Show `view` with its top-left corner just below the composition at `anchor`.
    pub fn show(&self, view: View, style: Style, anchor: RECT) {
        let l = measure(self.hwnd, &view, &style);
        let (w, h) = (l.width, l.height);
        VIEW.with(|v| *v.borrow_mut() = (view, style));
        unsafe {
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let x = anchor.left.min(sw - w).max(0);
            // Flip above the text when there's no room below.
            let y = if anchor.bottom + 4 + h > sh {
                (anchor.top - h - 4).max(0)
            } else {
                anchor.bottom + 4
            };
            let _ = SetWindowPos(
                self.hwnd,
                Some(HWND_TOPMOST),
                x,
                y,
                w,
                h,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
            let _ = InvalidateRect(Some(self.hwnd), None, true);
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
        }
    }
}

impl Drop for CandidateWindow {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

/// Where everything goes, measured with the real fonts.
struct Layout {
    width: i32,
    height: i32,
    /// The typed-input header line.
    header: RECT,
    label_w: i32,
    /// One cell per candidate (number label + text).
    cells: Vec<RECT>,
}

/// Measure `view` for the window `hwnd`.
fn measure(hwnd: HWND, view: &View, style: &Style) -> Layout {
    unsafe {
        let hdc = GetDC(Some(hwnd));
        let l = layout(hdc, view, style);
        ReleaseDC(Some(hwnd), hdc);
        l
    }
}

/// Candidate and label font heights in pixels for this DC.
fn font_px(hdc: HDC, style: &Style) -> (i32, i32) {
    let dpi = unsafe { GetDeviceCaps(Some(hdc), LOGPIXELSY) }.max(96);
    let big = (style.font_pt as i32 * dpi + 36) / 72;
    (big, (big * 2 / 3).max(10))
}

fn layout(hdc: HDC, view: &View, style: &Style) -> Layout {
    unsafe {
        let (big_px, small_px) = font_px(hdc, style);
        let big = font(big_px);
        let small = font(small_px);
        let old = SelectObject(hdc, big.into());
        let mut row_h = big_px + 10;
        let widths: Vec<i32> = view
            .items
            .iter()
            .map(|item| {
                let s = text_size(hdc, &crate::wide(item));
                row_h = row_h.max(s.cy + 4);
                s.cx
            })
            .collect();
        SelectObject(hdc, small.into());
        let label_w = text_size(hdc, &crate::wide("9.")).cx + 8;
        let raw = text_size(hdc, &crate::wide(&view.raw));
        SelectObject(hdc, old);
        let _ = DeleteObject(big.into());
        let _ = DeleteObject(small.into());

        let header = RECT {
            left: PAD + 4,
            top: PAD,
            right: PAD + 4 + raw.cx,
            bottom: PAD + raw.cy,
        };
        let top = header.bottom + PAD;
        let mut cells = Vec::with_capacity(widths.len());
        let (mut x, mut y) = (PAD, top);
        let column_w = widths.iter().copied().max().unwrap_or(0) + label_w + 8;
        for w in &widths {
            if style.horizontal {
                let cell_w = label_w + w + 8;
                cells.push(RECT {
                    left: x,
                    top,
                    right: x + cell_w,
                    bottom: top + row_h,
                });
                x += cell_w + COL_GAP;
            } else {
                cells.push(RECT {
                    left: PAD,
                    top: y,
                    right: PAD + column_w,
                    bottom: y + row_h,
                });
                y += row_h + ROW_GAP;
            }
        }
        let content_right = cells.iter().map(|c| c.right).max().unwrap_or(PAD);
        let content_bottom = cells.iter().map(|c| c.bottom).max().unwrap_or(top);
        let width = (content_right + PAD).max(header.right + PAD).max(140);
        let height = content_bottom + PAD;
        // Vertical rows span the whole window so the highlight looks even.
        if !style.horizontal {
            for c in &mut cells {
                c.right = width - PAD;
            }
        }
        Layout {
            width,
            height,
            header,
            label_w,
            cells,
        }
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_PAINT => {
            crate::guard((), || paint(hwnd));
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn paint(hwnd: HWND) {
    let (view, style) = VIEW.with(|v| v.borrow().clone());
    let colors = Colors::of(&style);
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let (big_px, small_px) = font_px(hdc, &style);
        let l = layout(hdc, &view, &style);
        {
            let bg = CreateSolidBrush(colors.bg);
            let border = CreatePen(PS_SOLID, 1, colors.border);
            let old_pen = SelectObject(hdc, border.into());
            let old_brush = SelectObject(hdc, bg.into());
            let _ = Rectangle(hdc, 0, 0, l.width, l.height);
            SelectObject(hdc, old_pen);
            SelectObject(hdc, old_brush);
            SetBkMode(hdc, TRANSPARENT);

            let big = font(big_px);
            let small = font(small_px);
            let old_font = SelectObject(hdc, small.into());

            // Header: what was typed.
            SetTextColor(hdc, colors.label);
            let mut raw = crate::wide(&view.raw);
            let mut r = l.header;
            DrawTextW(hdc, &mut raw, &mut r, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);

            let highlight = CreateSolidBrush(colors.highlight);
            for (i, (item, cell)) in view.items.iter().zip(&l.cells).enumerate() {
                if i == view.selected {
                    FillRect(hdc, cell, highlight);
                }
                SelectObject(hdc, small.into());
                SetTextColor(hdc, colors.label);
                let mut label = crate::wide(&format!("{}.", i + 1));
                let mut lr = RECT {
                    left: cell.left + 4,
                    right: cell.left + l.label_w,
                    ..*cell
                };
                DrawTextW(
                    hdc,
                    &mut label,
                    &mut lr,
                    DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );
                SelectObject(hdc, big.into());
                SetTextColor(hdc, colors.text);
                let mut text = crate::wide(item);
                let mut tr = RECT {
                    left: cell.left + l.label_w,
                    ..*cell
                };
                DrawTextW(
                    hdc,
                    &mut text,
                    &mut tr,
                    DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
                );
            }

            SelectObject(hdc, old_font);
            let _ = DeleteObject(big.into());
            let _ = DeleteObject(small.into());
            let _ = DeleteObject(bg.into());
            let _ = DeleteObject(border.into());
            let _ = DeleteObject(highlight.into());
        }
        let _ = EndPaint(hwnd, &ps);
    }
}
