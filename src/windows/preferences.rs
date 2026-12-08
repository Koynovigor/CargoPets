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
    w,
};

use crate::pet::Size;

const KEY: windows_sys::core::PCWSTR = w!("Software\\CargoPets");
const VALUE: windows_sys::core::PCWSTR = w!("SizePercent");

/// Читает сохранённый размер текущего пользователя и при недоступности возвращает исходный.
pub(super) fn load_size() -> Size {
    let mut percent = 0u32;
    let mut bytes = size_of::<u32>() as u32;
    // SAFETY: RegGetValueW получает доступный для записи буфер DWORD и его размер.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            KEY,
            VALUE,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&raw mut percent).cast(),
            &mut bytes,
        )
    };
    if status == ERROR_SUCCESS {
        Size::from_percent(percent)
    } else {
        Size::NORMAL
    }
}

/// Сохраняет выбранный размер для следующего запуска.
///
/// # Errors
///
/// Возвращает код ошибки реестра, если запись текущего пользователя недоступна.
pub(super) fn save_size(size: Size) -> io::Result<()> {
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
    let value = size.percent().to_le_bytes();
    // SAFETY: key принадлежит функции, value содержит четыре байта DWORD.
    let status = unsafe {
        let status = RegSetValueExW(key, VALUE, 0, REG_DWORD, value.as_ptr(), value.len() as u32);
        RegCloseKey(key);
        status
    };
    if status != ERROR_SUCCESS {
        return Err(io::Error::from_raw_os_error(status as i32));
    }
    Ok(())
}
