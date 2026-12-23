//! Отдельный временный раздел HKCU на каждый поток тестов.

use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::ERROR_SUCCESS,
    System::Registry::{
        HKEY_CURRENT_USER, KEY_SET_VALUE, REG_CREATED_NEW_KEY, REG_OPTION_VOLATILE, RegCloseKey,
        RegCreateKeyExW, RegDeleteKeyW,
    },
};

struct TemporaryKey(Vec<u16>);

impl TemporaryKey {
    fn new() -> Self {
        let path = crate::text::wide(&format!(
            "Software\\CargoPets-Test-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let mut key = null_mut();
        let mut disposition = 0;
        // SAFETY: Имя завершено нулём, оба выходных значения доступны для записи.
        unsafe {
            let result = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                null(),
                REG_OPTION_VOLATILE,
                KEY_SET_VALUE,
                null(),
                &mut key,
                &mut disposition,
            );
            assert_eq!(result, ERROR_SUCCESS);
            RegCloseKey(key);
        }
        // Существующий раздел нельзя использовать или удалять.
        assert_eq!(disposition, REG_CREATED_NEW_KEY);
        Self(path)
    }
}

impl Drop for TemporaryKey {
    fn drop(&mut self) {
        // SAFETY: Удаляем только созданный тестом раздел без вложенных ключей.
        unsafe {
            RegDeleteKeyW(HKEY_CURRENT_USER, self.0.as_ptr());
        }
    }
}

/// Возвращает путь, действительный до завершения текущего тестового потока.
pub(super) fn path() -> windows_sys::core::PCWSTR {
    thread_local! {
        static KEY: TemporaryKey = TemporaryKey::new();
    }
    KEY.with(|key| key.0.as_ptr())
}
