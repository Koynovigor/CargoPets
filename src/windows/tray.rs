use std::{
    io,
    sync::atomic::{AtomicU32, Ordering},
    time::Duration,
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT, WPARAM},
        UI::{
            Shell::{
                NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_NOSOUND,
                NIIF_RESPECT_QUIET_TIME, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION,
                NIN_SELECT, NINF_KEY, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
                Shell_NotifyIconGetRect, Shell_NotifyIconW,
            },
            WindowsAndMessaging::{
                ChangeWindowMessageFilterEx, GetCursorPos, GetSystemMetrics, MSG, MSGFLT_ALLOW,
                PostMessageW, RegisterWindowMessageW, SM_CXSMICON, WM_APP, WM_CONTEXTMENU,
                WM_LBUTTONUP,
            },
        },
    },
    w,
};

use crate::{
    pet::{Point, Speech},
    text::resource,
};

use super::{
    brand::{Icon, IconVariant},
    diagnostics, last_error,
};

const ID: u32 = 1;
const KEY_SELECT: u32 = NIN_SELECT | NINF_KEY;
const NOTIFICATION: u32 = WM_APP + 4;
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

/// Сообщение, которое Explorer передаёт оконной процедуре для значка.
pub(super) const CALLBACK: u32 = WM_APP + 2;

/// Внутреннее сообщение владельцу о запуске или перезапуске Explorer.
pub(super) const RECREATE: u32 = WM_APP + 3;

/// Ставит действия из callback Explorer в очередь владельца окна.
pub(super) fn enqueue_notification(window: HWND, wparam: WPARAM, lparam: LPARAM) {
    let notification = lparam as u32;
    if notification >> 16 == ID
        && matches!(
            notification & 0xFFFF,
            NIN_SELECT | KEY_SELECT | WM_LBUTTONUP | WM_CONTEXTMENU
        )
    {
        // SAFETY: Параметры содержат только координаты, идентификатор значка и код события.
        unsafe { PostMessageW(window, NOTIFICATION, wparam, lparam) };
    }
}

/// Распознаёт системное сообщение TaskbarCreated.
pub(super) fn is_taskbar_created(message: u32) -> bool {
    message != 0 && message == TASKBAR_CREATED.load(Ordering::Relaxed)
}

/// Действие пользователя в области уведомлений.
pub(super) enum Event {
    /// Показывает скрытого питомца.
    Reveal,
    /// Открывает мини-меню действий у значка.
    CommandMenu(Point),
}

/// Отслеживает последнее показанное облачко напоминания.
#[derive(Default)]
pub(super) struct ReminderDelivery {
    last_seen: Option<(Speech, Duration)>,
}

impl ReminderDelivery {
    /// Возвращает новое напоминание при включённых системных уведомлениях.
    ///
    /// Отмечает облачко по виду и сроку закрытия даже при выключенных уведомлениях.
    pub(super) fn next(
        &mut self,
        current: Option<(Speech, Duration)>,
        enabled: bool,
    ) -> Option<Speech> {
        let (kind, _) = current?;
        if self.last_seen == current {
            return None;
        }
        self.last_seen = current;
        enabled.then_some(kind)
    }
}

/// Владеет значком и его регистрацией в области уведомлений.
pub(super) struct Tray {
    window: HWND,
    icon: Icon,
    registered: bool,
}

impl Tray {
    /// Создаёт значок после появления окна питомца.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку при невозможности зарегистрировать callback или создать значок.
    pub(super) fn new(window: HWND, variant: IconVariant) -> io::Result<Self> {
        // SAFETY: Имя сообщения завершено нулём и действует весь сеанс.
        let message = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        if message == 0 {
            return Err(last_error(resource!(OP_TASKBAR_MESSAGE)));
        }
        TASKBAR_CREATED.store(message, Ordering::Relaxed);
        // SAFETY: Фильтр касается только сообщений Explorer для этого окна после запуска с повышенными правами.
        unsafe {
            ChangeWindowMessageFilterEx(window, CALLBACK, MSGFLT_ALLOW, std::ptr::null_mut());
            ChangeWindowMessageFilterEx(window, message, MSGFLT_ALLOW, std::ptr::null_mut());
        }
        let mut tray = Self {
            window,
            icon: load_icon(variant)?,
            registered: false,
        };
        tray.register();
        Ok(tray)
    }

    /// Меняет зарегистрированный значок на месте и сохраняет его для восстановления трея.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку загрузки или обновления Explorer и сохраняет прежний значок.
    pub(super) fn set_icon(&mut self, variant: IconVariant) -> io::Result<()> {
        let icon = load_icon(variant)?;
        if self.registered {
            let data = NOTIFYICONDATAW {
                uFlags: NIF_ICON,
                hIcon: icon.handle(),
                ..self.data()
            };
            // SAFETY: Значок и структура остаются действительными до возврата Shell_NotifyIconW.
            if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } == 0 {
                return Err(io::Error::other(resource!(ERROR_TRAY_UPDATE)));
            }
        }
        self.icon = icon;
        Ok(())
    }

    /// Передаёт текст напоминания Explorer для показа без звука с учётом настроек Windows.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если значок недоступен или Explorer отклонил запрос.
    pub(super) fn notify_reminder(&self, kind: Speech) -> io::Result<()> {
        if !self.registered {
            return Err(io::Error::other(resource!(ERROR_TRAY_UNAVAILABLE)));
        }
        let data = NOTIFYICONDATAW {
            uFlags: NIF_INFO,
            dwInfoFlags: NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME,
            szInfo: wide_text(super::speech::reminder(kind)),
            szInfoTitle: wide_text(resource!(APP_NAME)),
            ..self.data()
        };
        // SAFETY: Структура и дескриптор окна действительны до возврата Shell_NotifyIconW.
        if unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) } == 0 {
            return Err(io::Error::other(resource!(ERROR_TRAY_UPDATE)));
        }
        Ok(())
    }

    /// Возвращает доступность значка для восстановления скрытого окна.
    pub(super) fn is_ready(&self) -> bool {
        self.registered
    }

    /// Добавляет значок после запуска или перезапуска Explorer.
    pub(super) fn register(&mut self) {
        let mut data = self.data();
        // SAFETY: Обе структуры и значок живут до возврата Shell_NotifyIconW.
        unsafe {
            self.registered =
                Shell_NotifyIconW(NIM_ADD, &data) != 0 || Shell_NotifyIconW(NIM_MODIFY, &data) != 0;
            if self.registered {
                data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
                if Shell_NotifyIconW(NIM_SETVERSION, &data) == 0 {
                    Shell_NotifyIconW(NIM_DELETE, &data);
                    self.registered = false;
                }
            }
        }
        if !self.registered {
            diagnostics::failure(
                "tray.registration",
                &io::Error::other(resource!(ERROR_TRAY_UNAVAILABLE)),
            );
        }
    }

    /// Переводит поставленное в очередь уведомление своего значка в действие адаптера.
    pub(super) fn event(&self, message: &MSG) -> Option<Event> {
        if !self.registered || message.hwnd != self.window || message.message != NOTIFICATION {
            return None;
        }
        match message.lParam as u32 & 0xFFFF {
            NIN_SELECT | KEY_SELECT | WM_LBUTTONUP => Some(Event::Reveal),
            WM_CONTEXTMENU => Some(Event::CommandMenu(self.anchor())),
            _ => None,
        }
    }

    fn anchor(&self) -> Point {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.window,
            uID: ID,
            ..NOTIFYICONIDENTIFIER::default()
        };
        let mut rect = RECT::default();
        // SAFETY: id описывает зарегистрированный значок, rect доступен для записи.
        if unsafe { Shell_NotifyIconGetRect(&id, &mut rect) } >= 0 {
            return Point::new(rect.left + (rect.right - rect.left) / 2, rect.top);
        }
        let mut cursor = POINT::default();
        // SAFETY: GetCursorPos пишет в действительную структуру POINT.
        unsafe { GetCursorPos(&mut cursor) };
        Point::new(cursor.x, cursor.y)
    }

    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: ID,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: CALLBACK,
            hIcon: self.icon.handle(),
            szTip: wide_text(resource!(APP_NAME)),
            ..NOTIFYICONDATAW::default()
        }
    }
}

fn wide_text<const N: usize>(text: &str) -> [u16; N] {
    let mut result = [0; N];
    let mut offset = 0;
    for character in text.chars() {
        let mut encoded = [0; 2];
        let units = character.encode_utf16(&mut encoded);
        let end = offset + units.len();
        if end >= N {
            break;
        }
        result[offset..end].copy_from_slice(units);
        offset = end;
    }
    result
}

fn load_icon(variant: IconVariant) -> io::Result<Icon> {
    // SAFETY: Системная метрика считывается без указателей.
    let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
    Icon::load(variant, size)
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.registered {
            // SAFETY: Дескрипторы окна и значка ещё действительны.
            unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data()) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reminder_is_sent_once_and_enabling_does_not_repeat_an_old_one() {
        let mut delivery = ReminderDelivery::default();
        let first = Some((Speech::Stretch, Duration::from_secs(72)));
        assert_eq!(delivery.next(first, false), None);
        assert_eq!(delivery.next(first, true), None);
        let second = Some((Speech::Stretch, Duration::from_secs(132)));
        assert_eq!(delivery.next(second, true), Some(Speech::Stretch));
        assert_eq!(delivery.next(second, true), None);
        let next = Some((Speech::RestEyes, Duration::from_secs(144)));
        assert_eq!(delivery.next(next, true), Some(Speech::RestEyes));
    }

    #[test]
    fn a_reminder_resuming_visibility_is_not_sent_again() {
        let mut delivery = ReminderDelivery::default();
        let first = Some((Speech::RestEyes, Duration::from_secs(72)));
        assert_eq!(delivery.next(first, true), Some(Speech::RestEyes));
        assert_eq!(delivery.next(None, true), None);
        assert_eq!(delivery.next(first, true), None);
    }

    #[test]
    fn notification_text_truncates_at_a_character_boundary_and_stays_terminated() {
        assert_eq!(wide_text::<3>("A😀B"), [0x0041, 0, 0]);
        assert_eq!(wide_text::<4>("A😀B"), [0x0041, 0xD83D, 0xDE00, 0]);
    }
}
