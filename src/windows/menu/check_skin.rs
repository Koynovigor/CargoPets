//! Оформление нативного флажка без изменения его поведения.

use std::{io, ptr::null};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, CreatePen, DC_BRUSH, DT_CALCRECT, DT_END_ELLIPSIS, DT_NOPREFIX, DT_WORDBREAK,
        DeleteObject, DrawTextW, EndPaint, FrameRect, GetStockObject, HDC, InvalidateRect,
        PAINTSTRUCT, PS_SOLID, Polyline, RestoreDC, SaveDC, SelectObject, SetBkMode,
        SetDCBrushColor, SetTextColor, TRANSPARENT,
    },
    UI::{
        Controls::BST_CHECKED,
        Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            BM_CLICK, BM_GETCHECK, BM_GETSTATE, BM_SETCHECK, BM_SETSTATE, BST_PUSHED,
            GetClientRect, GetParent, GetWindowTextLengthW, GetWindowTextW, IsWindow,
            IsWindowVisible, PRF_CHECKVISIBLE, SendMessageW, WM_CANCELMODE, WM_CAPTURECHANGED,
            WM_ENABLE, WM_ERASEBKGND, WM_GETFONT, WM_KEYDOWN, WM_KEYUP, WM_KILLFOCUS,
            WM_LBUTTONDOWN, WM_LBUTTONUP, WM_NCDESTROY, WM_PAINT, WM_PRINTCLIENT, WM_SETFOCUS,
            WM_SETFONT, WM_SETTEXT, WM_SIZE, WM_UPDATEUISTATE,
        },
    },
};

use crate::text::resource;

use super::design::{
    ACCENT, DESCRIPTION_COLOR, SURFACE, TEXT, fill, high_contrast_enabled, panel_dpi, rounded,
    scale,
};

const SUBCLASS_ID: usize = 1;

/// Оформляет нативный флажок на GUI-потоке панели.
///
/// # Errors
///
/// Возвращает ошибку, если Win32 не устанавливает обработчик.
pub(super) fn attach(control: HWND) -> io::Result<()> {
    // SAFETY: Живой контрол создан на текущем потоке, обработчик не хранит данные.
    unsafe {
        if SetWindowSubclass(control, Some(handle), SUBCLASS_ID, 0) != 0 {
            InvalidateRect(control, null(), 0);
            return Ok(());
        }
    }
    Err(io::Error::other(resource!(ERROR_PANEL_UPDATE)))
}

unsafe extern "system" fn handle(
    control: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: Win32 передаёт действительный HWND и параметры сообщения на потоке контрола.
    unsafe {
        match message {
            WM_PAINT if !high_contrast_enabled() => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(control, &mut paint);
                if !dc.is_null() {
                    draw(control, dc);
                }
                EndPaint(control, &paint);
                return 0;
            }
            WM_PRINTCLIENT if !high_contrast_enabled() => {
                if wparam != 0
                    && (lparam as i32 & PRF_CHECKVISIBLE == 0 || IsWindowVisible(control) != 0)
                {
                    draw(control, wparam as HDC);
                }
                return 0;
            }
            // Фон заполняется одновременно с флажком и подписью.
            WM_ERASEBKGND if !high_contrast_enabled() => return 1,
            WM_NCDESTROY => {
                RemoveWindowSubclass(control, Some(handle), id);
            }
            _ => {}
        }
        let result = DefSubclassProc(control, message, wparam, lparam);
        if matches!(
            message,
            BM_CLICK
                | BM_SETCHECK
                | BM_SETSTATE
                | WM_CANCELMODE
                | WM_CAPTURECHANGED
                | WM_ENABLE
                | WM_KEYDOWN
                | WM_KEYUP
                | WM_KILLFOCUS
                | WM_LBUTTONDOWN
                | WM_LBUTTONUP
                | WM_SETFOCUS
                | WM_SETFONT
                | WM_SETTEXT
                | WM_SIZE
                | WM_UPDATEUISTATE
        ) && IsWindow(control) != 0
        {
            InvalidateRect(control, null(), 0);
        }
        result
    }
}

fn draw(control: HWND, dc: HDC) {
    let mut area = RECT::default();
    // SAFETY: Контрол и DC принадлежат текущей отрисовке, выбранные объекты DC восстанавливаются.
    unsafe {
        if GetClientRect(control, &mut area) == 0 || area.right <= 0 || area.bottom <= 0 {
            return;
        }
        let saved = SaveDC(dc);
        if saved == 0 {
            return;
        }
        let dpi = panel_dpi(GetParent(control));
        let px = |value| scale(value, dpi);
        let enabled = IsWindowEnabled(control) != 0;
        let checked = SendMessageW(control, BM_GETCHECK, 0, 0) == BST_CHECKED as LRESULT;
        let pressed = SendMessageW(control, BM_GETSTATE, 0, 0) & BST_PUSHED as LRESULT != 0;

        fill(dc, area, SURFACE);
        if GetFocus() == control {
            let brush = GetStockObject(DC_BRUSH);
            SetDCBrushColor(dc, ACCENT);
            FrameRect(dc, &area, brush);
        }
        let size = px(15);
        let left = px(2);
        let top = (area.bottom - size) / 2;
        let glyph = RECT {
            left,
            top,
            right: left + size,
            bottom: top + size,
        };
        let color = match (enabled, pressed, checked) {
            (true, true, _) => TEXT,
            (true, false, true) => ACCENT,
            _ => DESCRIPTION_COLOR,
        };
        rounded(dc, glyph, px(5), color);
        if checked {
            draw_mark(dc, glyph, dpi);
        } else {
            let edge = px(1);
            let center = RECT {
                left: glyph.left + edge,
                top: glyph.top + edge,
                right: glyph.right - edge,
                bottom: glyph.bottom - edge,
            };
            rounded(dc, center, px(3), SURFACE);
        }

        area.left = glyph.right + px(7);
        area.right -= px(2);
        draw_label(control, dc, area, enabled);
        RestoreDC(dc, saved);
    }
}

fn draw_mark(dc: HDC, glyph: RECT, dpi: u32) {
    let points = [(4, 8), (7, 11), (12, 5)].map(|(x, y)| POINT {
        x: glyph.left + scale(x, dpi),
        y: glyph.top + scale(y, dpi),
    });
    // SAFETY: Массив действует до конца Polyline, перо исключается из DC до освобождения.
    unsafe {
        let pen = CreatePen(PS_SOLID, scale(2, dpi), SURFACE);
        if !pen.is_null() {
            let previous = SelectObject(dc, pen);
            if !previous.is_null() {
                Polyline(dc, points.as_ptr(), points.len() as i32);
                SelectObject(dc, previous);
            }
            DeleteObject(pen);
        }
    }
}

fn draw_label(control: HWND, dc: HDC, mut area: RECT, enabled: bool) {
    if area.right <= area.left {
        return;
    }
    // SAFETY: Буфер вмещает строку и нулевой символ, шрифт контрола жив до конца отрисовки.
    unsafe {
        let capacity = GetWindowTextLengthW(control).saturating_add(1);
        let mut label = vec![0u16; capacity as usize];
        let length = GetWindowTextW(control, label.as_mut_ptr(), capacity);
        if length == 0 {
            return;
        }
        let font = SendMessageW(control, WM_GETFONT, 0, 0);
        if font != 0 {
            SelectObject(dc, font as _);
        }
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, if enabled { TEXT } else { DESCRIPTION_COLOR });
        let flags = DT_NOPREFIX | DT_WORDBREAK;
        let mut measured = area;
        let height = DrawTextW(
            dc,
            label.as_ptr(),
            length,
            &mut measured,
            flags | DT_CALCRECT,
        );
        area.top += ((area.bottom - area.top - height) / 2).max(0);
        DrawTextW(
            dc,
            label.as_ptr(),
            length,
            &mut area,
            flags | DT_END_ELLIPSIS,
        );
    }
}
