use super::events::MESSAGE;
use super::*;
use crate::{
    pet::{PetCommand, ReactionInterval},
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
            BM_CLICK, BM_GETCHECK, CWPSTRUCT, CallNextHookEx, FindWindowExW, GetClientRect,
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
        Content::Activities(None),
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

#[test]
fn pet_choices_are_named_and_reachable_by_keyboard_and_mouse_in_both_layouts() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    let mut selected = 1;
    // SAFETY: Все контролы и очередь сообщений созданы на потоке данного теста.
    unsafe {
        for width in [390, 816] {
            let [w, h] = main_extent([width, 320], design::panel_dpi(panel.hwnd)).unwrap();
            assert_ne!(
                SetWindowPos(
                    panel.hwnd,
                    null_mut(),
                    0,
                    0,
                    w,
                    h,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
                ),
                0
            );
            SetFocus(GetDlgItem(panel.hwnd, VISIBILITY));
            for number in 1..=8 {
                let label = wide(&if selected == number {
                    resource!(format PET_SELECTED, number = number)
                } else {
                    resource!(format PET_CHOICE, number = number)
                });
                let choice = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), label.as_ptr());
                assert!(!choice.is_null(), "Нет доступной кнопки {number}");
                assert!(panel.handle_navigation(&MSG {
                    hwnd: GetFocus(),
                    message: WM_KEYDOWN,
                    wParam: VK_TAB as WPARAM,
                    ..MSG::default()
                }));
                assert_eq!(GetFocus(), choice);
                let mut bounds = RECT::default();
                assert_ne!(GetWindowRect(choice, &mut bounds), 0);
                assert!(bounds.right > bounds.left && bounds.bottom > bounds.top);
                if width == 390 {
                    SendMessageW(choice, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
                    SendMessageW(choice, WM_KEYUP, VK_SPACE as WPARAM, 0);
                } else {
                    SendMessageW(choice, WM_LBUTTONDOWN, 1, (18 << 16) | 18);
                    SendMessageW(choice, WM_LBUTTONUP, 0, (18 << 16) | 18);
                }
                let mut queued = MSG::default();
                assert_ne!(
                    PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
                    0
                );
                let Some(Event::SetCharacter(kind)) = panel.event(&queued) else {
                    panic!("Не получен выбор питомца")
                };
                assert_eq!(kind as u32 + 1, number);
                panel.set_character(kind);
                selected = number;
                let mut caption = [0_u16; 128];
                let length = GetWindowTextW(choice, caption.as_mut_ptr(), caption.len() as i32);
                assert_eq!(
                    String::from_utf16_lossy(&caption[..length as usize]),
                    resource!(format PET_SELECTED, number = number)
                );
                assert_eq!(GetFocus(), choice);
            }
        }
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

fn tab_to(panel: &Panel, target: HWND, max_steps: usize) {
    assert!(!target.is_null());
    // SAFETY: GetFocus читает фокус очереди текущего потока.
    let focus = || unsafe { GetFocus() };
    for _ in 0..max_steps {
        let hwnd = focus();
        if hwnd == target {
            return;
        }
        assert!(panel.handle_navigation(&MSG {
            hwnd,
            message: WM_KEYDOWN,
            wParam: VK_TAB as WPARAM,
            ..MSG::default()
        }));
    }
    assert_eq!(focus(), target);
}

fn test_settings() -> Content {
    Content::Settings(Settings {
        character: crate::windows::plush::Character::default(),
        size: Size::NORMAL,
        reaction_interval: ReactionInterval::DEFAULT,
        reminders: Speech::ALL.map(Speech::default_settings),
        inactivity_timeout: InactivityTimeout::DEFAULT,
        inactivity_pause: true,
        notifications: true,
        new_year: None,
        language: None,
        autostart: Some(false),
        visible: true,
        update: UpdateStatus::Check,
    })
}

fn test_quick_settings() -> Content {
    Content::QuickSettings { size: Size::NORMAL }
}

fn open_full_settings(owner: HWND) -> Panel {
    open_settings(owner, test_settings())
}

fn open_settings(owner: HWND, content: Content) -> Panel {
    Panel::open_main(
        owner,
        Frame {
            origin: Point::new(0, 0),
            size: Size::NORMAL,
            pose: crate::pet::Pose::Idle,
            blend: None,
            mirrored: false,
        },
        content,
        IconVariant::Amber,
    )
    .unwrap()
}

#[test]
fn resizing_full_settings_makes_more_room_for_the_size_slider() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Окно и контролы принадлежат текущему потоку, RECT доступен для записи.
    unsafe {
        let slider = GetDlgItem(panel.hwnd, SLIDER);
        let resize = |width| {
            let [width, height] = main_extent([width, 500], design::panel_dpi(panel.hwnd)).unwrap();
            assert_ne!(
                SetWindowPos(
                    panel.hwnd,
                    null_mut(),
                    0,
                    0,
                    width,
                    height,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
                ),
                0,
            );
            let mut bounds = RECT::default();
            assert_ne!(GetClientRect(slider, &mut bounds), 0);
            bounds.right
        };
        assert!(resize(560) > resize(400));
    }
}

#[test]
fn narrow_settings_scroll_to_a_control_reached_with_tab() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Окно и фокус принадлежат текущему потоку, RECT доступны для записи.
    unsafe {
        let [width, height] = main_extent([390, 320], design::panel_dpi(panel.hwnd)).unwrap();
        assert_ne!(
            SetWindowPos(
                panel.hwnd,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0,
        );
        let language = GetDlgItem(panel.hwnd, dashboard::LANGUAGE);
        tab_to(&panel, language, 32);
        let mut viewport = RECT::default();
        let mut control = RECT::default();
        assert_ne!(GetClientRect(panel.hwnd, &mut viewport), 0);
        assert_ne!(GetWindowRect(language, &mut control), 0);
        let mut top = windows_sys::Win32::Foundation::POINT {
            x: control.left,
            y: control.top,
        };
        assert_ne!(
            windows_sys::Win32::Graphics::Gdi::ScreenToClient(panel.hwnd, &mut top),
            0
        );
        assert!(top.y >= 0);
        assert!(top.y + (control.bottom - control.top) <= viewport.bottom);
    }
}

#[test]
fn narrowing_the_window_keeps_its_focused_language_picker_visible() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Окно и фокус принадлежат текущему потоку, RECT доступны для записи.
    unsafe {
        let resize = |width, height| {
            let [width, height] =
                main_extent([width, height], design::panel_dpi(panel.hwnd)).unwrap();
            assert_ne!(
                SetWindowPos(
                    panel.hwnd,
                    null_mut(),
                    0,
                    0,
                    width,
                    height,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
                ),
                0
            );
        };
        resize(820, 712);
        let language = GetDlgItem(panel.hwnd, dashboard::LANGUAGE);
        SetFocus(language);
        let picker_is_visible = || {
            let mut window = RECT::default();
            let mut picker = RECT::default();
            assert_ne!(GetClientRect(panel.hwnd, &mut window), 0);
            assert_ne!(GetWindowRect(language, &mut picker), 0);
            let mut top = windows_sys::Win32::Foundation::POINT {
                x: picker.left,
                y: picker.top,
            };
            assert_ne!(
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(panel.hwnd, &mut top),
                0
            );
            top.y >= 0 && top.y + picker.bottom - picker.top <= window.bottom
        };
        assert!(
            picker_is_visible(),
            "список должен быть видим до изменения размера"
        );
        resize(390, 580);
        assert_eq!(GetFocus(), language);
        assert!(
            picker_is_visible(),
            "список должен остаться видим после изменения размера"
        );
    }
}

#[test]
fn scrolling_down_moves_the_controls_inside_a_short_window() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SB_PAGEDOWN, WM_VSCROLL};

    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Тест посылает запрос прокрутки от нативной полосы этого окна.
    unsafe {
        let [width, height] = main_extent([390, 320], design::panel_dpi(panel.hwnd)).unwrap();
        assert_ne!(
            SetWindowPos(
                panel.hwnd,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
        let bar = GetDlgItem(panel.hwnd, dashboard::SCROLLBAR);
        let settings = GetDlgItem(panel.hwnd, dashboard::LANGUAGE);
        let mut before = RECT::default();
        let mut after = RECT::default();
        let mut available = RECT::default();
        assert_ne!(GetClientRect(panel.hwnd, &mut available), 0);
        assert_ne!(GetWindowRect(settings, &mut before), 0);
        SendMessageW(panel.hwnd, WM_VSCROLL, SB_PAGEDOWN as WPARAM, bar as LPARAM);
        assert_ne!(GetWindowRect(settings, &mut after), 0);
        assert_eq!(after.top, before.top - available.bottom);
    }
}

const WHEEL_DOWN: WPARAM = (-120_i16 as u16 as WPARAM) << 16;
const WHEEL_UP: WPARAM = 120 << 16;

fn open_short_settings(owner: HWND) -> Panel {
    let panel = open_full_settings(owner);
    // SAFETY: Тест меняет размеры окна своего GUI-потока.
    unsafe {
        let [width, height] = main_extent([390, 320], design::panel_dpi(panel.hwnd)).unwrap();
        assert_ne!(
            SetWindowPos(
                panel.hwnd,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
    }
    panel
}

#[test]
fn wheeling_over_a_different_control_preserves_keyboard_focus() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{DispatchMessageW, WM_MOUSEWHEEL};

    let owner = test_owner();
    let panel = open_short_settings(owner.0);
    // SAFETY: Ввод направляется контролам и очереди GUI-потока теста.
    unsafe {
        let size = GetDlgItem(panel.hwnd, SLIDER);
        let interval = GetDlgItem(panel.hwnd, INTERVAL_SLIDER);
        SetFocus(size);
        assert_eq!(GetFocus(), size);
        let mut before = RECT::default();
        let mut after = RECT::default();
        assert_ne!(GetWindowRect(interval, &mut before), 0);
        let message = MSG {
            hwnd: interval,
            message: WM_MOUSEWHEEL,
            wParam: WHEEL_DOWN,
            ..MSG::default()
        };
        if !panel.handle_navigation(&message) {
            DispatchMessageW(&message);
        }
        assert_ne!(GetWindowRect(interval, &mut after), 0);
        assert!(after.top < before.top);
        assert_eq!(GetFocus(), size);
    }
}

#[test]
fn clicking_the_scrollbar_moves_the_page_without_taking_keyboard_focus() {
    use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

    let owner = test_owner();
    let panel = open_short_settings(owner.0);
    // SAFETY: Клик обрабатывает нативная полоса на потоке окна теста.
    unsafe {
        let size = GetDlgItem(panel.hwnd, SLIDER);
        let bar = GetDlgItem(panel.hwnd, dashboard::SCROLLBAR);
        SetFocus(size);
        assert_eq!(GetFocus(), size);
        let mut before = RECT::default();
        let mut after = RECT::default();
        let mut bounds = RECT::default();
        assert_ne!(GetWindowRect(size, &mut before), 0);
        assert_ne!(GetClientRect(bar, &mut bounds), 0);
        let point = ((bounds.bottom - 3) as LPARAM) << 16 | (bounds.right / 2) as LPARAM;
        // Нативный контрол ждёт отпускание кнопки в своей очереди при обработке нажатия.
        assert_ne!(PostMessageW(bar, WM_LBUTTONUP, 0, point), 0);
        SendMessageW(bar, WM_LBUTTONDOWN, 1, point);
        assert_ne!(GetWindowRect(size, &mut after), 0);
        assert!(after.top < before.top);
        assert_eq!(GetFocus(), size);
    }
}

#[test]
fn pressing_shift_does_not_jump_back_to_the_control_scrolled_out_of_view() {
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::VK_SHIFT,
        WindowsAndMessaging::{SB_BOTTOM, WM_VSCROLL},
    };

    let owner = test_owner();
    let panel = open_short_settings(owner.0);
    // SAFETY: Win32 вызывается на потоке, которому принадлежат панель и её контролы.
    unsafe {
        let size = GetDlgItem(panel.hwnd, SLIDER);
        let bar = GetDlgItem(panel.hwnd, dashboard::SCROLLBAR);
        SetFocus(size);
        SendMessageW(panel.hwnd, WM_VSCROLL, SB_BOTTOM as WPARAM, bar as LPARAM);
        let mut before = RECT::default();
        let mut after = RECT::default();
        assert_ne!(GetWindowRect(size, &mut before), 0);
        panel.handle_navigation(&MSG {
            hwnd: size,
            message: WM_KEYDOWN,
            wParam: VK_SHIFT as WPARAM,
            ..MSG::default()
        });
        assert_ne!(GetWindowRect(size, &mut after), 0);
        assert_eq!(after.top, before.top);
        assert_eq!(GetFocus(), size);
    }
}

#[test]
fn adjusting_an_offscreen_slider_with_the_keyboard_brings_it_into_view() {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::ScreenToClient,
        UI::WindowsAndMessaging::{SB_BOTTOM, WM_VSCROLL},
    };

    let owner = test_owner();
    let panel = open_short_settings(owner.0);
    // SAFETY: Тест отправляет клавишу ползунку своего GUI-потока.
    unsafe {
        let size = GetDlgItem(panel.hwnd, SLIDER);
        let bar = GetDlgItem(panel.hwnd, dashboard::SCROLLBAR);
        SetFocus(size);
        SendMessageW(panel.hwnd, WM_VSCROLL, SB_BOTTOM as WPARAM, bar as LPARAM);
        assert!(panel.handle_navigation(&MSG {
            hwnd: size,
            message: WM_KEYDOWN,
            wParam: VK_RIGHT as WPARAM,
            ..MSG::default()
        }));
        assert_eq!(SendMessageW(size, TBM_GETPOS, 0, 0), 101);
        assert_eq!(GetFocus(), size);
        let mut slider = RECT::default();
        let mut viewport = RECT::default();
        assert_ne!(GetWindowRect(size, &mut slider), 0);
        assert_ne!(GetClientRect(panel.hwnd, &mut viewport), 0);
        let mut top = POINT {
            x: slider.left,
            y: slider.top,
        };
        assert_ne!(ScreenToClient(panel.hwnd, &mut top), 0);
        assert!(top.y >= 0);
        assert!(top.y + slider.bottom - slider.top <= viewport.bottom);
    }
}

#[test]
fn keyboard_focus_on_the_scrollbar_does_not_move_the_viewport() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{SB_PAGEDOWN, WM_VSCROLL};

    let owner = test_owner();
    let panel = open_short_settings(owner.0);
    // SAFETY: Тест работает с прокруткой и фокусом нативной полосы своего окна.
    unsafe {
        let size = GetDlgItem(panel.hwnd, SLIDER);
        let bar = GetDlgItem(panel.hwnd, dashboard::SCROLLBAR);
        SendMessageW(panel.hwnd, WM_VSCROLL, SB_PAGEDOWN as WPARAM, bar as LPARAM);
        SetFocus(bar);
        assert_eq!(GetFocus(), bar);
        let mut before = RECT::default();
        let mut after = RECT::default();
        assert_ne!(GetWindowRect(size, &mut before), 0);
        panel.handle_navigation(&MSG {
            hwnd: bar,
            message: WM_KEYDOWN,
            wParam: VK_SPACE as WPARAM,
            ..MSG::default()
        });
        assert_ne!(GetWindowRect(size, &mut after), 0);
        assert_eq!(after.top, before.top);
    }
}

#[test]
fn owner_drawn_buttons_erase_to_the_dark_surface_before_painting() {
    use windows_sys::Win32::{
        Graphics::Gdi::{
            CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, FillRect, GetDC,
            GetPixel, ReleaseDC, SelectObject,
        },
        UI::WindowsAndMessaging::WM_CTLCOLORBTN,
    };

    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Тест использует отдельный битмап и освобождает его после восстановления контекста.
    unsafe {
        let screen = GetDC(null_mut());
        assert!(!screen.is_null());
        let dc = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, 12, 12);
        ReleaseDC(null_mut(), screen);
        let previous = SelectObject(dc, bitmap);
        let button = GetDlgItem(panel.hwnd, AUTOSTART);
        let brush = SendMessageW(panel.hwnd, WM_CTLCOLORBTN, dc as WPARAM, button as LPARAM);
        let sample = RECT {
            left: 0,
            top: 0,
            right: 12,
            bottom: 12,
        };
        let filled = FillRect(dc, &sample, brush as _);
        let color = GetPixel(dc, 6, 6);
        SelectObject(dc, previous);
        DeleteObject(bitmap);
        DeleteDC(dc);
        assert_ne!(filled, 0);
        assert_eq!(color, design::SURFACE);
    }
}

#[test]
fn wheeling_when_all_settings_fit_leaves_the_painted_controls_untouched() {
    use windows_sys::Win32::{
        Graphics::Gdi::UpdateWindow,
        UI::{
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                GetScrollInfo, SB_CTL, SCROLLINFO, SIF_PAGE, SIF_RANGE, WM_MOUSEWHEEL,
            },
        },
    };

    unsafe extern "system" fn observe_paint(
        control: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _: usize,
        state: usize,
    ) -> LRESULT {
        // SAFETY: Тест хранит Cell до снятия подкласса на том же потоке.
        unsafe {
            if message == WM_PAINT {
                (*(state as *const Cell<bool>)).set(true);
            }
            DefSubclassProc(control, message, wparam, lparam)
        }
    }

    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Панель и все её контролы принадлежат текущему потоку теста.
    unsafe {
        let [width, height] = main_extent([820, 900], design::panel_dpi(panel.hwnd)).unwrap();
        assert_ne!(
            SetWindowPos(
                panel.hwnd,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
        let bar = GetDlgItem(panel.hwnd, dashboard::SCROLLBAR);
        let size = GetDlgItem(panel.hwnd, SLIDER);
        let button = GetDlgItem(panel.hwnd, AUTOSTART);
        SetFocus(size);
        panel.paint_page().unwrap();
        let mut scroll = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_PAGE | SIF_RANGE,
            ..Default::default()
        };
        assert_ne!(GetScrollInfo(bar, SB_CTL, &mut scroll), 0);
        assert_eq!(scroll.nPage as i32, scroll.nMax - scroll.nMin + 1);
        let painted = Cell::new(false);
        assert_ne!(
            SetWindowSubclass(
                button,
                Some(observe_paint),
                1,
                (&raw const painted) as usize
            ),
            0
        );
        for delta in [WHEEL_DOWN, WHEEL_UP] {
            SendMessageW(size, WM_MOUSEWHEEL, delta, 0);
            UpdateWindow(button);
        }
        assert_ne!(RemoveWindowSubclass(button, Some(observe_paint), 1), 0);
        assert!(
            !painted.get(),
            "прокрутка отсутствует, кнопка уже отрисована"
        );
        assert_eq!(GetFocus(), size);
    }
}

#[test]
fn resizing_after_scrolling_keeps_the_offscreen_focused_control_out_of_view() {
    use windows_sys::Win32::{
        Foundation::POINT,
        Graphics::Gdi::ScreenToClient,
        UI::WindowsAndMessaging::{SB_BOTTOM, WM_VSCROLL},
    };

    let owner = test_owner();
    let panel = open_short_settings(owner.0);
    // SAFETY: Тест работает с прокруткой, размером и фокусом собственного окна.
    unsafe {
        let size = GetDlgItem(panel.hwnd, SLIDER);
        let bar = GetDlgItem(panel.hwnd, dashboard::SCROLLBAR);
        SetFocus(size);
        SendMessageW(panel.hwnd, WM_VSCROLL, SB_BOTTOM as WPARAM, bar as LPARAM);

        let [width, height] = main_extent([390, 360], design::panel_dpi(panel.hwnd)).unwrap();
        assert_ne!(
            SetWindowPos(
                panel.hwnd,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
        let mut rect = RECT::default();
        assert_ne!(GetWindowRect(size, &mut rect), 0);
        let mut bottom = POINT {
            x: rect.right,
            y: rect.bottom,
        };
        assert_ne!(ScreenToClient(panel.hwnd, &mut bottom), 0);
        assert!(bottom.y <= 0, "изменение высоты вернуло страницу к фокусу");
        assert_eq!(GetFocus(), size);
    }
}

#[test]
fn wheeling_over_a_slider_scrolls_settings_without_changing_the_value() {
    wheel_scrolls_settings(SLIDER, TBM_GETPOS, 100);
}

#[test]
fn wheeling_over_the_closed_language_picker_scrolls_settings_without_selecting() {
    use windows_sys::Win32::UI::WindowsAndMessaging::CB_GETCURSEL;

    wheel_scrolls_settings(dashboard::LANGUAGE, CB_GETCURSEL, 0);
}

#[test]
fn wheeling_in_the_open_language_list_leaves_the_page_and_selection_unchanged() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CB_GETCURSEL, CB_GETDROPPEDSTATE, CB_SHOWDROPDOWN, SB_BOTTOM, WM_MOUSEWHEEL, WM_VSCROLL,
    };

    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Тест открывает и закрывает список на том же GUI-потоке.
    unsafe {
        let [width, height] = main_extent([390, 320], design::panel_dpi(panel.hwnd)).unwrap();
        assert_ne!(
            SetWindowPos(
                panel.hwnd,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
        let bar = GetDlgItem(panel.hwnd, dashboard::SCROLLBAR);
        let picker = GetDlgItem(panel.hwnd, dashboard::LANGUAGE);
        assert!(!picker.is_null());
        SendMessageW(panel.hwnd, WM_VSCROLL, SB_BOTTOM as WPARAM, bar as LPARAM);
        let mut before = RECT::default();
        let mut after = RECT::default();
        assert_ne!(GetWindowRect(picker, &mut before), 0);
        SetFocus(picker);
        SendMessageW(picker, CB_SHOWDROPDOWN, 1, 0);
        assert_ne!(SendMessageW(picker, CB_GETDROPPEDSTATE, 0, 0), 0);
        assert_eq!(SendMessageW(picker, CB_GETCURSEL, 0, 0), 0);
        SendMessageW(picker, WM_MOUSEWHEEL, WHEEL_UP, 0);
        assert_ne!(SendMessageW(picker, CB_GETDROPPEDSTATE, 0, 0), 0);
        assert_eq!(SendMessageW(picker, CB_GETCURSEL, 0, 0), 0);
        assert_ne!(GetWindowRect(picker, &mut after), 0);
        assert_eq!(after.top, before.top);
        SendMessageW(picker, CB_SHOWDROPDOWN, 0, 0);
    }
}

fn wheel_scrolls_settings(id: i32, read_value: u32, expected: LRESULT) {
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_MOUSEWHEEL;

    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Тест посылает ввод своим контролам и читает их положение и значение.
    unsafe {
        let [width, height] = main_extent([390, 320], design::panel_dpi(panel.hwnd)).unwrap();
        assert_ne!(
            SetWindowPos(
                panel.hwnd,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
        let control = GetDlgItem(panel.hwnd, id);
        assert!(!control.is_null());
        SetFocus(control);
        let mut before = RECT::default();
        let mut after = RECT::default();
        assert_eq!(SendMessageW(control, read_value, 0, 0), expected);
        assert_ne!(GetWindowRect(control, &mut before), 0);
        SendMessageW(control, WM_MOUSEWHEEL, WHEEL_DOWN, 0);
        assert_eq!(SendMessageW(control, read_value, 0, 0), expected);
        assert_ne!(GetWindowRect(control, &mut after), 0);
        assert!(after.top < before.top, "колесо должно прокрутить страницу");
    }
}

#[test]
fn wheeling_in_quick_settings_leaves_the_pet_size_unchanged() {
    use windows_sys::Win32::UI::WindowsAndMessaging::WM_MOUSEWHEEL;

    let owner = test_owner();
    let panel = Panel::open(
        owner.0,
        Point::new(0, 0),
        test_quick_settings(),
        IconVariant::Amber,
    )
    .unwrap();
    // SAFETY: Сообщение получает нативный ползунок окна теста.
    unsafe {
        let slider = GetDlgItem(panel.hwnd, SLIDER);
        assert!(!slider.is_null());
        SendMessageW(slider, WM_MOUSEWHEEL, WHEEL_DOWN, 0);
        assert_eq!(SendMessageW(slider, TBM_GETPOS, 0, 0), 100);
    }
}

#[test]
fn narrow_settings_fit_the_localized_labels() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Тест измеряет клиентские области и шрифты контролов своего окна.
    unsafe {
        let dpi = design::panel_dpi(panel.hwnd);
        let [width, height] = main_extent([360, 500], dpi).unwrap();
        assert_ne!(
            SetWindowPos(
                panel.hwnd,
                null_mut(),
                0,
                0,
                width,
                height,
                SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
            ),
            0
        );
        let measure = design::Measure::new().unwrap();
        for (caption, class, padding) in [
            (resource!(MAIN_DESCRIPTION), w!("STATIC"), 0),
            (resource!(REACTION_INTERVAL), w!("STATIC"), 0),
            (resource!(REMINDER_EYES_TITLE), w!("STATIC"), 0),
            (resource!(INACTIVITY_TIMEOUT), w!("STATIC"), 0),
            (
                resource!(INACTIVITY_PAUSE),
                w!("BUTTON"),
                design::scale(26, dpi),
            ),
        ] {
            let control = FindWindowExW(panel.hwnd, null_mut(), class, wide(caption).as_ptr());
            assert!(!control.is_null(), "{caption}");
            let mut viewport = RECT::default();
            assert_ne!(GetClientRect(control, &mut viewport), 0);
            let font = SendMessageW(
                control,
                windows_sys::Win32::UI::WindowsAndMessaging::WM_GETFONT,
                0,
                0,
            ) as HFONT;
            assert!(
                measure.wrapped_height(font, caption, viewport.right - padding) <= viewport.bottom,
                "{caption}"
            );
        }
    }
}

#[test]
fn new_year_toggle_appears_only_in_season_and_takes_keyboard_and_pointer_in_both_layouts() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    let Content::Settings(mut settings) = test_settings() else {
        unreachable!()
    };
    // SAFETY: Все дочерние окна принадлежат потоку теста.
    unsafe {
        assert!(GetDlgItem(panel.hwnd, dashboard::NEW_YEAR).is_null());
        settings.new_year = Some(true);
        panel.relocalize_main(settings, IconVariant::Amber).unwrap();
        let check = FindWindowExW(
            panel.hwnd,
            null_mut(),
            w!("BUTTON"),
            resource!(wide NEW_YEAR_ENABLED),
        );
        assert!(!check.is_null());
        let measure = design::Measure::new().unwrap();
        for width in [390, 816] {
            let [w, h] = main_extent([width, 320], design::panel_dpi(panel.hwnd)).unwrap();
            assert_ne!(
                SetWindowPos(
                    panel.hwnd,
                    null_mut(),
                    0,
                    0,
                    w,
                    h,
                    SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE
                ),
                0
            );
            let last = FindWindowExW(
                panel.hwnd,
                null_mut(),
                w!("BUTTON"),
                wide(&resource!(format PET_CHOICE, number = 8)).as_ptr(),
            );
            SetFocus(last);
            assert!(panel.handle_navigation(&MSG {
                hwnd: last,
                message: WM_KEYDOWN,
                wParam: VK_TAB as WPARAM,
                ..Default::default()
            }));
            assert_eq!(GetFocus(), check);
            let mut bounds = RECT::default();
            let mut window = RECT::default();
            GetWindowRect(check, &mut bounds);
            GetWindowRect(panel.hwnd, &mut window);
            let mut pet = RECT::default();
            assert_ne!(GetWindowRect(last, &mut pet), 0);
            assert_ne!(IsWindowVisible(check), 0);
            assert!(
                bounds.left >= window.left
                    && bounds.right <= window.right
                    && bounds.top >= pet.bottom
            );
            let font = SendMessageW(
                check,
                windows_sys::Win32::UI::WindowsAndMessaging::WM_GETFONT,
                0,
                0,
            ) as HFONT;
            let text_width =
                bounds.right - bounds.left - design::scale(26, design::panel_dpi(panel.hwnd));
            assert!(text_width > 0);
            assert!(
                measure.wrapped_height(font, resource!(NEW_YEAR_ENABLED), text_width)
                    <= bounds.bottom - bounds.top
            );
            assert!(
                bounds.bottom > bounds.top
                    && bounds.bottom <= window.bottom
                    && bounds.top >= window.top
            );
            for (down, up, value, coord, expected) in [
                (WM_KEYDOWN, WM_KEYUP, VK_SPACE as usize, 0, false),
                (WM_LBUTTONDOWN, WM_LBUTTONUP, 1, (12 << 16) | 12, true),
            ] {
                SendMessageW(check, down, value, coord);
                SendMessageW(check, up, if up == WM_KEYUP { value } else { 0 }, coord);
                let mut msg = MSG::default();
                assert_ne!(
                    PeekMessageW(&mut msg, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
                    0
                );
                assert!(matches!(panel.event(&msg),Some(Event::SetNewYear(v)) if v==expected));
                panel.set_new_year(expected);
                assert_eq!(GetFocus(), check);
            }
        }
    }
}

#[test]
fn seasonal_buttons_route_gift_snowfall_and_the_displayed_year_after_a_page_round_trip() {
    for year in [None, Some(2032)] {
        let owner = test_owner();
        let content = Content::Activities(year);
        let mut panel =
            Panel::open(owner.0, Point::new(0, 0), content, IconVariant::Amber).unwrap();
        panel
            .replace(test_quick_settings(), IconVariant::Amber)
            .unwrap();
        panel
            .replace(Content::Activities(year), IconVariant::Amber)
            .unwrap();
        // SAFETY: Окно, контролы и очередь принадлежат потоку теста.
        unsafe {
            let greeting = wide(&resource!(format HAPPY_NEW_YEAR, year = 2032));
            let mut bounds = RECT::default();
            assert_ne!(GetWindowRect(panel.hwnd, &mut bounds), 0);
            let hunt = FindWindowExW(
                panel.hwnd,
                null_mut(),
                w!("BUTTON"),
                resource!(wide FOOD_HUNT),
            );
            let mut last = RECT::default();
            assert_ne!(GetWindowRect(hunt, &mut last), 0);
            for (title, expected) in [
                (resource!(wide GIFT), PetCommand::Gift),
                (resource!(wide SNOWFALL), PetCommand::Snowfall),
                (greeting.as_ptr(), PetCommand::Celebrate),
            ] {
                let control = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), title);
                assert_eq!(!control.is_null(), year.is_some());
                if control.is_null() {
                    continue;
                }
                let mut rect = RECT::default();
                assert_ne!(GetWindowRect(control, &mut rect), 0);
                assert_ne!(IsWindowVisible(control), 0);
                assert!(rect.bottom > rect.top && rect.top >= last.bottom);
                assert!(
                    rect.left >= bounds.left
                        && rect.right <= bounds.right
                        && rect.bottom <= bounds.bottom
                );
                last = rect;
                if expected == PetCommand::Gift {
                    SendMessageW(control, BM_CLICK, 0, 0);
                } else {
                    SetFocus(control);
                    SendMessageW(control, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
                    SendMessageW(control, WM_KEYUP, VK_SPACE as WPARAM, 0);
                }
                let mut msg = MSG::default();
                assert_ne!(
                    PeekMessageW(&mut msg, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
                    0
                );
                assert!(
                    matches!(panel.event(&msg),Some(Event::Activity(command)) if command==expected)
                );
            }
        }
    }
}

#[test]
fn the_snowfall_button_by_the_taskbar_supports_tab_and_mouse_clicks() {
    let owner = test_owner();
    let area = work_area(Point::new(0, 0)).unwrap();
    let frame = Frame {
        origin: Point::new(area.right - 170, area.bottom - 160),
        size: Size::NORMAL,
        pose: crate::pet::Pose::Idle,
        blend: None,
        mirrored: false,
    };
    let panel = Panel::open_for_pet(owner.0, frame, IconVariant::Amber, Some(2032)).unwrap();
    // SAFETY: Проверяем только окно панели, кнопки и очередь своего потока.
    unsafe {
        let mut menu = RECT::default();
        assert_ne!(GetWindowRect(panel.hwnd, &mut menu), 0);
        assert!(menu.left >= area.left && menu.top >= area.top);
        assert!(menu.right <= area.right && menu.bottom <= area.bottom);
        let gift = FindWindowExW(panel.hwnd, null_mut(), w!("BUTTON"), resource!(wide GIFT));
        let snow = FindWindowExW(
            panel.hwnd,
            null_mut(),
            w!("BUTTON"),
            resource!(wide SNOWFALL),
        );
        assert!(!gift.is_null() && !snow.is_null());
        SetFocus(gift);
        assert!(panel.handle_navigation(&MSG {
            hwnd: gift,
            message: WM_KEYDOWN,
            wParam: VK_TAB as WPARAM,
            ..MSG::default()
        }));
        assert_eq!(GetFocus(), snow);
        let point = (12 << 16) | 12;
        SendMessageW(snow, WM_LBUTTONDOWN, 1, point);
        SendMessageW(snow, WM_LBUTTONUP, 0, point);
        let mut click = MSG::default();
        assert_ne!(
            PeekMessageW(&mut click, owner.0, MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        assert!(matches!(
            panel.event(&click),
            Some(Event::Activity(PetCommand::Snowfall))
        ));
    }
}

#[test]
fn notifications_and_inactivity_controls_report_separate_changes() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Элементы управления и очередь принадлежат текущему потоку.
    unsafe {
        let inactivity = GetDlgItem(panel.hwnd, dashboard::INACTIVITY_TOGGLE);
        let timeout = GetDlgItem(panel.hwnd, dashboard::INACTIVITY_IDS.0);
        assert_eq!(
            SendMessageW(inactivity, BM_GETCHECK, 0, 0),
            BST_CHECKED as isize
        );
        assert_ne!(IsWindowEnabled(timeout), 0);
        assert_eq!(SendMessageW(timeout, TBM_GETPOS, 0, 0), 15);
        let notifications = GetDlgItem(panel.hwnd, dashboard::NOTIFICATIONS);
        SendMessageW(notifications, BM_CLICK, 0, 0);
        let mut queued = MSG::default();
        assert_ne!(
            PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        assert!(matches!(
            panel.event(&queued),
            Some(Event::SetNotifications(false))
        ));
        SendMessageW(timeout, WM_KEYDOWN, VK_RIGHT as WPARAM, 0);
        SendMessageW(timeout, WM_KEYUP, VK_RIGHT as WPARAM, 0);
        assert_ne!(
            PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        let Some(Event::SetInactivityTimeout(timeout)) = panel.event(&queued) else {
            panic!("ожидается новый интервал бездействия");
        };
        assert_eq!(timeout.minutes(), 16);
    }
}

#[test]
fn the_inactivity_pause_toggle_preserves_the_selected_timeout() {
    let owner = test_owner();
    let panel = open_settings(owner.0, inactivity_settings(true));
    // SAFETY: Элементы управления и очередь принадлежат текущему потоку.
    unsafe {
        let toggle = GetDlgItem(panel.hwnd, dashboard::INACTIVITY_TOGGLE);
        let slider = GetDlgItem(panel.hwnd, dashboard::INACTIVITY_IDS.0);
        assert_eq!(
            SendMessageW(toggle, BM_GETCHECK, 0, 0),
            BST_CHECKED as isize
        );
        assert_ne!(IsWindowEnabled(slider), 0);
        assert_eq!(SendMessageW(slider, TBM_GETPOS, 0, 0), 25);
        let take_event = || {
            let mut queued = MSG::default();
            assert_ne!(
                PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
                0
            );
            panel.event(&queued).unwrap()
        };

        SendMessageW(toggle, BM_CLICK, 0, 0);
        assert!(matches!(take_event(), Event::SetInactivityPause(false)));
        panel.set_inactivity_pause(false);
        assert_eq!(IsWindowEnabled(slider), 0);
        assert_eq!(SendMessageW(slider, TBM_GETPOS, 0, 0), 25);

        SetFocus(toggle);
        assert!(panel.handle_navigation(&MSG {
            hwnd: toggle,
            message: WM_KEYDOWN,
            wParam: VK_TAB as WPARAM,
            ..MSG::default()
        }));
        assert_eq!(GetFocus(), GetDlgItem(panel.hwnd, dashboard::NOTIFICATIONS));

        SetFocus(toggle);
        SendMessageW(toggle, WM_KEYDOWN, VK_SPACE as WPARAM, 0);
        SendMessageW(toggle, WM_KEYUP, VK_SPACE as WPARAM, 0);
        assert!(matches!(take_event(), Event::SetInactivityPause(true)));
        panel.set_inactivity_pause(true);
        assert_ne!(IsWindowEnabled(slider), 0);
        assert_eq!(SendMessageW(slider, TBM_GETPOS, 0, 0), 25);
    }
}

fn inactivity_settings(enabled: bool) -> Content {
    let Content::Settings(mut settings) = test_settings() else {
        unreachable!();
    };
    settings.inactivity_pause = enabled;
    settings.inactivity_timeout = InactivityTimeout::from_minutes(25);
    Content::Settings(settings)
}

#[test]
fn reopening_full_settings_reflects_a_disabled_pause_and_its_saved_timeout() {
    let owner = test_owner();
    let panel = open_settings(owner.0, inactivity_settings(false));
    // SAFETY: Элементы управления принадлежат тестовому окну текущего потока.
    unsafe {
        let toggle = GetDlgItem(panel.hwnd, dashboard::INACTIVITY_TOGGLE);
        let slider = GetDlgItem(panel.hwnd, dashboard::INACTIVITY_IDS.0);
        assert!(!toggle.is_null() && !slider.is_null());
        assert_eq!(SendMessageW(toggle, BM_GETCHECK, 0, 0), 0);
        assert_eq!(IsWindowEnabled(slider), 0);
        assert_eq!(SendMessageW(slider, TBM_GETPOS, 0, 0), 25);
    }
}

#[test]
fn full_settings_can_disable_stretching_and_change_the_eye_interval() {
    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Win32 получает события от контролов и очереди GUI-потока теста.
    unsafe {
        let stretch_check = GetDlgItem(panel.hwnd, dashboard::STRETCH_TOGGLE);
        let stretch = GetDlgItem(panel.hwnd, dashboard::STRETCH_IDS.0);
        let eyes = GetDlgItem(panel.hwnd, dashboard::EYES_IDS.0);
        SendMessageW(stretch_check, BM_CLICK, 0, 0);
        let mut queued = MSG::default();
        assert_ne!(
            PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        assert!(matches!(
            panel.event(&queued),
            Some(Event::SetReminderEnabled(Speech::Stretch, false))
        ));
        panel.set_reminder_enabled(Speech::Stretch, false);
        assert_eq!(IsWindowEnabled(stretch), 0);
        assert_ne!(IsWindowEnabled(eyes), 0);
        SendMessageW(eyes, WM_KEYDOWN, VK_RIGHT as WPARAM, 0);
        SendMessageW(eyes, WM_KEYUP, VK_RIGHT as WPARAM, 0);
        assert_ne!(
            PeekMessageW(&mut queued, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        assert!(matches!(
            panel.event(&queued),
            Some(Event::SetReminderInterval(Speech::RestEyes, 21))
        ));
    }
}

#[test]
fn moving_to_the_last_language_with_the_keyboard_reports_that_language() {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::VK_END;

    let owner = test_owner();
    let panel = open_full_settings(owner.0);
    // SAFETY: Комбинированный список и очередь принадлежат текущему потоку.
    unsafe {
        let language = GetDlgItem(panel.hwnd, dashboard::LANGUAGE);
        SetFocus(language);
        SendMessageW(language, WM_KEYDOWN, VK_END as WPARAM, 0);
        SendMessageW(language, WM_KEYUP, VK_END as WPARAM, 0);
        let mut message = MSG::default();
        assert_ne!(
            PeekMessageW(&mut message, panel.hwnd, MESSAGE, MESSAGE, PM_REMOVE),
            0
        );
        assert!(matches!(
            panel.event(&message),
            Some(Event::SetLanguage(Some(Locale::ZhCn)))
        ));
    }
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
            resource!(wide UPDATE_CHECK),
        );
        assert!(!button.is_null());
        tab_to(&panel, button, 32);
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
            FindWindowExW(
                panel.hwnd,
                null_mut(),
                w!("BUTTON"),
                resource!(wide UPDATE_CURRENT)
            ),
            button
        );
        assert_ne!(IsWindowEnabled(button), 0);
        panel.set_update_status(UpdateStatus::Available).unwrap();
        assert_eq!(
            FindWindowExW(
                panel.hwnd,
                null_mut(),
                w!("BUTTON"),
                resource!(wide UPDATE_AVAILABLE)
            ),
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
        blend: None,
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
                resource!(wide UPDATE_NOTICE)
            )
            .is_null()
        );
        let update = FindWindowExW(
            notice.hwnd,
            null_mut(),
            w!("BUTTON"),
            resource!(wide UPDATE_AVAILABLE),
        );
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
        tab_to(&panel, activities, 6);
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
        .replace(Content::Activities(None), IconVariant::Amber)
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
            Some(Event::Activity(PetCommand::Sleep))
        ));

        for (title, expected) in [
            (resource!(wide FEED), PetCommand::Feed),
            (resource!(wide SLEEP), PetCommand::Sleep),
            (resource!(wide WINDOW_JUMP), PetCommand::WindowJump),
            (resource!(wide FOOD_HUNT), PetCommand::FoodHunt),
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
        .replace(Content::Activities(None), IconVariant::Amber)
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
        Content::Activities(None),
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
        Content::Activities(None),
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
        blend: None,
        size: Size::NORMAL,
        mirrored: false,
    };
    let large = Frame {
        origin: Point::new(184, 160),
        size: Size::from_percent(200),
        ..normal
    };
    let pages = PageSizes::measure(None).unwrap();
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
        Content::Activities(None),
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
        .set_activity_status(resource!(FOOD_UNAVAILABLE))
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
    let value_lines = resource!(format SIZE_VALUE, percent = Size::NORMAL.percent())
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
        Content::Activities(None),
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
            resource!(format REACTION_INTERVAL_VALUE, minutes = 3)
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
            resource!(format REACTION_INTERVAL_VALUE, minutes = 4)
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
            resource!(format REACTION_INTERVAL_VALUE, minutes = minutes)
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
        blend: None,
        mirrored: false,
    };
    let mut panel = Panel::open_for_pet(owner.0, original, IconVariant::Amber, None).unwrap();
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
