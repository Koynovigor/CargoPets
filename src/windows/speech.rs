use std::{
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM,
        },
        Graphics::Gdi::{
            BeginPaint, CreateRectRgn, DC_BRUSH, DT_CALCRECT, DT_CENTER, DT_END_ELLIPSIS,
            DT_NOPREFIX, DT_WORDBREAK, DeleteObject, DrawTextW, EndPaint, FillRect, FrameRgn,
            GetDC, GetStockObject, GetWindowRgn, HFONT, InvalidateRect, PAINTSTRUCT, RGN_ERROR,
            ReleaseDC, SelectObject, SetBkMode, SetDCBrushColor, SetTextColor, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, GWLP_USERDATA, GetClientRect,
                GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, LWA_ALPHA, MA_NOACTIVATE,
                RegisterClassW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOZORDER,
                SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
                ShowWindow, WM_MOUSEACTIVATE, WM_PAINT, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
                WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
            },
        },
    },
    w,
};

use crate::{
    pet::{Frame, Speech},
    text::{resource, wide},
};

use super::{
    art::Surface,
    last_error,
    popup::{Placement, Preference, font, frame_center, scale, work_area},
};

/// Выбирает единый текст для облачка и уведомления Windows на текущем языке.
pub(super) fn reminder(kind: Speech) -> &'static str {
    match kind {
        Speech::Stretch => resource!(REMINDER_STRETCH),
        Speech::RestEyes => resource!(REMINDER_EYES),
    }
}

const CLASS: windows_sys::core::PCWSTR = w!("CargoPets.Speech");
const BACKGROUND: u32 = 0x00eff8ff;
const INK: u32 = 0x00322531;
const BORDER: u32 = 0x009fbedb;
const GAP: i32 = 2;
const TAIL_DEPTH: i32 = 6;
const HORIZONTAL_PADDING: i32 = TAIL_DEPTH + 10;
const VERTICAL_PADDING: i32 = TAIL_DEPTH + 6;
const MAX_TEXT_WIDTH: i32 = 204;
const TEXT_FLAGS: u32 = DT_WORDBREAK | DT_CENTER | DT_NOPREFIX;

struct Shown {
    frame: Frame,
    panel: Option<Placement>,
    max_width: i32,
    placement: Placement,
}

/// Владеет некликабельным облачком реплики над питомцем и его шрифтом.
pub(super) struct Bubble {
    hwnd: HWND,
    font: HFONT,
    dpi: u32,
    speech: String,
    shown: Option<Shown>,
}

impl Bubble {
    /// Подгоняет облачко под текст и размещает рядом с видимой частью кадра.
    /// Сохраняет шрифт и размеры текста при перемещении.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не позволяет обновить окно, форму или шрифт.
    pub(super) fn sync(
        bubble: &mut Option<Self>,
        owner: HWND,
        surface: &mut Surface,
        frame: Frame,
        speech: Option<&str>,
        panel: Option<Placement>,
        desktop_changed: bool,
    ) -> io::Result<()> {
        let Some(speech) = speech else {
            *bubble = None;
            return Ok(());
        };
        // SAFETY: Владелец — живое окно питомца на текущем потоке.
        let dpi = unsafe { GetDpiForWindow(owner) }.max(96);
        if !desktop_changed
            && bubble.as_ref().is_some_and(|current| {
                current.dpi == dpi
                    && current.speech == speech
                    && current
                        .shown
                        .as_ref()
                        .is_some_and(|shown| shown.frame == frame && shown.panel == panel)
            })
        {
            return Ok(());
        }
        let Some(area) = work_area(frame_center(frame)) else {
            *bubble = None;
            return Ok(());
        };
        let max_width = (area.right - area.left - 2 * scale(HORIZONTAL_PADDING, dpi))
            .min(scale(MAX_TEXT_WIDTH, dpi));
        if max_width <= 0 {
            *bubble = None;
            return Ok(());
        }
        let current = match bubble {
            Some(current) if current.dpi == dpi => current,
            _ => bubble.insert(Self::new(owner, dpi)?),
        };
        let extent = if let Some(shown) = &current.shown
            && current.speech == speech
            && shown.max_width == max_width
        {
            shown.placement.extent
        } else {
            current.measure(speech, max_width)?
        };
        let gap = scale(GAP, dpi);
        let mut body = surface.visible_bounds(frame)?;
        body.left -= gap;
        body.top -= gap;
        body.right += gap;
        body.bottom += gap;
        let placement = Placement::adjacent(
            body,
            area,
            extent,
            scale(TAIL_DEPTH, dpi),
            Preference::Above,
            panel,
        );
        if let Some(placement) = placement {
            current.show(
                Shown {
                    frame,
                    panel,
                    max_width,
                    placement,
                },
                speech,
            )?;
        } else {
            *bubble = None;
        }
        Ok(())
    }

    fn new(owner: HWND, dpi: u32) -> io::Result<Self> {
        // SAFETY: Класс, окно и шрифт создаются на потоке окна-владельца.
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(window_proc),
                hInstance: instance,
                lpszClassName: CLASS,
                ..WNDCLASSW::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(last_error(resource!(OP_SPEECH_CLASS)));
            }
            let hwnd = CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOOLWINDOW
                    | WS_EX_TOPMOST
                    | WS_EX_TRANSPARENT,
                CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                owner,
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(last_error(resource!(OP_SPEECH_WINDOW)));
            }
            let bubble = Self {
                hwnd,
                font: font(14, dpi, 500),
                dpi,
                speech: String::new(),
                shown: None,
            };
            if bubble.font.is_null() {
                return Err(last_error(resource!(OP_SPEECH_FONT)));
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, bubble.font as isize);
            if SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA) == 0 {
                return Err(last_error(resource!(OP_LAYER_ALPHA)));
            }
            Ok(bubble)
        }
    }

    fn measure(&self, speech: &str, max_width: i32) -> io::Result<[i32; 2]> {
        let text = wide(speech);
        let mut rect = RECT {
            right: max_width,
            ..RECT::default()
        };
        // SAFETY: Дескриптор окна и шрифт принадлежат self, UTF-16 доступен до конца вызова.
        let height = unsafe {
            let dc = GetDC(self.hwnd);
            if dc.is_null() {
                return Err(last_error(resource!(OP_SPEECH_CONTEXT)));
            }
            let previous = SelectObject(dc, self.font);
            let height = DrawTextW(dc, text.as_ptr(), -1, &mut rect, TEXT_FLAGS | DT_CALCRECT);
            SelectObject(dc, previous);
            ReleaseDC(self.hwnd, dc);
            height
        };
        if height == 0 {
            return Err(last_error(resource!(OP_SPEECH_MEASURE)));
        }
        Ok([
            rect.right.min(max_width) + 2 * scale(HORIZONTAL_PADDING, self.dpi),
            height + 2 * scale(VERTICAL_PADDING, self.dpi),
        ])
    }

    fn show(&mut self, next: Shown, speech: &str) -> io::Result<()> {
        let placement = next.placement;
        let previous = self.shown.as_ref();
        // SAFETY: Дескриптор действителен, строка доступна до конца SetWindowTextW.
        unsafe {
            if previous.is_none_or(|shown| {
                shown.placement.origin != placement.origin
                    || shown.placement.extent != placement.extent
            }) {
                let [width, height] = placement.extent;
                let origin = placement.origin;
                if SetWindowPos(
                    self.hwnd,
                    null_mut(),
                    origin.x,
                    origin.y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                ) == 0
                {
                    return Err(last_error(resource!(OP_SPEECH_MOVE)));
                }
            }
            if previous.is_none() || self.speech != speech {
                let text = wide(speech);
                if SetWindowTextW(self.hwnd, text.as_ptr()) == 0 {
                    return Err(last_error(resource!(OP_SPEECH_TEXT)));
                }
                speech.clone_into(&mut self.speech);
                InvalidateRect(self.hwnd, null(), 0);
            }
        }
        if previous.is_none_or(|shown| !placement.same_shape(shown.placement)) {
            placement.apply_shape(self.hwnd)?;
        }
        if previous.is_none() {
            // SAFETY: Готовое окно принадлежит текущему потоку и показывается без фокуса.
            unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
        }
        self.shown = Some(next);
        Ok(())
    }
}

impl Drop for Bubble {
    fn drop(&mut self) {
        // SAFETY: Окно освобождается до шрифта, которым пользуется его оконная процедура.
        unsafe {
            DestroyWindow(self.hwnd);
            if !self.font.is_null() {
                DeleteObject(self.font);
            }
        }
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_PAINT => {
            paint(hwnd);
            0
        }
        // SAFETY: Оконная процедура передаёт стандартному обработчику исходные аргументы Win32.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn paint(hwnd: HWND) {
    let mut paint = PAINTSTRUCT::default();
    let mut bounds = RECT::default();
    // SAFETY: Буферы доступны для записи во время WM_PAINT, контекст освобождается в EndPaint.
    unsafe {
        let dc = BeginPaint(hwnd, &mut paint);
        GetClientRect(hwnd, &mut bounds);
        let brush = GetStockObject(DC_BRUSH);
        SetDCBrushColor(dc, BACKGROUND);
        FillRect(dc, &bounds, brush);
        let dpi = GetDpiForWindow(hwnd).max(96);
        let outline = CreateRectRgn(0, 0, 0, 0);
        if !outline.is_null() {
            if GetWindowRgn(hwnd, outline) != RGN_ERROR {
                let width = scale(1, dpi);
                SetDCBrushColor(dc, BORDER);
                FrameRgn(dc, outline, brush, width, width);
            }
            DeleteObject(outline);
        }

        let length = GetWindowTextLengthW(hwnd);
        let font = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as HFONT;
        if length > 0 && !font.is_null() {
            let mut text = vec![0u16; length as usize + 1];
            let copied = GetWindowTextW(hwnd, text.as_mut_ptr(), length + 1);
            let previous = SelectObject(dc, font);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, INK);
            let x = scale(HORIZONTAL_PADDING, dpi);
            let y = scale(VERTICAL_PADDING, dpi);
            let mut line = RECT {
                left: x,
                top: y,
                right: bounds.right - x,
                bottom: bounds.bottom - y,
            };
            DrawTextW(
                dc,
                text.as_ptr(),
                copied,
                &mut line,
                TEXT_FLAGS | DT_END_ELLIPSIS,
            );
            SelectObject(dc, previous);
        }
        EndPaint(hwnd, &paint);
    }
}
