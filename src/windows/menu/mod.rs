mod contents;
mod design;
mod slider;

use std::{
    io,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM,
        },
        Graphics::Gdi::{
            DC_BRUSH, DeleteObject, GdiFlush, GetStockObject, HFONT, InvalidateRect,
            RDW_ALLCHILDREN, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow, SetBkMode,
            SetDCBrushColor, SetTextColor, TRANSPARENT,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Accessibility::NotifyWinEvent,
            Controls::{
                DRAWITEMSTRUCT, ICC_BAR_CLASSES, INITCOMMONCONTROLSEX, InitCommonControlsEx,
                NM_CUSTOMDRAW, NMCUSTOMDRAW, NMHDR, TB_ENDTRACK,
            },
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{
                EnableWindow, GetCapture, IsWindowEnabled, SetFocus, VK_ESCAPE,
            },
            WindowsAndMessaging::{
                BN_CLICKED, BS_OWNERDRAW, CHILDID_SELF, CS_DROPSHADOW, CreateWindowExW,
                DefWindowProcW, DestroyWindow, EVENT_OBJECT_NAMECHANGE, GW_CHILD, GW_OWNER,
                GWLP_USERDATA, GetDlgCtrlID, GetDlgItem, GetWindow, ICON_SMALL, IDC_ARROW, IsChild,
                IsDialogMessageW, KillTimer, LWA_ALPHA, LoadCursorW, MSG, OBJID_CLIENT,
                PostMessageW, RegisterClassW, SW_SHOW, SW_SHOWNOACTIVATE, SWP_NOACTIVATE,
                SWP_NOMOVE, SWP_NOZORDER, SendMessageW, SetForegroundWindow,
                SetLayeredWindowAttributes, SetTimer, SetWindowLongPtrW, SetWindowPos,
                SetWindowTextW, ShowWindow, WA_INACTIVE, WM_ACTIVATE, WM_APP, WM_CLOSE, WM_COMMAND,
                WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_HSCROLL, WM_KEYDOWN, WM_NOTIFY, WM_PAINT,
                WM_PRINTCLIENT, WM_SETFONT, WM_SETICON, WM_SETREDRAW, WM_TIMER, WNDCLASSW,
                WS_CHILD, WS_CLIPCHILDREN, WS_EX_CONTROLPARENT, WS_EX_LAYERED, WS_EX_TOOLWINDOW,
                WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
            },
        },
    },
    core::PCWSTR,
    w,
};

use crate::{
    pet::{Frame, Point, ReactionInterval, Size},
    text::{resource, wide},
};

use super::{
    brand::{Icon, IconVariant},
    last_error,
    popup::{Placement, Preference, TAIL, frame_bounds, frame_center, work_area},
    update::Status as UpdateStatus,
};

pub(super) use contents::Content;
use contents::{PageSize, PageSizes};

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
const COMMIT_SIZE: usize = 0x100;
const ACTIVITY_MESSAGE: usize = 0x200;
const INTERVAL_MESSAGE: usize = 0x400;
const MESSAGE: u32 = WM_APP + 1;
const TBM_GETPOS: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_USER;
const PAGE_FADE_TIMER: usize = 1;
const PAGE_FADE_DURATION: Duration = Duration::from_millis(120);
const PAGE_FADE_START: u8 = 190;

#[derive(Clone, Copy)]
enum Slider {
    Size,
    ReactionInterval,
}

impl Slider {
    fn ids(self) -> (i32, i32) {
        match self {
            Self::Size => (SLIDER, VALUE),
            Self::ReactionInterval => (INTERVAL_SLIDER, INTERVAL_VALUE),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Size => resource!(PET_SIZE),
            Self::ReactionInterval => resource!(REACTION_INTERVAL),
        }
    }

    fn range(self) -> [u32; 2] {
        match self {
            Self::Size => [Size::MIN_PERCENT, Size::MAX_PERCENT],
            Self::ReactionInterval => {
                [ReactionInterval::MIN_MINUTES, ReactionInterval::MAX_MINUTES]
            }
        }
    }

    fn value_text(self, value: u32) -> String {
        match self {
            Self::Size => format!(resource!(SIZE_VALUE), percent = value),
            Self::ReactionInterval => format!(resource!(REACTION_INTERVAL_VALUE), minutes = value),
        }
    }

    fn set_value(self, window: HWND, value: u32) {
        let (_, value_id) = self.ids();
        let text = wide(&self.value_text(value));
        // SAFETY: GetDlgItem получает живого родителя, строка действует до конца SetWindowTextW.
        unsafe { SetWindowTextW(GetDlgItem(window, value_id), text.as_ptr()) };
    }
}

/// Действие пользователя в панели, передаваемое владельцу.
pub(super) enum Event {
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

#[derive(Clone, Copy)]
enum Anchor {
    Cursor(Point),
    Pet(Frame),
}

impl Anchor {
    fn work_area(self) -> Option<RECT> {
        work_area(match self {
            Self::Cursor(point) => point,
            Self::Pet(frame) => frame_center(frame),
        })
    }

    fn placement(self, dimensions: [i32; 2], dpi: u32) -> Option<Placement> {
        let extent = dimensions.map(|pixels| design::scale(pixels, dpi));
        let [width, height] = extent;
        let area = self.work_area();
        match self {
            Self::Cursor(point) => Some(Placement::plain(
                position(point, width, height, area),
                extent,
            )),
            Self::Pet(frame) => {
                let inset = design::scale(TAIL, dpi).max(1);
                Placement::adjacent(
                    frame_bounds(frame),
                    area?,
                    extent.map(|value| value + 2 * inset),
                    inset,
                    Preference::Beside,
                    None,
                )
            }
        }
    }

    fn fit_dpi(self, dpi: u32, [width, height]: [i32; 2], area: Option<RECT>) -> u32 {
        let Some(work) = area else {
            return dpi;
        };
        let fit = |available: i32, extent: i32| {
            (i64::from(available.max(0)) * 96 / i64::from(extent)) as u32
        };
        let work_width = work.right - work.left;
        let work_height = work.bottom - work.top;
        match self {
            Self::Cursor(_) => dpi
                .min(fit(work_width, width))
                .min(fit(work_height, height))
                .max(1),
            Self::Pet(frame) => {
                // Запас покрывает независимое округление размеров панели и полей.
                let width = width + 2 * TAIL + 2;
                let height = height + 2 * TAIL + 2;
                // Оставляем место даже при переходе ползунка от текущего размера к максимальному.
                let largest = Size::from_percent(Size::MAX_PERCENT);
                let mut side_width = (work_width - largest.width()) / 2;
                let mut side_height = (work_height - largest.height()) / 2;
                if side_width <= 0 && side_height <= 0 {
                    let body = frame_bounds(frame);
                    side_width = (body.left - work.left)
                        .max(work.right - body.right)
                        .min(work_width);
                    side_height = (body.top - work.top)
                        .max(work.bottom - body.bottom)
                        .min(work_height);
                }
                let beside = fit(side_width, width).min(fit(work_height, height));
                let vertical = fit(work_width, width).min(fit(side_height, height));
                dpi.min(beside.max(vertical)).max(1)
            }
        }
    }
}

/// Владеет открытой панелью и её шрифтами до возвращения на рабочий стол.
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
        Self::open_anchored(owner, Anchor::Cursor(cursor), content, variant)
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
    ) -> io::Result<Self> {
        Self::open_anchored(owner, Anchor::Pet(frame), Content::Activities, variant)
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
        let activate = !matches!(content, Content::UpdateNotice);
        let pages = PageSizes::measure()?;
        let page = pages.page(&content);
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
                return Err(last_error(resource!(OP_PANEL_CLASS)));
            }
            let dpi = anchor.fit_dpi(
                GetDpiForWindow(owner).max(96),
                pages.max_dimensions(),
                anchor.work_area(),
            );
            let dimensions = page.dimensions;
            let placement = anchor
                .placement(dimensions, dpi)
                .ok_or_else(|| io::Error::other(resource!(ERROR_PANEL_SPACE)))?;
            let [width, height] = placement.extent;
            let origin = placement.origin;
            let hwnd = CreateWindowExW(
                WS_EX_CONTROLPARENT | WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_LAYERED,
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
                icon: Icon::load(variant, design::scale(design::ICON_SIZE, dpi)).ok(),
                anchor,
                pages,
                page,
                dimensions,
                placement,
                fade_start: None,
            };
            if panel.label_font.is_null() || panel.button_font.is_null() {
                return Err(last_error(resource!(OP_PANEL_FONT)));
            }
            placement.apply_shape(hwnd)?;
            if SetLayeredWindowAttributes(hwnd, 0, 0, LWA_ALPHA) == 0 {
                return Err(last_error(resource!(OP_LAYER_ALPHA)));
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
            if activate {
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
                SetFocus(focus);
            } else {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            }
            panel.paint_page()?;
            panel.begin_page_fade()?;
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
            loop {
                let child = GetWindow(hwnd, GW_CHILD);
                if child.is_null() {
                    break;
                }
                if DestroyWindow(child) == 0 {
                    return Err(last_error(resource!(OP_PANEL_CHILD_DESTROY)));
                }
            }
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
        let icon = Icon::load(variant, design::scale(design::ICON_SIZE, dpi))?;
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
        if message.message == MESSAGE && message.lParam == self.hwnd as LPARAM {
            return match message.wParam {
                DISMISS => Some(Event::Dismiss),
                TOGGLE => Some(Event::ToggleAutostart),
                TOGGLE_ICON => Some(Event::ToggleIcon),
                UPDATE => Some(Event::Update),
                TOGGLE_VISIBILITY => Some(Event::ToggleVisibility),
                REVEAL => Some(Event::Reveal),
                OPEN_SETTINGS => Some(Event::OpenSettings),
                OPEN_ACTIVITIES => Some(Event::OpenActivities),
                RESTART => Some(Event::Restart),
                CLOSE => Some(Event::Close),
                value if value & INTERVAL_MESSAGE != 0 => {
                    let minutes = u32::try_from(value ^ INTERVAL_MESSAGE).ok()?;
                    (ReactionInterval::MIN_MINUTES..=ReactionInterval::MAX_MINUTES)
                        .contains(&minutes)
                        .then(|| {
                            Event::SetReactionInterval(ReactionInterval::from_minutes(minutes))
                        })
                }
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

fn prepare_controls(content: &Content) -> io::Result<()> {
    if matches!(content, Content::Settings { .. }) {
        let controls = INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_BAR_CLASSES,
        };
        // SAFETY: Структура конфигурации действительна до конца вызова на GUI-потоке.
        if unsafe { InitCommonControlsEx(&controls) } == 0 {
            return Err(last_error(resource!(OP_PANEL_CONTROLS)));
        }
    }
    Ok(())
}

struct Layout {
    parent: HWND,
    instance: windows_sys::Win32::Foundation::HINSTANCE,
    dpi: u32,
    inset: i32,
    label_font: HFONT,
    button_font: HFONT,
}

impl Layout {
    fn child(
        &self,
        class: PCWSTR,
        text: &str,
        id: i32,
        style: u32,
        bounds: [i32; 4],
    ) -> io::Result<HWND> {
        let [x, y, width, height] = bounds.map(|value| design::scale(value, self.dpi));
        let text = wide(text);
        // SAFETY: Родитель жив, строки статические, для дочернего окна hMenu содержит числовой ID.
        let window = unsafe {
            CreateWindowExW(
                0,
                class,
                text.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x + self.inset,
                y + self.inset,
                width,
                height,
                self.parent,
                id as usize as _,
                self.instance,
                null(),
            )
        };
        if window.is_null() {
            return Err(last_error(resource!(OP_PANEL_CHILD_CREATE)));
        }
        Ok(window)
    }

    fn label(&self, text: &str, id: i32, style: u32, bounds: [i32; 4]) -> io::Result<HWND> {
        let label = self.child(w!("STATIC"), text, id, style, bounds)?;
        // SAFETY: Шрифт и дочерний HWND принадлежат открываемой панели.
        unsafe { SendMessageW(label, WM_SETFONT, self.label_font as WPARAM, 0) };
        Ok(label)
    }

    fn button(&self, text: &str, id: i32, style: u32, bounds: [i32; 4]) -> io::Result<HWND> {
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

fn position(cursor: Point, width: i32, height: i32, area: Option<RECT>) -> Point {
    let Some(area) = area else {
        return cursor;
    };
    Point::new(
        (cursor.x + 8).min(area.right - width).max(area.left),
        (cursor.y + 8).min(area.bottom - height).max(area.top),
    )
}

fn icon_button_text(variant: IconVariant) -> &'static str {
    match variant {
        IconVariant::Amber => resource!(ICON_AMBER),
        IconVariant::Purple => resource!(ICON_PURPLE),
    }
}

fn update_button_text(status: UpdateStatus) -> &'static str {
    match status {
        UpdateStatus::Check => resource!(UPDATE_CHECK),
        UpdateStatus::Checking => resource!(UPDATE_CHECKING),
        UpdateStatus::Current => resource!(UPDATE_CURRENT),
        UpdateStatus::Available => resource!(UPDATE_AVAILABLE),
        UpdateStatus::Downloading => resource!(UPDATE_DOWNLOADING),
    }
}

fn update_button_enabled(status: UpdateStatus) -> bool {
    !matches!(status, UpdateStatus::Checking | UpdateStatus::Downloading)
}

fn page_opacity(elapsed: Duration) -> u8 {
    let progress = elapsed.min(PAGE_FADE_DURATION).as_millis();
    let range = u128::from(u8::MAX - PAGE_FADE_START);
    PAGE_FADE_START + (range * progress / PAGE_FADE_DURATION.as_millis()) as u8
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use windows_sys::Win32::{
        System::Threading::GetCurrentThreadId,
        UI::{
            Controls::TBM_GETTHUMBRECT,
            Input::KeyboardAndMouse::{
                GetActiveWindow, GetCapture, GetFocus, SetActiveWindow, VK_RIGHT, VK_SPACE, VK_TAB,
            },
            WindowsAndMessaging::{
                BM_CLICK, CWPSTRUCT, CallNextHookEx, FindWindowExW, GetClientRect,
                GetLayeredWindowAttributes, GetWindowRect, GetWindowTextW, IsWindowVisible,
                PM_REMOVE, PeekMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROC,
                WM_CANCELMODE, WM_GETICON, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
                WM_SHOWWINDOW,
            },
        },
    };

    thread_local! {
        static OBSERVED_OWNER: Cell<HWND> = const { Cell::new(null_mut()) };
        static SHOW_OPACITY: Cell<Option<u8>> = const { Cell::new(None) };
        static FIRST_PAINT_OPACITY: Cell<Option<u8>> = const { Cell::new(None) };
    }

    unsafe extern "system" fn observe_presentation(
        code: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if code >= 0 {
            // SAFETY: WH_CALLWNDPROC передаёт CWPSTRUCT действительного окна на время вызова.
            let message = unsafe { &*(lparam as *const CWPSTRUCT) };
            if OBSERVED_OWNER.get() == unsafe { GetWindow(message.hwnd, GW_OWNER) } {
                let sample = match message.message {
                    WM_SHOWWINDOW if message.wParam != 0 => Some(&SHOW_OPACITY),
                    WM_PAINT => Some(&FIRST_PAINT_OPACITY),
                    _ => None,
                };
                if let Some(sample) = sample
                    && sample.get().is_none()
                {
                    let mut opacity = 0;
                    // SAFETY: Win32 записывает прозрачность наблюдаемой панели в локальную переменную.
                    if unsafe {
                        GetLayeredWindowAttributes(
                            message.hwnd,
                            null_mut(),
                            &mut opacity,
                            null_mut(),
                        )
                    } != 0
                    {
                        sample.set(Some(opacity));
                    }
                }
            }
        }
        // SAFETY: Передаём следующему перехватчику исходные аргументы Windows.
        unsafe { CallNextHookEx(null_mut(), code, wparam, lparam) }
    }

    #[test]
    fn a_new_panel_stays_transparent_until_its_first_paint() {
        let owner = test_owner();
        OBSERVED_OWNER.set(owner.0);
        SHOW_OPACITY.set(None);
        FIRST_PAINT_OPACITY.set(None);
        // SAFETY: Перехватчик установлен только на поток тестового окна и снимается до проверки.
        let hook = unsafe {
            SetWindowsHookExW(
                WH_CALLWNDPROC,
                Some(observe_presentation),
                null_mut(),
                GetCurrentThreadId(),
            )
        };
        assert!(!hook.is_null());
        let panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            Content::Activities,
            IconVariant::Amber,
        );
        // SAFETY: hook получен на текущем потоке и ещё не снимался.
        assert_ne!(unsafe { UnhookWindowsHookEx(hook) }, 0);
        let panel = panel.unwrap();
        assert_eq!(SHOW_OPACITY.get(), Some(0));
        assert_eq!(FIRST_PAINT_OPACITY.get(), Some(0));
        let mut opacity = 0;
        // SAFETY: Панель живёт до конца проверки прозрачности.
        assert_ne!(
            unsafe { GetLayeredWindowAttributes(panel.hwnd, null_mut(), &mut opacity, null_mut()) },
            0
        );
        assert_ne!(opacity, 0);
    }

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
            reaction_interval: ReactionInterval::DEFAULT,
            autostart: Some(false),
            visible: true,
            update: UpdateStatus::Check,
        }
    }

    #[test]
    fn settings_exposes_the_update_button() {
        let owner = test_owner();
        let panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            test_settings(),
            IconVariant::Amber,
        )
        .unwrap();

        // SAFETY: Окна настроек и сообщения принадлежат текущему потоку.
        unsafe {
            let button = FindWindowExW(
                panel.hwnd,
                null_mut(),
                w!("BUTTON"),
                w!("Проверить обновление"),
            );
            assert!(!button.is_null());
            for _ in 0..6 {
                if GetFocus() == button {
                    break;
                }
                assert!(panel.handle_navigation(&MSG {
                    hwnd: GetFocus(),
                    message: WM_KEYDOWN,
                    wParam: VK_TAB as WPARAM,
                    ..MSG::default()
                }));
            }
            assert_eq!(GetFocus(), button);
            SendMessageW(button, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
            SendMessageW(button, WM_KEYUP, VK_SPACE as WPARAM, 0);
            let mut queued = MSG::default();
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(panel.event(&queued), Some(Event::Update)));

            panel.set_update_status(UpdateStatus::Checking).unwrap();
            assert_eq!(IsWindowEnabled(button), 0);
            panel.set_update_status(UpdateStatus::Current).unwrap();
            assert_eq!(
                FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), w!("Обновлений нет")),
                button
            );
            assert_ne!(IsWindowEnabled(button), 0);
            panel.set_update_status(UpdateStatus::Available).unwrap();
            assert_eq!(
                FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), w!("Обновить")),
                button
            );
            SendMessageW(button, BM_CLICK, 0, 0);
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(panel.event(&queued), Some(Event::Update)));
        }
    }

    #[test]
    fn pet_announces_an_update_without_stealing_focus_and_accepts_a_click() {
        let owner = test_owner();
        // SAFETY: Тестовое окно принадлежит текущему потоку.
        let active_before = unsafe { GetActiveWindow() };
        let frame = Frame {
            origin: Point::new(250, 250),
            size: Size::NORMAL,
            pose: crate::pet::Pose::Idle,
            mirrored: false,
        };
        let notice = Panel::open_update_notice(owner.0, frame, IconVariant::Amber).unwrap();

        // SAFETY: Все окна и сообщения принадлежат текущему потоку.
        unsafe {
            assert_eq!(GetActiveWindow(), active_before);
            assert_ne!(IsWindowVisible(notice.hwnd), 0);
            assert!(
                !FindWindowExW(
                    notice.hwnd,
                    null_mut(),
                    w!("STATIC"),
                    w!("Вышла новая версия\nОбнови меня!")
                )
                .is_null()
            );
            let update = FindWindowExW(notice.hwnd, null_mut(), w!("BUTTON"), w!("Обновить"));
            assert!(!update.is_null());
            SetActiveWindow(notice.hwnd);
            SendMessageW(update, BM_CLICK, 0, 0);
            let mut queued = MSG::default();
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(notice.event(&queued), Some(Event::Update)));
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
            let activities = FindWindowExW(
                panel.hwnd,
                null_mut(),
                w!("BUTTON"),
                resource!(wide NAV_ACTIVITIES),
            );
            assert!(
                !activities.is_null(),
                "settings must expose the activities button"
            );
            for _ in 0..6 {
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
        let mut panel = Panel::open(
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
            let feed = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), resource!(wide FEED));
            assert!(!feed.is_null());
            assert_eq!(GetFocus(), feed);
            assert!(panel.handle_navigation(&MSG {
                hwnd: feed,
                message: WM_KEYDOWN,
                wParam: VK_TAB as WPARAM,
                ..MSG::default()
            }));
            let sleep = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), resource!(wide SLEEP));
            assert_eq!(GetFocus(), sleep);
            SendMessageW(sleep, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
            SendMessageW(sleep, WM_KEYUP, VK_SPACE as WPARAM, 0);
            let mut queued = MSG::default();
            assert_ne!(
                PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            assert!(matches!(
                panel.event(&queued),
                Some(Event::Activity(ActivityCommand::Sleep))
            ));

            for (title, expected) in [
                (resource!(wide FEED), ActivityCommand::Feed),
                (resource!(wide SLEEP), ActivityCommand::Sleep),
                (resource!(wide WINDOW_JUMP), ActivityCommand::WindowJump),
                (resource!(wide PAPER_PLANE), ActivityCommand::PaperPlane),
                (resource!(wide HIDDEN_LEAF), ActivityCommand::HiddenLeaf),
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

            let back = FindWindowExW(
                panel.hwnd,
                null_mut(),
                w!("BUTTON"),
                resource!(wide NAV_SETTINGS),
            );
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
        let area = work_area(Point::new(0, 0)).unwrap();
        let mut panel = Panel::open(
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
    fn the_action_panel_fits_each_line_of_a_localized_command() {
        let owner = test_owner();
        let panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            Content::Activities,
            IconVariant::Amber,
        )
        .unwrap();
        let mut button_bounds = RECT::default();
        let mut next_bounds = RECT::default();
        // SAFETY: Дочерние окна принадлежат панели, RECT доступны для записи.
        unsafe {
            let button = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), resource!(wide FEED));
            let next = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), resource!(wide SLEEP));
            assert_ne!(GetWindowRect(button, &mut button_bounds), 0);
            assert_ne!(GetWindowRect(next, &mut next_bounds), 0);
        }
        // Строки, явно заданные переводчиком, должны помещаться каждая на своей высоте.
        let lines = resource!(FEED).lines().count() as i32;
        let line_floor = design::scale(14, design::panel_dpi(panel.hwnd));
        assert!(button_bounds.bottom - button_bounds.top >= lines * line_floor);
        assert!(next_bounds.top > button_bounds.bottom);
    }

    #[test]
    fn a_page_fades_toward_full_opacity_and_stays_opaque_after_the_transition() {
        let initial = page_opacity(Duration::ZERO);
        let middle = page_opacity(Duration::from_millis(60));
        assert!(initial < middle && middle < u8::MAX);
        assert_eq!(page_opacity(Duration::from_millis(120)), u8::MAX);
        assert_eq!(page_opacity(Duration::from_secs(1)), u8::MAX);
    }

    #[test]
    fn a_finished_page_transition_keeps_the_same_active_window_and_readable_controls() {
        let owner = test_owner();
        let mut panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            Content::Activities,
            IconVariant::Amber,
        )
        .unwrap();
        let window = panel.hwnd;
        let opacity = || {
            let mut alpha = 0;
            // SAFETY: Дескриптор остаётся живым, переменная альфа доступна для записи.
            assert_ne!(
                unsafe { GetLayeredWindowAttributes(window, null_mut(), &mut alpha, null_mut()) },
                0
            );
            alpha
        };
        let timer = MSG {
            hwnd: window,
            message: WM_TIMER,
            wParam: PAGE_FADE_TIMER,
            ..MSG::default()
        };
        assert!(panel.advance_transition(&timer, Instant::now() + Duration::from_secs(1)));
        assert_eq!(opacity(), u8::MAX);
        panel.replace(test_settings(), IconVariant::Amber).unwrap();
        if design::animations_enabled() {
            assert!(opacity() < u8::MAX);
        }
        assert!(panel.advance_transition(&timer, Instant::now() + Duration::from_secs(1)));
        assert_eq!(opacity(), u8::MAX);
        // SAFETY: Панель и ползунок принадлежат текущему потоку.
        unsafe {
            assert_ne!(IsWindowVisible(window), 0);
            assert_eq!(GetActiveWindow(), window);
            assert_eq!(GetFocus(), GetDlgItem(window, SLIDER));
        }
    }

    #[test]
    fn the_attached_panel_has_room_after_scaling_up_on_a_small_monitor() {
        let area = RECT {
            left: 0,
            top: 0,
            right: 640,
            bottom: 480,
        };
        let normal = Frame {
            origin: Point::new(252, 316),
            pose: crate::pet::Pose::Idle,
            size: Size::NORMAL,
            mirrored: false,
        };
        let large = Frame {
            origin: Point::new(184, 160),
            size: Size::from_percent(200),
            ..normal
        };
        let pages = PageSizes::measure().unwrap();
        let dpi = Anchor::Pet(normal).fit_dpi(96, pages.max_dimensions(), Some(area));
        let inset = design::scale(TAIL, dpi).max(1);
        let dimensions = pages.page(&test_settings()).dimensions;
        let extent = dimensions.map(|value| design::scale(value, dpi) + 2 * inset);
        let body = frame_bounds(large);
        let side = Placement::adjacent(body, area, extent, inset, Preference::Beside, None)
            .expect("the settings can stay open when the giraffe reaches 200%");
        assert!(side.origin.x >= area.left && side.origin.x + extent[0] <= area.right);
        assert!(side.origin.y >= area.top && side.origin.y + extent[1] <= area.bottom);
    }

    #[test]
    fn an_action_status_expands_the_panel_and_clearing_it_recovers_the_space() {
        let owner = test_owner();
        let mut panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            Content::Activities,
            IconVariant::Amber,
        )
        .unwrap();
        let client_height = || {
            let mut bounds = RECT::default();
            // SAFETY: Окно принадлежит текущему потоку, RECT доступен для записи.
            assert_ne!(unsafe { GetWindowRect(GetActiveWindow(), &mut bounds) }, 0);
            bounds.bottom - bounds.top
        };
        let compact = client_height();
        panel
            .set_activity_status(resource!(JUMP_UNAVAILABLE))
            .unwrap();
        assert!(
            client_height() > compact,
            "сообщение должно получить место под кнопками"
        );
        panel.set_activity_status("").unwrap();
        assert_eq!(client_height(), compact);
    }

    #[test]
    fn the_settings_back_action_is_in_the_header_above_the_size_control() {
        let owner = test_owner();
        let panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            test_settings(),
            IconVariant::Amber,
        )
        .unwrap();
        let mut back_bounds = RECT::default();
        let mut value_bounds = RECT::default();
        let mut slider_bounds = RECT::default();
        // SAFETY: Оба дочерних окна принадлежат панели, RECT доступны для записи.
        unsafe {
            assert_ne!(
                GetWindowRect(GetDlgItem(panel.hwnd, ACTIVITIES_BUTTON), &mut back_bounds),
                0
            );
            assert_ne!(
                GetWindowRect(GetDlgItem(panel.hwnd, SLIDER), &mut slider_bounds),
                0
            );
            assert_ne!(
                GetWindowRect(GetDlgItem(panel.hwnd, VALUE), &mut value_bounds),
                0
            );
        }
        assert!(
            back_bounds.bottom <= slider_bounds.top,
            "переход назад должен быть в шапке"
        );
        let dpi = design::panel_dpi(panel.hwnd);
        let back_lines = resource!(NAV_ACTIVITIES).lines().count() as i32;
        let value_lines = format!(resource!(SIZE_VALUE), percent = Size::NORMAL.percent())
            .lines()
            .count() as i32;
        assert!(back_bounds.bottom - back_bounds.top >= design::scale(14, dpi) * back_lines);
        assert!(value_bounds.bottom - value_bounds.top >= design::scale(16, dpi) * value_lines);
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
    fn the_random_reaction_interval_reports_keyboard_and_mouse_changes() {
        let owner = test_owner();
        let panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            test_settings(),
            IconVariant::Amber,
        )
        .unwrap();

        // SAFETY: Тест обращается к контролам текущего потока и живым буферам Win32.
        unsafe {
            let slider = GetDlgItem(panel.hwnd, INTERVAL_SLIDER);
            let value = GetDlgItem(panel.hwnd, INTERVAL_VALUE);
            let label = || {
                let mut text = [0; 32];
                let length = GetWindowTextW(value, text.as_mut_ptr(), text.len() as i32);
                String::from_utf16_lossy(&text[..length as usize])
            };
            let selected_minutes = || {
                let mut queued = MSG::default();
                let mut selected = None;
                while PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE) != 0 {
                    if let Some(Event::SetReactionInterval(interval)) = panel.event(&queued) {
                        selected = Some(interval.minutes());
                    }
                }
                selected.expect("изменение ползунка должно дойти до владельца")
            };
            assert_eq!(
                label(),
                format!(resource!(REACTION_INTERVAL_VALUE), minutes = 3)
            );
            assert!(panel.handle_navigation(&MSG {
                hwnd: GetFocus(),
                message: WM_KEYDOWN,
                wParam: VK_TAB as WPARAM,
                ..MSG::default()
            }));
            assert_eq!(GetFocus(), slider);
            SendMessageW(slider, WM_KEYDOWN, VK_RIGHT as WPARAM, 0);
            SendMessageW(slider, WM_KEYUP, VK_RIGHT as WPARAM, 0);
            assert_eq!(selected_minutes(), 4);
            assert_eq!(
                label(),
                format!(resource!(REACTION_INTERVAL_VALUE), minutes = 4)
            );

            let mut bounds = RECT::default();
            assert_ne!(GetClientRect(slider, &mut bounds), 0);
            let mut thumb = RECT::default();
            SendMessageW(slider, TBM_GETTHUMBRECT, 0, (&raw mut thumb) as LPARAM);
            let y = (thumb.top + thumb.bottom) / 2;
            let x = (thumb.left + thumb.right) / 2;
            let start = (y << 16 | x) as LPARAM;
            let end = (y << 16 | (x + bounds.right / 3)) as LPARAM;
            SendMessageW(slider, WM_LBUTTONDOWN, 1, start);
            SendMessageW(slider, WM_MOUSEMOVE, 1, end);
            SendMessageW(slider, WM_LBUTTONUP, 0, end);
            let minutes = selected_minutes();
            assert!(minutes > 4);
            assert_eq!(
                label(),
                format!(resource!(REACTION_INTERVAL_VALUE), minutes = minutes)
            );
        }
    }

    #[test]
    fn both_sliders_select_the_pressed_position_and_keep_dragging_outside_the_row() {
        let owner = test_owner();
        let panel = Panel::open(
            owner.0,
            Point::new(0, 0),
            test_settings(),
            IconVariant::Amber,
        )
        .unwrap();

        for (id, minimum, maximum) in [(SLIDER, 20, 200), (INTERVAL_SLIDER, 1, 60)] {
            // SAFETY: Тест отправляет числовые координаты контролу текущего потока.
            unsafe {
                let control = GetDlgItem(panel.hwnd, id);
                let mut bounds = RECT::default();
                assert_ne!(GetClientRect(control, &mut bounds), 0);
                let position = || SendMessageW(control, TBM_GETPOS, 0, 0);
                let near_right_edge = (1 << 16 | (bounds.right - 2)) as LPARAM;
                let left_of_the_control = (-12i16) as u16 as LPARAM;

                SendMessageW(control, WM_LBUTTONDOWN, 1, near_right_edge);
                assert_eq!(position(), maximum);
                assert_eq!(GetCapture(), control);
                SendMessageW(control, WM_MOUSEMOVE, 1, left_of_the_control);
                assert_eq!(position(), minimum);
                if id == INTERVAL_SLIDER {
                    let ends = design::slider_ends(bounds.right, design::panel_dpi(panel.hwnd));
                    let next_pixel = ends[0] + 1;
                    SendMessageW(control, WM_MOUSEMOVE, 1, next_pixel as LPARAM);
                    assert_eq!(position(), 1);
                    assert_eq!(slider::marker(control, ends), next_pixel);
                }
                SendMessageW(control, WM_LBUTTONUP, 0, left_of_the_control);
                assert!(GetCapture().is_null());
                SendMessageW(control, WM_MOUSEMOVE, 0, near_right_edge);
                assert_eq!(position(), minimum);

                let middle = (bounds.right / 2) as LPARAM;
                SendMessageW(control, WM_LBUTTONDOWN, 1, middle);
                assert!((position() - (minimum + maximum) / 2).abs() <= 1);
                SendMessageW(control, WM_CANCELMODE, 0, 0);
                assert!(GetCapture().is_null());
            }
        }
    }

    #[test]
    fn the_attached_panel_keeps_its_position_during_a_size_slider_drag() {
        let owner = test_owner();
        let original = Frame {
            origin: Point::new(250, 250),
            size: Size::NORMAL,
            pose: crate::pet::Pose::Idle,
            mirrored: false,
        };
        let mut panel = Panel::open_for_pet(owner.0, original, IconVariant::Amber).unwrap();
        panel.replace(test_settings(), IconVariant::Amber).unwrap();
        let before = panel.placement().origin;
        let moved = Frame {
            origin: Point::new(340, 250),
            size: Size::from_percent(120),
            ..original
        };
        // SAFETY: Сообщения отправляются ползунку текущего потока.
        unsafe {
            let control = GetDlgItem(panel.hwnd, SLIDER);
            SendMessageW(control, WM_LBUTTONDOWN, 1, 30);
            assert!(panel.follow(moved, false).unwrap());
            assert_eq!(panel.placement().origin, before);
            SendMessageW(control, WM_LBUTTONUP, 0, 30);
        }
        assert!(panel.follow(moved, false).unwrap());
        assert_ne!(panel.placement().origin, before);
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
            let interval_slider = GetDlgItem(panel.hwnd, INTERVAL_SLIDER);
            assert_eq!(GetFocus(), interval_slider);
            assert!(panel.handle_navigation(&MSG {
                hwnd: interval_slider,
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
                resource!(ICON_PURPLE)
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
