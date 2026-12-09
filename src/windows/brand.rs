use std::{io, ptr::null};

use windows_sys::{
    Win32::{
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{DestroyIcon, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW},
    },
    core::PCWSTR,
};

use crate::text::resource;

use super::last_error;

/// Вариант значка CargoPets для панели и области уведомлений.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum IconVariant {
    /// Янтарный значок, используемый по умолчанию.
    #[default]
    Amber,
    /// Фиолетовый значок.
    Purple,
}

impl IconVariant {
    /// Возвращает второй вариант для переключателя значка.
    pub(super) fn other(self) -> Self {
        match self {
            Self::Amber => Self::Purple,
            Self::Purple => Self::Amber,
        }
    }

    fn resource(self) -> PCWSTR {
        // Числовые идентификаторы групп ICO в build.rs передаются через MAKEINTRESOURCE.
        match self {
            Self::Amber => 1 as PCWSTR,
            Self::Purple => 2 as PCWSTR,
        }
    }
}

/// Владеет нативным значком, доступным меню и области уведомлений.
pub(super) struct Icon(HICON);

impl Icon {
    /// Загружает выбранный встроенный значок указанного размера в физических пикселях.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Windows не может загрузить ресурс приложения.
    pub(super) fn load(variant: IconVariant, size: i32) -> io::Result<Self> {
        // SAFETY: Нулевой аргумент выбирает главный модуль процесса.
        let module = unsafe { GetModuleHandleW(null()) };
        if module.is_null() {
            return Err(last_error(resource!(OP_MODULE_HANDLE)));
        }
        // SAFETY: Идентификатор задаёт встроенную группу ICO, модуль живёт весь процесс.
        let icon = unsafe {
            LoadImageW(
                module,
                variant.resource(),
                IMAGE_ICON,
                size,
                size,
                LR_DEFAULTCOLOR,
            )
        };
        if icon.is_null() {
            return Err(last_error(resource!(OP_ICON_LOAD)));
        }
        Ok(Self(icon))
    }

    /// Возвращает дескриптор, действительный до освобождения владельца.
    pub(super) fn handle(&self) -> HICON {
        self.0
    }
}

impl Drop for Icon {
    fn drop(&mut self) {
        // SAFETY: Дескриптор создан без LR_SHARED и принадлежит только этому объекту.
        unsafe { DestroyIcon(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_icon_colors_are_available_in_the_executable() {
        for variant in [IconVariant::Amber, IconVariant::Purple] {
            for size in [16, 24, 48] {
                assert!(Icon::load(variant, size).is_ok(), "{variant:?}, {size} px");
            }
        }
    }
}
