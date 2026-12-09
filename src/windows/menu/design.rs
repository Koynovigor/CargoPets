//! Цветовые роли, базовая типографика и общие примитивы панели.

use std::ptr::null_mut;

use windows_sys::{
    Win32::UI::{
        Controls::{
            CDDS_PREPAINT, CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, NMCUSTOMDRAW, ODS_DISABLED, ODS_FOCUS,
            ODS_SELECTED, TBM_GETTHUMBRECT,
        },
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::GetFocus,
        WindowsAndMessaging::{
            AW_ACTIVATE, AW_BLEND, AnimateWindow, DI_NORMAL, DrawIconEx, GWLP_USERDATA,
            GetClientRect, GetWindowLongPtrW, HICON, ICON_SMALL, SPI_GETCLIENTAREAANIMATION,
            SW_SHOW, SendMessageW, ShowWindow, SystemParametersInfoW, WM_GETFONT, WM_GETICON,
        },
    },
    Win32::{
        Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT},
        Graphics::Gdi::{
            BeginPaint, CreateFontW, DC_BRUSH, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
            DT_END_ELLIPSIS, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DrawTextW, EndPaint, FillRect,
            FrameRect, GRADIENT_FILL_RECT_H, GRADIENT_RECT, GetStockObject, GradientFill, HDC,
            HFONT, NULL_PEN, PAINTSTRUCT, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkMode,
            SetDCBrushColor, SetTextColor, TRANSPARENT, TRIVERTEX,
        },
    },
    w,
};

/// Поверхность панели и фон контролов.
pub(super) const SURFACE: COLORREF = rgb(31, 24, 34);
const CARD: COLORREF = rgb(49, 37, 50);
const ACTIVE: COLORREF = rgb(77, 52, 59);
/// Основной текст на поверхности панели.
pub(super) const TEXT: COLORREF = rgb(255, 242, 230);
const MUTED: COLORREF = rgb(218, 192, 182);
/// Цвет значения, заполненной шкалы и бегунка.
pub(super) const ACCENT: COLORREF = rgb(255, 178, 112);
const ACCENT_LIGHT: COLORREF = rgb(255, 210, 142);
const TRACK: COLORREF = rgb(111, 81, 93);
/// Размер общего знака в панели при 96 DPI.
pub(super) const ICON_SIZE: i32 = 24;
const FADE_IN_MS: u32 = 120;

const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    r | (g << 8) | (b << 16)
}

/// Переводит размер из 96 DPI в пиксели окна.
pub(super) fn scale(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

/// Возвращает масштаб разметки, сохранённый панелью при открытии.
pub(super) fn panel_dpi(window: HWND) -> u32 {
    // SAFETY: Панель хранит обычное число в своём поле пользовательских данных.
    unsafe {
        let dpi = GetWindowLongPtrW(window, GWLP_USERDATA);
        if dpi > 0 {
            dpi as u32
        } else {
            GetDpiForWindow(window).max(96)
        }
    }
}

/// Создаёт шрифт Segoe UI, который вызывающий код освобождает после закрытия панели.
pub(super) fn font(size: i32, dpi: u32, weight: i32) -> HFONT {
    // SAFETY: Имя семейства статическое и завершено нулём.
    unsafe {
        CreateFontW(
            -scale(size, dpi),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            0,
            0,
            0,
            u32::from(DEFAULT_PITCH),
            w!("Segoe UI"),
        )
    }
}

/// Показывает панель с коротким фейдом при включённых системных анимациях.
pub(super) fn show(window: HWND) {
    let mut animate = 0i32;
    // SAFETY: Настройка записывает BOOL, а окно принадлежит текущему потоку.
    unsafe {
        let enabled =
            SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0) != 0
                && animate != 0;
        if !enabled || AnimateWindow(window, FADE_IN_MS, AW_BLEND | AW_ACTIVATE) == 0 {
            ShowWindow(window, SW_SHOW);
        }
    }
}

fn fade(dc: HDC, rect: RECT) {
    if rect.left >= rect.right {
        return;
    }
    let vertex = |x, y, color: COLORREF| TRIVERTEX {
        x,
        y,
        Red: ((color & 0xFF) << 8) as u16,
        Green: (color & 0xFF00) as u16,
        Blue: ((color >> 8) & 0xFF00) as u16,
        Alpha: 0,
    };
    let vertices = [
        vertex(rect.left, rect.top, ACCENT_LIGHT),
        vertex(rect.right, rect.bottom, ACCENT),
    ];
    let mesh = GRADIENT_RECT {
        UpperLeft: 0,
        LowerRight: 1,
    };
    // SAFETY: Прямоугольник ссылается на два элемента живого массива вершин.
    unsafe {
        GradientFill(
            dc,
            vertices.as_ptr(),
            2,
            (&raw const mesh).cast(),
            1,
            GRADIENT_FILL_RECT_H,
        );
    }
}

fn fill(dc: HDC, rect: RECT, color: COLORREF) {
    // SAFETY: Контекст и прямоугольник получены при обработке отрисовки, кисть системная.
    unsafe {
        let brush = GetStockObject(DC_BRUSH);
        SetDCBrushColor(dc, color);
        FillRect(dc, &rect, brush);
    }
}

fn rounded(dc: HDC, rect: RECT, radius: i32, color: COLORREF) {
    // SAFETY: Системные кисть и перо живут дольше вызова, прежнее состояние DC восстанавливается.
    unsafe {
        let state = SaveDC(dc);
        SelectObject(dc, GetStockObject(DC_BRUSH));
        SelectObject(dc, GetStockObject(NULL_PEN));
        SetDCBrushColor(dc, color);
        RoundRect(
            dc,
            rect.left,
            rect.top,
            rect.right,
            rect.bottom,
            radius,
            radius,
        );
        RestoreDC(dc, state);
    }
}

fn text(dc: HDC, mut rect: RECT, value: &[u16], color: COLORREF) {
    // SAFETY: DrawTextW получает длину строки и доступный прямоугольник для расчёта.
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        DrawTextW(
            dc,
            value.as_ptr(),
            value.len() as i32,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
    }
}

/// Заполняет поверхность панели при WM_PAINT.
pub(super) fn paint_background(window: HWND) -> LRESULT {
    let mut paint = PAINTSTRUCT::default();
    // SAFETY: WM_PAINT допускает один BeginPaint и один EndPaint на окно.
    unsafe {
        let dc = BeginPaint(window, &mut paint);
        paint_surface(window, dc);
        EndPaint(window, &paint);
    }
    0
}

/// Рисует фон и знак в переданном контексте, включая кадр системного фейда.
pub(super) fn paint_surface(window: HWND, dc: HDC) {
    let mut area = RECT::default();
    // SAFETY: HWND и HDC действуют во время WM_PAINT или WM_PRINTCLIENT.
    unsafe {
        GetClientRect(window, &mut area);
        fill(dc, area, SURFACE);
        let icon = SendMessageW(window, WM_GETICON, ICON_SMALL as usize, 0) as HICON;
        if !icon.is_null() {
            let dpi = panel_dpi(window);
            let size = scale(ICON_SIZE, dpi);
            DrawIconEx(
                dc,
                scale(16, dpi),
                scale(19, dpi),
                icon,
                size,
                size,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }
}

/// Рисует кнопку с учётом фокуса, нажатия и доступности.
pub(super) fn paint_button(item: &DRAWITEMSTRUCT) {
    let hot = item.itemState & (ODS_FOCUS | ODS_SELECTED) != 0;
    let background = if hot { ACTIVE } else { CARD };
    let color = if item.itemState & ODS_DISABLED != 0 {
        MUTED
    } else {
        TEXT
    };
    let mut label = [0u16; 64];
    // SAFETY: DRAWITEMSTRUCT содержит живые HDC и HWND, GDI-состояние восстанавливается после вывода.
    unsafe {
        let state = SaveDC(item.hDC);
        let font = SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as HFONT;
        if !font.is_null() {
            SelectObject(item.hDC, font);
        }
        let length = windows_sys::Win32::UI::WindowsAndMessaging::GetWindowTextW(
            item.hwndItem,
            label.as_mut_ptr(),
            label.len() as i32,
        );
        let radius = scale(10, GetDpiForWindow(item.hwndItem).max(96));
        fill(item.hDC, item.rcItem, SURFACE);
        rounded(item.hDC, item.rcItem, radius, background);
        text(
            item.hDC,
            item.rcItem,
            &label[..length.max(0) as usize],
            color,
        );
        RestoreDC(item.hDC, state);
    }
}

/// Рисует шкалу, бегунок и видимый индикатор клавиатурного фокуса.
pub(super) fn paint_slider(draw: &NMCUSTOMDRAW) -> LRESULT {
    if draw.dwDrawStage != CDDS_PREPAINT {
        return 0;
    }
    let mut area = RECT::default();
    let mut thumb = RECT::default();
    // SAFETY: HWND и HDC действительны во время NM_CUSTOMDRAW, обе структуры доступны для записи.
    let (dpi, focused) = unsafe {
        GetClientRect(draw.hdr.hwndFrom, &mut area);
        SendMessageW(
            draw.hdr.hwndFrom,
            TBM_GETTHUMBRECT,
            0,
            (&raw mut thumb) as LPARAM,
        );
        (
            GetDpiForWindow(draw.hdr.hwndFrom).max(96),
            GetFocus() == draw.hdr.hwndFrom,
        )
    };
    let middle = (area.top + area.bottom) / 2;
    let half_thumb = ((thumb.right - thumb.left) / 2).max(5);
    let marker = thumb.left + half_thumb;
    let line_half = scale(2, dpi);
    let knob = scale(7, dpi);
    let line = RECT {
        left: area.left + half_thumb,
        top: middle - line_half,
        right: area.right - half_thumb,
        bottom: middle + line_half,
    };
    fill(draw.hdc, area, SURFACE);
    fill(draw.hdc, line, TRACK);
    fade(
        draw.hdc,
        RECT {
            right: marker,
            ..line
        },
    );
    rounded(
        draw.hdc,
        RECT {
            left: marker - knob,
            top: middle - knob,
            right: marker + knob,
            bottom: middle + knob,
        },
        knob * 2,
        ACCENT,
    );
    if focused {
        let outline = RECT {
            left: area.left + 1,
            top: area.top + 2,
            right: area.right - 1,
            bottom: area.bottom - 2,
        };
        // SAFETY: Рамка рисуется в том же HDC с системной кистью.
        unsafe {
            SetDCBrushColor(draw.hdc, TRACK);
            FrameRect(draw.hdc, &outline, GetStockObject(DC_BRUSH));
        }
    }
    CDRF_SKIPDEFAULT as LRESULT
}
