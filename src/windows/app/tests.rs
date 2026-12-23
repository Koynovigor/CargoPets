use std::ptr::null_mut;

use super::*;
use crate::{
    pet::{Frame, Monitor, PetCommand, Season, Size, Speech},
    windows::{
        art::Surface,
        brand::IconVariant,
        menu::{Content, Event},
        plush::Character,
        popup, speech, tray,
    },
};
use windows_sys::Win32::UI::{
    Input::KeyboardAndMouse::GetActiveWindow,
    WindowsAndMessaging::{
        BM_CLICK, FindWindowExW, FindWindowW, GetWindowRect, IsWindow, PM_REMOVE, PeekMessageW,
        PostMessageW, SendMessageW, WM_LBUTTONUP,
    },
};
use windows_sys::Win32::{
    Foundation::{LPARAM, RECT},
    UI::WindowsAndMessaging::{MSG, WM_APP, WM_CONTEXTMENU, WM_INPUT},
};
use windows_sys::w;

#[test]
fn changing_local_time_requests_a_calendar_refresh_even_for_a_hidden_pet() {
    let owner = Window::new(Point::new(0, 0), Size::NORMAL).unwrap();
    let mut next = MSG::default();
    // SAFETY: Посылаем владельцу безадресное уведомление и читаем его очередь на том же потоке.
    unsafe {
        SendMessageW(
            owner.0,
            windows_sys::Win32::UI::WindowsAndMessaging::WM_TIMECHANGE,
            0,
            0,
        );
        assert_ne!(
            PeekMessageW(
                &mut next,
                owner.0,
                window::CALENDAR_CHANGED,
                window::CALENDAR_CHANGED,
                PM_REMOVE
            ),
            0
        );
    }
}

#[test]
fn an_explicit_party_handles_escape_and_leaves_other_keys_alone() {
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::{VK_ESCAPE, VK_SPACE},
        WindowsAndMessaging::{IsWindowVisible, WM_KEYDOWN},
    };
    let origin = Point::new(150, 404);
    let owner = Window::new(origin, Size::NORMAL).unwrap();
    let desktop = Desktop::new(
        Monitor::new(Point::new(0, 0), Point::new(800, 600), 560),
        vec![],
        vec![],
    );
    let mut pet = Pet::new(origin, Point::new(4, 4), Size::NORMAL, desktop);
    let season = Season::local(2031, 12, 30, Duration::from_secs(3600));
    pet.update(Action::SetSeason(season), Duration::ZERO);
    let character = Character::default();
    let mut display = Presentation::new(owner.0, &pet.view(Duration::ZERO), character).unwrap();
    // SAFETY: Окно проверяется на том же потоке до освобождения владельца.
    let visible = || unsafe { IsWindowVisible(owner.0) != 0 };
    let key = |code: u16| MSG {
        hwnd: owner.0,
        message: WM_KEYDOWN,
        wParam: code as usize,
        ..Default::default()
    };
    assert!(visible());
    assert!(!display.cancelled(&key(VK_ESCAPE)));

    let start = Duration::from_millis(100);
    pet.update(Action::Command(PetCommand::Celebrate), start);
    let party = pet.view(start);
    display.decorate(&party, character).unwrap();
    display.present(owner.0, &party, character).unwrap();
    assert!(!visible());
    assert!(!display.cancelled(&key(VK_SPACE)));
    assert!(display.cancelled(&key(VK_ESCAPE)));

    let stop = Duration::from_millis(150);
    pet.update(Action::EndScene, stop);
    let solo = pet.view(stop);
    display.decorate(&solo, character).unwrap();
    display.present(owner.0, &solo, character).unwrap();
    assert!(visible());
    assert!(!display.cancelled(&key(VK_ESCAPE)));
}

#[test]
fn queued_session_input_does_not_postpone_a_due_random_reaction() {
    let frame_origin = Point::new(150, 744);
    let window = Window::new(frame_origin, Size::NORMAL).unwrap();
    let mut usage = UsageInput::new(window.0).unwrap();
    let desktop = || {
        Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(1000, 940), 900),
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
    let epoch = Instant::now() - deadline;
    let now = update_due_usage(&mut pet, &mut usage, epoch);
    pet.update(Action::SetDesktop(desktop()), now);
    let view = pet.view(now + Duration::from_millis(100));
    assert!(view.frame.pose != crate::pet::Pose::Idle || view.speech.is_some());
    pet.update(Action::Tick, now + Duration::from_secs(20));
    assert_eq!(pet.wake_at(), Some(now + deadline));
}

#[test]
fn both_reminders_have_distinct_nonempty_captions() {
    let stretch = speech::reminder(Speech::Stretch);
    let eyes = speech::reminder(Speech::RestEyes);
    assert!(!stretch.trim().is_empty() && !eyes.trim().is_empty());
    assert_ne!(stretch, eyes);
}

#[test]
fn a_reminder_bubble_appears_above_the_pet_without_stealing_focus_and_clears() {
    let origin = starting_position(Size::NORMAL).unwrap();
    let owner = Window::new(origin, Size::NORMAL).unwrap();
    let frame = Frame {
        origin,
        pose: crate::pet::Pose::Idle,
        blend: None,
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
        Some(speech::reminder(Speech::Stretch)),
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
    let visible_top = surface.visible_bounds(frame).unwrap().top;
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
        Some(speech::reminder(Speech::Stretch)),
        None,
        false,
    )
    .unwrap();
    // SAFETY: Реплика уже показана, RECT доступен для записи.
    unsafe { assert_ne!(GetWindowRect(hwnd, &mut bounds), 0) };
    let visible_top = surface.visible_bounds(large).unwrap().top;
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
        blend: None,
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
            Some(line),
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

#[test]
fn dispatching_a_change_in_a_nested_message_loop_allows_future_refreshes() {
    let window = Window::new(Point::new(0, 0), Size::NORMAL).unwrap();
    let _watch = desktop::Watch::new(window.0).unwrap();
    let receive_change = || {
        let mut message = MSG::default();
        // SAFETY: MSG доступна для записи, фильтр выбирает уведомления этого окна.
        unsafe {
            PeekMessageW(
                &mut message,
                window.0,
                desktop::CHANGED,
                desktop::CHANGED,
                PM_REMOVE,
            ) != 0
        }
    };
    desktop::invalidate();
    assert!(receive_change());
    // SAFETY: Сообщение передаёт только код и не требует данных в wparam или lparam.
    unsafe { SendMessageW(window.0, desktop::CHANGED, 0, 0) };
    desktop::invalidate();
    assert!(receive_change());
}

#[test]
fn a_bubble_near_the_top_edge_leaves_the_context_menu_accessible() {
    let work = popup::work_area(Point::new(0, 0)).unwrap();
    let origin = Point::new(work.left + 5, work.top + 5);
    let owner = Window::new(origin, Size::NORMAL).unwrap();
    let frame = Frame {
        origin,
        pose: crate::pet::Pose::Idle,
        blend: None,
        size: Size::NORMAL,
        mirrored: false,
    };
    let panel = Panel::open_for_pet(owner.0, frame, IconVariant::Amber, None).unwrap();
    let mut bubble = None;
    let mut surface = Surface::new().unwrap();
    speech::Bubble::sync(
        &mut bubble,
        owner.0,
        &mut surface,
        frame,
        Some(speech::reminder(Speech::RestEyes)),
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
    let mut panel = Panel::open_for_pet(
        owner.0,
        Frame {
            origin,
            pose: crate::pet::Pose::Idle,
            blend: None,
            size: Size::NORMAL,
            mirrored: false,
        },
        IconVariant::Amber,
        None,
    )
    .unwrap();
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
            Content::QuickSettings { size: Size::NORMAL },
            IconVariant::Amber,
        )
        .unwrap();
    let new_frame = Frame {
        origin: Point::new(origin.x - 100, origin.y - 90),
        size: Size::from_percent(150),
        pose: crate::pet::Pose::Idle,
        blend: None,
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
    let panel = Panel::open_for_pet(
        owner.0,
        Frame {
            origin: Point::new(0, 0),
            pose: crate::pet::Pose::Idle,
            blend: None,
            size: Size::NORMAL,
            mirrored: false,
        },
        IconVariant::Amber,
        None,
    )
    .unwrap();
    // SAFETY: Меню и очередь сообщений принадлежат текущему потоку.
    unsafe {
        let menu = GetActiveWindow();
        assert!(!menu.is_null());
        for label in [
            resource!(wide FEED),
            resource!(wide SLEEP),
            resource!(wide WINDOW_JUMP),
            resource!(wide FOOD_HUNT),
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
        let settings = FindWindowExW(menu, null_mut(), w!("BUTTON"), resource!(wide NAV_SETTINGS));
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
