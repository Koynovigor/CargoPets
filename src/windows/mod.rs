mod app;
mod art;
mod autostart;
mod brand;
mod desktop;
mod frame_clock;
mod menu;
mod pointer;
mod popup;
mod preferences;
mod props;
mod speech;
mod tray;
mod update;
mod usage;

use std::{io, ptr::null_mut};

use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW, WM_APP};

use crate::text::{resource, wide};

pub(super) use app::{Exit, run};

const TITLE: windows_sys::core::PCWSTR = resource!(wide APP_NAME);
const CANCEL_PRESS: u32 = WM_APP;

/// Показывает ошибку в диалоге Windows, доступном при запуске без консоли.
pub(super) fn show_error(error: &io::Error) {
    let message = wide(&format!(resource!(ERROR_DIALOG), error = error));
    // SAFETY: Обе строки действительны до завершения вызова и завершены нулём.
    unsafe { MessageBoxW(null_mut(), message.as_ptr(), TITLE, MB_ICONERROR) };
    desktop::invalidate();
}

fn last_error(operation: &str) -> io::Error {
    let error = io::Error::last_os_error();
    io::Error::other(format!(
        resource!(ERROR_OPERATION),
        operation = operation,
        error = error
    ))
}
