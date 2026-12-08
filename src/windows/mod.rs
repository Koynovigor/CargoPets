mod art;
mod autostart;
mod brand;
mod desktop;
mod frame_clock;
mod menu;
mod pointer;
mod preferences;
mod tray;

use std::{
    io,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetSystemMetrics,
                IDC_ARROW, LoadCursorW, MA_NOACTIVATE, MB_ICONERROR, MSG, MessageBoxW,
                PA_NOACTIVATE, PostMessageW, PostQuitMessage, RegisterClassW, SM_CXDRAG, SM_CYDRAG,
                SPI_GETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
                SWP_NOZORDER, SetWindowPos, ShowWindow, SystemParametersInfoW, TranslateMessage,
                WM_APP, WM_CANCELMODE, WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED,
                WM_MOUSEACTIVATE, WM_POINTERACTIVATE, WM_POINTERCAPTURECHANGED, WM_POINTERDOWN,
                WM_POINTERUP, WM_POINTERUPDATE, WM_QUIT, WM_SETTINGCHANGE, WNDCLASSW,
                WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    w,
};

use crate::pet::{Action, Frame, Pet, Point, Size};

use self::{
    art::Surface,
    brand::IconVariant,
    frame_clock::FrameClock,
    menu::{Content, Event, Panel},
    tray::Tray,
};

const TITLE: windows_sys::core::PCWSTR = w!("CargoPets");
const CLASS: windows_sys::core::PCWSTR = w!("CargoPets.Pet");
const CANCEL_PRESS: u32 = WM_APP;

/// Действие точки входа после закрытия ресурсов текущего экземпляра.
pub(super) enum Exit {
    /// Обычное завершение.
    Close,
    /// Запуск новой копии после освобождения мьютекса сеанса.
    Restart,
}

/// Создаёт окно питомца в текущем сеансе и обрабатывает сообщения до выхода.
///
/// # Errors
///
/// Возвращает ошибку, если Win32 или подготовка кадра препятствует работе окна.
pub(super) fn run() -> io::Result<Exit> {
    let Some(_instance) = autostart::Instance::acquire()? else {
        return Ok(Exit::Close);
    };
    // SAFETY: Контекст DPI устанавливается для текущего потока до создания окна.
    if unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_null()
    {
        return Err(last_error("SetThreadDpiAwarenessContext"));
    }
    pointer::enable()?;
    let mut saved_size = preferences::load_size();
    let origin = starting_position(saved_size)?;
    let mut surface = Surface::new()?;
    let window = Window::new(origin, saved_size)?;
    let hwnd = window.0;
    let _watch = desktop::Watch::new(hwnd)?;

    // SAFETY: GetSystemMetrics принимает идентификаторы метрик Win32 без указателей.
    let threshold = unsafe {
        Point::new(
            GetSystemMetrics(SM_CXDRAG).max(1),
            GetSystemMetrics(SM_CYDRAG).max(1),
        )
    };

    let mut pet = Pet::new(origin, threshold, saved_size, desktop::snapshot()?);
    let initial = pet.view(Duration::ZERO);
    let mut shown = initial.frame;
    surface.show(hwnd, shown)?;
    // SAFETY: Окно принадлежит текущему потоку и содержит первый готовый кадр.
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let mut icon_variant = preferences::load_icon();
    let mut tray = Tray::new(hwnd, icon_variant)?;
    let epoch = Instant::now();
    let mut frame_clock = FrameClock::new()?;
    frame_clock.set_needed(initial.needs_timer)?;
    let mut visible = true;
    let mut panel: Option<Panel> = None;

    loop {
        let action = if let Some(message) = frame_clock.next()? {
            if message.message == WM_QUIT {
                persist_size(shown.size, &mut saved_size);
                return Ok(Exit::Close);
            }

            if let Some(active) = &mut panel
                && let Some(event) = active.event(&message)
            {
                match event {
                    Event::Resize(size) => Action::Resize(size),
                    Event::CommitSize(size) => {
                        persist_size(size, &mut saved_size);
                        Action::Resize(size)
                    }
                    Event::ToggleIcon => {
                        let next = icon_variant.other();
                        if let Err(error) = tray.set_icon(next) {
                            show_error(&error);
                            continue;
                        }
                        icon_variant = next;
                        let updated = active.set_icon(next);
                        if let Err(error) = preferences::save_icon(next).and(updated) {
                            show_error(&error);
                        }
                        continue;
                    }
                    Event::ToggleVisibility => {
                        panel = None;
                        persist_size(shown.size, &mut saved_size);
                        if visible && !tray.is_ready() {
                            tray.register();
                            if !tray.is_ready() {
                                show_error(&io::Error::other("Значок CargoPets в трее недоступен"));
                                continue;
                            }
                        }
                        Action::SetVisible(!visible)
                    }
                    Event::Dismiss | Event::ToggleAutostart => {
                        panel = None;
                        persist_size(shown.size, &mut saved_size);
                        if matches!(event, Event::ToggleAutostart)
                            && let Err(error) = autostart::is_enabled()
                                .and_then(|enabled| autostart::set_enabled(!enabled))
                        {
                            show_error(&error);
                        }
                        continue;
                    }
                    Event::Reveal => {
                        panel = None;
                        Action::SetVisible(true)
                    }
                    Event::OpenSettings => {
                        let content = settings(shown.size, visible);
                        if let Err(error) = active.replace(content, icon_variant) {
                            panel = None;
                            show_error(&error);
                        }
                        Action::Cancel
                    }
                    Event::Restart | Event::Close => {
                        persist_size(shown.size, &mut saved_size);
                        return Ok(if matches!(event, Event::Restart) {
                            Exit::Restart
                        } else {
                            Exit::Close
                        });
                    }
                }
            } else if let Some(event) = tray.event(&message) {
                match event {
                    tray::Event::Reveal => {
                        if panel.take().is_some() {
                            persist_size(shown.size, &mut saved_size);
                        }
                        Action::SetVisible(true)
                    }
                    tray::Event::CommandMenu(cursor) => {
                        if panel.is_some() {
                            persist_size(shown.size, &mut saved_size);
                        }
                        open_panel(
                            &mut panel,
                            hwnd,
                            cursor,
                            Content::Tray { visible },
                            icon_variant,
                        );
                        Action::Cancel
                    }
                }
            } else if message.hwnd != hwnd {
                if !panel
                    .as_ref()
                    .is_some_and(|panel| panel.handle_navigation(&message))
                {
                    dispatch(&message);
                }
                continue;
            } else {
                match message.message {
                    CANCEL_PRESS => Action::Cancel,
                    desktop::CHANGED => {
                        desktop::acknowledge();
                        if !visible {
                            continue;
                        }
                        let Ok(desktop) = desktop::snapshot() else {
                            continue;
                        };
                        Action::SetDesktop(desktop)
                    }
                    tray::RECREATE => {
                        tray.register();
                        desktop::invalidate();
                        if !visible && !tray.is_ready() {
                            Action::SetVisible(true)
                        } else {
                            continue;
                        }
                    }
                    WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP => {
                        match pointer::action(&message) {
                            Some(pointer::Input::Pet(action)) => {
                                if matches!(action, Action::Press(_)) && panel.take().is_some() {
                                    persist_size(shown.size, &mut saved_size);
                                }
                                action
                            }
                            Some(pointer::Input::Menu(cursor)) => {
                                if panel.is_some() {
                                    persist_size(shown.size, &mut saved_size);
                                }
                                open_panel(
                                    &mut panel,
                                    hwnd,
                                    cursor,
                                    settings(shown.size, visible),
                                    icon_variant,
                                );
                                Action::Cancel
                            }
                            None => continue,
                        }
                    }
                    _ => {
                        dispatch(&message);
                        continue;
                    }
                }
            }
        } else {
            Action::Tick
        };

        let now = epoch.elapsed();
        if !visible
            && matches!(action, Action::SetVisible(true))
            && let Ok(desktop) = desktop::snapshot()
        {
            pet.update(Action::SetDesktop(desktop), now);
        }
        pet.update(action, now);
        let view = pet.view(now);
        if view.visible && visible {
            update_frame(hwnd, &mut surface, shown, view.frame)?;
        } else if view.visible {
            surface.show(hwnd, view.frame)?;
            // SAFETY: hwnd принадлежит текущему потоку и содержит готовый кадр.
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        } else if visible {
            // SAFETY: Скрытие сохраняет окно, которому принадлежит значок в трее.
            unsafe { ShowWindow(hwnd, SW_HIDE) };
        }
        visible = view.visible;
        shown = view.frame;
        frame_clock.set_needed(view.needs_timer)?;
    }
}

fn dispatch(message: &MSG) {
    // SAFETY: MSG получено от GetMessageW и живёт до конца обоих вызовов.
    unsafe {
        TranslateMessage(message);
        DispatchMessageW(message);
    }
}

fn settings(size: Size, visible: bool) -> Content {
    Content::Settings {
        size,
        autostart: autostart::is_enabled().ok(),
        visible,
    }
}

fn open_panel(
    panel: &mut Option<Panel>,
    hwnd: HWND,
    cursor: Point,
    content: Content,
    variant: IconVariant,
) {
    *panel = None;
    match Panel::open(hwnd, cursor, content, variant) {
        Ok(opened) => *panel = Some(opened),
        Err(error) => show_error(&error),
    }
}

fn persist_size(size: Size, saved: &mut Size) {
    if size != *saved {
        match preferences::save_size(size) {
            Ok(()) => *saved = size,
            Err(error) => show_error(&error),
        }
    }
}

fn update_frame(hwnd: HWND, surface: &mut Surface, shown: Frame, next: Frame) -> io::Result<()> {
    if shown.pose != next.pose || shown.size != next.size {
        return surface.show(hwnd, next);
    }
    if shown.origin != next.origin {
        // SAFETY: hwnd принадлежит текущему потоку, флаги сохраняют размер и порядок окна.
        if unsafe {
            SetWindowPos(
                hwnd,
                null_mut(),
                next.origin.x,
                next.origin.y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            )
        } == 0
        {
            return Err(last_error("SetWindowPos"));
        }
    }
    Ok(())
}

fn starting_position(size: Size) -> io::Result<Point> {
    let mut work = RECT::default();
    // SAFETY: SPI_GETWORKAREA записывает RECT по адресу work.
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) } == 0 {
        return Err(last_error("SystemParametersInfoW(SPI_GETWORKAREA)"));
    }
    Ok(Point::new(
        (work.right - size.width() - 24).max(work.left),
        (work.bottom - size.height()).max(work.top),
    ))
}

struct Window(HWND);

impl Window {
    fn new(origin: Point, size: Size) -> io::Result<Self> {
        // SAFETY: Нулевой аргумент выбирает главный модуль процесса.
        let instance = unsafe { GetModuleHandleW(null()) };
        if instance.is_null() {
            return Err(last_error("GetModuleHandleW"));
        }

        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            // SAFETY: IDC_ARROW задаёт общий системный курсор, освобождать его не нужно.
            hCursor: unsafe { LoadCursorW(null_mut(), IDC_ARROW) },
            lpszClassName: CLASS,
            ..WNDCLASSW::default()
        };
        // SAFETY: class и статическая строка CLASS действительны, window_proc соблюдает ABI Win32.
        if unsafe { RegisterClassW(&class) } == 0 {
            return Err(last_error("RegisterClassW"));
        }
        // SAFETY: Имя класса зарегистрировано, строки завершены нулём и дополнительных данных нет.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                CLASS,
                TITLE,
                WS_POPUP,
                origin.x,
                origin.y,
                size.width(),
                size.height(),
                null_mut(),
                null_mut(),
                instance,
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(last_error("CreateWindowExW"));
        }
        Ok(Self(hwnd))
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        // SAFETY: Дескриптор принадлежит текущему потоку и освобождается единственным владельцем.
        unsafe { DestroyWindow(self.0) };
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        system if tray::is_taskbar_created(system) => {
            // SAFETY: Сообщение не заимствует данные из текущего Win32 callback.
            unsafe { PostMessageW(hwnd, tray::RECREATE, 0, 0) };
            0
        }
        tray::CALLBACK => {
            tray::enqueue_notification(hwnd, wparam, lparam);
            0
        }
        WM_CLOSE | WM_DESTROY => {
            // SAFETY: Оконная процедура вызывается на потоке окна.
            unsafe { PostQuitMessage(0) };
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_POINTERACTIVATE => PA_NOACTIVATE as LRESULT,
        desktop::CHANGED => {
            // Модальный цикл может доставить сообщение напрямую оконной процедуре.
            desktop::acknowledge();
            0
        }
        WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            desktop::invalidate();
            // SAFETY: Аргументы передала Windows, включая срок жизни указателей в lparam.
            unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
        }
        WM_CANCELMODE | WM_POINTERCAPTURECHANGED => {
            // SAFETY: Сообщение передаёт только числовой код и не заимствует данные.
            unsafe { PostMessageW(hwnd, CANCEL_PRESS, 0, 0) };
            0
        }
        // SAFETY: Windows передала аргументы оконной процедуры для стандартной обработки.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

/// Показывает ошибку в диалоге Windows, доступном при запуске без консоли.
pub(super) fn show_error(error: &io::Error) {
    let message: Vec<u16> = format!("Ошибка CargoPets\n{error}")
        .encode_utf16()
        .chain([0])
        .collect();
    // SAFETY: Обе строки действительны до завершения вызова и завершены нулём.
    unsafe { MessageBoxW(null_mut(), message.as_ptr(), TITLE, MB_ICONERROR) };
    desktop::invalidate();
}

fn last_error(operation: &str) -> io::Error {
    let error = io::Error::last_os_error();
    io::Error::other(format!("{operation}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        PM_REMOVE, PeekMessageW, SendMessageW, WM_CONTEXTMENU, WM_LBUTTONUP,
    };

    #[test]
    fn sent_tray_clicks_reach_the_window_message_loop() {
        let window = Window::new(Point::new(0, 0), Size::NORMAL).unwrap();

        for event in [WM_CONTEXTMENU, WM_LBUTTONUP] {
            let coordinates = 0x0040_0030;
            let notification = (1 << 16) | event as LPARAM;
            let mut queued = MSG::default();
            // SAFETY: Тестовое окно живёт на этом потоке, сообщение передаёт только числа.
            unsafe {
                SendMessageW(window.0, tray::CALLBACK, coordinates, notification);
                assert_ne!(
                    PeekMessageW(&mut queued, window.0, WM_APP, 0xBFFF, PM_REMOVE),
                    0,
                    "отправленный клик должен попасть в цикл сообщений окна"
                );
            }
            assert_eq!(queued.wParam, coordinates);
            assert_eq!(queued.lParam, notification);
        }
    }
}
