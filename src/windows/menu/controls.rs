use std::{io, ptr::null};

use windows_sys::{
    Win32::{
        Foundation::{HINSTANCE, HWND, WPARAM},
        Graphics::Gdi::HFONT,
        UI::{
            Controls::{ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx},
            WindowsAndMessaging::{
                BS_OWNERDRAW, CreateWindowExW, GetDlgItem, SendMessageW, SetWindowTextW,
                WM_SETFONT, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
            },
        },
    },
    core::PCWSTR,
    w,
};

use crate::{
    pet::{InactivityTimeout, ReactionInterval, ReminderSettings, Size, Speech},
    text::{resource, wide},
    windows::{brand::IconVariant, last_error, update::Status as UpdateStatus},
};

use super::{Content, INTERVAL_SLIDER, INTERVAL_VALUE, SLIDER, VALUE, dashboard, design};

/// Тип ползунка и его параметры.
#[derive(Clone, Copy)]
pub(super) enum Slider {
    /// Масштаб питомца в процентах.
    Size,
    /// Период случайных действий в минутах.
    ReactionInterval,
    /// Интервал одного напоминания.
    Reminder(Speech),
    /// Время отсутствия ввода перед паузой напоминаний.
    Inactivity,
}

impl Slider {
    /// Возвращает идентификаторы шкалы и подписи значения.
    pub(super) fn ids(self) -> (i32, i32) {
        match self {
            Self::Size => (SLIDER, VALUE),
            Self::ReactionInterval => (INTERVAL_SLIDER, INTERVAL_VALUE),
            Self::Reminder(Speech::Stretch) => dashboard::STRETCH_IDS,
            Self::Reminder(Speech::RestEyes) => dashboard::EYES_IDS,
            Self::Inactivity => dashboard::INACTIVITY_IDS,
        }
    }

    /// Возвращает локализованное название настройки.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Size => resource!(PET_SIZE),
            Self::ReactionInterval => resource!(REACTION_INTERVAL),
            Self::Reminder(Speech::Stretch) => resource!(REMINDER_STRETCH_TITLE),
            Self::Reminder(Speech::RestEyes) => resource!(REMINDER_EYES_TITLE),
            Self::Inactivity => resource!(INACTIVITY_TIMEOUT),
        }
    }

    /// Возвращает включительные границы допустимых значений.
    pub(super) fn range(self) -> [u32; 2] {
        match self {
            Self::Size => [Size::MIN_PERCENT, Size::MAX_PERCENT],
            Self::ReactionInterval => {
                [ReactionInterval::MIN_MINUTES, ReactionInterval::MAX_MINUTES]
            }
            Self::Reminder(_) => [ReminderSettings::MIN_MINUTES, ReminderSettings::MAX_MINUTES],
            Self::Inactivity => [
                InactivityTimeout::MIN_MINUTES,
                InactivityTimeout::MAX_MINUTES,
            ],
        }
    }

    /// Форматирует число с единицей измерения.
    pub(super) fn value_text(self, value: u32) -> String {
        match self {
            Self::Size => resource!(format SIZE_VALUE, percent = value),
            Self::ReactionInterval | Self::Inactivity => {
                resource!(format REACTION_INTERVAL_VALUE, minutes = value)
            }
            Self::Reminder(_) => resource!(format REMINDER_INTERVAL_VALUE, minutes = value),
        }
    }

    /// Обновляет подпись с текущим значением.
    pub(super) fn set_value(self, window: HWND, value: u32) {
        let (_, value_id) = self.ids();
        let text = wide(&self.value_text(value));
        // SAFETY: GetDlgItem получает живого родителя, строка действует до конца SetWindowTextW.
        unsafe { SetWindowTextW(GetDlgItem(window, value_id), text.as_ptr()) };
    }
}

/// Инициализирует общие контролы Win32 для страниц с ползунками.
///
/// # Errors
///
/// Возвращает ошибку, если Win32 не инициализирует контролы.
pub(super) fn prepare_controls(content: &Content) -> io::Result<()> {
    if matches!(
        content,
        Content::Settings(_) | Content::QuickSettings { .. }
    ) {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        // SAFETY: Структура конфигурации действительна до конца вызова на GUI-потоке.
        if unsafe { InitCommonControlsEx(&controls) } == 0 {
            return Err(last_error(resource!(OP_PANEL_CONTROLS)));
        }
    }
    Ok(())
}

/// Размещает дочерние элементы в логических координатах страницы.
pub(super) struct Layout {
    /// Дескриптор окна для дочерних контролов.
    pub(super) parent: HWND,
    /// Экземпляр модуля для создания контролов.
    pub(super) instance: HINSTANCE,
    /// Масштаб страницы.
    pub(super) dpi: u32,
    /// Внутренний отступ, оставленный для хвостика панели.
    pub(super) inset: i32,
    /// Шрифт подписей.
    pub(super) label_font: HFONT,
    /// Шрифт кнопок.
    pub(super) button_font: HFONT,
}

impl Layout {
    /// Создаёт дочерний контрол указанного класса.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания окна Win32.
    pub(super) fn child(
        &self,
        class: PCWSTR,
        text: &str,
        id: i32,
        style: u32,
        bounds: [i32; 4],
    ) -> io::Result<HWND> {
        let [x, y, width, height] = bounds.map(|value| design::scale(value, self.dpi));
        let text = wide(text);
        // SAFETY: Родитель жив, строки статические, для дочернего окна hMenu содержит числовой ID.
        let window = unsafe {
            CreateWindowExW(
                0,
                class,
                text.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x + self.inset,
                y + self.inset,
                width,
                height,
                self.parent,
                id as usize as _,
                self.instance,
                null(),
            )
        };
        if window.is_null() {
            return Err(last_error(resource!(OP_PANEL_CHILD_CREATE)));
        }
        Ok(window)
    }

    /// Создаёт подпись со шрифтом панели.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания окна Win32.
    pub(super) fn label(
        &self,
        text: &str,
        id: i32,
        style: u32,
        bounds: [i32; 4],
    ) -> io::Result<HWND> {
        let label = self.child(w!("STATIC"), text, id, style, bounds)?;
        // SAFETY: Шрифт и дочерний HWND принадлежат открываемой панели.
        unsafe { SendMessageW(label, WM_SETFONT, self.label_font as WPARAM, 0) };
        Ok(label)
    }

    /// Создаёт оформленную кнопку с клавиатурным фокусом.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания окна Win32.
    pub(super) fn button(
        &self,
        text: &str,
        id: i32,
        style: u32,
        bounds: [i32; 4],
    ) -> io::Result<HWND> {
        let button = self.child(
            w!("BUTTON"),
            text,
            id,
            WS_TABSTOP | BS_OWNERDRAW as u32 | style,
            bounds,
        )?;
        // SAFETY: Шрифт и дочерний HWND принадлежат открываемой панели.
        unsafe { SendMessageW(button, WM_SETFONT, self.button_font as WPARAM, 0) };
        Ok(button)
    }
}

/// Возвращает подпись выбранного варианта значка.
pub(super) fn icon_button_text(variant: IconVariant) -> &'static str {
    match variant {
        IconVariant::Amber => resource!(ICON_AMBER),
        IconVariant::Purple => resource!(ICON_PURPLE),
    }
}

/// Возвращает подпись кнопки для текущего состояния обновления.
pub(super) fn update_button_text(status: UpdateStatus) -> &'static str {
    match status {
        UpdateStatus::Check => resource!(UPDATE_CHECK),
        UpdateStatus::Checking => resource!(UPDATE_CHECKING),
        UpdateStatus::Current => resource!(UPDATE_CURRENT),
        UpdateStatus::Available => resource!(UPDATE_AVAILABLE),
        UpdateStatus::Downloading => resource!(UPDATE_DOWNLOADING),
    }
}

/// Проверяет, доступно ли действие обновления.
pub(super) fn update_button_enabled(status: UpdateStatus) -> bool {
    !matches!(status, UpdateStatus::Checking | UpdateStatus::Downloading)
}
