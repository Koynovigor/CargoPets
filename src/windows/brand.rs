use std::io;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, DestroyIcon, HICON, LR_DEFAULTCOLOR,
};

use super::last_error;

#[repr(align(4))]
struct AlignedPng<const N: usize>([u8; N]);

macro_rules! aligned_image {
    ($name:ident, $path:literal) => {
        static $name: AlignedPng<{ include_bytes!($path).len() }> =
            AlignedPng(*include_bytes!($path));
    };
}

aligned_image!(SMALL, "../../assets/brand/companion-mark-16.png");
aligned_image!(PANEL, "../../assets/brand/companion-mark-24.png");
aligned_image!(LARGE, "../../assets/brand/companion-mark.png");

/// Владеет нативным значком, доступным меню и области уведомлений.
pub(super) struct Icon(HICON);

impl Icon {
    /// Загружает общий знак CargoPets в заданном размере.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Windows не может создать значок из встроенного PNG.
    pub(super) fn load(size: i32) -> io::Result<Self> {
        let image: &[u8] = match size {
            ..=16 => &SMALL.0,
            17..=24 => &PANEL.0,
            _ => &LARGE.0,
        };
        // SAFETY: Статические PNG-данные выровнены по DWORD и имеют объявленный размер.
        let icon = unsafe {
            CreateIconFromResourceEx(
                image.as_ptr(),
                image.len() as u32,
                1,
                0x0003_0000,
                size,
                size,
                LR_DEFAULTCOLOR,
            )
        };
        if icon.is_null() {
            return Err(last_error("CreateIconFromResourceEx"));
        }
        Ok(Self(icon))
    }

    /// Возвращает заимствованный дескриптор для синхронного вызова Win32.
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
