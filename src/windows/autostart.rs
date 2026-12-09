use std::{ffi::OsStr, io, os::windows::ffi::OsStrExt, ptr::null_mut};

use windows_sys::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, GetLastError,
            HANDLE, SetLastError,
        },
        System::{
            Registry::{
                HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW,
                RegSetKeyValueW,
            },
            Threading::CreateMutexW,
        },
    },
    core::PCWSTR,
    w,
};

use crate::text::resource;

use super::last_error;

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const ENTRY: PCWSTR = w!("CargoPets");
const MAX_COMMAND: usize = 260;

/// Держит отметку о запущенном питомце до завершения процесса.
pub(super) struct Instance(HANDLE);

impl Instance {
    /// Возвращает живой дескриптор, если в текущем сеансе ещё нет экземпляра.
    pub(super) fn acquire() -> io::Result<Option<Self>> {
        // SAFETY: Имя статическое, права по умолчанию, начальное владение мьютексом не запрашиваем.
        unsafe {
            SetLastError(ERROR_SUCCESS);
            let handle = CreateMutexW(
                std::ptr::null(),
                0,
                w!("Local\\CargoPets.DesktopPet.6c695c2d"),
            );
            if handle.is_null() {
                return Err(last_error(resource!(OP_INSTANCE_MUTEX)));
            }
            let instance = Self(handle);
            if GetLastError() == ERROR_ALREADY_EXISTS {
                return Ok(None);
            }
            Ok(Some(instance))
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        // SAFETY: Экземпляр владеет дескриптором и закрывает его ровно один раз.
        unsafe { CloseHandle(self.0) };
    }
}

/// Проверяет, что запись автозапуска текущего пользователя указывает на этот файл.
pub(super) fn is_enabled() -> io::Result<bool> {
    let expected = command(&std::env::current_exe()?);
    let mut registered = [0u16; MAX_COMMAND + 1];
    let mut length = size_of_val(&registered) as u32;
    // SAFETY: Статические строки завершены нулём, length задаёт размер writable-буфера в байтах.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            ENTRY,
            RRF_RT_REG_SZ,
            null_mut(),
            registered.as_mut_ptr().cast(),
            &mut length,
        )
    };
    match status {
        ERROR_SUCCESS => Ok(registered[..length as usize / 2] == expected),
        ERROR_FILE_NOT_FOUND => Ok(false),
        _ => Err(registry_error("RegGetValueW", status)),
    }
}

/// Добавляет или удаляет запись автозапуска CargoPets для текущего пользователя.
pub(super) fn set_enabled(enabled: bool) -> io::Result<()> {
    if enabled {
        let command = command(&std::env::current_exe()?);
        if command.len() > MAX_COMMAND + 1 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                resource!(ERROR_AUTOSTART_PATH),
            ));
        }
        // SAFETY: Данные REG_SZ содержат нулевой терминатор, буфер живёт до конца вызова.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN_KEY,
                ENTRY,
                REG_SZ,
                command.as_ptr().cast(),
                size_of_val(command.as_slice()) as u32,
            )
        };
        if status != ERROR_SUCCESS {
            return Err(registry_error("RegSetKeyValueW", status));
        }
    } else {
        // SAFETY: Константы указывают на строки Win32 и предопределённый раздел пользователя.
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, ENTRY) };
        if !matches!(status, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
            return Err(registry_error("RegDeleteKeyValueW", status));
        }
    }
    Ok(())
}

fn command(path: impl AsRef<OsStr>) -> Vec<u16> {
    let quote = u16::from(b'"');
    std::iter::once(quote)
        .chain(path.as_ref().encode_wide())
        .chain([quote, 0])
        .collect()
}

fn registry_error(operation: &str, status: u32) -> io::Error {
    let error = io::Error::from_raw_os_error(status as i32);
    io::Error::other(format!(
        resource!(ERROR_OPERATION),
        operation = operation,
        error = error
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_command_preserves_a_unicode_path_with_spaces_as_one_argument() {
        let expected = "\"C:\\Мои программы\\CargoPets.exe\"\0"
            .encode_utf16()
            .collect::<Vec<_>>();
        assert_eq!(command("C:\\Мои программы\\CargoPets.exe"), expected);
    }
}
