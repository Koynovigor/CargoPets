use std::{ffi::OsStr, io, os::windows::ffi::OsStrExt, ptr::null_mut};

use windows_sys::{
    Win32::{
        Foundation::{
            CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, GetLastError,
            HANDLE, SetLastError,
        },
        Globalization::{CSTR_EQUAL, CompareStringOrdinal},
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

use super::{diagnostics::Win32Failure, last_error};

#[cfg(not(test))]
fn run_key() -> PCWSTR {
    w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run")
}
#[cfg(test)]
use super::test_registry::path as run_key;
const ENTRY: PCWSTR = w!("CargoPets");
const MAX_COMMAND: usize = 260;
const SWITCH: &str = "--autostart";

/// Возвращает признак ручного запуска, в том числе при передаче команды работающей копии.
pub(super) fn opens_settings(argument: Option<&OsStr>) -> bool {
    argument != Some(OsStr::new(SWITCH))
}

/// Держит отметку о запущенном питомце до завершения процесса.
pub(super) struct Instance(HANDLE);

impl Instance {
    /// Возвращает живой дескриптор, если в текущем сеансе ещё нет экземпляра.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку Win32, если не удалось получить мьютекс сеанса.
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
///
/// # Errors
///
/// Возвращает ошибку чтения раздела Run или определения пути текущего EXE.
pub(super) fn is_enabled() -> io::Result<bool> {
    Ok(registration()? != Registration::Other)
}

/// Обновляет только старую запись автозапуска этой копии после ручной замены EXE.
///
/// # Errors
///
/// Возвращает ошибку проверки или обновления записи Run, в том числе при превышении предела длины команды.
pub(super) fn migrate() -> io::Result<()> {
    if registration()? == Registration::Legacy {
        set_enabled(true)?;
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
enum Registration {
    Legacy,
    Current,
    Other,
}

fn identify(path: &OsStr, registered: &[u16]) -> Registration {
    let quoted = quoted_path(path).collect::<Vec<_>>();
    let Some((prefix, suffix)) = registered.split_at_checked(quoted.len()) else {
        return Registration::Other;
    };
    let len = quoted.len() as i32;
    // SAFETY: Оба среза содержат len кодовых единиц UTF-16 в пределах буфера Run.
    if unsafe { CompareStringOrdinal(prefix.as_ptr(), len, quoted.as_ptr(), len, 1) } != CSTR_EQUAL
    {
        return Registration::Other;
    }
    if suffix == [0] {
        Registration::Legacy
    } else if suffix.iter().copied().eq(switch_suffix()) {
        Registration::Current
    } else {
        Registration::Other
    }
}

fn registration() -> io::Result<Registration> {
    let mut registered = [0u16; MAX_COMMAND + 1];
    let mut length = size_of_val(&registered) as u32;
    // SAFETY: Статические строки завершены нулём, length задаёт размер выходного буфера в байтах.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            run_key(),
            ENTRY,
            RRF_RT_REG_SZ,
            null_mut(),
            registered.as_mut_ptr().cast(),
            &mut length,
        )
    };
    match status {
        ERROR_SUCCESS => Ok(identify(
            std::env::current_exe()?.as_os_str(),
            &registered[..length as usize / 2],
        )),
        ERROR_FILE_NOT_FOUND => Ok(Registration::Other),
        _ => Err(registry_error("RegGetValueW", status)),
    }
}

/// Добавляет или удаляет запись автозапуска CargoPets для текущего пользователя.
///
/// # Errors
///
/// Возвращает ошибку определения пути EXE, превышения 260 кодовых единиц UTF-16 или изменения записи Run.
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
                run_key(),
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
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run_key(), ENTRY) };
        if !matches!(status, ERROR_SUCCESS | ERROR_FILE_NOT_FOUND) {
            return Err(registry_error("RegDeleteKeyValueW", status));
        }
    }
    Ok(())
}

fn quoted_path(path: &OsStr) -> impl Iterator<Item = u16> + '_ {
    let quote = u16::from(b'"');
    std::iter::once(quote)
        .chain(path.encode_wide())
        .chain([quote])
}

fn switch_suffix() -> impl Iterator<Item = u16> {
    std::iter::once(u16::from(b' '))
        .chain(SWITCH.encode_utf16())
        .chain([0])
}

fn command(path: impl AsRef<OsStr>) -> Vec<u16> {
    quoted_path(path.as_ref()).chain(switch_suffix()).collect()
}

fn registry_error(operation: &'static str, status: u32) -> io::Error {
    Win32Failure::with_error(operation, io::Error::from_raw_os_error(status as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_login_invocation_leaves_settings_closed() {
        assert!(opens_settings(None));
        assert!(opens_settings(Some(OsStr::new("--other"))));
        assert!(!opens_settings(Some(OsStr::new("--autostart"))));
    }

    fn read_run() -> Option<String> {
        let mut buffer = [0u16; 261];
        let mut len = size_of_val(&buffer) as u32;
        // SAFETY: Временный раздел принадлежит тестовому потоку, буфер вмещает len байтов.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                run_key(),
                w!("CargoPets"),
                RRF_RT_REG_SZ,
                null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut len,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return None;
        }
        assert_eq!(status, ERROR_SUCCESS);
        Some(String::from_utf16(&buffer[..len as usize / 2 - 1]).unwrap())
    }

    fn seed_run(command: &str) {
        let text = crate::text::wide(command);
        // SAFETY: Обе строки завершены нулём, запись идёт в изолированный раздел.
        let result = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                run_key(),
                w!("CargoPets"),
                REG_SZ,
                text.as_ptr().cast(),
                size_of_val(text.as_slice()) as u32,
            )
        };
        assert_eq!(result, ERROR_SUCCESS);
    }

    #[test]
    fn login_registration_survives_reopening_and_can_be_disabled() {
        assert!(!is_enabled().unwrap());
        set_enabled(true).unwrap();
        assert!(is_enabled().unwrap());
        let path = std::env::current_exe().unwrap();
        assert_eq!(
            read_run(),
            Some(format!("\"{}\" --autostart", path.display()))
        );
        set_enabled(false).unwrap();
        assert_eq!(read_run(), None);
    }

    #[test]
    fn migration_only_updates_the_legacy_command_for_this_copy() {
        let path = std::env::current_exe().unwrap();
        let quoted = format!("\"{}\"", path.display());
        migrate().unwrap();
        assert_eq!(read_run(), None);
        for other in [
            r#""D:\Other\CargoPets.exe""#.to_owned(),
            format!("{quoted} --custom"),
        ] {
            seed_run(&other);
            migrate().unwrap();
            assert_eq!(read_run(), Some(other));
            assert!(!is_enabled().unwrap());
        }
        for legacy in [quoted.clone(), quoted.to_ascii_uppercase()] {
            seed_run(&legacy);
            migrate().unwrap();
            migrate().unwrap();
            assert_eq!(read_run().unwrap(), format!("{quoted} --autostart"));
            assert!(is_enabled().unwrap());
        }
    }

    #[test]
    fn startup_command_preserves_a_unicode_path_with_spaces_as_one_argument() {
        let expected = "\"C:\\Мои программы\\CargoPets.exe\" --autostart\0"
            .encode_utf16()
            .collect::<Vec<_>>();
        assert_eq!(command("C:\\Мои программы\\CargoPets.exe"), expected);
    }
}
