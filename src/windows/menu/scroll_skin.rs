use std::{io, ptr::null};

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    Graphics::Gdi::{BeginPaint, EndPaint, HDC, InvalidateRect, PAINTSTRUCT},
    UI::{
        Input::KeyboardAndMouse::{GetCapture, IsWindowEnabled},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GetClientRect, GetParent, GetScrollBarInfo, OBJID_CLIENT, SCROLLBARINFO, WM_CANCELMODE,
            WM_CAPTURECHANGED, WM_ENABLE, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_LBUTTONUP,
            WM_MOUSEMOVE, WM_NCDESTROY, WM_PAINT, WM_PRINTCLIENT,
        },
    },
};

use crate::text::resource;

use super::{design, last_error};

/// Рисует полосу прокрутки, сохраняя системный диапазон, ввод и интерфейс доступности.
///
/// # Errors
///
/// Возвращает ошибку подключения оконной процедуры к полосе прокрутки.
pub(super) fn attach(control: HWND) -> io::Result<()> {
    // SAFETY: Подкласс принадлежит текущему потоку и снимается при уничтожении контрола.
    if unsafe { SetWindowSubclass(control, Some(procedure), 1, 0) } == 0 {
        return Err(last_error(resource!(OP_PANEL_DPI_LAYOUT)));
    }
    Ok(())
}

fn paint(control: HWND, dc: HDC) {
    let mut bounds = RECT::default();
    let mut info = SCROLLBARINFO {
        cbSize: size_of::<SCROLLBARINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: Контрол принадлежит этому потоку, обе структуры доступны для записи.
    let (dpi, enabled, dragging, measured) = unsafe {
        GetClientRect(control, &mut bounds);
        (
            design::panel_dpi(GetParent(control)),
            IsWindowEnabled(control) != 0,
            GetCapture() == control,
            GetScrollBarInfo(control, OBJID_CLIENT, &mut info) != 0,
        )
    };
    design::fill(dc, bounds, design::SURFACE);
    if !enabled || !measured {
        return;
    }
    let px = |value| design::scale(value, dpi);
    let center = bounds.right / 2;
    let track = RECT {
        left: center - px(3),
        right: center + px(3),
        top: info.dxyLineButton,
        bottom: bounds.bottom - info.dxyLineButton,
    };
    design::rounded(dc, track, px(6), design::CARD);
    let thumb = RECT {
        left: center - px(5),
        right: center + px(5),
        top: info.xyThumbTop,
        bottom: info.xyThumbBottom,
    };
    let ink = if dragging {
        design::ACCENT
    } else {
        design::DESCRIPTION_COLOR
    };
    design::rounded(dc, thumb, px(8), ink);
    for (y, direction) in [
        (info.dxyLineButton / 2, -1),
        (bounds.bottom - info.dxyLineButton / 2, 1),
    ] {
        for offset in 0..3 {
            let width = px(3 - offset).max(1);
            let row = y + direction * offset;
            design::fill(
                dc,
                RECT {
                    left: center - width,
                    top: row,
                    right: center + width + 1,
                    bottom: row + 1,
                },
                design::DESCRIPTION_COLOR,
            );
        }
    }
}

unsafe extern "system" fn procedure(
    control: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_PAINT if !design::high_contrast_enabled() => {
            let mut paint_info = PAINTSTRUCT::default();
            // SAFETY: Контекст используется только между BeginPaint и EndPaint.
            unsafe {
                let dc = BeginPaint(control, &mut paint_info);
                if !dc.is_null() {
                    paint(control, dc);
                }
                EndPaint(control, &paint_info);
            }
            0
        }
        WM_PRINTCLIENT if wparam != 0 && !design::high_contrast_enabled() => {
            paint(control, wparam as HDC);
            0
        }
        WM_ERASEBKGND if !design::high_contrast_enabled() => 1,
        WM_NCDESTROY => {
            // SAFETY: Снимаем только установленный на этом контроле подкласс.
            unsafe {
                RemoveWindowSubclass(control, Some(procedure), id);
                DefSubclassProc(control, message, wparam, lparam)
            }
        }
        // SAFETY: Системный контрол обрабатывает исходное сообщение и сохраняет состояние.
        _ => unsafe {
            let result = DefSubclassProc(control, message, wparam, lparam);
            if matches!(
                message,
                WM_ENABLE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_CANCELMODE | WM_CAPTURECHANGED
            ) || message == WM_MOUSEMOVE && GetCapture() == control
            {
                InvalidateRect(control, null(), 0);
            }
            result
        },
    }
}
