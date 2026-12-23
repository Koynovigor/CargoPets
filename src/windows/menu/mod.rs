mod check_skin;
mod combo_skin;
mod contents;
mod controls;
mod dashboard;
mod design;
mod events;
mod placement;
mod scroll_skin;
mod slider;

use std::{
    io,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, WPARAM},
        Graphics::Gdi::{
            DeleteObject, GdiFlush, HFONT, InvalidateRect, RDW_ALLCHILDREN, RDW_INVALIDATE,
            RDW_UPDATENOW, RedrawWindow,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Accessibility::NotifyWinEvent,
            Controls::{BST_CHECKED, TBM_SETPOS},
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                EnableWindow, GetCapture, GetFocus, SetFocus, VK_DOWN, VK_END, VK_F4, VK_HOME,
                VK_LEFT, VK_NEXT, VK_PRIOR, VK_RETURN, VK_RIGHT, VK_SPACE, VK_UP,
            },
            WindowsAndMessaging::{
                BM_SETCHECK, CB_SETCURSEL, CHILDID_SELF, CS_DROPSHADOW, CreateWindowExW,
                DestroyWindow, EVENT_OBJECT_NAMECHANGE, GW_CHILD, GW_HWNDNEXT, GWLP_USERDATA,
                GetDlgCtrlID, GetDlgItem, GetWindow, ICON_SMALL, IDC_ARROW, IsDialogMessageW,
                IsIconic, KillTimer, LWA_ALPHA, LoadCursorW, MSG, OBJID_CLIENT, RegisterClassW,
                SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOZORDER,
                SendMessageW, SetForegroundWindow, SetLayeredWindowAttributes, SetTimer,
                SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, WM_SETICON,
                WM_SETREDRAW, WM_TIMER, WNDCLASSW, WS_CLIPCHILDREN, WS_EX_CONTROLPARENT,
                WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    core::PCWSTR,
    w,
};

use crate::{
    pet::{Frame, InactivityTimeout, Point, Size, Speech},
    text::{Locale, resource, wide},
};

use super::{
    brand::{Icon, IconVariant},
    last_error,
    popup::{Placement, frame_center},
    update::Status as UpdateStatus,
};

pub(super) use contents::Content;
pub(super) use dashboard::Settings;
pub(super) use events::Event;

use contents::{PageSize, PageSizes};
use controls::{
    Layout, Slider, icon_button_text, prepare_controls, update_button_enabled, update_button_text,
};
use placement::{Anchor, MAIN_EXTENDED_STYLE, MAIN_STYLE, main_extent};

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
const UPDATE_BUTTON: i32 = 31;
const DISMISS_UPDATE_BUTTON: i32 = 32;
const PRIMARY_UPDATE_BUTTON: i32 = 33;
const INTERVAL_VALUE: i32 = 34;
const INTERVAL_SLIDER: i32 = 35;
const APP_SETTINGS_BUTTON: i32 = 36;
const TBM_GETPOS: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_USER;
const PAGE_FADE_TIMER: usize = 1;
const PAGE_FADE_DURATION: Duration = Duration::from_millis(120);
const PAGE_FADE_START: u8 = 190;

/// Владеет окном CargoPets, его контролами и шрифтами.
pub(super) struct Panel {
    hwnd: HWND,
    label_font: HFONT,
    button_font: HFONT,
    icon: Option<Icon>,
    anchor: Anchor,
    pages: PageSizes,
    page: PageSize,
    dimensions: [i32; 2],
    placement: Placement,
    fade_start: Option<Instant>,
    dashboard: Option<Box<dashboard::Dashboard>>,
}

impl Panel {
    /// Показывает мини-меню трея в указанной экранной точке.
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
        Self::open_anchored(owner, Anchor::Cursor(cursor), content, variant)
    }

    /// Показывает полные настройки в отдельном окне на мониторе питомца.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не создаёт окно, элементы или шрифты.
    pub(super) fn open_main(
        pet: HWND,
        frame: Frame,
        content: Content,
        variant: IconVariant,
    ) -> io::Result<Self> {
        Self::open_anchored(pet, Anchor::Main(frame_center(frame)), content, variant)
    }

    /// Восстанавливает свёрнутое окно приложения и передаёт ему фокус.
    pub(super) fn activate(&self) {
        // SAFETY: Окно принадлежит текущему потоку и живёт на протяжении вызовов.
        unsafe {
            if IsIconic(self.hwnd) != 0 {
                ShowWindow(self.hwnd, SW_RESTORE);
            }
            SetForegroundWindow(self.hwnd);
        }
    }

    /// Открывает действия рядом с питомцем, оставляя его холст свободным.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если панель не помещается или Win32 не создаёт её ресурсы.
    pub(super) fn open_for_pet(
        owner: HWND,
        frame: Frame,
        variant: IconVariant,
        year: Option<u16>,
    ) -> io::Result<Self> {
        Self::open_anchored(
            owner,
            Anchor::Pet(frame),
            Content::Activities(year),
            variant,
        )
    }

    /// Показывает реплику о новой версии с кнопкой обновления без смены активного окна.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если реплика не помещается или Win32 не создаёт её ресурсы.
    pub(super) fn open_update_notice(
        owner: HWND,
        frame: Frame,
        variant: IconVariant,
    ) -> io::Result<Self> {
        Self::open_anchored(owner, Anchor::Pet(frame), Content::UpdateNotice, variant)
    }

    fn open_anchored(
        owner: HWND,
        anchor: Anchor,
        content: Content,
        variant: IconVariant,
    ) -> io::Result<Self> {
        prepare_controls(&content)?;
        let main = matches!(anchor, Anchor::Main(_));
        let activate = !matches!(content, Content::UpdateNotice);
        let pages = PageSizes::measure(if let Content::Activities(year) = &content {
            *year
        } else {
            None
        })?;
        let page = pages.page(&content);
        // SAFETY: Инициализация и создание окна выполняются на одном GUI-потоке.
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                style: CS_DROPSHADOW,
                lpfnWndProc: Some(events::panel_proc),
                hInstance: instance,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: CLASS,
                ..WNDCLASSW::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(last_error(resource!(OP_PANEL_CLASS)));
            }
            let dimensions = page.dimensions;
            let dpi = GetDpiForWindow(owner).max(96);
            let dpi = if main {
                dpi
            } else {
                anchor.fit_dpi(dpi, pages.max_dimensions(), anchor.work_area())
            };
            let placement = anchor
                .placement(dimensions, dpi)
                .ok_or_else(|| io::Error::other(resource!(ERROR_PANEL_SPACE)))?;
            let [width, height] = placement.extent;
            let origin = placement.origin;
            let (style, extended, owner) = if main {
                (MAIN_STYLE, MAIN_EXTENDED_STYLE, null_mut())
            } else {
                (
                    WS_POPUP | WS_CLIPCHILDREN,
                    WS_EX_CONTROLPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
                    owner,
                )
            };
            let hwnd = CreateWindowExW(
                extended,
                CLASS,
                content.title(),
                style,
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
                return Err(last_error(resource!(OP_PANEL_WINDOW)));
            }
            let user_data = if matches!(anchor, Anchor::Pet(_)) {
                -(dpi as isize)
            } else {
                dpi as isize
            };
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, user_data);

            let mut panel = Self {
                hwnd,
                label_font: design::font(16, dpi, 600),
                button_font: design::font(14, dpi, 500),
                icon: Icon::load(variant, icon_size(main, dpi)).ok(),
                anchor,
                pages,
                page,
                dimensions,
                placement,
                fade_start: None,
                dashboard: None,
            };
            if panel.label_font.is_null() || panel.button_font.is_null() {
                return Err(last_error(resource!(OP_PANEL_FONT)));
            }
            if !main {
                placement.apply_shape(hwnd)?;
                if SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA) == 0 {
                    return Err(last_error(resource!(OP_LAYER_ALPHA)));
                }
            }
            if let Some(icon) = &panel.icon {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    ICON_SMALL as WPARAM,
                    icon.handle() as LPARAM,
                );
            }
            let focus = content.install(&panel.layout(instance, dpi), page, variant)?;
            if main {
                panel.dashboard = Some(dashboard::Dashboard::attach(hwnd, dpi)?);
            }
            if activate {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
                SetFocus(focus);
            } else {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            panel.paint_page()?;
            if !main {
                panel.begin_page_fade()?;
            }
            Ok(panel)
        }
    }

    /// Меняет содержимое открытой панели без смены активного окна.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не позволяет заменить элементы панели.
    pub(super) fn replace(&mut self, content: Content, variant: IconVariant) -> io::Result<()> {
        prepare_controls(&content)?;
        let dpi = design::panel_dpi(self.hwnd);
        let page = self.pages.page(&content);
        let dimensions = page.dimensions;
        let placement = self
            .anchor
            .placement(dimensions, dpi)
            .ok_or_else(|| io::Error::other(resource!(ERROR_PANEL_PAGE_SPACE)))?;
        let hwnd = self.hwnd;
        // SAFETY: Блокируем отрисовку на время замены дочерних окон этого потока.
        unsafe { SendMessageW(hwnd, WM_SETREDRAW, 0, 0) };
        let result = self.replace_controls(content, page, placement, variant);
        // SAFETY: Восстанавливаем отрисовку даже при ошибке замены.
        unsafe { SendMessageW(hwnd, WM_SETREDRAW, 1, 0) };
        let focus = result?;
        self.page = page;
        self.dimensions = dimensions;
        // SAFETY: Новый контрол принадлежит панели на текущем потоке.
        unsafe { SetFocus(focus) };
        self.paint_page()?;
        self.begin_page_fade()
    }

    fn replace_controls(
        &mut self,
        content: Content,
        page: PageSize,
        placement: Placement,
        variant: IconVariant,
    ) -> io::Result<HWND> {
        self.move_window(placement)?;
        // SAFETY: Окно и его дочерние элементы принадлежат текущему потоку.
        unsafe {
            let hwnd = self.hwnd;
            destroy_controls(hwnd, None)?;
            if SetWindowTextW(hwnd, content.title()) == 0 {
                return Err(last_error(resource!(ERROR_PANEL_UPDATE)));
            }
            content.install(
                &self.layout(GetModuleHandleW(null()), design::panel_dpi(hwnd)),
                page,
                variant,
            )
        }
    }

    /// Переводит существующее окно, сохраняя его размеры и возвращая фокус к выбору языка.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку удаления, создания или перерисовки элементов основного окна.
    pub(super) fn relocalize_main(
        &self,
        settings: Settings,
        variant: IconVariant,
    ) -> io::Result<()> {
        let Some(dashboard) = &self.dashboard else {
            return Ok(());
        };
        let hwnd = self.hwnd;
        // SAFETY: Все дочерние контролы принадлежат окну на текущем потоке.
        unsafe { SendMessageW(hwnd, WM_SETREDRAW, 0, 0) };
        let result = destroy_controls(hwnd, Some(dashboard::SCROLLBAR)).and_then(|()| {
            // SAFETY: Нулевой аргумент выбирает текущий модуль.
            let instance = unsafe { GetModuleHandleW(null()) };
            dashboard::install(
                &self.layout(instance, design::panel_dpi(hwnd)),
                settings,
                variant,
            )?;
            dashboard.refresh(hwnd);
            Ok(())
        });
        // SAFETY: Восстанавливаем отрисовку даже при ошибке создания одного из контролов.
        unsafe { SendMessageW(hwnd, WM_SETREDRAW, 1, 0) };
        result?;
        // SAFETY: Список принадлежит окну и создан этим вызовом.
        unsafe { SetFocus(GetDlgItem(hwnd, dashboard::LANGUAGE)) };
        dashboard.reveal_focus(hwnd);
        self.paint_page()
    }

    /// Выделяет сохранённое оформление в сетке миниатюр.
    pub(super) fn set_character(&self, character: crate::windows::plush::Character) {
        dashboard::select_character(self.hwnd, character);
    }

    /// Возвращает сохранённый выбор при сбое записи языка.
    pub(super) fn set_language(&self, language: Option<Locale>) {
        // SAFETY: Элементы списка добавлены в порядке кодов языка начиная с нулевого.
        unsafe {
            SendMessageW(
                GetDlgItem(self.hwnd, dashboard::LANGUAGE),
                CB_SETCURSEL,
                language.map_or(0, Locale::code) as WPARAM,
                0,
            );
        }
    }

    /// Синхронизирует флажок и доступность ползунка напоминания.
    pub(super) fn set_reminder_enabled(&self, kind: Speech, enabled: bool) {
        let toggle = match kind {
            Speech::Stretch => dashboard::STRETCH_TOGGLE,
            Speech::RestEyes => dashboard::EYES_TOGGLE,
        };
        self.set_toggle_and_slider(toggle, Slider::Reminder(kind), enabled);
    }

    fn set_toggle_and_slider(&self, toggle: i32, slider: Slider, enabled: bool) {
        let (slider, _) = slider.ids();
        // SAFETY: Контролы, если они присутствуют, принадлежат окну на текущем потоке.
        unsafe {
            SendMessageW(
                GetDlgItem(self.hwnd, toggle),
                BM_SETCHECK,
                usize::from(enabled) * BST_CHECKED as usize,
                0,
            );
            EnableWindow(GetDlgItem(self.hwnd, slider), i32::from(enabled));
        }
    }

    /// Возвращает ползунок к сохранённому значению при сбое записи.
    pub(super) fn set_reminder_interval(&self, kind: Speech, minutes: u32) {
        self.set_slider(Slider::Reminder(kind), minutes);
    }

    /// Возвращает сохранённое время до паузы при сбое записи.
    pub(super) fn set_inactivity(&self, timeout: InactivityTimeout) {
        self.set_slider(Slider::Inactivity, timeout.minutes());
    }

    /// Синхронизирует флажок паузы и доступность её ползунка.
    pub(super) fn set_inactivity_pause(&self, enabled: bool) {
        self.set_toggle_and_slider(dashboard::INACTIVITY_TOGGLE, Slider::Inactivity, enabled);
    }

    /// Возвращает сохранённое состояние системных уведомлений при сбое записи.
    pub(super) fn set_notifications(&self, enabled: bool) {
        // SAFETY: Флажок, если он присутствует, принадлежит текущему окну.
        unsafe {
            SendMessageW(
                GetDlgItem(self.hwnd, dashboard::NOTIFICATIONS),
                BM_SETCHECK,
                usize::from(enabled) * BST_CHECKED as usize,
                0,
            );
        }
    }

    /// Применяет флажок к миниатюрам после сохранения или отката.
    pub(super) fn set_new_year(&self, enabled: bool) {
        // SAFETY: Обновляем дочерние элементы своего окна в потоке панели.
        unsafe {
            SendMessageW(
                GetDlgItem(self.hwnd, dashboard::NEW_YEAR),
                BM_SETCHECK,
                usize::from(enabled) * BST_CHECKED as usize,
                0,
            );
            InvalidateRect(self.hwnd, null(), 0);
        }
        dashboard::refresh_characters(self.hwnd);
    }

    fn set_slider(&self, slider: Slider, value: u32) {
        // SAFETY: Сообщение передаёт целое значение интервала нативному ползунку.
        unsafe {
            SendMessageW(
                GetDlgItem(self.hwnd, slider.ids().0),
                TBM_SETPOS,
                1,
                value as LPARAM,
            );
        }
        slider.set_value(self.hwnd, value);
    }

    fn paint_page(&self) -> io::Result<()> {
        // SAFETY: Панель и контролы принадлежат текущему потоку. Завершаем их отрисовку до показа кадра.
        unsafe {
            if RedrawWindow(
                self.hwnd,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            ) == 0
                || GdiFlush() == 0
            {
                return Err(io::Error::other(resource!(ERROR_PANEL_UPDATE)));
            }
        }
        Ok(())
    }

    fn begin_page_fade(&mut self) -> io::Result<()> {
        self.end_page_fade();
        let animate = design::animations_enabled();
        // SAFETY: Таймер и прозрачность относятся к живой панели на этом потоке.
        unsafe {
            if animate
                && SetLayeredWindowAttributes(self.hwnd, 0, PAGE_FADE_START, LWA_ALPHA) != 0
                && SetTimer(self.hwnd, PAGE_FADE_TIMER, 15, None) != 0
            {
                self.fade_start = Some(Instant::now());
            } else if SetLayeredWindowAttributes(self.hwnd, 0, u8::MAX, LWA_ALPHA) == 0 {
                return Err(last_error(resource!(OP_LAYER_ALPHA)));
            }
        }
        Ok(())
    }

    /// Обрабатывает кадр короткого перехода между страницами по монотонному времени.
    pub(super) fn advance_transition(&mut self, message: &MSG, now: Instant) -> bool {
        if message.hwnd != self.hwnd
            || message.message != WM_TIMER
            || message.wParam != PAGE_FADE_TIMER
        {
            return false;
        }
        if let Some(start) = self.fade_start {
            let elapsed = now.saturating_duration_since(start);
            if elapsed < PAGE_FADE_DURATION {
                let opacity = page_opacity(elapsed);
                // SAFETY: Панель остаётся живой до обработки текущего сообщения таймера.
                unsafe { SetLayeredWindowAttributes(self.hwnd, 0, opacity, LWA_ALPHA) };
            } else {
                self.end_page_fade();
            }
        }
        true
    }

    fn end_page_fade(&mut self) {
        if self.fade_start.take().is_some() {
            // SAFETY: Дескриптор панели действителен до её DestroyWindow.
            unsafe {
                KillTimer(self.hwnd, PAGE_FADE_TIMER);
                SetLayeredWindowAttributes(self.hwnd, 0, 255, LWA_ALPHA);
            }
        }
    }

    /// Перемещает прикреплённую панель за питомцем, сохраняя активную страницу и фокус.
    /// Во время захвата ползунка размера сохраняет положение панели.
    /// Значение `false` означает, что панель больше не помещается рядом с кадром.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку перемещения или изменения области окна Win32.
    pub(super) fn follow(&mut self, frame: Frame, desktop_changed: bool) -> io::Result<bool> {
        let Anchor::Pet(previous) = self.anchor else {
            return Ok(true);
        };
        // SAFETY: Окно панели и захват принадлежат текущему потоку.
        let sizing = unsafe {
            let capture = GetCapture();
            !capture.is_null() && capture == GetDlgItem(self.hwnd, SLIDER)
        };
        if sizing {
            return Ok(true);
        }
        if !desktop_changed
            && previous.draw_origin() == frame.draw_origin()
            && previous.size == frame.size
        {
            return Ok(true);
        }
        let anchor = Anchor::Pet(frame);
        let Some(placement) = anchor.placement(self.dimensions, design::panel_dpi(self.hwnd))
        else {
            return Ok(false);
        };
        self.move_window(placement)?;
        self.anchor = anchor;
        Ok(true)
    }

    /// Возвращает текущую область панели для размещения реплики рядом с ней.
    pub(super) fn placement(&self) -> Placement {
        self.placement
    }

    fn move_window(&mut self, placement: Placement) -> io::Result<()> {
        if placement == self.placement {
            return Ok(());
        }
        let [width, height] = placement.extent;
        let origin = placement.origin;
        // SAFETY: hwnd принадлежит текущему потоку, флаги сохраняют фокус и порядок окон.
        if unsafe {
            SetWindowPos(
                self.hwnd,
                null_mut(),
                origin.x,
                origin.y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            )
        } == 0
        {
            return Err(last_error(resource!(OP_PANEL_MOVE)));
        }
        if !placement.same_shape(self.placement) {
            placement.apply_shape(self.hwnd)?;
        }
        self.placement = placement;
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
        let icon = Icon::load(variant, icon_size(self.dashboard.is_some(), dpi))?;
        // SAFETY: Кнопка принадлежит панели, строка статическая, новый значок живёт до закрытия панели или замены.
        unsafe {
            let button = GetDlgItem(hwnd, ICON_BUTTON);
            if SetWindowTextW(button, wide(icon_button_text(variant)).as_ptr()) == 0 {
                return Err(last_error(resource!(OP_PANEL_ICON_TEXT)));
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

    /// Синхронизирует подпись и доступность кнопки, если она есть на открытой странице.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не обновляет подпись кнопки.
    pub(super) fn set_update_status(&self, status: UpdateStatus) -> io::Result<()> {
        // SAFETY: Контрол принадлежит панели на текущем потоке, строка живёт до конца вызова.
        unsafe {
            let mut button = GetDlgItem(self.hwnd, UPDATE_BUTTON);
            if button.is_null() {
                button = GetDlgItem(self.hwnd, PRIMARY_UPDATE_BUTTON);
            }
            if button.is_null() {
                return Ok(());
            }
            if SetWindowTextW(button, wide(update_button_text(status)).as_ptr()) == 0 {
                return Err(last_error(resource!(ERROR_PANEL_UPDATE)));
            }
            EnableWindow(button, i32::from(update_button_enabled(status)));
            InvalidateRect(button, null(), 0);
            NotifyWinEvent(
                EVENT_OBJECT_NAMECHANGE,
                button,
                OBJID_CLIENT,
                CHILDID_SELF as i32,
            );
        }
        Ok(())
    }

    /// Синхронизирует ползунок и подпись при изменении размера в другом окне.
    pub(super) fn set_size(&self, size: Size) {
        // SAFETY: Контрол принадлежит этому окну и может отсутствовать на текущей странице.
        unsafe {
            let control = GetDlgItem(self.hwnd, SLIDER);
            if !control.is_null() {
                SendMessageW(control, TBM_SETPOS, 1, size.percent() as LPARAM);
                Slider::Size.set_value(self.hwnd, size.percent());
            }
        }
    }

    /// Обновляет кнопку видимости питомца в полном окне настроек.
    pub(super) fn set_visibility(&self, visible: bool) {
        self.set_button_text(VISIBILITY, contents::visibility_text(visible));
    }

    /// Обновляет подпись автозапуска после сохранения настройки.
    pub(super) fn set_autostart(&self, enabled: bool) {
        self.set_button_text(AUTOSTART, contents::autostart_text(Some(enabled)));
    }

    fn set_button_text(&self, id: i32, text: &str) {
        // SAFETY: Контрол принадлежит окну, буфер строки живёт на протяжении вызова.
        unsafe {
            let button = GetDlgItem(self.hwnd, id);
            if !button.is_null() {
                SetWindowTextW(button, wide(text).as_ptr());
                InvalidateRect(button, null(), 0);
            }
        }
    }

    /// Показывает сообщение о выбранной команде, сохраняя фокус на текущем контроле.
    /// Пустая строка очищает сообщение.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если открыта другая страница или Win32 не обновляет подпись.
    pub(super) fn set_activity_status(&mut self, status: &str) -> io::Result<()> {
        let text = wide(status);
        // SAFETY: Дескриптор действителен, пока панель владеет дочерним контролом.
        let label = unsafe { GetDlgItem(self.hwnd, ACTIVITY_STATUS) };
        if label.is_null() {
            return Err(io::Error::other(resource!(ERROR_ACTIONS_CLOSED)));
        }
        let dpi = design::panel_dpi(self.hwnd);
        let width = design::scale(self.page.status_width(), dpi).max(1);
        let height = if status.is_empty() {
            0
        } else {
            design::Measure::new()?.wrapped_height(self.label_font, status, width)
        };
        let mut dimensions = self.page.dimensions;
        if height > 0 {
            dimensions[1] += (height as u32 * 96).div_ceil(dpi) as i32 + 4;
        }
        let placement = self
            .anchor
            .placement(dimensions, dpi)
            .ok_or_else(|| io::Error::other(resource!(ERROR_PANEL_PAGE_SPACE)))?;
        self.move_window(placement)?;
        self.dimensions = dimensions;
        // SAFETY: Подпись принадлежит панели, строка доступна на протяжении SetWindowTextW.
        unsafe {
            if SetWindowPos(
                label,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
            ) == 0
                || SetWindowTextW(label, text.as_ptr()) == 0
            {
                return Err(last_error(resource!(OP_PANEL_STATUS_TEXT)));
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
            inset: design::panel_inset(self.hwnd, dpi),
            label_font: self.label_font,
            button_font: self.button_font,
        }
    }

    /// Принимает события только из текущего экземпляра панели.
    pub(super) fn event(&self, message: &MSG) -> Option<Event> {
        events::event(self.hwnd, message)
    }

    /// Передаёт клавиатурную навигацию системным контролам открытой панели.
    pub(super) fn handle_navigation(&self, message: &MSG) -> bool {
        let dashboard = self
            .dashboard
            .as_ref()
            .filter(|_| message.message == windows_sys::Win32::UI::WindowsAndMessaging::WM_KEYDOWN);
        // SAFETY: GetFocus считывает фокус текущего потока панели.
        let before = dashboard.map(|_| unsafe { GetFocus() });
        if let (Some(dashboard), Some(focused)) = (dashboard, before)
            && focused == message.hwnd
            && matches!(
                message.wParam as u16,
                VK_LEFT
                    | VK_RIGHT
                    | VK_UP
                    | VK_DOWN
                    | VK_HOME
                    | VK_END
                    | VK_PRIOR
                    | VK_NEXT
                    | VK_SPACE
                    | VK_RETURN
                    | VK_F4
            )
        {
            dashboard.reveal_focus(self.hwnd);
        }
        // SAFETY: Панель и MSG действительны, Win32 использует их только в этом вызове.
        let handled = unsafe { IsDialogMessageW(self.hwnd, message) != 0 };
        if let (true, Some(dashboard), Some(before)) = (handled, dashboard, before)
            // SAFETY: Сравниваем фокус того же GUI-потока после обработки сообщения.
            && unsafe { GetFocus() } != before
        {
            dashboard.reveal_focus(self.hwnd);
        }
        handled
    }
}

fn icon_size(main: bool, dpi: u32) -> i32 {
    if main {
        128
    } else {
        design::scale(design::ICON_SIZE, dpi)
    }
}

fn destroy_controls(window: HWND, keep: Option<i32>) -> io::Result<()> {
    // SAFETY: Все дочерние окна принадлежат текущему потоку.
    unsafe {
        let mut child = GetWindow(window, GW_CHILD);
        while !child.is_null() {
            let next = GetWindow(child, GW_HWNDNEXT);
            if keep != Some(GetDlgCtrlID(child)) && DestroyWindow(child) == 0 {
                return Err(last_error(resource!(OP_PANEL_CHILD_DESTROY)));
            }
            child = next;
        }
    }
    Ok(())
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.end_page_fade();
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

fn page_opacity(elapsed: Duration) -> u8 {
    let progress = elapsed.min(PAGE_FADE_DURATION).as_millis();
    let range = u128::from(u8::MAX - PAGE_FADE_START);
    PAGE_FADE_START + (range * progress / PAGE_FADE_DURATION.as_millis()) as u8
}

#[cfg(test)]
mod tests;
