use std::{
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{ERROR_CLASS_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::WindowsAndMessaging::{
            CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, MA_NOACTIVATE,
            PA_NOACTIVATE, PostMessageW, RegisterClassW, SW_HIDE, SW_SHOWNOACTIVATE,
            SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
            SetWindowLongPtrW, SetWindowPos, ShowWindow, WM_CANCELMODE, WM_CLOSE, WM_MOUSEACTIVATE,
            WM_POINTERACTIVATE, WM_POINTERCAPTURECHANGED, WNDCLASSW, WS_EX_LAYERED,
            WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
        },
    },
    w,
};

use crate::text::resource;

use crate::pet::{Prop, Props};

use super::{CANCEL_PRESS, art::Surface, last_error, plush::Character};

const CLASS: windows_sys::core::PCWSTR = w!("CargoPets.Prop");
const BASE_STYLE: u32 = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW | WS_EX_TOPMOST;

/// Переиспользуемые окна для реквизита и временных эффектов.
pub(super) struct Layers {
    slots: [Option<Layer>; 5],
}

impl Layers {
    /// Регистрирует класс слоёв без создания видимых окон.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку регистрации класса окон реквизита.
    pub(super) fn new() -> io::Result<Self> {
        // SAFETY: Класс, имя и процедура остаются действительными на протяжении работы процесса.
        unsafe {
            let instance = GetModuleHandleW(null());
            let class = WNDCLASSW {
                lpfnWndProc: Some(layer_proc),
                hInstance: instance,
                lpszClassName: CLASS,
                ..WNDCLASSW::default()
            };
            if RegisterClassW(&class) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
                return Err(last_error(resource!(OP_PROP_CLASS)));
            }
        }
        Ok(Self {
            slots: Default::default(),
        })
    }

    /// Проверяет, принадлежит ли окно реквизиту этого питомца.
    pub(super) fn contains(&self, hwnd: HWND) -> bool {
        self.slots.iter().flatten().any(|layer| layer.hwnd == hwnd)
    }

    /// Применяет изменения размещения и кадров без перерисовки неизменённых слоёв.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания, перемещения или отрисовки очередного слоя.
    pub(super) fn show(
        &mut self,
        owner: HWND,
        surface: &mut Surface,
        next: Props,
    ) -> io::Result<()> {
        for (slot, prop) in self.slots.iter_mut().zip(next) {
            let Some(prop) = prop else {
                if let Some(layer) = slot
                    && layer.shown.take().is_some()
                {
                    // SAFETY: Слой принадлежит текущему потоку и остаётся доступен для повторного показа.
                    unsafe { ShowWindow(layer.hwnd, SW_HIDE) };
                }
                continue;
            };
            if slot.is_none() {
                *slot = Some(Layer::new(owner, prop.interactive)?);
            }
            if let Some(layer) = slot {
                layer.show(surface, prop)?;
            }
        }
        Ok(())
    }
}

/// Владеет одним прозрачным окном реквизита на потоке приложения.
pub(super) struct Layer {
    hwnd: HWND,
    shown: Option<(Prop, Option<Character>)>,
    interactive: bool,
}

impl Layer {
    /// Создаёт неактивируемый слой сцены после регистрации класса в Layers.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания окна Win32.
    pub(super) fn decoration() -> io::Result<Self> {
        Self::new(null_mut(), false)
    }

    /// Возвращает дескриптор слоя до освобождения владельца.
    pub(super) fn hwnd(&self) -> HWND {
        self.hwnd
    }

    fn new(owner: HWND, interactive: bool) -> io::Result<Self> {
        // SAFETY: Владелец и класс принадлежат текущему процессу.
        let hwnd = unsafe {
            CreateWindowExW(
                style(interactive),
                CLASS,
                w!(""),
                WS_POPUP,
                0,
                0,
                1,
                1,
                owner,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            )
        };
        if hwnd.is_null() {
            return Err(last_error(resource!(OP_PROP_WINDOW)));
        }
        Ok(Self {
            hwnd,
            shown: None,
            interactive,
        })
    }

    fn show(&mut self, surface: &mut Surface, prop: Prop) -> io::Result<()> {
        let frame = (prop, surface.prop_character(prop.pose));
        if self.shown == Some(frame) {
            return Ok(());
        }
        if self.interactive != prop.interactive {
            // SAFETY: Меняется стиль собственного окна на том же потоке.
            unsafe {
                if SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, style(prop.interactive) as isize) == 0
                    || SetWindowPos(
                        self.hwnd,
                        null_mut(),
                        0,
                        0,
                        0,
                        0,
                        SWP_FRAMECHANGED | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER,
                    ) == 0
                {
                    return Err(last_error(resource!(OP_PROP_STYLE)));
                }
            }
            self.interactive = prop.interactive;
        }
        surface.show_prop(self.hwnd, prop)?;
        if self.shown.is_none() {
            // SAFETY: Новый кадр уже передан Win32, активация окна запрещена.
            unsafe { ShowWindow(self.hwnd, SW_SHOWNOACTIVATE) };
        }
        self.shown = Some(frame);
        Ok(())
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        // SAFETY: Только этот объект владеет слоем и уничтожает его на потоке окна.
        unsafe { DestroyWindow(self.hwnd) };
    }
}

const fn style(interactive: bool) -> u32 {
    if interactive {
        BASE_STYLE
    } else {
        BASE_STYLE | WS_EX_TRANSPARENT
    }
}

unsafe extern "system" fn layer_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_POINTERACTIVATE => PA_NOACTIVATE as LRESULT,
        WM_CLOSE => 0,
        WM_POINTERCAPTURECHANGED | WM_CANCELMODE => {
            // SAFETY: Сообщение не заимствует данные и обрабатывается в цикле владельца.
            unsafe { PostMessageW(hwnd, CANCEL_PRESS, 0, 0) };
            0
        }
        // SAFETY: Win32 передаёт исходные данные сообщения этому окну.
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}
