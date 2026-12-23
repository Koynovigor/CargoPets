use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    io,
    mem::size_of,
    ops::Range,
    ptr::null_mut,
};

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
                WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
            },
        },
    },
    core::BOOL,
};

use crate::text::resource;

use crate::pet::{Desktop, Ledge, Monitor, Point, WindowId};

use super::last_error;

/// Сообщение окну питомца о необходимости обновить опоры.
pub(super) const CHANGED: u32 = WM_APP + 5;

thread_local! {
    static TARGET: Cell<Option<(HWND, bool)>> = const { Cell::new(None) };
    static WINDOW_IDS: RefCell<WindowIds> = RefCell::new(WindowIds::default());
}

#[derive(Default)]
struct WindowIds {
    next: u64,
    observed: HashMap<HWND, (u32, u32, WindowId)>,
}

impl WindowIds {
    fn observe(&mut self, hwnd: HWND, process: u32, thread: u32) -> WindowId {
        if let Some(&(last_process, last_thread, id)) = self.observed.get(&hwnd)
            && (process, thread) == (last_process, last_thread)
        {
            return id;
        }

        let id = WindowId::new(self.next);
        self.next += 1;
        self.observed.insert(hwnd, (process, thread, id));
        id
    }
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
                return Err(last_error(resource!(OP_WATCH_WINDOWS)));
            }
            watch.0.push(hook);
        }
        Ok(watch)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        TARGET.set(None);
        WINDOW_IDS.with_borrow_mut(|ids| ids.observed.clear());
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
        EVENT_OBJECT_DESTROY => {
            // Событие может прийти после освобождения HWND, когда сведения об окне уже недоступны.
            WINDOW_IDS.with_borrow_mut(|ids| ids.observed.remove(&hwnd));
            invalidate();
        }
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
    let floor = work_area(primary).ok_or_else(|| last_error(resource!(OP_MONITOR_INFO)))?;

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
        return Err(last_error(resource!(OP_ENUM_MONITORS)));
    }
    let other = monitors
        .into_iter()
        .filter(|&monitor| monitor != primary)
        .filter_map(work_area)
        .collect();
    let frames = window_frames(std::process::id())?;
    Ok(Desktop::new(floor, other, exposed_tops(&frames)))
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
        .with_work_bounds(
            Point::new(info.rcWork.left, info.rcWork.top),
            Point::new(info.rcWork.right, floor),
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
    support: Option<WindowId>,
}

fn window_frames(exclude_process: u32) -> io::Result<Vec<WindowFrame>> {
    let mut windows = WindowFrames {
        exclude_process,
        frames: Vec::new(),
    };
    // SAFETY: EnumWindows перечисляет окна синхронно, windows живёт до конца вызова.
    if unsafe { EnumWindows(Some(collect_window), (&raw mut windows) as LPARAM) } == 0 {
        return Err(last_error(resource!(OP_ENUM_WINDOWS)));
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
    // SAFETY: Оба запроса допускают, что окно уже исчезло.
    if unsafe { IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 } {
        return None;
    }
    let mut process = 0;
    // SAFETY: HWND получен при перечислении, process доступна для записи.
    let thread = unsafe { GetWindowThreadProcessId(hwnd, &mut process) };
    if thread == 0 || process == exclude_process {
        return None;
    }
    let mut class = [0u16; 256];
    // SAFETY: Буфер вмещает указанное число кодовых единиц UTF-16.
    let len = unsafe { GetClassNameW(hwnd, class.as_mut_ptr(), class.len() as i32) } as usize;
    let has_class = |name: &str| class[..len].iter().copied().eq(name.encode_utf16());
    if len == 0 || has_class("Progman") || has_class("WorkerW") {
        return None;
    }

    let taskbar = has_class("Shell_TrayWnd") || has_class("Shell_SecondaryTrayWnd");
    // SAFETY: HWND получен при перечислении, запрос стиля принимает этот дескриптор.
    let style = unsafe { GetWindowLongW(hwnd, GWL_EXSTYLE) } as u32;
    let click_through_layer = WS_EX_LAYERED | WS_EX_TRANSPARENT;
    if !taskbar && style & click_through_layer == click_through_layer {
        return None;
    }
    let tool = style & WS_EX_TOOLWINDOW != 0;
    let menu = has_class("#32768");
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
        if (taskbar
            || DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS as u32,
                (&raw mut frame).cast(),
                size_of::<RECT>() as u32,
            ) < 0)
            && GetWindowRect(hwnd, &mut frame) == 0
        {
            return None;
        }
    }
    (frame.left < frame.right && frame.top < frame.bottom).then(|| WindowFrame {
        bounds: frame,
        support: (taskbar || (!tool && !menu))
            .then(|| WINDOW_IDS.with_borrow_mut(|ids| ids.observe(hwnd, process, thread))),
    })
}

fn exposed_tops(frames: &[WindowFrame]) -> Vec<Ledge> {
    let mut ledges = Vec::new();
    let mut covers = Vec::new();
    for (index, window) in frames.iter().enumerate() {
        let Some(id) = window.support else {
            continue;
        };
        let frame = window.bounds;
        let origin = Point::new(frame.left, frame.top);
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
                })
                .map(|cover| cover.left..cover.right),
        );
        for_each_exposed(frame.left..frame.right, &mut covers, |range| {
            ledges.push(Ledge::for_window(
                range.start,
                range.end,
                origin,
                frame.right,
                id,
            ));
        });
    }
    ledges
}

fn for_each_exposed(
    bounds: Range<i32>,
    covers: &mut [Range<i32>],
    mut expose: impl FnMut(Range<i32>),
) {
    covers.sort_unstable_by_key(|cover| cover.start);
    let mut start = bounds.start;
    for cover in covers {
        if start < cover.start {
            expose(start..cover.start);
        }
        start = start.max(cover.end);
    }
    if start < bounds.end {
        expose(start..bounds.end);
    }
}

#[cfg(test)]
mod tests {
    use std::{
        process::Command,
        ptr::null,
        time::{Duration, Instant},
    };

    use windows_sys::{
        Win32::{
            System::LibraryLoader::GetModuleHandleW,
            UI::WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, MSG, PM_REMOVE, PeekMessageW,
                RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOSIZE,
                SWP_NOZORDER, SetWindowLongW, SetWindowPos, ShowWindow, UnregisterClassW,
                WNDCLASSW, WS_EX_NOACTIVATE, WS_POPUP,
            },
        },
        w,
    };

    use super::*;
    use crate::pet::{Action, Pet, PetCommand, Size};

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
                support: None,
            },
            WindowFrame {
                bounds: RECT {
                    left: 100,
                    top: 350,
                    right: 550,
                    bottom: 600,
                },
                support: Some(WindowId::new(1)),
            },
        ]));
        let open = desktop.support_at(Point::new(239, 350)).unwrap();
        assert_eq!((open.left, open.right), (100, 240));
        assert_eq!(open.window_origin, Point::new(100, 350));
        assert_eq!(open.window_right, 550);
        assert!(desktop.support_at(Point::new(240, 350)).is_none());
        assert!(desktop.translated_support(open.id, 140).is_none());
        let right = desktop.translated_support(open.id, 300).unwrap();
        assert_eq!(right.position, Point::new(400, 350));
        assert_eq!((right.left, right.right), (400, 550));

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
                top: -150,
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

    #[test]
    fn a_food_hunt_needs_enough_walkable_space_between_docked_bars() {
        let monitor = monitor_from_info(&MONITORINFO {
            rcMonitor: RECT {
                left: 0,
                top: 0,
                right: 1000,
                bottom: 850,
            },
            rcWork: RECT {
                left: 910,
                top: 50,
                right: 950,
                bottom: 800,
            },
            ..MONITORINFO::default()
        })
        .unwrap();
        let mut pet = Pet::new(
            Point::new(862, 644),
            Point::new(4, 4),
            Size::NORMAL,
            Desktop::new(monitor, Vec::new(), Vec::new()),
        );
        assert!(!pet.can_hunt_food(Duration::ZERO));
        pet.update(Action::Command(PetCommand::FoodHunt), Duration::ZERO);
        pet.update(Action::Tick, Duration::from_millis(500));
        let view = pet.view(Duration::from_millis(500));
        assert_eq!(view.frame.origin, Point::new(862, 644));
        assert!(!view.needs_timer);
        assert!(view.props.into_iter().all(|prop| prop.is_none()));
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

    fn native_window_layout(window: &TestWindow) -> Desktop {
        let frames: Vec<_> = window_frame(window.0, 0).into_iter().collect();
        Desktop::new(
            Monitor::new(Point::new(-7960, 0), Point::new(-7000, 840), 800),
            Vec::new(),
            exposed_tops(&frames),
        )
    }

    #[test]
    fn primary_and_secondary_taskbar_windows_offer_visible_support_at_the_work_boundary() {
        for class_name in [w!("Shell_TrayWnd"), w!("Shell_SecondaryTrayWnd")] {
            // SAFETY: Тест регистрирует локальный класс и создаёт собственное окно вне видимого экрана.
            unsafe {
                let instance = GetModuleHandleW(null());
                let class = WNDCLASSW {
                    lpfnWndProc: Some(DefWindowProcW),
                    hInstance: instance,
                    lpszClassName: class_name,
                    ..WNDCLASSW::default()
                };
                assert_ne!(RegisterClassW(&class), 0);
                let taskbar = TestWindow(CreateWindowExW(
                    WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    class_name,
                    w!(""),
                    WS_POPUP,
                    -8000,
                    800,
                    600,
                    30,
                    null_mut(),
                    null_mut(),
                    instance,
                    null(),
                ));
                assert!(!taskbar.0.is_null());
                ShowWindow(taskbar.0, SW_SHOWNOACTIVATE);
                assert!(
                    native_window_layout(&taskbar)
                        .support_at(Point::new(-7800, 800))
                        .is_some()
                );
                ShowWindow(taskbar.0, SW_HIDE);
                assert!(
                    native_window_layout(&taskbar)
                        .support_at(Point::new(-7800, 800))
                        .is_none()
                );
                drop(taskbar);
                assert_ne!(UnregisterClassW(class_name, instance), 0);
            }
        }
    }

    #[test]
    fn a_click_through_layer_does_not_cover_a_ledge() {
        let overlay = test_window();
        let ledge = WindowFrame {
            bounds: RECT {
                left: -7990,
                top: 350,
                right: -7830,
                bottom: 510,
            },
            support: Some(WindowId::new(700)),
        };
        let layered = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW;
        // SAFETY: Тест настраивает и показывает собственное окно на текущем потоке.
        unsafe {
            SetWindowLongW(overlay.0, GWL_EXSTYLE, layered as i32);
            ShowWindow(overlay.0, SW_SHOWNOACTIVATE);
        }
        let mut frames = vec![window_frame(overlay.0, 0).unwrap(), ledge];
        let monitor = Monitor::new(Point::new(-8100, 0), Point::new(-7000, 840), 800);
        let paws = Point::new(-7900, 350);
        let covered = Desktop::new(monitor, Vec::new(), exposed_tops(&frames));
        assert!(covered.support_at(paws).is_none());

        // SAFETY: Тест меняет расширенный стиль того же окна.
        unsafe {
            SetWindowLongW(overlay.0, GWL_EXSTYLE, (layered | WS_EX_TRANSPARENT) as i32);
        }
        frames.splice(..1, window_frame(overlay.0, 0));
        let exposed = Desktop::new(monitor, Vec::new(), exposed_tops(&frames));
        assert_eq!(exposed.support_at(paws).unwrap().id, WindowId::new(700));
    }

    #[test]
    fn a_moved_native_window_preserves_support_offset_and_clips_to_the_monitor() {
        let window = test_window();
        // SAFETY: Тестовое окно живёт на текущем потоке.
        unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
        let support = native_window_layout(&window)
            .support_at(Point::new(-7950, 300))
            .unwrap();
        assert_eq!(support.left, -7960);
        assert_eq!(support.offset_x(), 50);
        assert!(
            native_window_layout(&window)
                .support_at(Point::new(-7961, 300))
                .is_none()
        );

        // SAFETY: Тестовое окно живёт на текущем потоке, меняется только его позиция.
        assert_ne!(
            unsafe {
                SetWindowPos(
                    window.0,
                    null_mut(),
                    -7930,
                    355,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
                )
            },
            0
        );
        let moved = native_window_layout(&window)
            .translated_support(support.id, support.offset_x())
            .unwrap();
        assert_eq!(moved.position, Point::new(-7880, 355));
        assert_eq!((moved.left, moved.right), (-7930, -7730));
    }

    #[test]
    fn a_different_native_window_at_the_same_position_does_not_inherit_the_attachment() {
        let original = test_window();
        let replacement = test_window();
        // SAFETY: Оба окна живут на текущем потоке.
        unsafe { ShowWindow(original.0, SW_SHOWNOACTIVATE) };
        let feet = Point::new(-7950, 300);
        let support = native_window_layout(&original).support_at(feet).unwrap();
        drop(original);
        // SAFETY: Окно для замены живёт на текущем потоке.
        unsafe { ShowWindow(replacement.0, SW_SHOWNOACTIVATE) };
        let desktop = native_window_layout(&replacement);
        assert!(desktop.support_at(feet).is_some());
        assert!(
            desktop
                .translated_support(support.id, support.offset_x())
                .is_none()
        );
    }

    #[test]
    fn a_destroy_event_revokes_the_attachment_even_when_the_handle_is_observed_again() {
        let window = test_window();
        // SAFETY: Тестовое окно живёт на текущем потоке.
        unsafe { ShowWindow(window.0, SW_SHOWNOACTIVATE) };
        let feet = Point::new(-7950, 300);
        let support = native_window_layout(&window).support_at(feet).unwrap();

        // SAFETY: Аргументы изображают уведомление об уничтожении окна с тем же HWND.
        unsafe {
            window_event(
                null_mut(),
                EVENT_OBJECT_DESTROY,
                window.0,
                OBJID_WINDOW,
                CHILDID_SELF as i32,
                0,
                0,
            );
        }
        let desktop = native_window_layout(&window);
        assert!(desktop.support_at(feet).is_some());
        assert!(
            desktop
                .translated_support(support.id, support.offset_x())
                .is_none()
        );
    }

    fn receive_change(window: &TestWindow) -> bool {
        let mut message = MSG::default();
        // SAFETY: MSG доступна для записи, фильтр выбирает уведомления тестового окна.
        unsafe { PeekMessageW(&mut message, window.0, CHANGED, CHANGED, PM_REMOVE) != 0 }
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
