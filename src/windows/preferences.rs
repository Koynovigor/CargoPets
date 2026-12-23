use std::{
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::ERROR_SUCCESS,
        System::Registry::{
            HKEY_CURRENT_USER, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, RRF_RT_REG_DWORD,
            RegCloseKey, RegCreateKeyExW, RegGetValueW, RegSetValueExW,
        },
    },
    core::PCWSTR,
    w,
};

use crate::{
    pet::{InactivityTimeout, ReactionInterval, ReminderSettings, Size, Speech},
    text::Locale,
};

use super::{brand::IconVariant, plush::Character};

#[cfg(not(test))]
fn settings_key() -> PCWSTR {
    w!("Software\\CargoPets")
}
#[cfg(test)]
use super::test_registry::path as settings_key;
const NEW_YEAR: PCWSTR = w!("NewYearEnabled");
const CHARACTER: PCWSTR = w!("PetAppearance");
const SIZE: PCWSTR = w!("SizePercent");
const ICON: PCWSTR = w!("IconVariant");
const REACTION_INTERVAL: PCWSTR = w!("ReactionIntervalMinutes");
const STRETCH_REMINDER: PCWSTR = w!("StretchReminder");
const EYE_REMINDER: PCWSTR = w!("EyeReminder");
const INACTIVITY_TIMEOUT: PCWSTR = w!("InactivityTimeoutMinutes");
const INACTIVITY_PAUSE: PCWSTR = w!("InactivityPauseEnabled");
const SYSTEM_NOTIFICATIONS: PCWSTR = w!("SystemReminderNotifications");
const LANGUAGE: PCWSTR = w!("Language");
const REMINDER_DISABLED: u32 = 1 << 31;

/// Восстанавливает оформление, подставляя исходное при неизвестном или недоступном значении.
pub(super) fn load_character() -> Character {
    load_dword(CHARACTER)
        .and_then(Character::from_code)
        .unwrap_or_default()
}

/// Включает праздничное оформление по умолчанию, в том числе для прежних профилей.
pub(super) fn load_new_year() -> bool {
    load_dword(NEW_YEAR) != Some(0)
}

/// Сохраняет общий флажок праздничных сцен на следующие сезоны.
///
/// # Errors
///
/// Возвращает ошибку реестра, если запись в профиль текущего пользователя недоступна.
pub(super) fn save_new_year(enabled: bool) -> io::Result<()> {
    save_dword(NEW_YEAR, u32::from(enabled))
}

/// Записывает стабильный код оформления в профиль текущего пользователя.
///
/// # Errors
///
/// Возвращает ошибку реестра, если запись в профиль текущего пользователя недоступна.
pub(super) fn save_character(character: Character) -> io::Result<()> {
    save_dword(CHARACTER, character as u32)
}

/// Читает сохранённый размер текущего пользователя и при недоступности возвращает исходный.
pub(super) fn load_size() -> Size {
    load_dword(SIZE).map_or(Size::NORMAL, Size::from_percent)
}

/// Сохраняет выбранный размер для следующего запуска.
///
/// # Errors
///
/// Возвращает код ошибки реестра, если запись текущего пользователя недоступна.
pub(super) fn save_size(size: Size) -> io::Result<()> {
    save_dword(SIZE, size.percent())
}

/// Читает период случайных действий в минутах, по умолчанию три минуты.
pub(super) fn load_reaction_interval() -> ReactionInterval {
    load_dword(REACTION_INTERVAL).map_or(ReactionInterval::DEFAULT, ReactionInterval::from_minutes)
}

/// Сохраняет период случайных действий для следующего запуска.
///
/// # Errors
///
/// Возвращает код ошибки реестра, если запись текущего пользователя недоступна.
pub(super) fn save_reaction_interval(interval: ReactionInterval) -> io::Result<()> {
    save_dword(REACTION_INTERVAL, interval.minutes())
}

/// Загружает параметры одного напоминания или его исходные параметры.
pub(super) fn load_reminder(kind: Speech) -> ReminderSettings {
    load_dword(reminder_key(kind)).map_or_else(
        || kind.default_settings(),
        |value| ReminderSettings::new(value & REMINDER_DISABLED == 0, value & !REMINDER_DISABLED),
    )
}

/// Сохраняет флажок и минуты одним значением реестра.
///
/// # Errors
///
/// Возвращает ошибку реестра, если запись в профиль текущего пользователя недоступна.
pub(super) fn save_reminder(kind: Speech, settings: ReminderSettings) -> io::Result<()> {
    let disabled = if settings.enabled {
        0
    } else {
        REMINDER_DISABLED
    };
    save_dword(reminder_key(kind), settings.minutes() | disabled)
}

/// Параметры обоих напоминаний и общие настройки их показа.
#[derive(Clone, Copy)]
pub(super) struct BreakPreferences {
    /// Настройки отдельных напоминаний в порядке `Speech::ALL`.
    pub(super) reminders: [ReminderSettings; 2],
    /// Время отсутствия ввода до паузы.
    pub(super) inactivity: InactivityTimeout,
    /// Приостанавливается ли отсчёт обоих напоминаний при отсутствии ввода.
    pub(super) inactivity_pause: bool,
    /// Дублирование облачка уведомлением Windows.
    pub(super) notifications: bool,
}

impl BreakPreferences {
    /// Загружает параметры текущего пользователя со значениями по умолчанию.
    pub(super) fn load() -> Self {
        Self {
            reminders: Speech::ALL.map(load_reminder),
            inactivity: load_dword(INACTIVITY_TIMEOUT)
                .map_or(InactivityTimeout::DEFAULT, InactivityTimeout::from_minutes),
            inactivity_pause: load_dword(INACTIVITY_PAUSE) != Some(0),
            notifications: load_dword(SYSTEM_NOTIFICATIONS) != Some(0),
        }
    }

    /// Возвращает порог для модели, если пауза при отсутствии ввода включена.
    pub(super) fn inactivity_limit(self) -> Option<InactivityTimeout> {
        self.inactivity_pause.then_some(self.inactivity)
    }
}

/// Сохраняет время до паузы для обоих напоминаний.
///
/// # Errors
///
/// Возвращает ошибку реестра, если запись в профиль текущего пользователя недоступна.
pub(super) fn save_inactivity(timeout: InactivityTimeout) -> io::Result<()> {
    save_dword(INACTIVITY_TIMEOUT, timeout.minutes())
}

/// Сохраняет состояние паузы, оставляя выбранное время в реестре.
///
/// # Errors
///
/// Возвращает ошибку реестра, если запись в профиль текущего пользователя недоступна.
pub(super) fn save_inactivity_pause(enabled: bool) -> io::Result<()> {
    save_dword(INACTIVITY_PAUSE, u32::from(enabled))
}

/// Сохраняет настройку системных уведомлений.
///
/// # Errors
///
/// Возвращает ошибку реестра, если запись в профиль текущего пользователя недоступна.
pub(super) fn save_notifications(enabled: bool) -> io::Result<()> {
    save_dword(SYSTEM_NOTIFICATIONS, u32::from(enabled))
}

fn reminder_key(kind: Speech) -> PCWSTR {
    match kind {
        Speech::Stretch => STRETCH_REMINDER,
        Speech::RestEyes => EYE_REMINDER,
    }
}

/// Возвращает предпочитаемый язык интерфейса или использование языка Windows.
pub(super) fn load_language() -> Option<Locale> {
    load_dword(LANGUAGE).and_then(Locale::from_code)
}

/// Сохраняет язык интерфейса, используя ноль для автоматического выбора.
///
/// # Errors
///
/// Возвращает ошибку реестра, если запись в профиль текущего пользователя недоступна.
pub(super) fn save_language(language: Option<Locale>) -> io::Result<()> {
    save_dword(LANGUAGE, language.map_or(0, Locale::code))
}

/// Читает цвет значка, используя янтарный при отсутствующем или неизвестном значении.
pub(super) fn load_icon() -> IconVariant {
    match load_dword(ICON) {
        Some(1) => IconVariant::Purple,
        _ => IconVariant::default(),
    }
}

/// Сохраняет цвет значка для следующего запуска текущего пользователя.
///
/// # Errors
///
/// Возвращает код ошибки реестра, если запись текущего пользователя недоступна.
pub(super) fn save_icon(variant: IconVariant) -> io::Result<()> {
    let value = match variant {
        IconVariant::Amber => 0,
        IconVariant::Purple => 1,
    };
    save_dword(ICON, value)
}

fn load_dword(name: PCWSTR) -> Option<u32> {
    let mut value = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: RegGetValueW получает доступный для записи буфер DWORD и его размер.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            settings_key(),
            name,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut value).cast(),
            &mut bytes,
        )
    };
    (status == ERROR_SUCCESS).then_some(value)
}

fn save_dword(name: PCWSTR, value: u32) -> io::Result<()> {
    let mut key = null_mut();
    // SAFETY: Статическое имя завершено нулём, key доступен для записи дескриптора.
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            settings_key(),
            0,
            null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            null(),
            &mut key,
            null_mut(),
        )
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    let value = value.to_le_bytes();
    // SAFETY: key принадлежит функции, value содержит четыре байта DWORD.
    let status = unsafe {
        let status = RegSetValueExW(key, name, 0, REG_DWORD, value.as_ptr(), value.len() as u32);
        RegCloseKey(key);
        status
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_year_defaults_on_and_remembers_both_choices() {
        assert!(load_new_year());
        for choice in [false, true] {
            save_new_year(choice).unwrap();
            assert_eq!(load_new_year(), choice);
        }
    }

    #[test]
    fn missing_or_unknown_appearance_starts_with_the_new_giraffe() {
        assert_eq!(load_character(), Character::Giraffe);
        for code in [8, u32::MAX] {
            save_dword(CHARACTER, code).unwrap();
            assert_eq!(load_character(), Character::Giraffe);
        }
    }

    #[test]
    fn previous_selections_survive_reopening_the_settings() {
        for (code, expected) in [
            (0, Character::Giraffe),
            (1, Character::Axolotl),
            (2, Character::Pig),
            (3, Character::RedPanda),
            (4, Character::Puppy),
            (5, Character::Sloth),
            (6, Character::Bear),
            (7, Character::Calico),
        ] {
            save_character(expected).unwrap();
            assert_eq!(load_dword(w!("PetAppearance")), Some(code));
            assert_eq!(load_character(), expected);
        }
    }
}
