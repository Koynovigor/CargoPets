use std::ptr::null;

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{
        DC_BRUSH, GetStockObject, InvalidateRect, SetBkMode, SetDCBrushColor, SetTextColor,
        TRANSPARENT,
    },
    UI::{
        Controls::{DRAWITEMSTRUCT, NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR, TB_ENDTRACK},
        Input::KeyboardAndMouse::{IsWindowEnabled, VK_ESCAPE},
        WindowsAndMessaging::{
            BN_CLICKED, DefWindowProcW, GW_OWNER, GetDlgCtrlID, GetDlgItem, GetWindow, IsChild,
            MSG, PostMessageW, SendMessageW, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CLOSE,
            WM_COMMAND, WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_HSCROLL, WM_KEYDOWN, WM_NOTIFY,
            WM_PAINT, WM_PRINTCLIENT,
        },
    },
};

use crate::pet::{ReactionInterval, Size};

use super::{
    ACTIVITIES_BUTTON, APP_SETTINGS_BUTTON, AUTOSTART, CLOSE_BUTTON, DISMISS_UPDATE_BUTTON,
    ICON_BUTTON, INTERVAL_SLIDER, INTERVAL_VALUE, OPEN_BUTTON, PRIMARY_UPDATE_BUTTON,
    RESTART_BUTTON, SETTINGS_BUTTON, SLIDER, Slider, TBM_GETPOS, UPDATE_BUTTON, VALUE, VISIBILITY,
    design,
};

const DISMISS: usize = 1;
const TOGGLE: usize = 2;
const TOGGLE_VISIBILITY: usize = 3;
const REVEAL: usize = 4;
const OPEN_SETTINGS: usize = 5;
const RESTART: usize = 6;
const CLOSE: usize = 7;
const TOGGLE_ICON: usize = 8;
const OPEN_ACTIVITIES: usize = 9;
const UPDATE: usize = 10;
const OPEN_APP: usize = 11;
const COMMIT_SIZE: usize = 0x100;
const ACTIVITY_MESSAGE: usize = 0x200;
const INTERVAL_MESSAGE: usize = 0x400;
/// Сообщение с действием контрола и HWND отправителя.
pub(super) const MESSAGE: u32 = WM_APP + 1;

/// Действие пользователя в панели, передаваемое владельцу.
pub(in crate::windows) enum Event {
    /// Предпросмотр нового размера без записи в реестр.
    Resize(Size),
    /// Завершение изменения с выбранным размером.
    CommitSize(Size),
    /// Передаёт выбранный период случайных действий в минутах.
    SetReactionInterval(ReactionInterval),
    /// Закрытие панели с сохранением последнего выбранного размера.
    Dismiss,
    /// Переключение автозапуска текущего пользователя.
    ToggleAutostart,
    /// Переключает цвет значка приложения.
    ToggleIcon,
    /// Проверяет релиз или запускает обновление приложения.
    Update,
    /// Показывает или скрывает питомца в рабочей области.
    ToggleVisibility,
    /// Показывает питомца и окно приложения из мини-меню трея.
    Reveal,
    /// Показывает быстрые настройки в открытой панели действий.
    OpenSettings,
    /// Показывает основное окно приложения.
    OpenApp,
    /// Показывает действия питомца в открытой панели.
    OpenActivities,
    /// Передаёт владельцу выбранное действие питомца.
    Activity(ActivityCommand),
    /// Завершает текущий экземпляр и запрашивает следующий запуск.
    Restart,
    /// Завершает приложение.
    Close,
}

/// Команда, выбранная на странице действий питомца.
#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub(in crate::windows) enum ActivityCommand {
    /// Кормит питомца листом.
    Feed = 20,
    /// Укладывает питомца спать.
    Sleep,
    /// Запрашивает прыжок на кромку другого окна.
    WindowJump,
    /// Начинает игру с бумажным самолётиком.
    PaperPlane,
    /// Начинает игру со спрятанным листом.
    HiddenLeaf,
}

impl ActivityCommand {
    fn from_control(id: i32) -> Option<Self> {
        [
            Self::Feed,
            Self::Sleep,
            Self::WindowJump,
            Self::PaperPlane,
            Self::HiddenLeaf,
        ]
        .into_iter()
        .find(|&command| command as i32 == id)
    }
}

/// Принимает события только из текущего экземпляра панели.
pub(super) fn event(window: HWND, message: &MSG) -> Option<Event> {
    if message.message == MESSAGE && message.lParam == window as LPARAM {
        return match message.wParam {
            DISMISS => Some(Event::Dismiss),
            TOGGLE => Some(Event::ToggleAutostart),
            TOGGLE_ICON => Some(Event::ToggleIcon),
            UPDATE => Some(Event::Update),
            TOGGLE_VISIBILITY => Some(Event::ToggleVisibility),
            REVEAL => Some(Event::Reveal),
            OPEN_SETTINGS => Some(Event::OpenSettings),
            OPEN_APP => Some(Event::OpenApp),
            OPEN_ACTIVITIES => Some(Event::OpenActivities),
            RESTART => Some(Event::Restart),
            CLOSE => Some(Event::Close),
            value if value & INTERVAL_MESSAGE != 0 => {
                let minutes = u32::try_from(value ^ INTERVAL_MESSAGE).ok()?;
                (ReactionInterval::MIN_MINUTES..=ReactionInterval::MAX_MINUTES)
                    .contains(&minutes)
                    .then(|| Event::SetReactionInterval(ReactionInterval::from_minutes(minutes)))
            }
            value if value & ACTIVITY_MESSAGE != 0 => {
                let id = i32::try_from(value ^ ACTIVITY_MESSAGE).ok()?;
                ActivityCommand::from_control(id).map(Event::Activity)
            }
            value => {
                let percent = value & !COMMIT_SIZE;
                if !(Size::MIN_PERCENT as usize..=Size::MAX_PERCENT as usize).contains(&percent) {
                    return None;
                }
                let size = Size::from_percent(percent as u32);
                Some(if value & COMMIT_SIZE == 0 {
                    Event::Resize(size)
                } else {
                    Event::CommitSize(size)
                })
            }
        };
    }
    // SAFETY: Оба HWND принадлежат текущему потоку и проверяются до обработки сообщения.
    let inside = message.hwnd == window || unsafe { IsChild(window, message.hwnd) } != 0;
    if inside && message.message == WM_KEYDOWN && message.wParam == VK_ESCAPE as WPARAM {
        return Some(Event::Dismiss);
    }
    None
}

fn post(window: HWND, event: usize) {
    // SAFETY: Сообщение передаёт два числа, включая дескриптор уже созданной панели.
    unsafe {
        let owner = GetWindow(window, GW_OWNER);
        let target = if owner.is_null() { window } else { owner };
        PostMessageW(target, MESSAGE, event, window as LPARAM)
    };
}

/// Обрабатывает отрисовку, закрытие и ввод в контролах окна настроек.
///
/// # Safety
///
/// Аргументы передаёт Win32 на срок текущего вызова оконной процедуры.
pub(super) unsafe extern "system" fn panel_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CLOSE => {
            post(hwnd, DISMISS);
            0
        }
        WM_ACTIVATE if wparam & 0xFFFF == WA_INACTIVE as WPARAM => {
            // SAFETY: Win32 передаёт живое окно, у всплывающих панелей есть владелец.
            if unsafe { !GetWindow(hwnd, GW_OWNER).is_null() } {
                post(hwnd, DISMISS);
                return 0;
            }
            // SAFETY: Обычное окно использует обработку активации Win32.
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        WM_HSCROLL => {
            let control = lparam as HWND;
            if control.is_null() {
                return 0;
            }
            // SAFETY: WM_HSCROLL дочернего trackbar несёт его HWND в lparam.
            let id = unsafe { GetDlgCtrlID(control) };
            let slider = match id {
                SLIDER => Slider::Size,
                INTERVAL_SLIDER => Slider::ReactionInterval,
                _ => return 0,
            };
            // SAFETY: Оба HWND действительны, GetDlgItem проверяет контрол текущей панели.
            let value = unsafe {
                if GetDlgItem(hwnd, id) != control {
                    return 0;
                }
                // Нативный контрол может пометить только прежнюю и новую позицию бегунка.
                // Собственная шкала перекрашивается целиком.
                InvalidateRect(control, null(), 0);
                SendMessageW(control, TBM_GETPOS, 0, 0) as u32
            };
            slider.set_value(hwnd, value);
            let event = match slider {
                Slider::ReactionInterval => INTERVAL_MESSAGE,
                Slider::Size if wparam & 0xFFFF == TB_ENDTRACK as usize => COMMIT_SIZE,
                Slider::Size => 0,
            };
            post(hwnd, value as usize | event);
            0
        }
        WM_COMMAND if (wparam >> 16) & 0xFFFF == BN_CLICKED as WPARAM => {
            match (wparam & 0xFFFF) as i32 {
                AUTOSTART => post(hwnd, TOGGLE),
                ICON_BUTTON => post(hwnd, TOGGLE_ICON),
                UPDATE_BUTTON | PRIMARY_UPDATE_BUTTON => post(hwnd, UPDATE),
                DISMISS_UPDATE_BUTTON => post(hwnd, DISMISS),
                VISIBILITY => post(hwnd, TOGGLE_VISIBILITY),
                OPEN_BUTTON => post(hwnd, REVEAL),
                SETTINGS_BUTTON => post(hwnd, OPEN_SETTINGS),
                APP_SETTINGS_BUTTON => post(hwnd, OPEN_APP),
                ACTIVITIES_BUTTON => post(hwnd, OPEN_ACTIVITIES),
                RESTART_BUTTON => post(hwnd, RESTART),
                CLOSE_BUTTON => post(hwnd, CLOSE),
                id => {
                    let control = lparam as HWND;
                    // SAFETY: Оконная процедура проверяет код и дочерний HWND на потоке окна.
                    if ActivityCommand::from_control(id).is_some()
                        && !control.is_null()
                        && unsafe {
                            control == GetDlgItem(hwnd, id) && IsWindowEnabled(control) != 0
                        }
                    {
                        post(hwnd, ACTIVITY_MESSAGE | id as usize);
                    }
                }
            }
            0
        }
        WM_PAINT => design::paint_background(hwnd),
        WM_PRINTCLIENT => {
            design::paint_surface(hwnd, wparam as _);
            0
        }
        WM_CTLCOLORSTATIC => {
            // SAFETY: Сообщение несёт HDC и HWND дочернего статического текста.
            unsafe {
                let dc = wparam as _;
                let color = if matches!(GetDlgCtrlID(lparam as HWND), VALUE | INTERVAL_VALUE) {
                    design::ACCENT
                } else {
                    design::TEXT
                };
                SetTextColor(dc, color);
                SetBkMode(dc, TRANSPARENT as i32);
                SetDCBrushColor(dc, design::SURFACE);
                GetStockObject(DC_BRUSH) as LRESULT
            }
        }
        WM_DRAWITEM if lparam != 0 => {
            // SAFETY: Win32 передаёт действительный DRAWITEMSTRUCT на время оконного вызова.
            let item = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            design::paint_button(item, item.CtlID == PRIMARY_UPDATE_BUTTON as u32);
            1
        }
        WM_NOTIFY if lparam != 0 => {
            // SAFETY: WM_NOTIFY даёт NMHDR, а NM_CUSTOMDRAW начинается с заголовка NMHDR.
            let header = unsafe { &*(lparam as *const NMHDR) };
            if (header.idFrom == SLIDER as usize || header.idFrom == INTERVAL_SLIDER as usize)
                && header.code == NM_CUSTOMDRAW
            {
                return design::paint_slider(unsafe { &*(lparam as *const NMCUSTOMDRAW) });
            }
            0
        }
        // SAFETY: Аргументы переданы Windows для этой оконной процедуры.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}
