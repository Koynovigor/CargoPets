use std::{
    cell::RefCell,
    collections::VecDeque,
    io,
    mem::size_of,
    ptr::null_mut,
    rc::Rc,
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, WPARAM},
        System::RemoteDesktop::{
            NOTIFY_FOR_THIS_SESSION, WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION,
            WTS_SESSIONSTATE_LOCK, WTSActive, WTSFreeMemory, WTSINFOEXW,
            WTSQuerySessionInformationW, WTSRegisterSessionNotification, WTSSessionInfoEx,
            WTSUnRegisterSessionNotification,
        },
        UI::{
            Input::{RAWINPUTDEVICE, RIDEV_INPUTSINK, RIDEV_REMOVE, RegisterRawInputDevices},
            WindowsAndMessaging::{
                DispatchMessageW, GetPropW, MSG, PBT_APMRESUMEAUTOMATIC, PBT_APMSUSPEND, PM_REMOVE,
                PeekMessageW, PostMessageW, RemovePropW, SetPropW, WM_APP, WM_INPUT,
                WM_POWERBROADCAST, WM_WTSSESSION_CHANGE, WTS_CONSOLE_CONNECT,
                WTS_CONSOLE_DISCONNECT, WTS_REMOTE_CONNECT, WTS_REMOTE_DISCONNECT,
                WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
            },
        },
    },
    core::PCWSTR,
    w,
};

use crate::text::resource;

use crate::pet::Action;

use super::last_error;

/// Сообщение об изменении доступности сеанса или питании, доставленное в главный цикл.
pub(super) const CHANGED: u32 = WM_APP + 6;
const PENDING_CHANGES: PCWSTR = w!("CargoPets.UsageChanges");

struct Change {
    message: u32,
    event: u32,
    received_at: Instant,
}

type PendingChanges = RefCell<VecDeque<Change>>;

/// Ставит системное уведомление в очередь с моментом его получения оконной процедурой.
///
/// # Safety
///
/// Окно принадлежит текущему потоку, свойство `PENDING_CHANGES` устанавливает только `UsageInput`.
pub(super) unsafe fn post_change(hwnd: HWND, message: u32, event: WPARAM, received_at: Instant) {
    // SAFETY: Свойство окна этого потока установлено UsageInput и снимается до освобождения очереди.
    let pending = unsafe {
        GetPropW(hwnd, PENDING_CHANGES)
            .cast::<PendingChanges>()
            .as_ref()
    };
    if let Some(pending) = pending {
        let wake = {
            let mut pending = pending.borrow_mut();
            let wake = pending.is_empty();
            pending.push_back(Change {
                message,
                event: event as u32,
                received_at,
            });
            wake
        };
        if wake {
            // SAFETY: Сообщение пробуждает поток окна и не передаёт указателей.
            unsafe { PostMessageW(hwnd, CHANGED, 0, 0) };
        }
    }
}

/// Регистрация уведомлений о вводе, блокировке и подключении текущего сеанса.
pub(super) struct UsageInput {
    hwnd: HWND,
    pending: Rc<PendingChanges>,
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
        let pending = Rc::new(PendingChanges::default());
        // SAFETY: Окно принадлежит текущему потоку, UsageInput удерживает Rc до снятия свойства.
        if unsafe {
            SetPropW(
                hwnd,
                PENDING_CHANGES,
                Rc::as_ptr(&pending).cast_mut().cast(),
            )
        } == 0
        {
            let error = io::Error::last_os_error();
            register_devices(null_mut(), RIDEV_REMOVE);
            return Err(error);
        }
        Ok(Self {
            hwnd,
            pending,
            session_notifications: false,
            locked: false,
            disconnected: false,
            suspended: false,
            last_registration_attempt: None,
        })
    }

    /// Проверяет очередь даже после того, как вложенный цикл забрал сообщение о пробуждении.
    pub(super) fn has_pending(&self) -> bool {
        !self.pending.borrow().is_empty()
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

    fn change(&mut self, message: u32, event: u32) -> Option<Action> {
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

    /// Применяет все накопленные переходы в порядке получения и с их исходными отметками времени.
    pub(super) fn apply_pending(
        &mut self,
        epoch: Instant,
        mut apply: impl FnMut(Action, Duration),
    ) {
        loop {
            let change = self.pending.borrow_mut().pop_front();
            let Some(change) = change else { break };
            if let Some(action) = self.change(change.message, change.event) {
                apply(action, change.received_at.saturating_duration_since(epoch));
            }
        }
    }

    /// Перед обработкой срока принимает один ожидающий сигнал ввода.
    pub(super) fn pending_input(&self) -> bool {
        let mut message = MSG::default();
        // SAFETY: Очередь принадлежит потоку hwnd, буфер MSG доступен для записи.
        unsafe {
            let input = PeekMessageW(&mut message, self.hwnd, WM_INPUT, WM_INPUT, PM_REMOVE) != 0;
            if input {
                DispatchMessageW(&message);
            }
            input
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
        // SAFETY: Окно живо, свойство удаляется до освобождения очереди.
        unsafe { RemovePropW(self.hwnd, PENDING_CHANGES) };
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

#[cfg(test)]
mod tests {
    use std::ptr::null;

    use windows_sys::Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, HWND_MESSAGE},
    };

    use crate::pet::{Desktop, Monitor, Pet, Point, ReminderSettings, Size, Speech};

    use super::*;

    struct TestWindow(HWND);

    impl Drop for TestWindow {
        fn drop(&mut self) {
            // SAFETY: Тест владеет окном на текущем потоке.
            unsafe { DestroyWindow(self.0) };
        }
    }

    #[test]
    fn queued_sleep_and_lock_transitions_exclude_the_full_paused_interval() {
        // SAFETY: Тестовое окно без интерфейса принимает сообщения на текущем потоке.
        let window = TestWindow(unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!(""),
                0,
                0,
                0,
                0,
                0,
                HWND_MESSAGE,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        });
        assert!(!window.0.is_null());
        let mut usage = UsageInput::new(window.0).unwrap();
        // Начальное состояние тестового сеанса не зависит от блокировки реального сеанса.
        usage.session_notifications = true;
        let epoch = Instant::now();
        let at = Duration::from_secs;
        let desktop = Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(1000, 940), 900),
            vec![],
            vec![],
        );
        let mut pet = Pet::new(
            Point::new(150, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop,
        );
        pet.update(Action::SetInactivityPause(None), at(0));
        pet.update(
            Action::SetReminder(Speech::Stretch, ReminderSettings::new(true, 3)),
            at(0),
        );

        // SAFETY: UsageInput установил свою очередь в окно этого потока.
        unsafe {
            post_change(
                window.0,
                WM_POWERBROADCAST,
                PBT_APMSUSPEND as WPARAM,
                epoch + at(60),
            );
            post_change(
                window.0,
                WM_WTSSESSION_CHANGE,
                WTS_SESSION_LOCK as WPARAM,
                epoch + at(70),
            );
            post_change(
                window.0,
                WM_POWERBROADCAST,
                PBT_APMRESUMEAUTOMATIC as WPARAM,
                epoch + at(240),
            );
            post_change(
                window.0,
                WM_WTSSESSION_CHANGE,
                WTS_SESSION_UNLOCK as WPARAM,
                epoch + at(300),
            );
        }
        usage.apply_pending(epoch, |action, instant| pet.update(action, instant));

        pet.update(Action::Tick, at(419));
        assert!(pet.view(at(419)).speech.is_none());
        pet.update(Action::Tick, at(420));
        assert_eq!(
            pet.view(at(420)).speech.map(|(kind, _)| kind),
            Some(Speech::Stretch)
        );
    }
}
