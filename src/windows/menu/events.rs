use std::ptr::null;

use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    Graphics::Gdi::{
        DC_BRUSH, GetStockObject, InvalidateRect, SetBkMode, SetDCBrushColor, SetTextColor,
        TRANSPARENT,
    },
    UI::{
        Controls::{
            BST_CHECKED, DRAWITEMSTRUCT, NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR, ODT_COMBOBOX,
            TB_ENDTRACK, TB_THUMBTRACK,
        },
        Input::KeyboardAndMouse::{IsWindowEnabled, VK_ESCAPE},
        WindowsAndMessaging::{
            BM_GETCHECK, BN_CLICKED, BS_OWNERDRAW, BS_TYPEMASK, CB_GETCURSEL, CB_GETDROPPEDSTATE,
            CB_GETITEMDATA, CBN_CLOSEUP, CBN_DROPDOWN, CBN_SELCHANGE, CBN_SELENDOK, DefWindowProcW,
            GW_OWNER, GWL_STYLE, GetDlgCtrlID, GetDlgItem, GetWindow, GetWindowLongPtrW, IsChild,
            MSG, PostMessageW, SendMessageW, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CLOSE,
            WM_COMMAND, WM_CTLCOLORBTN, WM_CTLCOLORLISTBOX, WM_CTLCOLORSTATIC, WM_DRAWITEM,
            WM_HSCROLL, WM_KEYDOWN, WM_NOTIFY, WM_PAINT, WM_PRINTCLIENT,
        },
    },
};

use crate::{
    pet::{InactivityTimeout, PetCommand, ReactionInterval, ReminderSettings, Size, Speech},
    text::Locale,
    windows::plush::Character,
};

use super::{
    ACTIVITIES_BUTTON, APP_SETTINGS_BUTTON, AUTOSTART, CLOSE_BUTTON, DISMISS_UPDATE_BUTTON,
    ICON_BUTTON, INTERVAL_VALUE, OPEN_BUTTON, PRIMARY_UPDATE_BUTTON, RESTART_BUTTON,
    SETTINGS_BUTTON, Slider, TBM_GETPOS, UPDATE_BUTTON, VALUE, VISIBILITY, combo_skin,
    dashboard::{self, EYES_TOGGLE, INACTIVITY_TOGGLE, LANGUAGE, LICENSE, STRETCH_TOGGLE},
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
const OPEN_LICENSE: usize = 12;
const NOTIFICATIONS_DISABLED: usize = 13;
const NOTIFICATIONS_ENABLED: usize = 14;
const INACTIVITY_PAUSE_DISABLED: usize = 15;
const INACTIVITY_PAUSE_ENABLED: usize = 16;
const NEW_YEAR_OFF: usize = 17;
const NEW_YEAR_ON: usize = 18;
const COMMIT_SIZE: usize = 0x100;
const ACTIVITY_MESSAGE: usize = 0x200;
const INTERVAL_MESSAGE: usize = 0x400;
const REMINDER_INTERVAL: usize = 0x800;
const REMINDER_TOGGLE: usize = 0x1000;
const LANGUAGE_CHOICE: usize = 0x2000;
const INACTIVITY_MESSAGE: usize = 0x4000;
const CHARACTER_CHOICE: usize = 0x8000;
const EYE_REMINDER: usize = 0x80;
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
    /// Передаёт новый интервал заданного напоминания.
    SetReminderInterval(Speech, u32),
    /// Включает или отключает выбранное напоминание.
    SetReminderEnabled(Speech, bool),
    /// Меняет время до паузы напоминаний при отсутствии ввода.
    SetInactivityTimeout(InactivityTimeout),
    /// Включает или отключает общую паузу напоминаний при отсутствии ввода.
    SetInactivityPause(bool),
    /// Меняет отправку системных уведомлений о перерывах.
    SetNotifications(bool),
    /// Меняет праздничное оформление и все новогодние действия.
    SetNewYear(bool),
    /// Выбирает оформление питомца в основном окне.
    SetCharacter(Character),
    /// Выбирает язык интерфейса или использование языка Windows.
    SetLanguage(Option<Locale>),
    /// Открывает условия лицензии.
    OpenLicense,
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
    Activity(PetCommand),
    /// Завершает текущий экземпляр и запрашивает следующий запуск.
    Restart,
    /// Завершает приложение.
    Close,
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
            OPEN_LICENSE => Some(Event::OpenLicense),
            NOTIFICATIONS_DISABLED => Some(Event::SetNotifications(false)),
            NOTIFICATIONS_ENABLED => Some(Event::SetNotifications(true)),
            NEW_YEAR_OFF => Some(Event::SetNewYear(false)),
            NEW_YEAR_ON => Some(Event::SetNewYear(true)),
            INACTIVITY_PAUSE_DISABLED => Some(Event::SetInactivityPause(false)),
            INACTIVITY_PAUSE_ENABLED => Some(Event::SetInactivityPause(true)),
            value if value & CHARACTER_CHOICE != 0 => {
                let code = u32::try_from(value ^ CHARACTER_CHOICE).ok()?;
                Character::from_code(code).map(Event::SetCharacter)
            }
            value if value & INACTIVITY_MESSAGE != 0 => {
                let minutes = (value ^ INACTIVITY_MESSAGE) as u32;
                (InactivityTimeout::MIN_MINUTES..=InactivityTimeout::MAX_MINUTES)
                    .contains(&minutes)
                    .then(|| Event::SetInactivityTimeout(InactivityTimeout::from_minutes(minutes)))
            }
            value if value & LANGUAGE_CHOICE != 0 => {
                let code = (value ^ LANGUAGE_CHOICE) as u32;
                if code == 0 {
                    Some(Event::SetLanguage(None))
                } else {
                    Locale::from_code(code).map(|locale| Event::SetLanguage(Some(locale)))
                }
            }
            value if value & REMINDER_TOGGLE != 0 => Some(Event::SetReminderEnabled(
                reminder_from_message(value),
                value & 1 != 0,
            )),
            value if value & REMINDER_INTERVAL != 0 => {
                let minutes = (value & !(REMINDER_INTERVAL | EYE_REMINDER)) as u32;
                (ReminderSettings::MIN_MINUTES..=ReminderSettings::MAX_MINUTES)
                    .contains(&minutes)
                    .then(|| Event::SetReminderInterval(reminder_from_message(value), minutes))
            }
            value if value & INTERVAL_MESSAGE != 0 => {
                let minutes = u32::try_from(value ^ INTERVAL_MESSAGE).ok()?;
                (ReactionInterval::MIN_MINUTES..=ReactionInterval::MAX_MINUTES)
                    .contains(&minutes)
                    .then(|| Event::SetReactionInterval(ReactionInterval::from_minutes(minutes)))
            }
            value if value & ACTIVITY_MESSAGE != 0 => {
                let id = i32::try_from(value ^ ACTIVITY_MESSAGE).ok()?;
                super::contents::activity_command(id).map(Event::Activity)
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
    if inside
        && message.message == WM_KEYDOWN
        && message.wParam == VK_ESCAPE as WPARAM
        && !language_dropdown_open(window)
    {
        return Some(Event::Dismiss);
    }
    None
}

fn slider_for_id(id: i32) -> Option<Slider> {
    [
        Slider::Size,
        Slider::ReactionInterval,
        Slider::Reminder(Speech::Stretch),
        Slider::Reminder(Speech::RestEyes),
        Slider::Inactivity,
    ]
    .into_iter()
    .find(|slider| slider.ids().0 == id)
}

fn reminder_from_message(value: usize) -> Speech {
    if value & EYE_REMINDER == 0 {
        Speech::Stretch
    } else {
        Speech::RestEyes
    }
}

fn language_dropdown_open(window: HWND) -> bool {
    // SAFETY: Список, если есть, принадлежит текущему потоку окна.
    unsafe {
        let combo = GetDlgItem(window, LANGUAGE);
        !combo.is_null() && SendMessageW(combo, CB_GETDROPPEDSTATE, 0, 0) != 0
    }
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
            let Some(slider) = slider_for_id(id) else {
                return 0;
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
                Slider::Reminder(_) | Slider::Inactivity
                    if wparam & 0xFFFF == TB_THUMBTRACK as usize =>
                {
                    return 0;
                }
                Slider::Reminder(Speech::Stretch) => REMINDER_INTERVAL,
                Slider::Reminder(Speech::RestEyes) => REMINDER_INTERVAL | EYE_REMINDER,
                Slider::Inactivity => INACTIVITY_MESSAGE,
                Slider::Size if wparam & 0xFFFF == TB_ENDTRACK as usize => COMMIT_SIZE,
                Slider::Size => 0,
            };
            post(hwnd, value as usize | event);
            0
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as i32;
            let notification = ((wparam >> 16) & 0xFFFF) as u32;
            if id == LANGUAGE {
                if matches!(notification, CBN_DROPDOWN | CBN_CLOSEUP) {
                    // SAFETY: HWND списка передаётся нативным уведомлением CBN_*.
                    unsafe { InvalidateRect(lparam as HWND, null(), 0) };
                }
                if notification == CBN_SELENDOK
                    || (notification == CBN_SELCHANGE && !language_dropdown_open(hwnd))
                {
                    // SAFETY: Список является дочерним контролом окна, данные элемента числовые.
                    unsafe {
                        let combo = GetDlgItem(hwnd, LANGUAGE);
                        let selected = SendMessageW(combo, CB_GETCURSEL, 0, 0);
                        if selected >= 0 {
                            let code = SendMessageW(combo, CB_GETITEMDATA, selected as WPARAM, 0);
                            if code >= 0 {
                                post(hwnd, LANGUAGE_CHOICE | code as usize);
                            }
                        }
                    }
                }
                return 0;
            }
            if notification != BN_CLICKED {
                return 0;
            }
            if let Some(character) = dashboard::character(id) {
                post(hwnd, CHARACTER_CHOICE | character as usize);
                return 0;
            }
            match id {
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
                LICENSE => post(hwnd, OPEN_LICENSE),
                dashboard::NEW_YEAR | dashboard::NOTIFICATIONS | INACTIVITY_TOGGLE => {
                    // SAFETY: Флажок принадлежит текущему окну.
                    let checked = unsafe {
                        SendMessageW(GetDlgItem(hwnd, id), BM_GETCHECK, 0, 0)
                            == BST_CHECKED as isize
                    };
                    let code = match (id, checked) {
                        (dashboard::NEW_YEAR, true) => NEW_YEAR_ON,
                        (dashboard::NEW_YEAR, false) => NEW_YEAR_OFF,
                        (INACTIVITY_TOGGLE, true) => INACTIVITY_PAUSE_ENABLED,
                        (INACTIVITY_TOGGLE, false) => INACTIVITY_PAUSE_DISABLED,
                        (_, true) => NOTIFICATIONS_ENABLED,
                        (_, false) => NOTIFICATIONS_DISABLED,
                    };
                    post(hwnd, code);
                }
                STRETCH_TOGGLE | EYES_TOGGLE => {
                    // SAFETY: Флажок принадлежит текущей панели, BM_GETCHECK возвращает его состояние.
                    let checked = unsafe {
                        SendMessageW(GetDlgItem(hwnd, id), BM_GETCHECK, 0, 0)
                            == BST_CHECKED as isize
                    };
                    let kind = if id == EYES_TOGGLE { EYE_REMINDER } else { 0 };
                    post(hwnd, REMINDER_TOGGLE | kind | usize::from(checked));
                }
                id => {
                    let control = lparam as HWND;
                    // SAFETY: Оконная процедура проверяет код и дочерний HWND на потоке окна.
                    if super::contents::activity_command(id).is_some()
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
        WM_CTLCOLORBTN => {
            // SAFETY: HWND и HDC принадлежат нативной кнопке на срок вызова.
            unsafe {
                let style = GetWindowLongPtrW(lparam as HWND, GWL_STYLE);
                if style & BS_TYPEMASK as isize != BS_OWNERDRAW as isize {
                    return DefWindowProcW(hwnd, message, wparam, lparam);
                }
                SetDCBrushColor(wparam as _, design::SURFACE);
                GetStockObject(DC_BRUSH) as LRESULT
            }
        }
        // SAFETY: Это единственный выпадающий список панели, wparam содержит его HDC.
        WM_CTLCOLORLISTBOX if unsafe { !GetDlgItem(hwnd, LANGUAGE).is_null() } => {
            combo_skin::list_background(wparam as _)
        }
        WM_CTLCOLORSTATIC => {
            // SAFETY: Сообщение несёт HDC и HWND дочернего контрола.
            unsafe {
                let dc = wparam as _;
                let id = GetDlgCtrlID(lparam as HWND);
                if matches!(
                    id,
                    STRETCH_TOGGLE
                        | EYES_TOGGLE
                        | INACTIVITY_TOGGLE
                        | dashboard::NOTIFICATIONS
                        | dashboard::NEW_YEAR
                ) && design::high_contrast_enabled()
                {
                    return DefWindowProcW(hwnd, message, wparam, lparam);
                }
                let color = if matches!(id, VALUE | INTERVAL_VALUE)
                    || id == dashboard::STRETCH_IDS.1
                    || id == dashboard::EYES_IDS.1
                    || id == dashboard::INACTIVITY_IDS.1
                {
                    design::ACCENT
                } else if id == dashboard::DESCRIPTION {
                    design::DESCRIPTION_COLOR
                } else {
                    design::TEXT
                };
                SetTextColor(dc, color);
                SetBkMode(dc, TRANSPARENT as i32);
                let background = if matches!(id, dashboard::TITLE | dashboard::DESCRIPTION) {
                    design::BRAND_SURFACE
                } else {
                    design::SURFACE
                };
                SetDCBrushColor(dc, background);
                GetStockObject(DC_BRUSH) as LRESULT
            }
        }
        WM_DRAWITEM if lparam != 0 => {
            // SAFETY: Win32 передаёт действительный DRAWITEMSTRUCT на время оконного вызова.
            let item = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            if item.CtlType == ODT_COMBOBOX {
                combo_skin::paint_item(item);
            } else if let Some(character) = dashboard::character(item.CtlID as i32) {
                // SAFETY: Кнопка и флажок принадлежат этой панели.
                let festive = unsafe {
                    let toggle = GetDlgItem(hwnd, dashboard::NEW_YEAR);
                    !toggle.is_null()
                        && SendMessageW(toggle, BM_GETCHECK, 0, 0) == BST_CHECKED as isize
                };
                design::paint_character(item, character, festive);
            } else {
                design::paint_button(item, item.CtlID == PRIMARY_UPDATE_BUTTON as u32);
            }
            1
        }
        WM_NOTIFY if lparam != 0 => {
            // SAFETY: WM_NOTIFY даёт NMHDR, а NM_CUSTOMDRAW начинается с заголовка NMHDR.
            let header = unsafe { &*(lparam as *const NMHDR) };
            if header.code == NM_CUSTOMDRAW && slider_for_id(header.idFrom as i32).is_some() {
                return design::paint_slider(unsafe { &*(lparam as *const NMCUSTOMDRAW) });
            }
            0
        }
        // SAFETY: Аргументы переданы Windows для этой оконной процедуры.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}
