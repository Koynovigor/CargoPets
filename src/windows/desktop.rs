use std::{cell::Cell, io, mem::size_of, ptr::null_mut};

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, POINT, RECT},
        Graphics::{
            Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
            Gdi::{
                EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTOPRIMARY,
                MONITORINFO, MonitorFromPoint,
            },
        },
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            WindowsAndMessaging::{
                CHILDID_SELF, EVENT_OBJECT_CLOAKED, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY,
                EVENT_OBJECT_HIDE, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_REORDER,
                EVENT_OBJECT_SHOW, EVENT_OBJECT_UNCLOAKED, EVENT_SYSTEM_DESKTOPSWITCH,
                EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
                EnumWindows, GA_ROOT, GWL_EXSTYLE, GetAncestor, GetClassNameW, GetWindowLongW,
                GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, OBJID_WINDOW,
                PostMessageW, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_APP,
                WS_EX_TOOLWINDOW,
            },
        },
    },
    core::BOOL,
};

use crate::pet::{Desktop, Ledge, Monitor, Point};

use super::last_error;

/// Сообщение окну питомца о необходимости обновить опоры.
pub(super) const CHANGED: u32 = WM_APP + 5;

thread_local! {
    static TARGET: Cell<Option<(HWND, bool)>> = const { Cell::new(None) };
}

/// Подписка на изменения окон, привязанная к потоку окна питомца.
pub(super) struct Watch(Vec<HWINEVENTHOOK>);

impl Watch {
    /// Подписывается на события рабочего стола и направляет их в очередь `hwnd`.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если подписка на события Windows недоступна.
    pub(super) fn new(hwnd: HWND) -> io::Result<Self> {
        let mut watch = Self(Vec::new());
        TARGET.set(Some((hwnd, false)));
        for (first, last) in [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_SYSTEM_DESKTOPSWITCH, EVENT_SYSTEM_DESKTOPSWITCH),
            (EVENT_OBJECT_CREATE, EVENT_OBJECT_LOCATIONCHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ] {
            // SAFETY: Обработчик статический и вызывается в цикле сообщений этого потока.
            let hook = unsafe {
                SetWinEventHook(
                    first,
                    last,
                    null_mut(),
                    Some(window_event),
                    0,
                    0,
                    WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
                )
            };
            if hook.is_null() {
                return Err(last_error("SetWinEventHook"));
            }
            watch.0.push(hook);
        }
        Ok(watch)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        TARGET.set(None);
        for &hook in &self.0 {
            // SAFETY: Подписка зарегистрирована на текущем потоке и снимается один раз.
            unsafe { UnhookWinEvent(hook) };
        }
    }
}

/// Ставит одно уведомление об изменении опор до обработки очереди.
pub(super) fn invalidate() {
    if let Some((hwnd, false)) = TARGET.get() {
        // SAFETY: Подписка живёт внутри времени жизни окна и сообщение содержит только код.
        if unsafe { PostMessageW(hwnd, CHANGED, 0, 0) } != 0 {
            TARGET.set(Some((hwnd, true)));
        }
    }
}

/// Разрешает поставить в очередь следующее изменение после получения `CHANGED`.
pub(super) fn acknowledge() {
    if let Some((hwnd, _)) = TARGET.get() {
        TARGET.set(Some((hwnd, false)));
    }
}

unsafe extern "system" fn window_event(
    _: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if event == EVENT_SYSTEM_DESKTOPSWITCH {
        invalidate();
        return;
    }
    if hwnd.is_null() || object != OBJID_WINDOW || child != CHILDID_SELF as i32 {
        return;
    }
    match event {
        EVENT_OBJECT_DESTROY => invalidate(),
        EVENT_SYSTEM_FOREGROUND
        | EVENT_SYSTEM_MINIMIZESTART
        | EVENT_SYSTEM_MINIMIZEEND
        | EVENT_OBJECT_CREATE
        | EVENT_OBJECT_HIDE
        | EVENT_OBJECT_SHOW
        | EVENT_OBJECT_REORDER
        | EVENT_OBJECT_LOCATIONCHANGE
        | EVENT_OBJECT_CLOAKED
        | EVENT_OBJECT_UNCLOAKED => {
            // SAFETY: GetAncestor принимает системный HWND и возвращает null для исчезнувшего окна.
            if unsafe { GetAncestor(hwnd, GA_ROOT) } == hwnd {
                invalidate();
            }
        }
        _ => {}
    }
}

/// Считывает рабочие области и открытые верхние кромки окон на текущем рабочем столе.
///
/// # Errors
///
/// Возвращает ошибку, если Windows не может перечислить окна или определить основной монитор.
pub(super) fn snapshot() -> io::Result<Desktop> {
    // SAFETY: Начало координат принадлежит основному монитору.
    let primary = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) };
    let floor = work_area(primary).ok_or_else(|| last_error("GetMonitorInfoW"))?;

    let mut monitors = Vec::<HMONITOR>::new();
    // SAFETY: EnumDisplayMonitors синхронно передаёт указатель на живой вектор в collect_monitor.
    if unsafe {
        EnumDisplayMonitors(
            null_mut(),
            std::ptr::null(),
            Some(collect_monitor),
            (&raw mut monitors) as LPARAM,
        )
    } == 0
    {
        return Err(last_error("EnumDisplayMonitors"));
    }
    let other = monitors
        .into_iter()
        .filter(|&monitor| monitor != primary)
        .filter_map(work_area)
        .collect();
    Ok(Desktop::new(
        floor,
        other,
        exposed_tops(&window_frames(std::process::id())?),
    ))
}

fn work_area(handle: HMONITOR) -> Option<Monitor> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: info доступна для записи и содержит размер структуры MONITORINFO.
    if unsafe { GetMonitorInfoW(handle, &mut info) } == 0 {
        return None;
    }
    monitor_from_info(&info)
}

fn monitor_from_info(info: &MONITORINFO) -> Option<Monitor> {
    let bounds = info.rcMonitor;
    let floor = info.rcWork.bottom.min(bounds.bottom);
    (bounds.left < bounds.right && bounds.top < floor).then(|| {
        Monitor::new(
            Point::new(bounds.left, bounds.top),
            Point::new(bounds.right, bounds.bottom),
            floor,
        )
    })
}

unsafe extern "system" fn collect_monitor(
    monitor: HMONITOR,
    _: HDC,
    _: *mut RECT,
    data: LPARAM,
) -> BOOL {
    // SAFETY: snapshot передаёт исключительный доступ к живому вектору на время перечисления.
    let monitors = unsafe { &mut *(data as *mut Vec<HMONITOR>) };
    monitors.push(monitor);
    1
}

struct WindowFrames {
    exclude_process: u32,
    frames: Vec<WindowFrame>,
}

struct WindowFrame {
    bounds: RECT,
    supports_pet: bool,
}

fn window_frames(exclude_process: u32) -> io::Result<Vec<WindowFrame>> {
    let mut windows = WindowFrames {
        exclude_process,
        frames: Vec::new(),
    };
    // SAFETY: EnumWindows перечисляет окна синхронно, windows живёт до конца вызова.
    if unsafe { EnumWindows(Some(collect_window), (&raw mut windows) as LPARAM) } == 0 {
        return Err(last_error("EnumWindows"));
    }
    Ok(windows.frames)
}

unsafe extern "system" fn collect_window(hwnd: HWND, data: LPARAM) -> BOOL {
    // SAFETY: window_frames передаёт исключительный доступ к WindowFrames на время перечисления.
    let windows = unsafe { &mut *(data as *mut WindowFrames) };
    if let Some(frame) = window_frame(hwnd, windows.exclude_process) {
        windows.frames.push(frame);
    }
    1
}

fn window_frame(hwnd: HWND, exclude_process: u32) -> Option<WindowFrame> {
    let mut process = 0;
    // SAFETY: Все запросы допускают исчезновение окна, process доступна для записи.
    if unsafe {
        IsWindowVisible(hwnd) == 0
            || IsIconic(hwnd) != 0
            || GetWindowThreadProcessId(hwnd, &mut process) == 0
            || process == exclude_process
    } {
        return None;
    }
    let mut class = [0u16; 256];
    // SAFETY: Буфер вмещает указанное число кодовых единиц UTF-16.
    let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) } as usize;
    if len == 0
        || [
            "Progman",
            "WorkerW",
            "Shell_TrayWnd",
            "Shell_SecondaryTrayWnd",
        ]
        .iter()
        .any(|name| class[..len].iter().copied().eq(name.encode_utf16()))
    {
        return None;
    }

    // SAFETY: GetWindowLongW читает расширенный стиль по HWND.
    let tool = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32 & WS_EX_TOOLWINDOW != 0;
    let menu = class[..len].iter().copied().eq("#32768".encode_utf16());
    let mut cloaked = 0u32;
    let mut frame = RECT::default();
    // SAFETY: Тип и размер каждого буфера соответствуют запрашиваемому атрибуту DWM.
    unsafe {
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        ) >= 0
            && cloaked != 0
        {
            return None;
        }
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut frame).cast(),
            size_of::<RECT>() as u32,
        ) < 0
            && GetWindowRect(hwnd, &mut frame) == 0
        {
            return None;
        }
    }
    (frame.left < frame.right && frame.top < frame.bottom).then_some(WindowFrame {
        bounds: frame,
        supports_pet: !tool && !menu,
    })
}

fn exposed_tops(frames: &[WindowFrame]) -> Vec<Ledge> {
    let mut ledges = Vec::new();
    let mut covers = Vec::<&RECT>::new();
    for (index, window) in frames.iter().enumerate() {
        if !window.supports_pet {
            continue;
        }
        let frame = window.bounds;
        // EnumWindows перечисляет окна сверху вниз по Z-порядку.
        covers.clear();
        covers.extend(
            frames[..index]
                .iter()
                .map(|window| &window.bounds)
                .filter(|cover| {
                    (cover.top..cover.bottom).contains(&frame.top)
                        && cover.left < frame.right
                        && cover.right > frame.left
                }),
        );
        covers.sort_unstable_by_key(|cover| cover.left);
        let mut left = frame.left;
        for cover in &covers {
            if left < cover.left {
                ledges.push(Ledge::new(left, cover.left, frame.top));
            }
            left = left.max(cover.right);
        }
        if left < frame.right {
            ledges.push(Ledge::new(left, frame.right, frame.top));
        }
    }
    ledges
}

#[cfg(test)]
mod tests {
    use std::{
        process::Command,
        ptr::null,
        time::{Duration, Instant},
    };

    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, DestroyWindow, MSG, PM_REMOVE, PeekMessageW, SW_HIDE,
            SW_SHOWNOACTIVATE, ShowWindow, WS_EX_NOACTIVATE, WS_POPUP,
        },
        w,
    };

    use super::*;
    use crate::pet::{Action, Pet, Size};

    fn test_desktop(ledges: Vec<Ledge>) -> Desktop {
        Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(1000, 840), 800),
            Vec::new(),
            ledges,
        )
    }

    #[test]
    fn only_the_uncovered_portions_of_a_window_top_can_support_the_pet() {
        let desktop = test_desktop(exposed_tops(&[
            WindowFrame {
                bounds: RECT {
                    left: 240,
                    top: 220,
                    right: 400,
                    bottom: 450,
                },
                supports_pet: false,
            },
            WindowFrame {
                bounds: RECT {
                    left: 100,
                    top: 350,
                    right: 550,
                    bottom: 600,
                },
                supports_pet: true,
            },
        ]));
        let mut pet = Pet::new(Point::new(182, 20), Point::new(4, 4), Size::NORMAL, desktop);
        pet.update(Action::Tick, Duration::from_secs(2));
        assert_eq!(pet.view(Duration::from_secs(2)).frame.origin.y, 644);

        pet.update(Action::Press(Point::new(250, 720)), Duration::from_secs(3));
        pet.update(
            Action::Release(Point::new(200, 176)),
            Duration::from_secs(3),
        );
        pet.update(Action::Tick, Duration::from_secs(5));
        assert_eq!(pet.view(Duration::from_secs(5)).frame.origin.y, 194);
    }

    #[test]
    fn docked_app_bars_keep_the_window_top_and_vertical_drop_reachable() {
        let monitor = monitor_from_info(&MONITORINFO {
            rcMonitor: RECT {
                left: 0,
                top: 0,
                right: 1000,
                bottom: 850,
            },
            rcWork: RECT {
                left: 40,
                top: 50,
                right: 1000,
                bottom: 800,
            },
            ..MONITORINFO::default()
        })
        .unwrap();
        let desktop = Desktop::new(monitor, Vec::new(), vec![Ledge::new(120, 300, 50)]);
        let mut pet = Pet::new(
            Point::new(100, -116),
            Point::new(4, 4),
            Size::NORMAL,
            desktop,
        );
        pet.update(Action::Tick, Duration::from_secs(2));
        assert_eq!(
            pet.view(Duration::from_secs(2)).frame.origin,
            Point::new(100, -106)
        );

        pet.update(Action::Press(Point::new(168, 48)), Duration::from_secs(3));
        pet.update(Action::Release(Point::new(20, 200)), Duration::from_secs(3));
        pet.update(Action::Tick, Duration::from_secs(5));
        assert_eq!(
            pet.view(Duration::from_secs(5)).frame.origin,
            Point::new(-48, 644)
        );
    }

    struct TestWindow(HWND);

    impl Drop for TestWindow {
        fn drop(&mut self) {
            // SAFETY: Тест создал окно на текущем потоке.
            unsafe { DestroyWindow(self.0) };
        }
    }

    fn test_window() -> TestWindow {
        // SAFETY: Системный класс STATIC зарегистрирован, передаваемые строки статические.
        let window = TestWindow(unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                w!("STATIC"),
                w!(""),
                WS_POPUP,
                -8000,
                300,
                200,
                180,
                null_mut(),
                null_mut(),
                null_mut(),
                null(),
            )
        });
        assert!(!window.0.is_null());
        window
    }

    fn receive_change(window: &TestWindow) -> bool {
        let mut message = MSG::default();
        // SAFETY: MSG доступна для записи, фильтр выбирает уведомления тестового окна.
        unsafe { PeekMessageW(&mut message, window.0, CHANGED, CHANGED, PM_REMOVE) != 0 }
    }

    #[test]
    fn dispatching_a_change_in_a_nested_message_loop_allows_future_refreshes() {
        let window = test_window();
        let _watch = Watch::new(window.0).unwrap();
        invalidate();
        assert!(receive_change(&window));
        // SAFETY: Сообщение передаёт только код и не требует данных в wparam или lparam.
        unsafe { super::super::window_proc(window.0, CHANGED, 0, 0) };
        invalidate();
        assert!(receive_change(&window));
    }

    #[test]
    fn an_external_window_change_reaches_the_pet_message_queue() {
        const EVENT_SOURCE: &str = "CARGOPETS_TEST_EVENT_SOURCE";
        let window = test_window();
        if std::env::var_os(EVENT_SOURCE).is_some() {
            // SAFETY: Тестовое окно живёт на текущем потоке.
            unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
            return;
        }

        let _watch = Watch::new(window.0).unwrap();
        let child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "windows::desktop::tests::an_external_window_change_reaches_the_pet_message_queue",
            ])
            .env(EVENT_SOURCE, "1")
            .output()
            .unwrap();
        assert!(child.status.success(), "{child:?}");
        let deadline = Instant::now() + Duration::from_secs(2);
        while !receive_change(&window) {
            assert!(
                Instant::now() < deadline,
                "external WinEvents should wake the window"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn a_hidden_native_window_no_longer_supports_the_pet() {
        let window = test_window();
        let layout = || {
            let frames: Vec<_> = window_frame(window.0, 0).into_iter().collect();
            Desktop::new(
                Monitor::new(Point::new(-9000, 0), Point::new(-7000, 840), 800),
                Vec::new(),
                exposed_tops(&frames),
            )
        };
        // SAFETY: Тестовое окно живёт на текущем потоке.
        unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
        let mut pet = Pet::new(
            Point::new(-7970, 20),
            Point::new(4, 4),
            Size::NORMAL,
            layout(),
        );
        pet.update(Action::Tick, Duration::from_secs(2));
        assert_eq!(pet.view(Duration::from_secs(2)).frame.origin.y, 144);

        // SAFETY: Тестовое окно живёт на текущем потоке.
        unsafe { ShowWindow(window.0, SW_HIDE) };
        pet.update(Action::SetDesktop(layout()), Duration::from_secs(3));
        pet.update(Action::Tick, Duration::from_secs(5));
        let view = pet.view(Duration::from_secs(5));
        assert_eq!(view.frame.origin.y, 644);
        assert!(!view.needs_timer);
    }
}
