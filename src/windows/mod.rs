mod app;
mod art;
mod autostart;
mod brand;
mod desktop;
mod diagnostics;
mod festival;
mod frame_clock;
mod menu;
mod plush;
mod pointer;
mod popup;
mod preferences;
mod props;
mod speech;
#[cfg(test)]
mod test_registry;
mod tray;
mod update;
mod usage;

use std::{io, ptr::null_mut};

use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW, WM_APP};

use crate::text::{resource, wide};

pub(super) use app::{Exit, run};
pub(super) use diagnostics::init as init_diagnostics;

const TITLE: windows_sys::core::PCWSTR = resource!(wide APP_NAME);
const CANCEL_PRESS: u32 = WM_APP;

/// Записывает серьёзную ошибку и показывает доступный без консоли диалог.
pub(super) fn show_error(context: &'static str, error: &io::Error) {
    diagnostics::failure(context, error);
    let message = wide(&resource!(format ERROR_DIALOG, error = error));
    // SAFETY: Обе строки действительны до завершения вызова и завершены нулём.
    diagnostics::watchdog::while_waiting(|| unsafe {
        MessageBoxW(null_mut(), message.as_ptr(), TITLE, MB_ICONERROR)
    });
    desktop::invalidate();
}

fn last_error(operation: &'static str) -> io::Error {
    diagnostics::Win32Failure::last(operation)
}
