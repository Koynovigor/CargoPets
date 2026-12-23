//! Цветовые роли, базовая типографика и общие примитивы панели.

use std::{io, ptr::null_mut};

use windows_sys::{
    Win32::UI::{
        Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
        Controls::{
            CDDS_PREPAINT, CDRF_SKIPDEFAULT, DRAWITEMSTRUCT, NMCUSTOMDRAW, ODS_DISABLED, ODS_FOCUS,
            ODS_SELECTED,
        },
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{GetFocus, IsWindowEnabled},
        WindowsAndMessaging::{
            DI_NORMAL, DrawIconEx, GWLP_USERDATA, GetClientRect, GetParent, GetWindowLongPtrW,
            GetWindowTextLengthW, GetWindowTextW, HICON, ICON_SMALL, SPI_GETCLIENTAREAANIMATION,
            SPI_GETHIGHCONTRAST, SendMessageW, SystemParametersInfoW, WM_GETFONT, WM_GETICON,
        },
    },
    Win32::{
        Foundation::{COLORREF, HWND, LRESULT, RECT, SIZE},
        Graphics::Gdi::{
            BeginPaint, CreateCompatibleDC, DC_BRUSH, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS,
            DT_NOPREFIX, DT_WORDBREAK, DeleteDC, DrawTextW, EndPaint, FillRect, FrameRect,
            GRADIENT_FILL_RECT_H, GRADIENT_RECT, GetStockObject, GetTextExtentPoint32W,
            GradientFill, HDC, HFONT, NULL_PEN, PAINTSTRUCT, RestoreDC, RoundRect, SaveDC,
            SelectObject, SetBkMode, SetDCBrushColor, SetTextColor, TRANSPARENT, TRIVERTEX,
        },
    },
};

use super::slider;
use crate::{
    text::resource,
    windows::{last_error, plush::Character, popup::TAIL},
};

pub(super) use crate::windows::popup::{font, scale};

/// Поверхность панели и фон контролов.
pub(super) const SURFACE: COLORREF = rgb(31, 24, 34);
/// Поверхность нативного контрола в обычном состоянии.
pub(super) const CARD: COLORREF = rgb(49, 37, 50);
/// Поверхность контрола при нажатии и фокусе.
pub(super) const ACTIVE: COLORREF = rgb(77, 52, 59);
/// Основной текст на поверхности панели.
pub(super) const TEXT: COLORREF = rgb(255, 242, 230);
const MUTED: COLORREF = rgb(218, 192, 182);
/// Поверхность брендированного блока основного окна.
pub(super) const BRAND_SURFACE: COLORREF = rgb(55, 37, 49);
/// Акцент значения, шкалы, бегунка и основной команды реплики.
pub(super) const ACCENT: COLORREF = rgb(255, 178, 112);
const ACCENT_LIGHT: COLORREF = rgb(255, 210, 142);
const TRACK: COLORREF = rgb(111, 81, 93);
const THUMB_RADIUS: i32 = 7;
/// Размер общего знака в панели при 96 DPI.
pub(super) const ICON_SIZE: i32 = 24;
/// Горизонтальный отступ текста кнопки при 96 DPI.
pub(super) const BUTTON_TEXT_INSET: i32 = 10;

const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    r | (g << 8) | (b << 16)
}

/// Возвращает масштаб разметки, сохранённый панелью при открытии.
pub(super) fn panel_dpi(window: HWND) -> u32 {
    // SAFETY: Панель хранит обычное число в своём поле пользовательских данных.
    unsafe {
        let dpi = GetWindowLongPtrW(window, GWLP_USERDATA);
        if dpi != 0 {
            dpi.unsigned_abs() as u32
        } else {
            GetDpiForWindow(window).max(96)
        }
    }
}

/// Возвращает поле прикреплённой панели, оставленное для её хвостика.
pub(super) fn panel_inset(window: HWND, dpi: u32) -> i32 {
    // SAFETY: Отрицательный знак сохранённого числа DPI отмечает прикреплённую панель.
    if unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) } < 0 {
        scale(TAIL, dpi).max(1)
    } else {
        0
    }
}

/// Возвращает системное предпочтение для анимации интерфейса.
pub(super) fn animations_enabled() -> bool {
    let mut animate = 0i32;
    // SAFETY: Настройка записывает BOOL в переменную текущего потока.
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut animate).cast(), 0) != 0
            && animate != 0
    }
}

/// Сообщает, включена ли системная тема высокой контрастности.
pub(super) fn high_contrast_enabled() -> bool {
    let mut settings = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        ..HIGHCONTRASTW::default()
    };
    // SAFETY: SPI_GETHIGHCONTRAST заполняет подготовленную структуру, читается только поле флагов.
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            settings.cbSize,
            (&raw mut settings).cast(),
            0,
        ) != 0
            && settings.dwFlags & HCF_HIGHCONTRASTON != 0
    }
}

/// Владеет контекстом GDI для измерения подписей в выбранном шрифте.
pub(super) struct Measure(HDC);

impl Measure {
    /// Создаёт контекст, совместимый с экраном.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не создаёт контекст.
    pub(super) fn new() -> io::Result<Self> {
        // SAFETY: Нулевой дескриптор выбирает экранный контекст.
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return Err(last_error(resource!(OP_DRAW_CONTEXT)));
        }
        Ok(Self(dc))
    }

    /// Измеряет ширину однострочной подписи в пикселях заданного шрифта.
    pub(super) fn width(&self, font: HFONT, text: &str) -> i32 {
        // SAFETY: Шрифт и строка действительны на время вызова, выбор шрифта восстанавливается.
        unsafe {
            let previous = SelectObject(self.0, font);
            let maximum = text
                .lines()
                .map(|line| {
                    let units: Vec<u16> = line.encode_utf16().collect();
                    let mut size = SIZE::default();
                    GetTextExtentPoint32W(self.0, units.as_ptr(), units.len() as i32, &mut size);
                    size.cx
                })
                .max()
                .unwrap_or(0);
            SelectObject(self.0, previous);
            maximum
        }
    }

    /// Измеряет высоту сообщения с переносом в пределах заданной ширины.
    pub(super) fn wrapped_height(&self, font: HFONT, text: &str, width: i32) -> i32 {
        let units: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT {
            right: width,
            ..RECT::default()
        };
        // SAFETY: Шрифт, строка и прямоугольник действительны до конца вызова.
        unsafe {
            let previous = SelectObject(self.0, font);
            let height = DrawTextW(
                self.0,
                units.as_ptr(),
                units.len() as i32,
                &mut rect,
                DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX,
            );
            SelectObject(self.0, previous);
            height
        }
    }
}

impl Drop for Measure {
    fn drop(&mut self) {
        // SAFETY: Контекст принадлежит этому объекту, выбранные шрифты уже восстановлены.
        unsafe { DeleteDC(self.0) };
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

/// Заполняет прямоугольник системной кистью с выбранной ролью палитры.
pub(super) fn fill(dc: HDC, rect: RECT, color: COLORREF) {
    // SAFETY: Контекст и прямоугольник получены при обработке отрисовки, кисть системная.
    unsafe {
        let brush = GetStockObject(DC_BRUSH);
        SetDCBrushColor(dc, color);
        FillRect(dc, &rect, brush);
    }
}

/// Заполняет скруглённый прямоугольник без обводки.
pub(super) fn rounded(dc: HDC, rect: RECT, radius: i32, color: COLORREF) {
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

fn text(dc: HDC, mut rect: RECT, value: &[u16], color: COLORREF, dpi: u32) {
    let inset = scale(BUTTON_TEXT_INSET, dpi);
    rect.left += inset;
    rect.right -= inset;
    let flags = DT_CENTER | DT_WORDBREAK | DT_NOPREFIX;
    let mut measured = rect;
    // SAFETY: DrawTextW получает длину строки и доступный прямоугольник для расчёта.
    unsafe {
        SetBkMode(dc, TRANSPARENT as i32);
        SetTextColor(dc, color);
        let height = DrawTextW(
            dc,
            value.as_ptr(),
            value.len() as i32,
            &mut measured,
            flags | DT_CALCRECT,
        );
        rect.top += ((rect.bottom - rect.top - height) / 2).max(0);
        DrawTextW(
            dc,
            value.as_ptr(),
            value.len() as i32,
            &mut rect,
            flags | DT_END_ELLIPSIS,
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

/// Рисует фон и знак в переданном контексте, в том числе по запросу WM_PRINTCLIENT.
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
            let inset = panel_inset(window, dpi);
            DrawIconEx(
                dc,
                scale(16, dpi) + inset,
                scale(19, dpi) + inset,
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

/// Рисует фон и блок с крупным знаком основного окна с учётом прокрутки.
pub(super) fn paint_dashboard(
    window: HWND,
    dc: HDC,
    edge: i32,
    width: i32,
    height: i32,
    scroll: i32,
) {
    let dpi = panel_dpi(window);
    let px = |value| scale(value, dpi);
    let mut client = RECT::default();
    // SAFETY: Окно и контекст действуют на протяжении отрисовки, RECT доступен для записи.
    unsafe { GetClientRect(window, &mut client) };
    fill(dc, client, SURFACE);
    let hero = RECT {
        left: px(edge),
        top: px(18) - scroll,
        right: px(edge + width),
        bottom: px(18 + height) - scroll,
    };
    if hero.bottom <= 0 {
        return;
    }
    rounded(dc, hero, px(18), BRAND_SURFACE);
    let accent = RECT {
        left: hero.left + px(12),
        top: hero.top + px(24),
        right: hero.left + px(16),
        bottom: hero.bottom - px(24),
    };
    rounded(dc, accent, px(4), ACCENT);
    // SAFETY: Окно владеет дескриптором значка до конца текущего кадра.
    unsafe {
        let icon = SendMessageW(window, WM_GETICON, ICON_SMALL as usize, 0) as HICON;
        if !icon.is_null() {
            DrawIconEx(
                dc,
                hero.left + px(22),
                hero.top + px(22),
                icon,
                px(60),
                px(60),
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }
}

/// Цвет описания в брендированном блоке.
pub(super) const DESCRIPTION_COLOR: COLORREF = MUTED;

/// Рисует обычную или акцентную кнопку с учётом фокуса, нажатия и доступности.
pub(super) fn paint_button(item: &DRAWITEMSTRUCT, primary: bool) {
    let hot = item.itemState & (ODS_FOCUS | ODS_SELECTED) != 0;
    let enabled = item.itemState & ODS_DISABLED == 0;
    let (background, color) = if primary && enabled {
        (if hot { ACCENT_LIGHT } else { ACCENT }, SURFACE)
    } else {
        (
            if hot { ACTIVE } else { CARD },
            if enabled { TEXT } else { MUTED },
        )
    };
    // SAFETY: DRAWITEMSTRUCT содержит живые HDC и HWND, GDI-состояние восстанавливается после вывода.
    unsafe {
        let state = SaveDC(item.hDC);
        let font = SendMessageW(item.hwndItem, WM_GETFONT, 0, 0) as HFONT;
        if !font.is_null() {
            SelectObject(item.hDC, font);
        }
        let capacity = GetWindowTextLengthW(item.hwndItem) + 1;
        let mut label = vec![0u16; capacity as usize];
        let length = GetWindowTextW(item.hwndItem, label.as_mut_ptr(), capacity);
        let dpi = panel_dpi(GetParent(item.hwndItem));
        let radius = scale(10, dpi);
        fill(item.hDC, item.rcItem, SURFACE);
        rounded(item.hDC, item.rcItem, radius, background);
        text(
            item.hDC,
            item.rcItem,
            &label[..length.max(0) as usize],
            color,
            dpi,
        );
        RestoreDC(item.hDC, state);
    }
}

/// Рисует постоянный контур выбора и отдельное выделение клавиатурного фокуса.
pub(super) fn paint_character(item: &DRAWITEMSTRUCT, kind: Character, festive: bool) {
    use tiny_skia::Pixmap;
    use windows_sys::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, SetDIBitsToDevice,
    };
    // SAFETY: Windows передаёт HWND и контекст живой дочерней кнопки.
    let (dpi, selected) = unsafe {
        (
            panel_dpi(GetParent(item.hwndItem)),
            GetWindowLongPtrW(item.hwndItem, GWLP_USERDATA) != 0,
        )
    };
    let mut rect = item.rcItem;
    let radius = scale(10, dpi);
    fill(item.hDC, rect, SURFACE);
    for (show, color) in [
        (item.itemState & (ODS_FOCUS | ODS_SELECTED) != 0, TEXT),
        (selected, ACCENT),
    ] {
        if show {
            rounded(item.hDC, rect, radius, color);
            let inset = scale(2, dpi);
            rect.left += inset;
            rect.top += inset;
            rect.right -= inset;
            rect.bottom -= inset;
        }
    }
    rounded(item.hDC, rect, radius, CARD);
    let h = item.rcItem.bottom - item.rcItem.top - scale(6, dpi);
    if h <= 0 {
        return;
    }
    let w = h * 9 / 10;
    // На поток окна приходится не более одной миниатюры каждого оформления для текущего DPI.
    thread_local! {
        static THUMBNAILS: std::cell::RefCell<[Option<(bool, Pixmap)>; Character::ALL.len()]> =
            const { std::cell::RefCell::new([const { None }; Character::ALL.len()]) };
    }
    THUMBNAILS.with_borrow_mut(|cache| {
        let entry = &mut cache[kind as usize];
        if entry
            .as_ref()
            .is_none_or(|(dressed, image)| *dressed != festive || image.height() != h as u32)
        {
            let Some(mut image) = Pixmap::new(w as u32, h as u32) else {
                return;
            };
            crate::windows::art::thumbnail(&mut image, kind, festive);
            let [r, g, b, _] = CARD.to_le_bytes();
            for pixel in image.data_mut().as_chunks_mut::<4>().0 {
                let [red, green, blue, a] = *pixel;
                let over = |src: u8, bg: u8| {
                    src.saturating_add(((255 - u16::from(a)) * u16::from(bg) / 255) as u8)
                };
                *pixel = [over(blue, b), over(green, g), over(red, r), 255];
            }
            *entry = Some((festive, image));
        }
        let Some((_, image)) = entry else {
            return;
        };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        // SAFETY: Синхронный вывод читает w × h пикселей BGRX из буфера текущего потока.
        unsafe {
            SetDIBitsToDevice(
                item.hDC,
                (rect.left + rect.right - w) / 2,
                item.rcItem.bottom - h - scale(5, dpi),
                w as u32,
                h as u32,
                0,
                0,
                0,
                h as u32,
                image.data().as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
            );
        }
    });
}

/// Рисует шкалу, бегунок и видимый индикатор клавиатурного фокуса.
pub(super) fn paint_slider(draw: &NMCUSTOMDRAW) -> LRESULT {
    if draw.dwDrawStage != CDDS_PREPAINT {
        return 0;
    }
    let mut area = RECT::default();
    let control = draw.hdr.hwndFrom;
    // SAFETY: HWND и HDC действительны во время NM_CUSTOMDRAW, RECT доступен для записи.
    let (dpi, focused, enabled) = unsafe {
        GetClientRect(control, &mut area);
        (
            panel_dpi(GetParent(control)),
            GetFocus() == control,
            IsWindowEnabled(control) != 0,
        )
    };
    let middle = (area.top + area.bottom) / 2;
    let [left, right] = slider_ends(area.right, dpi);
    let marker = slider::marker(control, [left, right]);
    let line_half = scale(2, dpi).max(1);
    let knob = scale(THUMB_RADIUS, dpi).max(1);
    let line = RECT {
        left,
        top: middle - line_half,
        right,
        bottom: middle + line_half,
    };
    fill(draw.hdc, area, SURFACE);
    fill(draw.hdc, line, TRACK);
    if enabled {
        fade(
            draw.hdc,
            RECT {
                right: marker,
                ..line
            },
        );
    }
    rounded(
        draw.hdc,
        RECT {
            left: marker - knob,
            top: middle - knob,
            right: marker + knob,
            bottom: middle + knob,
        },
        knob * 2,
        if enabled { ACCENT } else { TRACK },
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

/// Возвращает крайние позиции центра бегунка в клиентских координатах.
pub(super) fn slider_ends(width: i32, dpi: u32) -> [i32; 2] {
    let last = (width - 1).max(0);
    let inset = scale(THUMB_RADIUS, dpi).max(1).min(last / 2);
    [inset, last - inset]
}
