mod art;
mod autostart;
mod brand;
mod desktop;
mod frame_clock;
mod menu;
mod pointer;
mod popup;
mod preferences;
mod props;
mod speech;
mod tray;
mod update;
mod usage;

use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    io,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM,
        },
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
                WM_INPUT, WM_MOUSEACTIVATE, WM_POINTERACTIVATE, WM_POINTERCAPTURECHANGED,
                WM_POINTERDOWN, WM_POINTERLEAVE, WM_POINTERUP, WM_POINTERUPDATE, WM_POWERBROADCAST,
                WM_QUIT, WM_SETTINGCHANGE, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_EX_LAYERED,
                WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
            },
        },
    },
    w,
};

use crate::text::{resource, wide};

use crate::pet::{Action, Frame, Pet, PetCommand, Point, ReactionInterval, Size};

use self::{
    art::Surface,
    brand::IconVariant,
    frame_clock::FrameClock,
    menu::{ActivityCommand, Content, Event, Panel},
    tray::Tray,
    usage::UsageInput,
};

const TITLE: windows_sys::core::PCWSTR = resource!(wide APP_NAME);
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
        return Err(last_error(resource!(OP_DPI_CONTEXT)));
    }
    pointer::enable()?;
    let mut saved_size = preferences::load_size();
    let origin = starting_position(saved_size)?;
    let mut surface = Surface::new()?;
    let window = Window::new(origin, saved_size)?;
    let hwnd = window.0;
    let mut usage_input = UsageInput::new(hwnd)?;
    let mut prop_layers = props::Layers::new()?;
    let _watch = desktop::Watch::new(hwnd)?;

    // SAFETY: GetSystemMetrics принимает идентификаторы метрик Win32 без указателей.
    let threshold = unsafe {
        Point::new(
            GetSystemMetrics(SM_CXDRAG).max(1),
            GetSystemMetrics(SM_CYDRAG).max(1),
        )
    };

    let seed = RandomState::new().hash_one(0u8);
    let mut pet = Pet::with_seed(origin, threshold, saved_size, desktop::snapshot()?, seed);
    let mut reaction_interval = preferences::load_reaction_interval();
    pet.update(
        Action::SetReactionInterval(reaction_interval),
        Duration::ZERO,
    );
    if let Some(action) = usage_input.ensure_session(Duration::ZERO) {
        pet.update(action, Duration::ZERO);
    }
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
    let mut bubble = None;
    let mut menu_open = false;
    let mut updater = update::Updater::default();
    let mut startup_check = updater.activate(hwnd).is_ok();
    let mut announce_update = false;

    loop {
        if announce_update && visible && panel.is_none() {
            announce_update = false;
            panel = Panel::open_update_notice(hwnd, shown, icon_variant).ok();
        }
        if menu_open != panel.is_some() {
            menu_open = panel.is_some();
            pet.update(Action::MenuOpen(menu_open), epoch.elapsed());
        }
        let deadline = pet.wake_at().and_then(|at| epoch.checked_add(at));
        let action = if let Some(message) = frame_clock.next(deadline)? {
            if message.message == WM_QUIT {
                persist_size(shown.size, &mut saved_size);
                return Ok(Exit::Close);
            }
            if panel
                .as_mut()
                .is_some_and(|active| active.advance_transition(&message, Instant::now()))
            {
                continue;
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
                    Event::SetReactionInterval(next) => {
                        if next == reaction_interval {
                            continue;
                        }
                        reaction_interval = next;
                        if let Err(error) = preferences::save_reaction_interval(next) {
                            show_error(&error);
                        }
                        Action::SetReactionInterval(next)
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
                    Event::Update => {
                        announce_update = false;
                        let changed = updater.activate(hwnd);
                        if let Err(error) =
                            changed.and_then(|()| active.set_update_status(updater.status()))
                        {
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
                                show_error(&io::Error::other(resource!(ERROR_TRAY_UNAVAILABLE)));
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
                        let content =
                            settings(shown.size, reaction_interval, visible, updater.status());
                        if let Err(error) = active.replace(content, icon_variant) {
                            panel = None;
                            show_error(&error);
                        }
                        Action::Cancel
                    }
                    Event::OpenActivities => {
                        if let Err(error) = active.replace(Content::Activities, icon_variant) {
                            panel = None;
                            show_error(&error);
                        }
                        Action::Cancel
                    }
                    Event::Activity(ActivityCommand::Sleep) => {
                        panel = None;
                        Action::Command(PetCommand::Sleep)
                    }
                    Event::Activity(ActivityCommand::Feed) => {
                        panel = None;
                        Action::Command(PetCommand::Feed)
                    }
                    Event::Activity(ActivityCommand::WindowJump) => {
                        let command = PetCommand::WindowJump;
                        if !pet.can_navigate(command, epoch.elapsed()) {
                            if let Err(error) =
                                active.set_activity_status(resource!(JUMP_UNAVAILABLE))
                            {
                                show_error(&error);
                            }
                            Action::Cancel
                        } else {
                            panel = None;
                            Action::Command(command)
                        }
                    }
                    Event::Activity(
                        command @ (ActivityCommand::PaperPlane | ActivityCommand::HiddenLeaf),
                    ) => {
                        let (command, unavailable) = match command {
                            ActivityCommand::PaperPlane => {
                                (PetCommand::PaperPlane, resource!(PLANE_UNAVAILABLE))
                            }
                            _ => (PetCommand::HiddenLeaf, resource!(LEAF_UNAVAILABLE)),
                        };
                        if !pet.can_play(command, epoch.elapsed()) {
                            if let Err(error) = active.set_activity_status(unavailable) {
                                show_error(&error);
                            }
                            Action::Cancel
                        } else {
                            panel = None;
                            Action::Command(command)
                        }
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
            } else if message.hwnd != hwnd && !prop_layers.contains(message.hwnd) {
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
                    update::FINISHED => {
                        let automatic = std::mem::take(&mut startup_check);
                        let checking = updater.status() == update::Status::Checking;
                        match updater.complete() {
                            Ok(true) => {
                                persist_size(shown.size, &mut saved_size);
                                return Ok(Exit::Close);
                            }
                            Ok(false)
                                if checking && updater.status() == update::Status::Available =>
                            {
                                announce_update = true;
                            }
                            Err(error) if !automatic => show_error(&error),
                            _ => {}
                        }
                        if let Some(active) = &panel
                            && let Err(error) = active.set_update_status(updater.status())
                        {
                            show_error(&error);
                        }
                        continue;
                    }
                    WM_INPUT => {
                        // Передаём сообщение оконной процедуре для освобождения данных Win32.
                        dispatch(&message);
                        let now = epoch.elapsed();
                        if let Some(action) = usage_input.ensure_session(now) {
                            pet.update(action, now);
                        }
                        pet.update(Action::UserInput, now);
                        continue;
                    }
                    usage::CHANGED => {
                        let Some(action) =
                            usage_input.change(message.lParam as u32, message.wParam as u32)
                        else {
                            continue;
                        };
                        action
                    }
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
                    WM_POINTERDOWN | WM_POINTERLEAVE | WM_POINTERUPDATE | WM_POINTERUP => {
                        match pointer::action(&message) {
                            Some(pointer::Input::Pet(action)) => {
                                if panel.is_some() && matches!(action, Action::Hover(_)) {
                                    continue;
                                }
                                if matches!(action, Action::Press(_)) && panel.take().is_some() {
                                    persist_size(shown.size, &mut saved_size);
                                }
                                action
                            }
                            Some(pointer::Input::Menu) => {
                                if panel.is_some() {
                                    persist_size(shown.size, &mut saved_size);
                                }
                                open_pet_menu(&mut panel, hwnd, shown, icon_variant);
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
        if !matches!(action, Action::UsagePaused(_)) && pet.wake_at().is_some_and(|due| now >= due)
        {
            update_due_usage(&mut pet, &mut usage_input, now);
        }
        if menu_open != panel.is_some() {
            menu_open = panel.is_some();
            pet.update(Action::MenuOpen(menu_open), now);
        }
        if !visible
            && matches!(action, Action::SetVisible(true))
            && let Ok(desktop) = desktop::snapshot()
        {
            pet.update(Action::SetDesktop(desktop), now);
        }
        let desktop_changed = matches!(action, Action::SetDesktop(_));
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
        prop_layers.show(hwnd, &mut surface, view.props)?;
        if let Some(active) = &mut panel
            && !active.follow(view.frame, desktop_changed)?
        {
            panel = None;
            persist_size(view.frame.size, &mut saved_size);
        }
        speech::Bubble::sync(
            &mut bubble,
            hwnd,
            &mut surface,
            view.frame,
            view.speech,
            panel.as_ref().map(Panel::placement),
            desktop_changed,
        )?;
        visible = view.visible;
        shown = view.frame;
        frame_clock.set_needed(view.needs_timer)?;
    }
}

fn update_due_usage(pet: &mut Pet, usage: &mut UsageInput, now: Duration) {
    let (paused, input) = usage.pending_at_deadline();
    if let Some(action) = paused {
        pet.update(action, now);
    }
    if input {
        pet.update(Action::UserInput, now);
    }
}

fn dispatch(message: &MSG) {
    // SAFETY: MSG получено из очереди Win32 и живёт до конца обоих вызовов.
    unsafe {
        TranslateMessage(message);
        DispatchMessageW(message);
    }
}

fn settings(
    size: Size,
    reaction_interval: ReactionInterval,
    visible: bool,
    update: update::Status,
) -> Content {
    Content::Settings {
        size,
        reaction_interval,
        autostart: autostart::is_enabled().ok(),
        visible,
        update,
    }
}

fn open_pet_menu(panel: &mut Option<Panel>, owner: HWND, frame: Frame, variant: IconVariant) {
    *panel = None;
    match Panel::open_for_pet(owner, frame, variant) {
        Ok(opened) => *panel = Some(opened),
        Err(error) => show_error(&error),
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
    if shown.pose != next.pose || shown.size != next.size || shown.mirrored != next.mirrored {
        return surface.show(hwnd, next);
    }
    if shown.origin != next.origin {
        // SAFETY: hwnd принадлежит текущему потоку, флаги сохраняют размер и порядок окна.
        let origin = next.draw_origin();
        if unsafe {
            SetWindowPos(
                hwnd,
                null_mut(),
                origin.x,
                origin.y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            )
        } == 0
        {
            return Err(last_error(resource!(OP_WINDOW_MOVE)));
        }
    }
    Ok(())
}

fn starting_position(size: Size) -> io::Result<Point> {
    let mut work = RECT::default();
    // SAFETY: SPI_GETWORKAREA записывает RECT по адресу work.
    if unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, (&raw mut work).cast(), 0) } == 0 {
        return Err(last_error(resource!(OP_WORK_AREA)));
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
            return Err(last_error(resource!(OP_MODULE_HANDLE)));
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
        if unsafe { RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS } {
            return Err(last_error(resource!(OP_WINDOW_CLASS)));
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
            return Err(last_error(resource!(OP_WINDOW_CREATE)));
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
        WM_POWERBROADCAST | WM_WTSSESSION_CHANGE => {
            usage::post_change(hwnd, message, wparam);
            1
        }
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
    let message = wide(&format!(resource!(ERROR_DIALOG), error = error));
    // SAFETY: Обе строки действительны до завершения вызова и завершены нулём.
    unsafe { MessageBoxW(null_mut(), message.as_ptr(), TITLE, MB_ICONERROR) };
    desktop::invalidate();
}

fn last_error(operation: &str) -> io::Error {
    let error = io::Error::last_os_error();
    io::Error::other(format!(
        resource!(ERROR_OPERATION),
        operation = operation,
        error = error
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::GetActiveWindow,
        WindowsAndMessaging::{
            BM_CLICK, FindWindowExW, FindWindowW, GetWindowRect, IsWindow, PM_REMOVE, PeekMessageW,
            SendMessageW, WM_CONTEXTMENU, WM_LBUTTONUP,
        },
    };

    #[test]
    fn queued_session_input_does_not_postpone_a_due_random_reaction() {
        let frame_origin = Point::new(150, 744);
        let window = Window::new(frame_origin, Size::NORMAL).unwrap();
        let mut usage = UsageInput::new(window.0).unwrap();
        let desktop = || {
            crate::pet::Desktop::new(
                crate::pet::Monitor::new(Point::new(0, 0), Point::new(1000, 940), 900),
                vec![],
                vec![],
            )
        };
        let mut pet = Pet::new(frame_origin, Point::new(4, 4), Size::NORMAL, desktop());
        let deadline = Duration::from_secs(180);
        // SAFETY: Тест ставит сообщения собственного окна без данных устройств.
        unsafe {
            assert_ne!(PostMessageW(window.0, desktop::CHANGED, 0, 0), 0);
            assert_ne!(PostMessageW(window.0, WM_INPUT, 1, 0), 0);
        }
        let mut ready = MSG::default();
        // SAFETY: Буфер MSG доступен для записи, фильтр выбирает сообщение этого окна.
        unsafe {
            assert_ne!(
                PeekMessageW(
                    &mut ready,
                    window.0,
                    desktop::CHANGED,
                    desktop::CHANGED,
                    PM_REMOVE
                ),
                0
            );
        }
        update_due_usage(&mut pet, &mut usage, deadline);
        pet.update(Action::SetDesktop(desktop()), deadline);
        let view = pet.view(deadline + Duration::from_millis(100));
        assert!(view.frame.pose != crate::pet::Pose::Idle || view.speech.is_some());
        pet.update(Action::Tick, deadline + Duration::from_secs(20));
        assert_eq!(pet.wake_at(), Some(Duration::from_secs(360)));
    }

    #[test]
    fn a_reminder_bubble_appears_above_the_pet_without_stealing_focus_and_clears() {
        let origin = starting_position(Size::NORMAL).unwrap();
        let owner = Window::new(origin, Size::NORMAL).unwrap();
        let frame = Frame {
            origin,
            pose: crate::pet::Pose::Idle,
            size: Size::NORMAL,
            mirrored: false,
        };
        let mut bubble = None;
        let mut surface = Surface::new().unwrap();
        // SAFETY: Читаем активное окно текущего потока.
        let active = unsafe { GetActiveWindow() };
        speech::Bubble::sync(
            &mut bubble,
            owner.0,
            &mut surface,
            frame,
            Some(crate::pet::Speech::Stretch),
            None,
            false,
        )
        .unwrap();
        let mut bounds = RECT::default();
        // SAFETY: Статическое имя класса завершено нулём, RECT доступен для записи.
        let (hwnd, dpi) = unsafe {
            let hwnd = FindWindowW(w!("CargoPets.Speech"), resource!(wide REMINDER_STRETCH));
            assert!(!hwnd.is_null());
            assert_ne!(GetWindowRect(hwnd, &mut bounds), 0);
            assert_eq!(GetActiveWindow(), active);
            (
                hwnd,
                windows_sys::Win32::UI::HiDpi::GetDpiForWindow(owner.0).max(96),
            )
        };
        // Верхняя строка кадра содержит прозрачное поле над головой.
        let visible_top = origin.y + idle_visible_top();
        assert!(
            (0..=popup::scale(4, dpi)).contains(&(visible_top - bounds.bottom)),
            "облачко должно быть рядом с видимой частью кадра"
        );
        assert!((bounds.left..bounds.right).contains(&(origin.x + 72)));
        let large = Frame {
            size: Size::from_percent(200),
            origin: starting_position(Size::from_percent(200)).unwrap(),
            ..frame
        };
        speech::Bubble::sync(
            &mut bubble,
            owner.0,
            &mut surface,
            large,
            Some(crate::pet::Speech::Stretch),
            None,
            false,
        )
        .unwrap();
        // SAFETY: Реплика уже показана, RECT доступен для записи.
        unsafe { assert_ne!(GetWindowRect(hwnd, &mut bounds), 0) };
        let visible_top = large.origin.y + 2 * idle_visible_top();
        assert!((0..=popup::scale(4, dpi)).contains(&(visible_top - bounds.bottom)));

        speech::Bubble::sync(&mut bubble, owner.0, &mut surface, frame, None, None, false).unwrap();
        // SAFETY: IsWindow проверяет дескриптор, в том числе после уничтожения.
        assert_eq!(unsafe { IsWindow(hwnd) }, 0);
    }

    #[test]
    fn a_speech_bubble_grows_for_wrapped_text_and_shrinks_for_a_short_reply() {
        let origin = starting_position(Size::NORMAL).unwrap();
        let owner = Window::new(origin, Size::NORMAL).unwrap();
        let frame = Frame {
            origin,
            pose: crate::pet::Pose::Idle,
            size: Size::NORMAL,
            mirrored: false,
        };
        let mut bubble = None;
        let mut surface = Surface::new().unwrap();
        let mut bounds_for = |line: &'static str| {
            speech::Bubble::sync(
                &mut bubble,
                owner.0,
                &mut surface,
                frame,
                Some(crate::pet::Speech::Line(line)),
                None,
                false,
            )
            .unwrap();
            let mut bounds = RECT::default();
            let title: Vec<u16> = line.encode_utf16().chain([0]).collect();
            // SAFETY: Обе строки завершены нулём, RECT доступен для записи.
            unsafe {
                let hwnd = FindWindowW(w!("CargoPets.Speech"), title.as_ptr());
                assert_ne!(GetWindowRect(hwnd, &mut bounds), 0);
            }
            [bounds.right - bounds.left, bounds.bottom - bounds.top]
        };
        let short = bounds_for("Привет!");
        let long = bounds_for("Самое время немного отдохнуть и посмотреть в окно.");
        assert!(short[0] < long[0], "длинной реплике нужно больше ширины");
        assert!(short[1] < long[1], "реплика с переносом должна быть выше");
        assert_eq!(bounds_for("Привет!"), short);
    }

    fn idle_visible_top() -> i32 {
        let mut reader = png::Decoder::new(std::io::Cursor::new(include_bytes!(
            "../../assets/cat/idle.png"
        )))
        .read_info()
        .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
        let frame = reader.next_frame(&mut pixels).unwrap();
        pixels
            .chunks_exact(frame.line_size)
            .position(|row| row.iter().skip(3).step_by(4).any(|&alpha| alpha > 0))
            .unwrap() as i32
    }

    #[test]
    fn a_bubble_near_the_top_edge_leaves_the_context_menu_accessible() {
        let work = popup::work_area(Point::new(0, 0)).unwrap();
        let origin = Point::new(work.left + 5, work.top + 5);
        let owner = Window::new(origin, Size::NORMAL).unwrap();
        let frame = Frame {
            origin,
            pose: crate::pet::Pose::Idle,
            size: Size::NORMAL,
            mirrored: false,
        };
        let panel = Panel::open_for_pet(owner.0, frame, IconVariant::Amber).unwrap();
        let mut bubble = None;
        let mut surface = Surface::new().unwrap();
        speech::Bubble::sync(
            &mut bubble,
            owner.0,
            &mut surface,
            frame,
            Some(crate::pet::Speech::RestEyes),
            Some(panel.placement()),
            false,
        )
        .unwrap();
        let mut bounds = RECT::default();
        let mut menu = RECT::default();
        // SAFETY: Имена класса и окна статические, RECT доступны для записи.
        unsafe {
            let hwnd = FindWindowW(w!("CargoPets.Speech"), resource!(wide REMINDER_EYES));
            assert_ne!(GetWindowRect(hwnd, &mut bounds), 0);
            assert_ne!(GetWindowRect(GetActiveWindow(), &mut menu), 0);
        }
        assert!(bounds.top >= work.top && bounds.bottom <= work.bottom);
        assert!(bounds.left >= work.left && bounds.right <= work.right);
        assert!(
            menu.right <= bounds.left
                || menu.left >= bounds.right
                || menu.bottom <= bounds.top
                || menu.top >= bounds.bottom
        );
    }

    #[test]
    fn a_context_menu_opened_at_the_screen_corner_leaves_the_pet_uncovered() {
        let origin = starting_position(Size::NORMAL).unwrap();
        let owner = Window::new(origin, Size::NORMAL).unwrap();
        let mut panel = None;
        open_pet_menu(
            &mut panel,
            owner.0,
            Frame {
                origin,
                pose: crate::pet::Pose::Idle,
                size: Size::NORMAL,
                mirrored: false,
            },
            IconVariant::Amber,
        );
        let mut panel = panel.unwrap();
        let mut body = RECT::default();
        let mut menu = RECT::default();
        // SAFETY: Окна принадлежат текущему потоку, RECT доступны для записи.
        unsafe {
            assert_ne!(GetWindowRect(owner.0, &mut body), 0);
            assert_ne!(GetWindowRect(GetActiveWindow(), &mut menu), 0);
        }
        assert!(
            menu.right <= body.left
                || menu.left >= body.right
                || menu.bottom <= body.top
                || menu.top >= body.bottom,
            "панель перекрывает окно питомца"
        );

        panel
            .replace(
                settings(
                    Size::NORMAL,
                    ReactionInterval::DEFAULT,
                    true,
                    update::Status::Check,
                ),
                IconVariant::Amber,
            )
            .unwrap();
        let new_frame = Frame {
            origin: Point::new(origin.x - 100, origin.y - 90),
            size: Size::from_percent(150),
            pose: crate::pet::Pose::Idle,
            mirrored: false,
        };
        assert!(panel.follow(new_frame, true).unwrap());
        // SAFETY: Окно панели остаётся активным, RECT доступен для записи.
        unsafe { assert_ne!(GetWindowRect(GetActiveWindow(), &mut menu), 0) };
        let body = popup::frame_bounds(new_frame);
        assert!(
            menu.right <= body.left
                || menu.left >= body.right
                || menu.bottom <= body.top
                || menu.top >= body.bottom
        );
    }

    #[test]
    fn the_pet_context_menu_offers_actions_and_a_settings_entry_immediately() {
        let owner = Window::new(Point::new(0, 0), Size::NORMAL).unwrap();
        let mut panel = None;
        open_pet_menu(
            &mut panel,
            owner.0,
            Frame {
                origin: Point::new(0, 0),
                pose: crate::pet::Pose::Idle,
                size: Size::NORMAL,
                mirrored: false,
            },
            IconVariant::Amber,
        );
        let panel = panel.unwrap();
        // SAFETY: Меню и очередь сообщений принадлежат текущему потоку.
        unsafe {
            let menu = GetActiveWindow();
            assert!(!menu.is_null());
            for label in [
                resource!(wide FEED),
                resource!(wide SLEEP),
                resource!(wide WINDOW_JUMP),
                resource!(wide PAPER_PLANE),
                resource!(wide HIDDEN_LEAF),
            ] {
                let command = FindWindowExW(menu, null_mut(), w!("BUTTON"), label);
                assert!(
                    !command.is_null(),
                    "команда должна быть на первой странице меню"
                );
            }
            for label in [
                w!("Сказать что-нибудь"),
                w!("Пузыри"),
                w!("Отменить действие"),
                w!("Подглядеть сбоку"),
                w!("Дать воды"),
            ] {
                assert!(FindWindowExW(menu, null_mut(), w!("BUTTON"), label).is_null());
            }
            let settings =
                FindWindowExW(menu, null_mut(), w!("BUTTON"), resource!(wide NAV_SETTINGS));
            assert!(!settings.is_null());
            SendMessageW(settings, BM_CLICK, 0, 0);
            let mut message = MSG::default();
            assert_ne!(
                PeekMessageW(&mut message, owner.0, WM_APP, 0xBFFF, PM_REMOVE),
                0
            );
            assert!(matches!(panel.event(&message), Some(Event::OpenSettings)));
        }
    }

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
