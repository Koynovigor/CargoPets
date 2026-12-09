use std::{io, mem::size_of, ptr::null_mut, time::Duration};

use windows_sys::Win32::{
    Foundation::{HWND, WPARAM},
    System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION,
        WTS_SESSIONSTATE_LOCK, WTSActive, WTSFreeMemory, WTSINFOEXW, WTSQuerySessionInformationW,
        WTSRegisterSessionNotification, WTSSessionInfoEx, WTSUnRegisterSessionNotification,
    },
    UI::{
        Input::{RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices},
        WindowsAndMessaging::{
            DispatchMessageW, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, PM_REMOVE, PeekMessageW,
            PostMessageW, WM_APP, WM_INPUT, WM_POWERBROADCAST, WM_WTSSESSION_CHANGE,
            WTS_CONSOLE_CONNECT, WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT,
            WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
        },
    },
};

use crate::text::resource;

use crate::pet::Action;

use super::last_error;

/// Сообщение об изменении доступности сеанса или питании, доставленное в главный цикл.
pub(super) const CHANGED: u32 = WM_APP + 6;

/// Переносит системное уведомление из оконной процедуры в очередь действий модели.
pub(super) fn post_change(hwnd: HWND, message: u32, event: WPARAM) {
    // SAFETY: hwnd принадлежит текущему потоку, сообщение передаёт только числовые коды.
    unsafe { PostMessageW(hwnd, CHANGED, event, message as isize) };
}

/// Регистрация уведомлений о вводе, блокировке и подключении текущего сеанса.
pub(super) struct UsageInput {
    hwnd: HWND,
    session_notifications: bool,
    locked: bool,
    disconnected: bool,
    suspended: bool,
    last_registration_attempt: Option<Duration>,
}

impl UsageInput {
    /// Подписывается на факт ввода от мыши и клавиатуры без чтения содержимого Raw Input.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не позволяет зарегистрировать устройства ввода.
    pub(super) fn new(hwnd: HWND) -> io::Result<Self> {
        if !register_devices(hwnd, RIDEV_INPUTSINK) {
            return Err(last_error(resource!(OP_REGISTER_INPUT)));
        }
        Ok(Self {
            hwnd,
            session_notifications: false,
            locked: false,
            disconnected: false,
            suspended: false,
            last_registration_attempt: None,
        })
    }

    /// Подписывается на состояние сеанса при запуске или при следующем вводе после временного сбоя WTS.
    pub(super) fn ensure_session(&mut self, now: Duration) -> Option<Action> {
        if self.session_notifications
            || self
                .last_registration_attempt
                .is_some_and(|last| now - last < Duration::from_secs(30))
        {
            return None;
        }
        self.last_registration_attempt = Some(now);
        // SAFETY: Живое окно текущего потока подписывается на события собственного сеанса.
        self.session_notifications =
            unsafe { WTSRegisterSessionNotification(self.hwnd, NOTIFY_FOR_THIS_SESSION) } != 0;
        if self.session_notifications
            && let Some((locked, disconnected)) = session_state()
        {
            (self.locked, self.disconnected) = (locked, disconnected);
        }
        Some(self.pause_action())
    }

    /// Преобразует изменение доступности сеанса в паузу или возобновление учёта.
    pub(super) fn change(&mut self, message: u32, event: u32) -> Option<Action> {
        match (message, event) {
            (WM_POWERBROADCAST, PBT_APMSUSPEND) => self.suspended = true,
            (WM_POWERBROADCAST, PBT_APMRESUMEAUTOMATIC) => self.suspended = false,
            (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => self.locked = true,
            (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => self.locked = false,
            (WM_WTSSESSION_CHANGE, WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT) => {
                self.disconnected = true;
            }
            (WM_WTSSESSION_CHANGE, WTS_CONSOLE_CONNECT | WTS_REMOTE_CONNECT) => {
                self.disconnected = false;
            }
            _ => return None,
        }
        Some(self.pause_action())
    }

    /// Перед обработкой срока принимает уже ожидающие изменения сеанса и один сигнал ввода.
    pub(super) fn pending_at_deadline(&mut self) -> (Option<Action>, bool) {
        let mut state = None;
        let mut message = MSG::default();
        // SAFETY: Очередь принадлежит потоку hwnd, буфер MSG доступен для записи.
        unsafe {
            while PeekMessageW(&mut message, self.hwnd, CHANGED, CHANGED, PM_REMOVE) != 0 {
                if let Some(action) = self.change(message.lParam as u32, message.wParam as u32) {
                    state = Some(action);
                }
            }
            let input = PeekMessageW(&mut message, self.hwnd, WM_INPUT, WM_INPUT, PM_REMOVE) != 0;
            if input {
                DispatchMessageW(&message);
            }
            (state, input)
        }
    }

    fn pause_action(&self) -> Action {
        Action::UsagePaused(
            !self.session_notifications || self.locked || self.disconnected || self.suspended,
        )
    }
}

impl Drop for UsageInput {
    fn drop(&mut self) {
        if self.session_notifications {
            // SAFETY: Владелец держит hwnd живым до завершения этой регистрации.
            unsafe { WTSUnRegisterSessionNotification(self.hwnd) };
        }
        register_devices(null_mut(), RIDEV_REMOVE);
    }
}

fn register_devices(hwnd: HWND, flags: u32) -> bool {
    // HID Generic Desktop: 0x02 — мышь, 0x06 — клавиатура.
    let devices = [0x02, 0x06].map(|usage| RAWINPUTDEVICE {
        usUsagePage: 0x01,
        usUsage: usage,
        dwFlags: flags,
        hwndTarget: hwnd,
    });
    // SAFETY: Win32 читает переданные элементы только во время вызова.
    unsafe {
        RegisterRawInputDevices(
            devices.as_ptr(),
            devices.len() as u32,
            size_of::<RAWINPUTDEVICE>() as u32,
        ) != 0
    }
}

fn session_state() -> Option<(bool, bool)> {
    let mut buffer = null_mut();
    let mut bytes = 0;
    // SAFETY: Запрашиваем собственный сеанс, проверяем размер и версию перед чтением флагов.
    unsafe {
        if WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buffer,
            &mut bytes,
        ) == 0
            || buffer.is_null()
        {
            return None;
        }
        let state = if bytes as usize >= size_of::<WTSINFOEXW>() {
            let info = &*buffer.cast::<WTSINFOEXW>();
            (info.Level == 1).then(|| {
                let session = &info.Data.WTSInfoExLevel1;
                (
                    session.SessionFlags == WTS_SESSIONSTATE_LOCK as i32,
                    session.SessionState != WTSActive,
                )
            })
        } else {
            None
        };
        WTSFreeMemory(buffer.cast());
        state
    }
}
