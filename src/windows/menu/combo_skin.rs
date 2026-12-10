//! Оформление системного списка выбора языка.

use std::io;

use windows_sys::Win32::{
    Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        BeginPaint, COLOR_GRAYTEXT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_WINDOW,
        COLOR_WINDOWTEXT, DC_BRUSH, DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER,
        DrawTextW, EndPaint, GetStockObject, GetSysColor, HDC, HFONT, InvalidateRect, NULL_PEN,
        PAINTSTRUCT, Polygon, RestoreDC, SaveDC, SelectObject, SetBkColor, SetBkMode,
        SetDCBrushColor, SetTextColor, TRANSPARENT,
    },
    UI::{
        Controls::{DRAWITEMSTRUCT, ODS_COMBOBOXEDIT, ODS_DISABLED, ODS_FOCUS, ODS_SELECTED},
        Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled},
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            CB_GETCURSEL, CB_GETDROPPEDSTATE, CB_GETLBTEXT, CB_GETLBTEXTLEN, CB_SETCURSEL,
            CB_SETITEMHEIGHT, CB_SHOWDROPDOWN, DefWindowProcW, GetClientRect, GetParent,
            SendMessageW, WM_CAPTURECHANGED, WM_CHAR, WM_CTLCOLORLISTBOX,
            WM_DPICHANGED_AFTERPARENT, WM_ENABLE, WM_ERASEBKGND, WM_GETFONT, WM_KEYDOWN,
            WM_KILLFOCUS, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT,
            WM_PRINTCLIENT, WM_SETFOCUS, WM_SETFONT,
        },
    },
};

use crate::text::resource;

use super::design::{
    ACCENT, ACTIVE, BUTTON_TEXT_INSET, CARD, DESCRIPTION_COLOR, SURFACE, TEXT, fill,
    high_contrast_enabled, panel_dpi, rounded, scale,
};

const SUBCLASS_ID: usize = 1;
const FIELD_HEIGHT: i32 = 23;
const ROW_HEIGHT: i32 = 26;
const ARROW_SPACE: i32 = 28;

/// Подключает оформление к `CBS_DROPDOWNLIST | CBS_OWNERDRAWFIXED | CBS_HASSTRINGS`.
///
/// Размеры строк задаются через CB_SETITEMHEIGHT для текущего DPI.
/// Ввод, выбор и открытие списка обслуживает системный ComboBox.
///
/// # Errors
///
/// Возвращает ошибку, если Win32 не устанавливает обработчик.
pub(super) fn attach(control: HWND) -> io::Result<()> {
    // SAFETY: Контрол принадлежит текущему потоку, обработчик не сохраняет указателей.
    if unsafe { SetWindowSubclass(control, Some(handle), SUBCLASS_ID, 0) } == 0 {
        return Err(io::Error::other(resource!(ERROR_PANEL_UPDATE)));
    }
    resize_items(control);
    Ok(())
}

/// Заполняет свободную часть списка цветом панели или системным цветом высокой контрастности.
pub(super) fn list_background(dc: HDC) -> LRESULT {
    let (background, _) = row_colors(false, true, high_contrast_enabled());
    // SAFETY: Контекст получен в WM_CTLCOLORLISTBOX, кисть принадлежит системе.
    unsafe {
        SetBkColor(dc, background);
        SetDCBrushColor(dc, background);
        GetStockObject(DC_BRUSH) as LRESULT
    }
}

/// Рисует строку Combobox по данным WM_DRAWITEM и использует сохранённую нативную подпись.
pub(super) fn paint_item(item: &DRAWITEMSTRUCT) {
    let enabled = item.itemState & ODS_DISABLED == 0;
    let field = item.itemState & ODS_COMBOBOXEDIT != 0;
    let high_contrast = high_contrast_enabled();
    let focused = item.itemState & (ODS_FOCUS | ODS_SELECTED) != 0;
    let (background, foreground) =
        row_colors(focused && (!field || high_contrast), enabled, high_contrast);
    let dpi = control_dpi(item.hwndItem);
    let mut rect = item.rcItem;
    let label = label(item.hwndItem, item.itemID as WPARAM);
    // SAFETY: HWND и HDC действуют во время WM_DRAWITEM, настройки контекста восстанавливаются.
    unsafe {
        let state = SaveDC(item.hDC);
        if state == 0 {
            return;
        }
        fill(item.hDC, rect, background);
        if focused && enabled && !field && !high_contrast {
            fill(
                item.hDC,
                RECT {
                    left: rect.left + scale(3, dpi),
                    right: rect.left + scale(5, dpi),
                    top: rect.top + scale(4, dpi),
                    bottom: rect.bottom - scale(4, dpi),
                },
                ACCENT,
            );
        }
        rect.left += scale(BUTTON_TEXT_INSET, dpi);
        rect.right -= scale(BUTTON_TEXT_INSET, dpi);
        draw_label(item.hwndItem, item.hDC, rect, &label, foreground);
        RestoreDC(item.hDC, state);
    }
}

unsafe extern "system" fn handle(
    control: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    match message {
        WM_MOUSEWHEEL if unsafe { SendMessageW(control, CB_GETDROPPEDSTATE, 0, 0) } == 0 => {
            // SAFETY: Для закрытого списка DefWindowProcW передаёт колесо родительскому окну.
            return unsafe { DefWindowProcW(control, message, wparam, lparam) };
        }
        WM_PAINT if !high_contrast_enabled() => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: Этот обработчик полностью обслуживает WM_PAINT одним BeginPaint и EndPaint.
            unsafe {
                let dc = BeginPaint(control, &mut paint);
                if !dc.is_null() {
                    paint_field(control, dc);
                }
                EndPaint(control, &paint);
            }
            return 0;
        }
        WM_PRINTCLIENT if wparam != 0 && !high_contrast_enabled() => {
            paint_field(control, wparam as HDC);
            return 0;
        }
        WM_ERASEBKGND if !high_contrast_enabled() => return 1,
        WM_CTLCOLORLISTBOX => return list_background(wparam as HDC),
        WM_NCDESTROY => {
            // SAFETY: Обработчик снимает свою подписку при уничтожении окна.
            unsafe { RemoveWindowSubclass(control, Some(handle), id) };
        }
        _ => {}
    }
    // SAFETY: Исходное сообщение передаётся нативному обработчику с теми же параметрами.
    let result = unsafe { DefSubclassProc(control, message, wparam, lparam) };
    match message {
        WM_SETFONT | WM_DPICHANGED_AFTERPARENT => resize_items(control),
        WM_SETFOCUS | WM_KILLFOCUS | WM_ENABLE | WM_LBUTTONDOWN | WM_LBUTTONUP
        | WM_CAPTURECHANGED | WM_MOUSEWHEEL | WM_KEYDOWN | WM_CHAR | CB_SETCURSEL
        | CB_SHOWDROPDOWN => {
            // SAFETY: Обработчик запрашивает перерисовку клиентской области текущего контрола.
            unsafe { InvalidateRect(control, std::ptr::null(), 0) };
        }
        _ => {}
    }
    result
}

fn resize_items(control: HWND) {
    let dpi = control_dpi(control);
    // SAFETY: Указатели не передаются. Индекс -1 задаёт высоту поля, индекс 0 — высоту строк.
    unsafe {
        SendMessageW(
            control,
            CB_SETITEMHEIGHT,
            usize::MAX,
            scale(FIELD_HEIGHT, dpi) as LPARAM,
        );
        SendMessageW(
            control,
            CB_SETITEMHEIGHT,
            0,
            scale(ROW_HEIGHT, dpi) as LPARAM,
        );
        InvalidateRect(control, std::ptr::null(), 0);
    }
}

fn control_dpi(control: HWND) -> u32 {
    // SAFETY: Контрол принадлежит текущей панели.
    panel_dpi(unsafe { GetParent(control) })
}

fn row_colors(selected: bool, enabled: bool, high_contrast: bool) -> (COLORREF, COLORREF) {
    let selected = enabled && selected;
    if high_contrast {
        let background = if selected {
            COLOR_HIGHLIGHT
        } else {
            COLOR_WINDOW
        };
        let foreground = if !enabled {
            COLOR_GRAYTEXT
        } else if selected {
            COLOR_HIGHLIGHTTEXT
        } else {
            COLOR_WINDOWTEXT
        };
        // SAFETY: GetSysColor принимает только идентификатор системной цветовой роли.
        return unsafe { (GetSysColor(background), GetSysColor(foreground)) };
    }
    (
        if selected { ACTIVE } else { CARD },
        if enabled { TEXT } else { DESCRIPTION_COLOR },
    )
}

fn label(control: HWND, index: WPARAM) -> Vec<u16> {
    // SAFETY: CBS_HASSTRINGS хранит подписи на этом GUI-потоке, между запросами список не меняется.
    unsafe {
        let length = SendMessageW(control, CB_GETLBTEXTLEN, index, 0);
        if length <= 0 {
            return Vec::new();
        }
        let mut text = vec![0; length as usize + 1];
        let copied = SendMessageW(control, CB_GETLBTEXT, index, text.as_mut_ptr() as LPARAM);
        text.truncate(copied.max(0) as usize);
        text
    }
}

fn draw_label(control: HWND, dc: HDC, mut rect: RECT, label: &[u16], color: COLORREF) {
    if rect.left >= rect.right || label.is_empty() {
        return;
    }
    // SAFETY: Отрисовка использует живой HDC. Выбранный шрифт и параметры восстанавливает вызывающий код.
    unsafe {
        let font = SendMessageW(control, WM_GETFONT, 0, 0) as HFONT;
        if !font.is_null() {
            SelectObject(dc, font);
        }
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        DrawTextW(
            dc,
            label.as_ptr(),
            label.len() as i32,
            &mut rect,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }
}

fn paint_field(control: HWND, dc: HDC) {
    let mut rect = RECT::default();
    // SAFETY: HWND и HDC действуют в WM_PAINT или WM_PRINTCLIENT.
    let (focused, enabled, expanded, index) = unsafe {
        GetClientRect(control, &mut rect);
        (
            GetFocus() == control,
            IsWindowEnabled(control) != 0,
            SendMessageW(control, CB_GETDROPPEDSTATE, 0, 0) != 0,
            SendMessageW(control, CB_GETCURSEL, 0, 0),
        )
    };
    let dpi = control_dpi(control);
    let px = |value| scale(value, dpi);
    let (background, foreground) = row_colors(focused || expanded, enabled, false);
    // SAFETY: Сохраняем состояние контекста до смены объектов GDI.
    let state = unsafe { SaveDC(dc) };
    if state == 0 {
        return;
    }
    fill(dc, rect, SURFACE);
    if enabled && (focused || expanded) {
        rounded(dc, rect, px(10), ACCENT);
        let inset = px(1).max(1);
        rect.left += inset;
        rect.top += inset;
        rect.right -= inset;
        rect.bottom -= inset;
    }
    rounded(dc, rect, px(10), background);
    draw_arrow(
        dc,
        (rect.right - px(15), (rect.top + rect.bottom) / 2),
        dpi,
        expanded,
        if enabled { ACCENT } else { DESCRIPTION_COLOR },
    );
    rect.left += px(BUTTON_TEXT_INSET);
    rect.right -= px(ARROW_SPACE);
    if index >= 0 {
        draw_label(
            control,
            dc,
            rect,
            &label(control, index as WPARAM),
            foreground,
        );
    }
    // SAFETY: Восстанавливаем сохранение текущего HDC.
    unsafe { RestoreDC(dc, state) };
}

fn draw_arrow(dc: HDC, (x, y): (i32, i32), dpi: u32, expanded: bool, color: COLORREF) {
    let width = scale(5, dpi);
    let depth = scale(2, dpi) * if expanded { -1 } else { 1 };
    let thickness = scale(2, dpi).max(1);
    let points = [
        POINT {
            x: x - width,
            y: y - depth,
        },
        POINT { x, y: y + depth },
        POINT {
            x: x + width,
            y: y - depth,
        },
        POINT {
            x: x + width,
            y: y - depth + thickness,
        },
        POINT {
            x,
            y: y + depth + thickness,
        },
        POINT {
            x: x - width,
            y: y - depth + thickness,
        },
    ];
    // SAFETY: Точки принадлежат локальному массиву, системные объекты GDI остаются живы.
    unsafe {
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(NULL_PEN));
        SetDCBrushColor(dc, color);
        Polygon(dc, points.as_ptr(), points.len() as i32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropdown_rows_use_the_panel_colors_for_each_selection_state() {
        assert_eq!(row_colors(false, true, false), (CARD, TEXT));
        assert_eq!(row_colors(true, true, false), (ACTIVE, TEXT));
        assert_eq!(row_colors(false, false, false), (CARD, DESCRIPTION_COLOR));
    }
}
