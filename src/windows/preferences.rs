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

use crate::pet::{ReactionInterval, Size};

use super::brand::IconVariant;

const KEY: PCWSTR = w!("Software\\CargoPets");
const SIZE: PCWSTR = w!("SizePercent");
const ICON: PCWSTR = w!("IconVariant");
const REACTION_INTERVAL: PCWSTR = w!("ReactionIntervalMinutes");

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
            KEY,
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
            KEY,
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
