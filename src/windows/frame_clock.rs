use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::{WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::Threading::{
        CREATE_WAITABLE_TIMER_HIGH_RESOLUTION, CancelWaitableTimer, CreateWaitableTimerExW,
        INFINITE, SetWaitableTimer, TIMER_ALL_ACCESS, WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{
        MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, QS_ALLINPUT,
    },
};

use crate::text::resource;

use super::{diagnostics::watchdog, last_error};

// Относительный срок около 8,33 мс в 100-наносекундных интервалах Win32.
const FRAME_DELAY: i64 = -83_333;

/// Однократный кадровый таймер и ожидание сообщений на потоке окна.
pub(super) struct FrameClock {
    timer: OwnedHandle,
    armed: bool,
}

impl FrameClock {
    /// Создаёт неактивный таймер с обычным разрешением на Windows до версии 1803.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Windows не может создать таймер.
    pub(super) fn new() -> io::Result<Self> {
        let timer =
            create_timer(CREATE_WAITABLE_TIMER_HIGH_RESOLUTION).or_else(|_| create_timer(0))?;
        Ok(Self::with_timer(timer))
    }

    fn with_timer(timer: OwnedHandle) -> Self {
        Self {
            timer,
            armed: false,
        }
    }

    /// Планирует один следующий кадр либо прекращает ожидание кадров.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если таймер не удалось запустить или отменить.
    pub(super) fn set_needed(&mut self, needed: bool) -> io::Result<()> {
        self.plan(needed, FRAME_DELAY)
    }

    /// Планирует кадр полноэкранной сцены с учётом уже затраченного времени отрисовки.
    /// Оставляет промежуток для сообщений, даже если вывод занял больше 1/60 секунды.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку установки однократного таймера.
    pub(super) fn scene_frame(&mut self, rendered: Duration) -> io::Result<()> {
        let delay = Duration::from_micros(16_667)
            .saturating_sub(rendered)
            .max(Duration::from_millis(2));
        self.plan(true, -((delay.as_nanos() / 100) as i64))
    }

    fn plan(&mut self, needed: bool, delay: i64) -> io::Result<()> {
        if needed == self.armed {
            return Ok(());
        }
        let handle = self.timer.as_raw_handle();
        if needed {
            // SAFETY: Дескриптор открыт, срок передаётся по живой ссылке, обратного вызова нет.
            if unsafe { SetWaitableTimer(handle, &delay, 0, None, null(), 0) } == 0 {
                return Err(last_error(resource!(OP_TIMER_START)));
            }
        } else {
            // SAFETY: Дескриптор открытого таймера принадлежит self.
            if unsafe { CancelWaitableTimer(handle) } == 0 {
                return Err(last_error(resource!(OP_TIMER_CANCEL)));
            }
        }
        self.armed = needed;
        Ok(())
    }

    /// Возвращает сообщение потока или `None` при наступлении срока кадра или другого события.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку ожидания таймера или очереди сообщений.
    pub(super) fn next(&mut self, deadline: Option<Instant>) -> io::Result<Option<MSG>> {
        let mut message = MSG::default();
        let handle = self.timer.as_raw_handle();
        let count = u32::from(self.armed);
        loop {
            let timeout = if let Some(deadline) = deadline {
                let remaining = deadline.saturating_duration_since(Instant::now());
                if remaining.is_zero() {
                    return Ok(None);
                }
                remaining
                    .as_nanos()
                    .div_ceil(1_000_000)
                    .min(u128::from(INFINITE - 1)) as u32
            } else {
                INFINITE
            };
            // SAFETY: При count == 1 дескриптор открыт, а при count == 0 Windows ждёт только очередь.
            match watchdog::while_waiting(|| unsafe {
                MsgWaitForMultipleObjectsEx(
                    count,
                    &handle,
                    timeout,
                    QS_ALLINPUT,
                    MWMO_INPUTAVAILABLE,
                )
            }) {
                WAIT_TIMEOUT => continue,
                status if status == WAIT_OBJECT_0 + count => {
                    // При готовом сообщении Windows может вернуть очередь раньше готового таймера.
                    // SAFETY: Дескриптор открыт, нулевой срок не блокирует поток окна.
                    if self.armed {
                        match unsafe { WaitForSingleObject(handle, 0) } {
                            WAIT_OBJECT_0 => break,
                            WAIT_TIMEOUT => {}
                            _ => return Err(last_error(resource!(OP_TIMER_WAIT))),
                        }
                    }
                    // SAFETY: Буфер MSG доступен для записи, очередь принадлежит текущему потоку.
                    if unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } != 0 {
                        return Ok(Some(message));
                    }
                }
                WAIT_OBJECT_0 => break,
                WAIT_FAILED => return Err(last_error(resource!(OP_MESSAGE_WAIT))),
                status => {
                    return Err(io::Error::other(
                        resource!(format ERROR_UNEXPECTED_WAIT, status = status
                        ),
                    ));
                }
            }
        }
        self.armed = false;
        Ok(None)
    }
}

fn create_timer(flags: u32) -> io::Result<OwnedHandle> {
    // SAFETY: Нулевые указатели задают собственный неименованный таймер без наследования.
    let handle = unsafe { CreateWaitableTimerExW(null(), null(), flags, TIMER_ALL_ACCESS) };
    if handle.is_null() {
        return Err(last_error(resource!(OP_TIMER_CREATE)));
    }
    // SAFETY: CreateWaitableTimerExW передал новый дескриптор в исключительное владение.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::{
        System::Threading::{CREATE_WAITABLE_TIMER_MANUAL_RESET, GetCurrentThreadId},
        UI::WindowsAndMessaging::{PM_NOREMOVE, PostThreadMessageW, WM_APP},
    };

    use super::*;

    #[test]
    fn a_due_frame_is_served_with_pending_input_and_cancellation_leaves_input_available() {
        // Ручной сброс сохраняет сигнал для очереди после того, как тест дождался кадра.
        let timer = create_timer(CREATE_WAITABLE_TIMER_MANUAL_RESET).unwrap();
        let signal = timer.try_clone().unwrap();
        let mut clock = FrameClock::with_timer(timer);
        let wait_for_frame = || {
            // SAFETY: Отдельный дескриптор того же таймера открыт до конца проверки.
            assert_eq!(
                unsafe { WaitForSingleObject(signal.as_raw_handle(), 2000) },
                WAIT_OBJECT_0
            );
        };
        let post_input = || {
            // SAFETY: Очередь принадлежит текущему потоку, тест передаёт только код сообщения.
            assert_ne!(
                unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_APP, 0, 0) },
                0
            );
        };
        let mut queue = MSG::default();
        // SAFETY: PeekMessageW создаёт очередь текущего потока, буфер MSG доступен для записи.
        unsafe { PeekMessageW(&mut queue, null_mut(), 0, 0, PM_NOREMOVE) };

        clock.set_needed(true).unwrap();
        wait_for_frame();
        post_input();
        assert!(clock.next(None).unwrap().is_none());
        assert_eq!(clock.next(None).unwrap().unwrap().message, WM_APP);

        clock.set_needed(true).unwrap();
        wait_for_frame();
        clock.set_needed(false).unwrap();
        post_input();
        assert_eq!(clock.next(None).unwrap().unwrap().message, WM_APP);
    }
}
