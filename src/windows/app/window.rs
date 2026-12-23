use std::{
    io,
    ptr::{null, null_mut},
    time::Instant,
};

use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            AllowSetForegroundWindow, CreateWindowExW, DefWindowProcW, DestroyWindow, FindWindowW,
            GetWindowThreadProcessId, IDC_ARROW, LoadCursorW, MA_NOACTIVATE, PA_NOACTIVATE,
            PostMessageW, PostQuitMessage, RegisterClassW, SPI_GETWORKAREA, SWP_NOACTIVATE,
            SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, SystemParametersInfoW, WM_APP, WM_CANCELMODE,
            WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_DPICHANGED, WM_MOUSEACTIVATE,
            WM_POINTERACTIVATE, WM_POINTERCAPTURECHANGED, WM_POWERBROADCAST, WM_SETTINGCHANGE,
            WM_TIMECHANGE, WM_WTSSESSION_CHANGE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
            WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
        },
    },
    w,
};

use crate::{
    pet::{Frame, Point, Size},
    text::resource,
};

use crate::windows::{CANCEL_PRESS, TITLE, art::Surface, desktop, last_error, tray, usage};

const CLASS: windows_sys::core::PCWSTR = w!("CargoPets.Pet");
/// Запрос открыть окно приложения из другого процесса CargoPets.
pub(super) const OPEN_MAIN: u32 = WM_APP + 8;
/// Повторное чтение местной даты, даже если питомец в данный момент скрыт.
pub(super) const CALENDAR_CHANGED: u32 = WM_APP + 9;

/// Передаёт работающему питомцу запрос на показ окна приложения.
pub(super) fn open_running_app() {
    // SAFETY: Имена классов статические, сообщение не несёт указателей.
    unsafe {
        let window = FindWindowW(CLASS, TITLE);
        if !window.is_null() {
            let mut process = 0;
            if GetWindowThreadProcessId(window, &mut process) != 0 {
                AllowSetForegroundWindow(process);
                PostMessageW(window, OPEN_MAIN, 0, 0);
            }
        }
    }
}

/// Перемещает или перерисовывает окно при изменении кадра.
///
/// # Errors
///
/// Возвращает ошибку, если Win32 не перемещает окно или не выводит кадр.
pub(super) fn update_frame(
    hwnd: HWND,
    surface: &mut Surface,
    shown: Frame,
    next: Frame,
) -> io::Result<()> {
    if shown.pose != next.pose
        || shown.blend != next.blend
        || shown.size != next.size
        || shown.mirrored != next.mirrored
    {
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

/// Возвращает стартовую позицию у нижней границы рабочей области.
///
/// # Errors
///
/// Возвращает ошибку, если Win32 не предоставляет рабочую область.
pub(super) fn starting_position(size: Size) -> io::Result<Point> {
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

/// Владеет многослойным окном питомца на GUI-потоке.
pub(super) struct Window(
    /// Дескриптор окна до освобождения владельца.
    pub(super) HWND,
);

impl Window {
    /// Создаёт окно питомца без активации.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку регистрации класса или создания окна Win32.
    pub(super) fn new(origin: Point, size: Size) -> io::Result<Self> {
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
            // SAFETY: Это окно питомца на GUI-потоке приложения.
            unsafe { usage::post_change(hwnd, message, wparam, Instant::now()) };
            1
        }
        desktop::CHANGED => {
            // Модальный цикл может доставить сообщение напрямую оконной процедуре.
            desktop::acknowledge();
            0
        }
        WM_TIMECHANGE | WM_DISPLAYCHANGE | WM_DPICHANGED | WM_SETTINGCHANGE => {
            if matches!(message, WM_TIMECHANGE | WM_SETTINGCHANGE) {
                // SAFETY: В очередь владельца передаётся только числовой код, без указателей из lparam.
                unsafe { PostMessageW(hwnd, CALENDAR_CHANGED, 0, 0) };
            }
            if message != WM_TIMECHANGE {
                desktop::invalidate();
            }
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
