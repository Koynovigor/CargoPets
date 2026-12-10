use super::events::MESSAGE;
use super::*;
use crate::{
    pet::ReactionInterval,
    windows::popup::{Preference, TAIL, frame_bounds, work_area},
};
use std::cell::Cell;
use windows_sys::Win32::{
    Foundation::{LRESULT, RECT},
    UI::{
        Input::KeyboardAndMouse::{IsWindowEnabled, VK_ESCAPE},
        WindowsAndMessaging::{GW_OWNER, WA_INACTIVE, WM_ACTIVATE, WM_CLOSE, WM_KEYDOWN},
    },
};
use windows_sys::Win32::{
    System::Threading::GetCurrentThreadId,
    UI::{
        Controls::TBM_GETTHUMBRECT,
        Input::KeyboardAndMouse::{
            GetActiveWindow, GetCapture, GetFocus, SetActiveWindow, VK_RIGHT, VK_SPACE, VK_TAB,
        },
        WindowsAndMessaging::{
            BM_CLICK, CWPSTRUCT, CallNextHookEx, FindWindowExW, GetClientRect,
            GetLayeredWindowAttributes, GetWindowRect, GetWindowTextW, IsWindowVisible, PM_REMOVE,
            PeekMessageW, SetWindowsHookExW, UnhookWindowsHookEx, WH_CALLWNDPROC, WM_CANCELMODE,
            WM_GETICON, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT,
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
                    GetLayeredWindowAttributes(message.hwnd, null_mut(), &mut opacity, null_mut())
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

struct TestOwner(HWND);

impl Drop for TestOwner {
    fn drop(&mut self) {
        // SAFETY: Тест владеет окном на текущем потоке.
        unsafe { DestroyWindow(self.0) };
    }
}

fn test_owner() -> TestOwner {
    // SAFETY: Тестовый владелец создаётся на текущем потоке и освобождается после панели.
    let owner = TestOwner(unsafe {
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

fn test_quick_settings() -> Content {
    Content::QuickSettings { size: Size::NORMAL }
}

fn open_full_settings(owner: HWND) -> Panel {
    Panel::open_main(
        owner,
        Frame {
            origin: Point::new(0, 0),
            size: Size::NORMAL,
            pose: crate::pet::Pose::Idle,
            mirrored: false,
        },
        test_settings(),
        IconVariant::Amber,
    )
    .unwrap()
}

#[test]
fn pet_settings_tab_order_offers_size_hide_restart_and_return_to_activities() {
    let owner = test_owner();
    let panel = Panel::open(
        owner.0,
        Point::new(0, 0),
        test_quick_settings(),
        IconVariant::Amber,
    )
    .unwrap();

    // SAFETY: Тест работает с фокусом и контролами своего GUI-потока.
    unsafe {
        let size = GetFocus();
        for (index, label) in [
            resource!(wide HIDE),
            resource!(wide RESTART),
            resource!(wide NAV_ACTIVITIES),
        ]
        .into_iter()
        .enumerate()
        {
            assert!(panel.handle_navigation(&MSG {
                hwnd: GetFocus(),
                message: WM_KEYDOWN,
                wParam: VK_TAB as WPARAM,
                ..MSG::default()
            }));
            let expected = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), label);
            assert!(!expected.is_null());
            assert_eq!(GetFocus(), expected);
            if index < 2 {
                SendMessageW(expected, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
                SendMessageW(expected, WM_KEYUP, VK_SPACE as WPARAM, 0);
                let mut queued = MSG::default();
                assert_ne!(
                    PeekMessageW(&mut queued, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                    0
                );
                assert!(matches!(
                    (index == 0, panel.event(&queued)),
                    (true, Some(Event::ToggleVisibility)) | (false, Some(Event::Restart))
                ));
            }
        }
        panel.handle_navigation(&MSG {
            hwnd: GetFocus(),
            message: WM_KEYDOWN,
            wParam: VK_TAB as WPARAM,
            ..MSG::default()
        });
        assert_eq!(GetFocus(), size);
    }
}

#[test]
fn full_settings_can_lose_focus_and_close_without_closing_the_pet() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);

    // SAFETY: Все окна и очередь принадлежат текущему потоку.
    unsafe {
        let mut queued = MSG::default();
        SendMessageW(panel.hwnd, WM_ACTIVATE, WA_INACTIVE as WPARAM, 0);
        assert_eq!(
            PeekMessageW(&mut queued, null_mut(), MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        assert_ne!(IsWindowVisible(panel.hwnd), 0);
        SendMessageW(panel.hwnd, WM_CLOSE, 0, 0);
        assert_ne!(
            PeekMessageW(&mut queued, null_mut(), MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        assert!(matches!(panel.event(&queued), Some(Event::Dismiss)));
        drop(panel);
        assert_ne!(
            windows_sys::Win32::UI::WindowsAndMessaging::IsWindow(owner.0),
            0
        );
    }
}

#[test]
fn settings_exposes_the_update_button() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);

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
            PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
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
            PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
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
        test_quick_settings(),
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
        test_quick_settings(),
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
        panel
            .replace(test_quick_settings(), IconVariant::Amber)
            .unwrap();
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
    panel
        .replace(test_quick_settings(), IconVariant::Amber)
        .unwrap();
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
    let dimensions = pages.page(&test_quick_settings()).dimensions;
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
        .set_activity_status(resource!(LEAF_UNAVAILABLE))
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
        test_quick_settings(),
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
    let panel = open_full_settings(owner.0);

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
            while PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE) != 0 {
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
    let panel = open_full_settings(owner.0);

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
    panel
        .replace(test_quick_settings(), IconVariant::Amber)
        .unwrap();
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
    let mut panel = open_full_settings(owner.0);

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
            PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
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
            PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        assert!(matches!(panel.event(&queued), Some(Event::ToggleIcon)));
    }
}
