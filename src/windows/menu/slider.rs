use std::{cell::Cell, io, ptr::null};

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::InvalidateRect,
        UI::{
            Controls::{TB_ENDTRACK, TB_THUMBTRACK, TBM_GETRANGEMAX, TBM_GETRANGEMIN, TBM_SETPOS},
            Input::KeyboardAndMouse::{GetCapture, ReleaseCapture, SetCapture, SetFocus},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                DefWindowProcW, GetClientRect, GetParent, GetPropW, RemovePropW, SendMessageW,
                SetPropW, WM_CANCELMODE, WM_CAPTURECHANGED, WM_HSCROLL, WM_LBUTTONDBLCLK,
                WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCDESTROY,
            },
        },
    },
    core::PCWSTR,
    w,
};

use crate::text::resource;

use super::{TBM_GETPOS, design};

const SUBCLASS_ID: usize = 1;
const DRAG_STATE: PCWSTR = w!("CargoPets.SliderDrag");
type Drag = Cell<Option<i32>>;

/// Подключает прямое позиционирование мышью к нативному ползунку текущего потока.
///
/// # Errors
///
/// Возвращает ошибку, если Win32 не устанавливает обработчик.
pub(super) fn enable(control: HWND) -> io::Result<()> {
    let drag = Box::into_raw(Box::new(Drag::new(None)));
    // SAFETY: Контрол создан на текущем потоке, Box живёт до WM_NCDESTROY или ошибки установки.
    unsafe {
        if SetPropW(control, DRAG_STATE, drag.cast()) != 0 {
            if SetWindowSubclass(control, Some(handle), SUBCLASS_ID, drag as usize) != 0 {
                return Ok(());
            }
            RemovePropW(control, DRAG_STATE);
        }
        drop(Box::from_raw(drag));
    }
    Err(io::Error::other(resource!(ERROR_PANEL_SLIDER_INPUT)))
}

/// Возвращает пиксель шкалы под указателем при захвате или позицию целого значения.
pub(super) fn marker(control: HWND, [left, right]: [i32; 2]) -> i32 {
    // SAFETY: Свойство текущего контрола ссылается на Box<Drag> до его освобождения.
    let drag = unsafe { GetPropW(control, DRAG_STATE).cast::<Drag>().as_ref() };
    if let Some(x) = drag.and_then(Cell::get) {
        return x.clamp(left, right);
    }
    let [minimum, maximum] = range(control);
    let value = position(control).clamp(minimum, maximum);
    let steps = (maximum - minimum).max(1);
    left + ((value - minimum) * (right - left) + steps / 2) / steps
}

unsafe extern "system" fn handle(
    control: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let drag = data as *const Drag;
    // SAFETY: Win32 передаёт Box<Drag> текущего контрола до его удаления в WM_NCDESTROY.
    let dragging = unsafe { (*drag).get().is_some() };
    match message {
        WM_MOUSEWHEEL => {
            // SAFETY: DefWindowProcW передаёт исходное сообщение родительскому окну.
            return unsafe { DefWindowProcW(control, message, wparam, lparam) };
        }
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
            // SAFETY: Контрол принадлежит этому потоку и получает фокус и захват мыши.
            unsafe {
                SetFocus(control);
                SetCapture(control);
            }
            move_to_pointer(control, drag, lparam);
            // SAFETY: Читается захват текущего потока после попытки SetCapture.
            if unsafe { GetCapture() } != control {
                finish(control, drag);
            }
            return 0;
        }
        WM_MOUSEMOVE if dragging => {
            move_to_pointer(control, drag, lparam);
            return 0;
        }
        WM_LBUTTONUP if dragging => {
            move_to_pointer(control, drag, lparam);
            finish(control, drag);
            return 0;
        }
        WM_CAPTURECHANGED | WM_CANCELMODE if dragging => {
            finish(control, drag);
            return 0;
        }
        WM_NCDESTROY => {
            // SAFETY: Убираем обе ссылки Win32 до освобождения принадлежащего обработчику Box.
            unsafe {
                RemovePropW(control, DRAG_STATE);
                RemoveWindowSubclass(control, Some(handle), id);
                drop(Box::from_raw(drag.cast_mut()));
            }
        }
        _ => {}
    }
    // SAFETY: Исходное сообщение передаётся следующему обработчику нативного trackbar.
    unsafe { DefSubclassProc(control, message, wparam, lparam) }
}

fn position(control: HWND) -> i32 {
    // SAFETY: Сообщение отправляется живому trackbar и возвращает числовую позицию.
    unsafe { SendMessageW(control, TBM_GETPOS, 0, 0) as i32 }
}

fn range(control: HWND) -> [i32; 2] {
    // SAFETY: Сообщения отправляются живому trackbar и возвращают числовые границы.
    unsafe {
        [
            SendMessageW(control, TBM_GETRANGEMIN, 0, 0) as i32,
            SendMessageW(control, TBM_GETRANGEMAX, 0, 0) as i32,
        ]
    }
}

fn move_to_pointer(control: HWND, drag: *const Drag, lparam: LPARAM) {
    let mut bounds = RECT::default();
    // SAFETY: RECT доступен для записи, контрол и его родитель принадлежат панели.
    let dpi = unsafe {
        GetClientRect(control, &mut bounds);
        design::panel_dpi(GetParent(control))
    };
    let [left, right] = design::slider_ends(bounds.right, dpi);
    let x = i32::from(lparam as i16).clamp(left, right);
    // SAFETY: Указатель принадлежит активному обработчику контрола и жив до его удаления.
    if unsafe { (*drag).replace(Some(x)) } == Some(x) {
        return;
    }
    let [minimum, maximum] = range(control);
    let width = (right - left).max(1);
    let value = minimum + ((x - left) * (maximum - minimum) + width / 2) / width;
    if value == position(control) {
        // SAFETY: Даже между соседними значениями бегунок рисуется в новом пикселе.
        unsafe { InvalidateRect(control, null(), 0) };
        return;
    }
    // SAFETY: Нативный trackbar получает числовую позицию в своём диапазоне.
    unsafe { SendMessageW(control, TBM_SETPOS, 0, value as LPARAM) };
    notify(control, TB_THUMBTRACK);
}

fn finish(control: HWND, drag: *const Drag) {
    // SAFETY: Обработчик очищает живую ячейку до синхронного WM_CAPTURECHANGED.
    unsafe {
        (*drag).set(None);
        if GetCapture() == control {
            ReleaseCapture();
        }
    }
    notify(control, TB_ENDTRACK);
}

fn notify(control: HWND, event: u32) {
    // SAFETY: Живой контрол передаёт своей панели код прокрутки и собственный HWND.
    unsafe {
        SendMessageW(
            GetParent(control),
            WM_HSCROLL,
            event as WPARAM,
            control as LPARAM,
        )
    };
}
