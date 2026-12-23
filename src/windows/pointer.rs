use std::io;

use windows_sys::Win32::UI::{
    Input::Pointer::{
        EnableMouseInPointer, GetPointerInfo, POINTER_CHANGE_FIRSTBUTTON_DOWN,
        POINTER_CHANGE_FIRSTBUTTON_UP, POINTER_CHANGE_SECONDBUTTON_UP, POINTER_FLAG_CANCELED,
        POINTER_FLAG_FIRSTBUTTON, POINTER_FLAG_SECONDBUTTON, POINTER_INFO,
    },
    WindowsAndMessaging::{MSG, PT_MOUSE, WM_POINTERLEAVE, WM_POINTERUPDATE},
};

use crate::text::resource;

use crate::pet::{Action, Point};

use super::last_error;

/// Платформенное событие, полученное из одного сообщения указателя.
pub(super) enum Input {
    /// Действие, изменяющее состояние модели питомца.
    Pet(Action),
    /// Запрос контекстного меню, прикреплённого к питомцу.
    Menu,
}

/// Включает сообщения указателя для мыши перед созданием окна.
///
/// # Errors
///
/// Возвращает ошибку Win32, если включить сообщения указателя для мыши не удалось.
pub(super) fn enable() -> io::Result<()> {
    // SAFETY: Настройка выполняется один раз, до обработки ввода Win32.
    if unsafe { EnableMouseInPointer(1) } == 0 {
        return Err(last_error(resource!(OP_MOUSE_POINTER)));
    }
    Ok(())
}

/// Читает данные текущего WM_POINTER и сохраняет координаты самого события.
pub(super) fn action(message: &MSG) -> Option<Input> {
    if message.message == WM_POINTERLEAVE {
        return Some(Input::Pet(Action::Leave));
    }
    let mut info = POINTER_INFO::default();
    let pointer_id = (message.wParam & 0xFFFF) as u32;
    // SAFETY: Идентификатор взят из текущего сообщения, info доступен для записи.
    if unsafe { GetPointerInfo(pointer_id, &mut info) } == 0 {
        return Some(Input::Pet(Action::Cancel));
    }
    if info.pointerType != PT_MOUSE {
        return None;
    }
    if info.pointerFlags & POINTER_FLAG_CANCELED != 0 {
        return Some(Input::Pet(Action::Cancel));
    }

    let cursor = Point::new(info.ptPixelLocation.x, info.ptPixelLocation.y);
    match info.ButtonChangeType {
        POINTER_CHANGE_FIRSTBUTTON_DOWN => Some(Input::Pet(Action::Press(cursor))),
        POINTER_CHANGE_FIRSTBUTTON_UP => Some(Input::Pet(Action::Release(cursor))),
        POINTER_CHANGE_SECONDBUTTON_UP => Some(Input::Menu),
        _ if message.message == WM_POINTERUPDATE
            && info.pointerFlags & POINTER_FLAG_FIRSTBUTTON != 0 =>
        {
            Some(Input::Pet(Action::Move(cursor)))
        }
        _ if message.message == WM_POINTERUPDATE
            && info.pointerFlags & POINTER_FLAG_SECONDBUTTON == 0 =>
        {
            Some(Input::Pet(Action::Hover(cursor)))
        }
        _ => None,
    }
}
