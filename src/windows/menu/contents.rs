use std::io;

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM},
        System::SystemServices::SS_RIGHT,
        UI::{
            Controls::{
                TBM_SETLINESIZE, TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGE, TBS_NOTICKS,
                TRACKBAR_CLASSW,
            },
            WindowsAndMessaging::{SendMessageW, WS_DISABLED, WS_TABSTOP},
        },
    },
    core::PCWSTR,
    w,
};

use crate::pet::Size;
use crate::windows::brand::IconVariant;

use super::{
    AUTOSTART, CLOSE_BUTTON, ICON_BUTTON, Layout, OPEN_BUTTON, RESTART_BUTTON, SETTINGS_BUTTON,
    SLIDER, VALUE, VISIBILITY, icon_button_text, set_value,
};

/// Содержимое всплывающей панели CargoPets.
pub(in crate::windows) enum Content {
    /// Настройки питомца с живым предпросмотром размера.
    Settings {
        /// Текущий размер.
        size: Size,
        /// Состояние автозапуска при доступной настройке.
        autostart: Option<bool>,
        /// Видимость питомца на рабочем столе.
        visible: bool,
    },
    /// Действия над приложением из области уведомлений.
    Tray {
        /// Доступность действия «Скрыть».
        visible: bool,
    },
}

impl Content {
    /// Возвращает ширину и высоту панели до масштабирования по DPI.
    pub(super) fn dimensions(&self) -> [i32; 2] {
        match self {
            Self::Settings { .. } => [268, 196],
            Self::Tray { .. } => [218, 238],
        }
    }

    /// Возвращает текст для заголовка окна и средств доступности.
    pub(super) fn title(&self) -> PCWSTR {
        match self {
            Self::Settings { .. } => w!("Настройки CargoPets"),
            Self::Tray { .. } => w!("Действия CargoPets"),
        }
    }

    /// Создаёт элементы и возвращает контрол начального фокуса.
    pub(super) fn install(self, layout: &Layout, variant: IconVariant) -> io::Result<HWND> {
        match self {
            Self::Settings {
                size,
                autostart,
                visible,
            } => settings(layout, size, autostart, visible, variant),
            Self::Tray { visible } => tray_actions(layout, visible),
        }
    }
}

fn settings(
    layout: &Layout,
    size: Size,
    autostart: Option<bool>,
    visible: bool,
    variant: IconVariant,
) -> io::Result<HWND> {
    layout.label(w!("Размер питомца"), 0, 0, [50, 20, 154, 23])?;
    layout.label(w!(""), VALUE, SS_RIGHT, [204, 20, 48, 23])?;
    let slider = layout.child(
        TRACKBAR_CLASSW,
        w!("Размер питомца"),
        SLIDER,
        WS_TABSTOP | TBS_NOTICKS,
        [12, 49, 244, 38],
    )?;
    layout.button(icon_button_text(variant), ICON_BUTTON, 0, [16, 94, 236, 34])?;
    let (label, style) = match autostart {
        Some(true) => (w!("Автозапуск · вкл."), 0),
        Some(false) => (w!("Автозапуск · выкл."), 0),
        None => (w!("Автозапуск недоступен"), WS_DISABLED),
    };
    layout.button(label, AUTOSTART, style, [16, 144, 147, 34])?;
    layout.button(
        if visible {
            w!("Скрыть")
        } else {
            w!("Показать")
        },
        VISIBILITY,
        0,
        [171, 144, 81, 34],
    )?;
    let range = (Size::MAX_PERCENT << 16) | Size::MIN_PERCENT;
    // SAFETY: slider — нативный trackbar, сообщения получают только числовые аргументы.
    unsafe {
        SendMessageW(slider, TBM_SETRANGE, 0, range as LPARAM);
        SendMessageW(slider, TBM_SETLINESIZE, 0, 1);
        SendMessageW(slider, TBM_SETPAGESIZE, 0, 10);
        SendMessageW(slider, TBM_SETPOS, 1, size.percent() as LPARAM);
    }
    set_value(layout.parent, size.percent());
    Ok(slider)
}

fn tray_actions(layout: &Layout, visible: bool) -> io::Result<HWND> {
    layout.label(w!("CargoPets"), 0, 0, [50, 20, 152, 23])?;
    let open = layout.button(w!("Открыть"), OPEN_BUTTON, 0, [16, 54, 186, 30])?;
    layout.button(w!("Настройки"), SETTINGS_BUTTON, 0, [16, 87, 186, 30])?;
    layout.button(
        w!("Скрыть"),
        VISIBILITY,
        if visible { 0 } else { WS_DISABLED },
        [16, 120, 186, 30],
    )?;
    layout.button(w!("Перезапустить"), RESTART_BUTTON, 0, [16, 160, 186, 30])?;
    layout.button(w!("Закрыть"), CLOSE_BUTTON, 0, [16, 193, 186, 30])?;
    Ok(open)
}
