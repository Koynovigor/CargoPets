mod contents;
mod design;

use std::{
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
        },
        Graphics::Gdi::{
            DC_BRUSH, DeleteObject, GetMonitorInfoW, GetStockObject, HFONT, InvalidateRect, MONITORINFO,
            MONITOR_DEFAULTTONEAREST, MonitorFromPoint, RDW_ALLCHILDREN,
            RDW_INVALIDATE, RedrawWindow, SetBkMode, SetDCBrushColor, SetTextColor, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Accessibility::NotifyWinEvent,
            Controls::{
                DRAWITEMSTRUCT, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx, NMCUSTOMDRAW, NMHDR,
                NM_CUSTOMDRAW, TB_ENDTRACK,
            },
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{IsWindowEnabled, SetFocus, VK_ESCAPE},
            WindowsAndMessaging::{
                BN_CLICKED, BS_OWNERDRAW, CHILDID_SELF, CS_DROPSHADOW, CreateWindowExW,
                DefWindowProcW, DestroyWindow, EVENT_OBJECT_NAMECHANGE,
                GWLP_USERDATA, GW_CHILD, GW_OWNER, GetDlgCtrlID, GetDlgItem, GetWindow, ICON_SMALL, IDC_ARROW, IsChild,
                IsDialogMessageW, LoadCursorW, MSG, OBJID_CLIENT, PostMessageW, RegisterClassW,
                SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow, SetWindowLongPtrW,
                SetWindowPos, SetWindowTextW, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CLOSE,
                WM_COMMAND, WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_HSCROLL, WM_KEYDOWN, WM_NOTIFY,
                WM_PAINT, WM_PRINTCLIENT, WM_SETFONT, WM_SETICON, WNDCLASSW, WS_CHILD,
                WS_CLIPCHILDREN, WS_EX_CONTROLPARENT, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
                WS_VISIBLE,
            },
        },
    },
    core::PCWSTR,
    w,
};

use crate::pet::{Point, Size};

use super::{
    brand::{Icon, IconVariant},
    last_error,
};

pub(super) use contents::Content;

const CLASS: PCWSTR = w!("CargoPets.Settings");
const VALUE: i32 = 10;
const SLIDER: i32 = 11;
const AUTOSTART: i32 = 12;
const VISIBILITY: i32 = 13;
const OPEN_BUTTON: i32 = 14;
const SETTINGS_BUTTON: i32 = 15;
const RESTART_BUTTON: i32 = 16;
const CLOSE_BUTTON: i32 = 17;
const ICON_BUTTON: i32 = 18;
const ACTIVITIES_BUTTON: i32 = 19;
const ACTIVITY_STATUS: i32 = 30;
const DISMISS: usize = 1;
const TOGGLE: usize = 2;
const TOGGLE_VISIBILITY: usize = 3;
const REVEAL: usize = 4;
const OPEN_SETTINGS: usize = 5;
const RESTART: usize = 6;
const CLOSE: usize = 7;
const TOGGLE_ICON: usize = 8;
const OPEN_ACTIVITIES: usize = 9;
const COMMIT_SIZE: usize = 0x100;
const ACTIVITY_MESSAGE: usize = 0x200;
const MESSAGE: u32 = WM_APP + 1;
const TBM_GETPOS: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_USER;

/// Действие пользователя в панели, передаваемое владельцу.
pub(super) enum Event {
    /// Предпросмотр нового размера без записи в реестр.
    Resize(Size),
    /// Завершение изменения с выбранным размером.
    CommitSize(Size),
    /// Закрытие панели с сохранением последнего выбранного размера.
    Dismiss,
    /// Переключение автозапуска текущего пользователя.
    ToggleAutostart,
    /// Переключает цвет значка приложения.
    ToggleIcon,
    /// Показывает или скрывает питомца в рабочей области.
    ToggleVisibility,
    /// Показывает питомца из мини-меню трея.
    Reveal,
    /// Показывает настройки в открытой панели действий или мини-меню.
    OpenSettings,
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
pub(super) enum ActivityCommand {
    /// Кормит питомца листом.
    Feed = 20,
    /// Даёт питомцу воду.
    Drink,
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
            Self::Drink,
            Self::Sleep,
            Self::WindowJump,
            Self::PaperPlane,
            Self::HiddenLeaf,
        ]
        .into_iter()
        .find(|&command| command as i32 == id)
    }
}

/// Владеет открытой панелью и её шрифтами до возвращения на рабочий стол.
pub(super) struct Panel {
    hwnd: HWND,
    label_font: HFONT,
    button_font: HFONT,
    icon: Option<Icon>,
    anchor: Point,
}

impl Panel {
    /// Показывает настройки, действия питомца или мини-меню трея в указанной экранной точке.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не создаёт окно, элементы или шрифты.
    pub(super) fn open(
        owner: HWND,
        cursor: Point,
        content: Content,
        variant: IconVariant,
    ) -> io::Result<Self> {
        prepare_controls(&content)?;
        // SAFETY: Инициализация и создание окна выполняются на одном GUI-потоке.
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                style: CS_DROPSHADOW,
                lpfnWndProc: Some(panel_proc),
                hInstance: instance,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: CLASS,
                ..WNDCLASSW::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(last_error("RegisterClassW (settings)"));
            }
            let work_area = work_area(cursor);
            let dpi = fit_dpi(GetDpiForWindow(owner).max(96), work_area);
            let [width, height] = content
                .dimensions()
                .map(|pixels| design::scale(pixels, dpi));
            let origin = position(cursor, width, height, work_area);
            let hwnd = CreateWindowExW(
                WS_EX_CONTROLPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                CLASS,
                content.title(),
                WS_POPUP | WS_CLIPCHILDREN,
                origin.x,
                origin.y,
                width,
                height,
                owner,
                null_mut(),
                instance,
                null(),
            );
            if hwnd.is_null() {
                return Err(last_error("CreateWindowExW (settings)"));
            }
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, dpi as isize);

            let panel = Self {
                hwnd,
                label_font: design::font(16, dpi, 600),
                button_font: design::font(14, dpi, 500),
                icon: Icon::load(variant, design::scale(design::ICON_SIZE, dpi)).ok(),
                anchor: cursor,
            };
            if panel.label_font.is_null() || panel.button_font.is_null() {
                return Err(last_error("CreateFontW (settings)"));
            }
            if let Some(icon) = &panel.icon {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    ICON_SMALL as WPARAM,
                    icon.handle() as LPARAM,
                );
            }
            let focus = content.install(&panel.layout(instance, dpi), variant)?;
            design::show(hwnd);
            SetForegroundWindow(hwnd);
            SetFocus(focus);
            Ok(panel)
        }
    }

    /// Меняет содержимое открытой панели без смены активного окна.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не позволяет заменить элементы панели.
    pub(super) fn replace(&self, content: Content, variant: IconVariant) -> io::Result<()> {
        prepare_controls(&content)?;
        // SAFETY: Окно и его дочерние элементы принадлежат текущему потоку.
        unsafe {
            let hwnd = self.hwnd;
            let dpi = design::panel_dpi(hwnd);
            let [width, height] = content
                .dimensions()
                .map(|pixels| design::scale(pixels, dpi));
            let origin = position(self.anchor, width, height, work_area(self.anchor));
            loop {
                let child = GetWindow(hwnd, GW_CHILD);
                if child.is_null() {
                    break;
                }
                if DestroyWindow(child) == 0 {
                    return Err(last_error("DestroyWindow (settings control)"));
                }
            }
            if SetWindowTextW(hwnd, content.title()) == 0
                || SetWindowPos(
                    hwnd,
                    null_mut(),
                    origin.x,
                    origin.y,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                ) == 0
            {
                return Err(last_error("Обновление панели CargoPets"));
            }
            let focus = content.install(&self.layout(GetModuleHandleW(null()), dpi), variant)?;
            SetFocus(focus);
            RedrawWindow(hwnd, null(), null_mut(), RDW_INVALIDATE | RDW_ALLCHILDREN);
        }
        Ok(())
    }

    /// Обновляет кнопку цвета и значок открытой панели настроек, сохраняя фокус.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не позволяет загрузить значок или обновить кнопку.
    pub(super) fn set_icon(&mut self, variant: IconVariant) -> io::Result<()> {
        let hwnd = self.hwnd;
        let dpi = design::panel_dpi(hwnd);
        let icon = Icon::load(variant, design::scale(design::ICON_SIZE, dpi))?;
        // SAFETY: Кнопка принадлежит панели, строка статическая, новый значок живёт до закрытия панели или замены.
        unsafe {
            let button = GetDlgItem(hwnd, ICON_BUTTON);
            if SetWindowTextW(button, icon_button_text(variant)) == 0 {
                return Err(last_error("SetWindowTextW (значок CargoPets)"));
            }
            SendMessageW(
                hwnd,
                WM_SETICON,
                ICON_SMALL as WPARAM,
                icon.handle() as LPARAM,
            );
            InvalidateRect(hwnd, null(), 0);
            InvalidateRect(button, null(), 0);
        }
        self.icon = Some(icon);
        Ok(())
    }

    /// Показывает сообщение о выбранной команде, сохраняя фокус на текущем контроле.
    /// Пустая строка очищает сообщение.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если открыта другая страница или Win32 не обновляет подпись.
    pub(super) fn set_activity_status(&mut self, status: &str) -> io::Result<()> {
        let text: Vec<u16> = status.encode_utf16().chain([0]).collect();
        // SAFETY: Подпись принадлежит панели, строка доступна на протяжении SetWindowTextW.
        unsafe {
            let label = GetDlgItem(self.hwnd, ACTIVITY_STATUS);
            if label.is_null() {
                return Err(io::Error::other("Страница действий питомца не открыта"));
            }
            if SetWindowTextW(label, text.as_ptr()) == 0 {
                return Err(last_error("SetWindowTextW (действие CargoPets)"));
            }
            NotifyWinEvent(
                EVENT_OBJECT_NAMECHANGE,
                label,
                OBJID_CLIENT,
                CHILDID_SELF as i32,
            );
        }
        Ok(())
    }

    fn layout(&self, instance: windows_sys::Win32::Foundation::HINSTANCE, dpi: u32) -> Layout {
        Layout {
            parent: self.hwnd,
            instance,
            dpi,
            label_font: self.label_font,
            button_font: self.button_font,
        }
    }

    /// Принимает события только из текущего экземпляра панели.
    pub(super) fn event(&self, message: &MSG) -> Option<Event> {
        if message.message == MESSAGE && message.lParam == self.hwnd as LPARAM {
            return match message.wParam {
                DISMISS => Some(Event::Dismiss),
                TOGGLE => Some(Event::ToggleAutostart),
                TOGGLE_ICON => Some(Event::ToggleIcon),
                TOGGLE_VISIBILITY => Some(Event::ToggleVisibility),
                REVEAL => Some(Event::Reveal),
                OPEN_SETTINGS => Some(Event::OpenSettings),
                OPEN_ACTIVITIES => Some(Event::OpenActivities),
                RESTART => Some(Event::Restart),
                CLOSE => Some(Event::Close),
                value if value & ACTIVITY_MESSAGE != 0 => {
                    let id = i32::try_from(value ^ ACTIVITY_MESSAGE).ok()?;
                    ActivityCommand::from_control(id).map(Event::Activity)
                }
                value => {
                    let percent = value & !COMMIT_SIZE;
                    if !(Size::MIN_PERCENT as usize..=Size::MAX_PERCENT as usize).contains(&percent)
                    {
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
        let inside = message.hwnd == self.hwnd || unsafe { IsChild(self.hwnd, message.hwnd) } != 0;
        if inside && message.message == WM_KEYDOWN && message.wParam == VK_ESCAPE as WPARAM {
            return Some(Event::Dismiss);
        }
        None
    }

    /// Передаёт клавиатурную навигацию системным контролам открытой панели.
    pub(super) fn handle_navigation(&self, message: &MSG) -> bool {
        // SAFETY: Панель и MSG действительны, Win32 использует их только в этом вызове.
        unsafe { IsDialogMessageW(self.hwnd, message) != 0 }
    }
}

impl Drop for Panel {
    fn drop(&mut self) {
        // SAFETY: Сначала закрываем окно и дочерние контролы, затем освобождаем принадлежащие панели шрифты.
        unsafe {
            DestroyWindow(self.hwnd);
            if !self.label_font.is_null() {
                DeleteObject(self.label_font);
            }
            if !self.button_font.is_null() {
                DeleteObject(self.button_font);
            }
        }
    }
}

fn prepare_controls(content: &Content) -> io::Result<()> {
    if matches!(content, Content::Settings { .. }) {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        // SAFETY: Структура конфигурации действительна до конца вызова на GUI-потоке.
        if unsafe { InitCommonControlsEx(&controls) } == 0 {
            return Err(last_error("InitCommonControlsEx"));
        }
    }
    Ok(())
}

struct Layout {
    parent: HWND,
    instance: windows_sys::Win32::Foundation::HINSTANCE,
    dpi: u32,
    label_font: HFONT,
    button_font: HFONT,
}

impl Layout {
    fn child(
        &self,
        class: PCWSTR,
        text: PCWSTR,
        id: i32,
        style: u32,
        bounds: [i32; 4],
    ) -> io::Result<HWND> {
        let [x, y, width, height] = bounds.map(|value| design::scale(value, self.dpi));
        // SAFETY: Родитель жив, строки статические, для дочернего окна hMenu содержит числовой ID.
        let window = unsafe {
            CreateWindowExW(
                0,
                class,
                text,
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                width,
                height,
                self.parent,
                id as usize as _,
                self.instance,
                null(),
            )
        };
        if window.is_null() {
            return Err(last_error("CreateWindowExW (settings control)"));
        }
        Ok(window)
    }

    fn label(&self, text: PCWSTR, id: i32, style: u32, bounds: [i32; 4]) -> io::Result<HWND> {
        let label = self.child(w!("STATIC"), text, id, style, bounds)?;
        // SAFETY: Шрифт и дочерний HWND принадлежат открываемой панели.
        unsafe { SendMessageW(label, WM_SETFONT, self.label_font as WPARAM, 0) };
        Ok(label)
    }

    fn button(&self, text: PCWSTR, id: i32, style: u32, bounds: [i32; 4]) -> io::Result<HWND> {
        let button = self.child(
            w!("BUTTON"),
            text,
            id,
            windows_sys::Win32::UI::WindowsAndMessaging::WS_TABSTOP | BS_OWNERDRAW as u32 | style,
            bounds,
        )?;
        // SAFETY: Шрифт и дочерний HWND принадлежат открываемой панели.
        unsafe { SendMessageW(button, WM_SETFONT, self.button_font as WPARAM, 0) };
        Ok(button)
    }
}

fn work_area(cursor: Point) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: Монитор выбирается по переданному POINT, info доступен для записи.
    let exists = unsafe {
        let monitor = MonitorFromPoint(
            POINT {
                x: cursor.x,
                y: cursor.y,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        GetMonitorInfoW(monitor, &mut info) != 0
    };
    exists.then_some(info.rcWork)
}

fn fit_dpi(dpi: u32, area: Option<RECT>) -> u32 {
    let Some(area) = area else {
        return dpi;
    };
    let [width, height] = Content::MAX_DIMENSIONS;
    let fit = |available: i32, extent: i64| (i64::from(available) * 96 / extent).max(1) as u32;
    dpi.min(fit(area.right - area.left, i64::from(width)))
        .min(fit(area.bottom - area.top, i64::from(height)))
}

fn position(cursor: Point, width: i32, height: i32, area: Option<RECT>) -> Point {
    let Some(area) = area else {
        return cursor;
    };
    Point::new(
        (cursor.x + 8).min(area.right - width).max(area.left),
        (cursor.y + 8).min(area.bottom - height).max(area.top),
    )
}

fn set_value(window: HWND, percent: u32) {
    let text: Vec<u16> = format!("{percent}%").encode_utf16().chain([0]).collect();
    // SAFETY: GetDlgItem получает живого родителя, строка действует до конца SetWindowTextW.
    unsafe { SetWindowTextW(GetDlgItem(window, VALUE), text.as_ptr()) };
}

fn icon_button_text(variant: IconVariant) -> PCWSTR {
    match variant {
        IconVariant::Amber => w!("Значок · янтарный"),
        IconVariant::Purple => w!("Значок · фиолетовый"),
    }
}

fn post(window: HWND, event: usize) {
    // SAFETY: Сообщение передаёт два числа, включая дескриптор уже созданной панели.
    unsafe {
        PostMessageW(
            GetWindow(window, GW_OWNER),
            MESSAGE,
            event,
            window as LPARAM,
        )
    };
}

unsafe extern "system" fn panel_proc(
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
            post(hwnd, DISMISS);
            0
        }
        WM_HSCROLL => {
            // SAFETY: WM_HSCROLL дочернего trackbar несёт его HWND в lparam.
            let percent = unsafe {
                let slider = GetDlgItem(hwnd, SLIDER);
                if slider.is_null() || lparam as HWND != slider {
                    return 0;
                }
                // Нативный контрол может пометить только прежнюю и новую позицию бегунка.
                // Собственная шкала перекрашивается целиком.
                InvalidateRect(slider, null(), 0);
                SendMessageW(slider, TBM_GETPOS, 0, 0) as u32
            };
            set_value(hwnd, percent);
            let commit = if wparam & 0xFFFF == TB_ENDTRACK as usize {
                COMMIT_SIZE
            } else {
                0
            };
            post(hwnd, percent as usize | commit);
            0
        }
        WM_COMMAND if (wparam >> 16) & 0xFFFF == BN_CLICKED as WPARAM => {
            match (wparam & 0xFFFF) as i32 {
                AUTOSTART => post(hwnd, TOGGLE),
                ICON_BUTTON => post(hwnd, TOGGLE_ICON),
                VISIBILITY => post(hwnd, TOGGLE_VISIBILITY),
                OPEN_BUTTON => post(hwnd, REVEAL),
                SETTINGS_BUTTON => post(hwnd, OPEN_SETTINGS),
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
                let color = if GetDlgCtrlID(lparam as HWND) == VALUE {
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
            design::paint_button(unsafe { &*(lparam as *const DRAWITEMSTRUCT) });
            1
        }
        WM_NOTIFY if lparam != 0 => {
            // SAFETY: WM_NOTIFY даёт NMHDR, а NM_CUSTOMDRAW начинается с заголовка NMHDR.
            let header = unsafe { &*(lparam as *const NMHDR) };
            if header.idFrom == SLIDER as usize && header.code == NM_CUSTOMDRAW {
                return design::paint_slider(unsafe { &*(lparam as *const NMCUSTOMDRAW) });
            }
            0
        }
        // SAFETY: Аргументы переданы Windows для этой оконной процедуры.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{GetActiveWindow, GetFocus, VK_SPACE, VK_TAB},
        WindowsAndMessaging::{
            BM_CLICK, FindWindowExW, GetWindowRect, GetWindowTextW, PM_REMOVE, PeekMessageW,
            WM_GETICON, WM_KEYUP,
        },
    };

    fn test_owner() -> super::super::Window {
        // SAFETY: Тестовый владелец создаётся на текущем потоке и освобождается после панели.
        let owner = super::super::Window(unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                w!(""),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        });
        assert!(!owner.0.is_null());
        owner
    }

    fn test_settings() -> Content {
        Content::Settings {
            size: Size::NORMAL,
            autostart: Some(false),
            visible: true,
        }
    }

    #[test]
    fn settings_exposes_activities_to_mouse_and_keyboard() {
        let owner = test_owner();
        let panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            test_settings(),
            IconVariant::Amber,
        )
        .unwrap();

        // SAFETY: Все окна и сообщения принадлежат текущему потоку.
        unsafe {
            let activities = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), w!("Действия"));
            assert!(
                !activities.is_null(),
                "settings must expose the activities button"
            );
            for _ in 0..5 {
                if GetFocus() == activities {
                    break;
                }
                assert!(panel.handle_navigation(&MSG {
                    hwnd: GetFocus(),
                    message: WM_KEYDOWN,
                    wParam: VK_TAB as WPARAM,
                    ..MSG::default()
                }));
            }
            assert_eq!(GetFocus(), activities);
            SendMessageW(activities, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
            SendMessageW(activities, WM_KEYUP, VK_SPACE as WPARAM, 0);
            let mut queued = MSG::default();
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(panel.event(&queued), Some(Event::OpenActivities)));

            SendMessageW(activities, BM_CLICK, 0, 0);
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(panel.event(&queued), Some(Event::OpenActivities)));
        }
    }

    #[test]
    fn activities_controls_route_each_command_and_return_to_settings() {
        let owner = test_owner();
        let panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            test_settings(),
            IconVariant::Amber,
        )
        .unwrap();
        panel
            .replace(Content::Activities, IconVariant::Amber)
            .unwrap();
        // SAFETY: Элементы, очередь и активное окно принадлежат текущему потоку.
        unsafe {
            assert_eq!(GetActiveWindow(), panel.hwnd);
            let feed = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), w!("Покормить"));
            assert!(!feed.is_null());
            assert_eq!(GetFocus(), feed);
            assert!(panel.handle_navigation(&MSG {
                hwnd: feed,
                message: WM_KEYDOWN,
                wParam: VK_TAB as WPARAM,
                ..MSG::default()
            }));
            let drink = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), w!("Дать воды"));
            assert_eq!(GetFocus(), drink);
            SendMessageW(drink, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
            SendMessageW(drink, WM_KEYUP, VK_SPACE as WPARAM, 0);
            let mut queued = MSG::default();
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(
                panel.event(&queued),
                Some(Event::Activity(ActivityCommand::Drink))
            ));

            for (title, expected) in [
                (w!("Покормить"), ActivityCommand::Feed),
                (w!("Дать воды"), ActivityCommand::Drink),
                (w!("Уложить спать"), ActivityCommand::Sleep),
                (w!("Прыжок между окнами"), ActivityCommand::WindowJump),
                (w!("Самолётик"), ActivityCommand::PaperPlane),
                (w!("Спрятанный лист"), ActivityCommand::HiddenLeaf),
            ] {
                let button = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), title);
                assert!(!button.is_null());
                SendMessageW(button, BM_CLICK, 0, 0);
                assert_ne!(
                    PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                    0
                );
                assert!(
                    matches!(panel.event(&queued), Some(Event::Activity(command)) if command == expected)
                );
            }

            let back = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), w!("Настройки"));
            assert!(!back.is_null());
            SendMessageW(back, BM_CLICK, 0, 0);
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(panel.event(&queued), Some(Event::OpenSettings)));

            let escape = MSG {
                hwnd: GetFocus(),
                message: WM_KEYDOWN,
                wParam: VK_ESCAPE as WPARAM,
                ..MSG::default()
            };
            assert!(matches!(panel.event(&escape), Some(Event::Dismiss)));
            panel.replace(test_settings(), IconVariant::Amber).unwrap();
            assert_eq!(GetFocus(), GetDlgItem(panel.hwnd, SLIDER));
        }
    }

    #[test]
    fn replacing_tray_with_activities_fits_the_work_area() {
        let owner = test_owner();
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..MONITORINFO::default()
        };
        // SAFETY: Буфер мониторных данных доступен для записи.
        unsafe {
            let primary = MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTONEAREST);
            assert_ne!(GetMonitorInfoW(primary, &mut monitor), 0);
        }
        let area = monitor.rcWork;
        let panel = Panel::open(
            owner.0,
            Point::new(area.right - 1, area.bottom - 1),
            Content::Tray { visible: true },
            IconVariant::Amber,
        )
        .unwrap();
        panel
            .replace(Content::Activities, IconVariant::Amber)
            .unwrap();
        // SAFETY: Все окна и очередь принадлежат текущему потоку, RECT доступен для записи.
        unsafe {
            let mut bounds = RECT::default();
            assert_ne!(GetWindowRect(panel.hwnd, &mut bounds), 0);
            assert!(bounds.left >= area.left && bounds.top >= area.top);
            assert!(bounds.right <= area.right && bounds.bottom <= area.bottom);
        }
    }

    #[test]
    fn activity_status_updates_the_visible_panel_without_moving_focus() {
        let owner = test_owner();
        let mut panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            Content::Activities,
            IconVariant::Amber,
        )
        .unwrap();
        // SAFETY: Фокус и текст дочернего элемента читаются на текущем потоке.
        unsafe {
            let focus = GetFocus();
            panel.set_activity_status("Нет доступного окна").unwrap();
            assert_eq!(GetFocus(), focus);
            let status = FindWindowExW(
                panel.hwnd,
                null_mut(),
                w!("STATIC"),
                w!("Нет доступного окна"),
            );
            assert!(!status.is_null());
            panel.set_activity_status("").unwrap();
            let mut text = [0; 32];
            assert_eq!(
                GetWindowTextW(status, text.as_mut_ptr(), text.len() as i32),
                0
            );
        }
    }

    #[test]
    fn icon_button_accepts_click_and_keyboard_without_losing_focus_on_update() {
        let owner = test_owner();
        let mut panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            test_settings(),
            IconVariant::Amber,
        )
        .unwrap();

        // SAFETY: Все окна и сообщения принадлежат текущему потоку.
        unsafe {
            let slider = GetDlgItem(panel.hwnd, SLIDER);
            let button = GetDlgItem(panel.hwnd, ICON_BUTTON);
            assert!(!button.is_null());
            assert_eq!(GetFocus(), slider);
            assert!(panel.handle_navigation(&MSG {
                hwnd: slider,
                message: WM_KEYDOWN,
                wParam: VK_TAB as WPARAM,
                ..MSG::default()
            }));
            assert_eq!(GetFocus(), button);

            SendMessageW(button, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
            SendMessageW(button, WM_KEYUP, VK_SPACE as WPARAM, 0);
            let mut queued = MSG::default();
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(panel.event(&queued), Some(Event::ToggleIcon)));

            let previous = SendMessageW(panel.hwnd, WM_GETICON, ICON_SMALL as WPARAM, 0);
            panel.set_icon(IconVariant::Purple).unwrap();
            assert_eq!(GetFocus(), button);
            let current = SendMessageW(panel.hwnd, WM_GETICON, ICON_SMALL as WPARAM, 0);
            assert_ne!(current, 0);
            assert_ne!(current, previous);
            let mut label = [0; 32];
            let length = GetWindowTextW(button, label.as_mut_ptr(), label.len() as i32);
            assert_eq!(
                String::from_utf16_lossy(&label[..length as usize]),
                "Значок · фиолетовый"
            );

            SendMessageW(button, BM_CLICK, 0, 0);
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(panel.event(&queued), Some(Event::ToggleIcon)));
        }
    }
}
