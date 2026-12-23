use std::{
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, RECT, WPARAM,
        },
        Graphics::Gdi::{DeleteObject, HFONT},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{SetFocus, VK_ESCAPE},
            WindowsAndMessaging::{
                CreateWindowExW, DefWindowProcW, DestroyWindow, ES_AUTOVSCROLL, ES_MULTILINE,
                ES_READONLY, GWLP_USERDATA, GetClientRect, GetDlgItem, GetWindowLongPtrW,
                GetWindowRect, IDC_ARROW, IsChild, LoadCursorW, MSG, RegisterClassW, SW_HIDE,
                SW_SHOW, SWP_NOACTIVATE, SWP_NOZORDER, SendMessageW, SetForegroundWindow,
                SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_CLOSE, WM_CREATE, WM_DPICHANGED,
                WM_KEYDOWN, WM_NCDESTROY, WM_SETFONT, WM_SIZE, WNDCLASSW, WS_CAPTION, WS_CHILD,
                WS_CLIPCHILDREN, WS_EX_CLIENTEDGE, WS_EX_TOOLWINDOW, WS_SYSMENU, WS_TABSTOP,
                WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
            },
        },
    },
    core::PCWSTR,
    w,
};

use crate::{
    pet::Point,
    text::{resource, wide},
};

use super::super::{
    last_error,
    popup::{font, scale, work_area},
};

const CLASS: PCWSTR = w!("CargoPets.License");
const TEXT: i32 = 1;
const TERMS: &str = include_str!("../../../LICENSE");

/// Владеет немодальным окном с лицензией из текущей сборки.
pub(super) struct LicenseWindow(HWND);

impl LicenseWindow {
    /// Создаёт окно возле настроек, оставляя основной цикл свободным.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку регистрации класса или создания окна с текстом лицензии.
    pub(super) fn open(settings: HWND) -> io::Result<Self> {
        // SAFETY: Окна принадлежат текущему GUI-потоку, имя класса статическое.
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance,
                hCursor: LoadCursorW(null_mut(), IDC_ARROW),
                lpszClassName: CLASS,
                ..Default::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(last_error(resource!(OP_PANEL_CLASS)));
            }
            let mut start = RECT::default();
            GetWindowRect(settings, &mut start);
            let center = Point::new(
                (start.left + start.right) / 2,
                (start.top + start.bottom) / 2,
            );
            let dpi = GetDpiForWindow(settings).max(96);
            let (mut width, mut height) = (scale(660, dpi), scale(580, dpi));
            let (x, y) = if let Some(area) = work_area(center) {
                width = width.min(area.right - area.left);
                height = height.min(area.bottom - area.top);
                (
                    (center.x - width / 2).clamp(area.left, area.right - width),
                    (center.y - height / 2).clamp(area.top, area.bottom - height),
                )
            } else {
                (center.x - width / 2, center.y - height / 2)
            };
            let handle = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                resource!(wide APP_NAME),
                WS_CAPTION | WS_SYSMENU | WS_THICKFRAME | WS_CLIPCHILDREN,
                x,
                y,
                width,
                height,
                settings,
                null_mut(),
                instance,
                null(),
            );
            if handle.is_null() {
                return Err(last_error(resource!(ERROR_LICENSE_OPEN)));
            }
            let license = Self(handle);
            license.show();
            Ok(license)
        }
    }

    /// Возвращает уже созданное окно на передний план.
    pub(super) fn show(&self) {
        // SAFETY: Окно и текстовый контрол принадлежат текущему потоку.
        unsafe {
            ShowWindow(self.0, SW_SHOW);
            SetForegroundWindow(self.0);
            SetFocus(GetDlgItem(self.0, TEXT));
        }
    }

    /// Закрывает по Esc, если сообщение относится к окну лицензии.
    pub(super) fn dismiss_on_escape(&self, message: &MSG) -> bool {
        // SAFETY: Дескриптор остаётся действительным до уничтожения владельца.
        unsafe {
            if message.message != WM_KEYDOWN
                || message.wParam != VK_ESCAPE as WPARAM
                || (message.hwnd != self.0 && IsChild(self.0, message.hwnd) == 0)
            {
                return false;
            }
            ShowWindow(self.0, SW_HIDE);
        }
        true
    }
}

impl Drop for LicenseWindow {
    fn drop(&mut self) {
        // SAFETY: Self уничтожается раньше окна владельца на том же потоке.
        unsafe { DestroyWindow(self.0) };
    }
}

fn update_font(window: HWND) {
    // SAFETY: Окно и дочерний Edit действительны, Win32 не владеет переданным шрифтом.
    unsafe {
        let next = font(15, GetDpiForWindow(window).max(96), 400);
        if !next.is_null() {
            SendMessageW(GetDlgItem(window, TEXT), WM_SETFONT, next as WPARAM, 1);
            let previous = SetWindowLongPtrW(window, GWLP_USERDATA, next as isize) as HFONT;
            if !previous.is_null() {
                DeleteObject(previous);
            }
        }
    }
}

unsafe extern "system" fn procedure(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_CREATE => {
            let terms = wide(&TERMS.replace("\r\n", "\n").replace('\n', "\r\n"));
            // SAFETY: Edit копирует текст при создании, указатель действует на время вызова.
            let text = unsafe {
                CreateWindowExW(
                    WS_EX_CLIENTEDGE,
                    w!("EDIT"),
                    terms.as_ptr(),
                    WS_CHILD
                        | WS_VISIBLE
                        | WS_TABSTOP
                        | WS_VSCROLL
                        | (ES_MULTILINE | ES_AUTOVSCROLL | ES_READONLY) as u32,
                    0,
                    0,
                    0,
                    0,
                    window,
                    TEXT as usize as _,
                    GetModuleHandleW(null()),
                    null(),
                )
            };
            if text.is_null() {
                return -1;
            }
            update_font(window);
            0
        }
        WM_SIZE => {
            let mut area = RECT::default();
            // SAFETY: Оба окна принадлежат потоку, RECT доступен для записи.
            unsafe {
                GetClientRect(window, &mut area);
                SetWindowPos(
                    GetDlgItem(window, TEXT),
                    null_mut(),
                    0,
                    0,
                    area.right,
                    area.bottom,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
            0
        }
        WM_DPICHANGED => {
            // SAFETY: Windows передаёт RECT нового положения на срок текущего вызова.
            let next = unsafe { &*(lparam as *const RECT) };
            unsafe {
                SetWindowPos(
                    window,
                    null_mut(),
                    next.left,
                    next.top,
                    next.right - next.left,
                    next.bottom - next.top,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
            update_font(window);
            0
        }
        WM_CLOSE => {
            // SAFETY: Владелец LicenseWindow хранит дескриптор для повторного показа.
            unsafe { ShowWindow(window, SW_HIDE) };
            0
        }
        WM_NCDESTROY => {
            // SAFETY: После уничтожения Edit его шрифт можно освободить.
            unsafe {
                let font = GetWindowLongPtrW(window, GWLP_USERDATA) as HFONT;
                if !font.is_null() {
                    DeleteObject(font);
                }
                DefWindowProcW(window, message, wparam, lparam)
            }
        }
        // SAFETY: Необработанное сообщение передаётся вместе с исходными параметрами.
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::UI::{
        Input::KeyboardAndMouse::IsWindowEnabled,
        WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowTextLengthW, GetWindowTextW, IsWindowVisible, WS_EX_TOPMOST,
        },
    };

    #[test]
    fn viewing_the_bundled_terms_leaves_the_owner_enabled() {
        // SAFETY: Тест создаёт обычное окно настроек на своём GUI-потоке.
        let owner = super::super::Window(unsafe {
            CreateWindowExW(
                0,
                w!("STATIC"),
                resource!(wide APP_NAME),
                WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
                0,
                0,
                400,
                350,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        });
        assert!(!owner.0.is_null());
        let license = LicenseWindow::open(owner.0).unwrap();
        // SAFETY: Тест читает видимость и текст окон своего GUI-потока.
        unsafe {
            assert_ne!(IsWindowVisible(license.0), 0);
            assert_eq!(
                GetWindowLongPtrW(license.0, GWL_EXSTYLE) & WS_EX_TOPMOST as isize,
                0
            );
            assert_ne!(IsWindowEnabled(owner.0), 0);
            let edit = GetDlgItem(license.0, TEXT);
            let mut terms = vec![0; (GetWindowTextLengthW(edit) + 1) as usize];
            let len = GetWindowTextW(edit, terms.as_mut_ptr(), terms.len() as i32);
            let terms = String::from_utf16_lossy(&terms[..len as usize]);
            assert!(terms.contains("Personal Noncommercial Use License"));
            assert!(terms.contains("3. Restrictions"));
            SendMessageW(license.0, WM_CLOSE, 0, 0);
            assert_eq!(IsWindowVisible(license.0), 0);
            license.show();
            assert_ne!(IsWindowVisible(license.0), 0);
        }
    }
}
