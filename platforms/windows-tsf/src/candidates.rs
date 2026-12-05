//! Candidate popup: a top-most window that never takes focus, drawn with GDI
//! (which shapes Burmese correctly through Uniscribe with the "Myanmar Text" font).

use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint,
    FillRect, GetDC, GetTextExtentPoint32W, InvalidateRect, Rectangle, ReleaseDC, SelectObject,
    SetBkMode, SetTextColor, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DT_LEFT,
    DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, FW_NORMAL, HDC, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
    PS_SOLID, TRANSPARENT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetSystemMetrics, RegisterClassExW,
    SetWindowPos, ShowWindow, CS_DROPSHADOW, HWND_TOPMOST, MA_NOACTIVATE, SM_CXSCREEN, SM_CYSCREEN,
    SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_HIDE, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSEXW,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};

const CLASS_NAME: PCWSTR = w!("BurmesePhoneticCandidates");
const PAD: i32 = 6;
const ROW_GAP: i32 = 2;
const FONT_PX: i32 = 22;
const LABEL_PX: i32 = 15;

static CLASS_REGISTERED: AtomicBool = AtomicBool::new(false);

#[derive(Default, Clone)]
pub struct View {
    pub raw: String,
    pub items: Vec<String>,
    /// Index into `items` of the highlighted row.
    pub selected: usize,
}

thread_local! {
    static VIEW: RefCell<View> = RefCell::new(View::default());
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
    pub fn show(&self, view: View, anchor: RECT) {
        let (w, h) = measure(self.hwnd, &view);
        VIEW.with(|v| *v.borrow_mut() = view);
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

fn measure(hwnd: HWND, view: &View) -> (i32, i32) {
    unsafe {
        let hdc = GetDC(Some(hwnd));
        let big = font(FONT_PX);
        let small = font(LABEL_PX);
        let old = SelectObject(hdc, big.into());
        let mut width = 0;
        let mut row_h = FONT_PX + 10;
        for item in &view.items {
            let s = text_size(hdc, &crate::wide(item));
            width = width.max(s.cx);
            row_h = row_h.max(s.cy + 4);
        }
        SelectObject(hdc, small.into());
        let label_w = text_size(hdc, &crate::wide("9.")).cx + 8;
        let raw = text_size(hdc, &crate::wide(&view.raw));
        SelectObject(hdc, old);
        let _ = DeleteObject(big.into());
        let _ = DeleteObject(small.into());
        ReleaseDC(Some(hwnd), hdc);
        let header_h = raw.cy + PAD;
        let w = (label_w + width).max(raw.cx).max(140) + PAD * 2;
        let h = header_h + view.items.len() as i32 * (row_h + ROW_GAP) + PAD * 2;
        (w, h)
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
    let view = VIEW.with(|v| v.borrow().clone());
    unsafe {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let (w, h) = measure(hwnd, &view);

        let bg = CreateSolidBrush(rgb(0xff, 0xff, 0xff));
        let border = CreatePen(PS_SOLID, 1, rgb(0xc8, 0xd2, 0xce));
        let old_pen = SelectObject(hdc, border.into());
        let old_brush = SelectObject(hdc, bg.into());
        let _ = Rectangle(hdc, 0, 0, w, h);
        SelectObject(hdc, old_pen);
        SelectObject(hdc, old_brush);
        SetBkMode(hdc, TRANSPARENT);

        let big = font(FONT_PX);
        let small = font(LABEL_PX);
        let old_font = SelectObject(hdc, small.into());

        // Header: what was typed.
        SetTextColor(hdc, rgb(0x5b, 0x6b, 0x65));
        let mut raw = crate::wide(&view.raw);
        let raw_h = text_size(hdc, &raw).cy;
        let mut r = RECT {
            left: PAD + 4,
            top: PAD,
            right: w - PAD,
            bottom: PAD + raw_h,
        };
        DrawTextW(hdc, &mut raw, &mut r, DT_LEFT | DT_SINGLELINE | DT_NOPREFIX);
        let label_w = text_size(hdc, &crate::wide("9.")).cx + 8;

        let row_h = (h - raw_h - PAD * 3) / (view.items.len().max(1) as i32) - ROW_GAP;
        let highlight = CreateSolidBrush(rgb(0xff, 0xf1, 0xc2));
        let mut top = PAD * 2 + raw_h;
        for (i, item) in view.items.iter().enumerate() {
            let row = RECT {
                left: PAD,
                top,
                right: w - PAD,
                bottom: top + row_h,
            };
            if i == view.selected {
                FillRect(hdc, &row, highlight);
            }
            SelectObject(hdc, small.into());
            SetTextColor(hdc, rgb(0x5b, 0x6b, 0x65));
            let mut label = crate::wide(&format!("{}.", i + 1));
            let mut lr = RECT {
                left: row.left + 4,
                right: row.left + label_w,
                ..row
            };
            DrawTextW(
                hdc,
                &mut label,
                &mut lr,
                DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
            SelectObject(hdc, big.into());
            SetTextColor(hdc, rgb(0x14, 0x20, 0x1c));
            let mut text = crate::wide(item);
            let mut tr = RECT {
                left: row.left + label_w,
                ..row
            };
            DrawTextW(
                hdc,
                &mut text,
                &mut tr,
                DT_LEFT | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX,
            );
            top += row_h + ROW_GAP;
        }

        SelectObject(hdc, old_font);
        let _ = DeleteObject(big.into());
        let _ = DeleteObject(small.into());
        let _ = DeleteObject(bg.into());
        let _ = DeleteObject(border.into());
        let _ = DeleteObject(highlight.into());
        let _ = EndPaint(hwnd, &ps);
    }
}
