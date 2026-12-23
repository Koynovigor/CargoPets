//! Преобразование сообщений Win32 в действия и обработка фоновых уведомлений.
use std::time::Instant;

use windows_sys::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, TranslateMessage, WM_INPUT, WM_POINTERDOWN, WM_POINTERLEAVE,
    WM_POINTERUP, WM_POINTERUPDATE, WM_QUIT,
};

use crate::{
    pet::Action,
    windows::{
        CANCEL_PRESS, desktop,
        menu::{Content, Panel},
        pointer, show_error, tray, update, usage,
    },
};

use super::{Application, Exit, Step, apply_pending_usage, refresh_desktop, window};

impl Application<'_> {
    /// Обрабатывает сообщение на потоке окна.
    /// Служебные события обходятся без перерисовки.
    pub(super) fn route(&mut self, message: &MSG) -> Step {
        if self.display.cancelled(message) {
            if message.message == WM_INPUT {
                dispatch(message);
            }
            return Step::Apply(Action::EndScene);
        }
        if message.message == WM_QUIT {
            return Step::Exit(Exit::Close);
        }
        if self
            .panels
            .license
            .as_ref()
            .is_some_and(|window| window.dismiss_on_escape(message))
            || self
                .panels
                .popup
                .as_mut()
                .is_some_and(|panel| panel.advance_transition(message, Instant::now()))
        {
            return Step::Wait;
        }
        if let Some(step) = self.panel_event(message) {
            return step;
        }
        if let Some(event) = self.tray.event(message) {
            return self.tray_event(event);
        }
        if message.hwnd != self.owner.0 && !self.display.owns_prop(message.hwnd) {
            if ![self.panels.popup.as_ref(), self.panels.main.as_ref()]
                .into_iter()
                .flatten()
                .any(|panel| panel.handle_navigation(message))
            {
                dispatch(message);
            }
            return Step::Wait;
        }
        match message.message {
            CANCEL_PRESS => Step::Apply(Action::Cancel),
            window::OPEN_MAIN => {
                self.close_popup();
                self.show_main();
                Step::Apply(Action::SetVisible(true))
            }
            update::FINISHED => self.finish_update(),
            WM_INPUT => {
                // Оконная процедура освобождает данные Win32 до обработки очереди сеанса.
                dispatch(message);
                let now = apply_pending_usage(&mut self.pet, &mut self.usage, self.epoch);
                if let Some(action) = self.usage.ensure_session(now) {
                    self.pet.update(action, now);
                }
                let now = apply_pending_usage(&mut self.pet, &mut self.usage, self.epoch);
                self.pet.update(Action::UserInput, now);
                Step::Wait
            }
            usage::CHANGED | window::CALENDAR_CHANGED => Step::RefreshCalendar,
            desktop::CHANGED => {
                desktop::acknowledge();
                if self.display.visible
                    && let Some(desktop) = refresh_desktop()
                {
                    Step::Apply(Action::SetDesktop(desktop))
                } else {
                    Step::Wait
                }
            }
            tray::RECREATE => {
                self.tray.register();
                desktop::invalidate();
                if !self.display.visible && !self.tray.is_ready() {
                    Step::Apply(Action::SetVisible(true))
                } else {
                    Step::Wait
                }
            }
            WM_POINTERDOWN | WM_POINTERLEAVE | WM_POINTERUPDATE | WM_POINTERUP => {
                self.pointer_event(message)
            }
            _ => {
                dispatch(message);
                Step::Wait
            }
        }
    }

    fn pointer_event(&mut self, message: &MSG) -> Step {
        match pointer::action(message) {
            Some(pointer::Input::Pet(Action::Hover(_))) if self.panels.popup.is_some() => {
                Step::Wait
            }
            Some(pointer::Input::Pet(action)) => {
                if matches!(action, Action::Press(_)) {
                    self.close_popup();
                }
                Step::Apply(action)
            }
            Some(pointer::Input::Menu) => {
                self.close_popup();
                match Panel::open_for_pet(
                    self.owner.0,
                    self.display.frame,
                    self.profile.icon,
                    self.calendar.year(),
                ) {
                    Ok(panel) => self.panels.popup = Some(panel),
                    Err(error) => show_error("menu.pet", &error),
                }
                Step::Apply(Action::Cancel)
            }
            None => Step::Wait,
        }
    }

    fn tray_event(&mut self, event: tray::Event) -> Step {
        self.close_popup();
        match event {
            tray::Event::Reveal => Step::Apply(Action::SetVisible(true)),
            tray::Event::CommandMenu(cursor) => {
                let content = Content::Tray {
                    visible: self.display.visible,
                };
                match Panel::open(self.owner.0, cursor, content, self.profile.icon) {
                    Ok(panel) => self.panels.popup = Some(panel),
                    Err(error) => show_error("menu.tray", &error),
                }
                Step::Apply(Action::Cancel)
            }
        }
    }

    fn finish_update(&mut self) -> Step {
        let automatic = std::mem::take(&mut self.updates.startup_check);
        let checking = self.updates.worker.status() == update::Status::Checking;
        match self.updates.worker.complete() {
            Ok(true) => return Step::Exit(Exit::Close),
            Ok(false) if checking && self.updates.worker.status() == update::Status::Available => {
                self.updates.announce = !automatic || self.updates.manual_launch;
            }
            Err(error) if !automatic => show_error("update.result", &error),
            _ => {}
        }
        if let Err(error) = self.sync_update_status() {
            show_error("update.button", &error);
        }
        Step::Wait
    }
}

fn dispatch(message: &MSG) {
    // SAFETY: MSG получено из очереди Win32 и живёт до конца обоих вызовов.
    unsafe {
        TranslateMessage(message);
        DispatchMessageW(message);
    }
}
