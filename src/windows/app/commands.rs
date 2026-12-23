//! Команды основного окна и всплывающего меню.
use std::io;

use windows_sys::Win32::UI::WindowsAndMessaging::MSG;

use crate::{
    pet::{Action, InactivityTimeout, PetCommand, ReactionInterval, ReminderSettings, Speech},
    text::{Locale, resource},
    windows::{
        autostart,
        menu::{Content, Event, Panel, Settings},
        plush::Character,
        preferences, show_error,
        tray::Tray,
    },
};

use super::{Application, Calendar, Exit, LicenseWindow, Panels, Profile, Step, apply_language};

impl Panels {
    fn close_main(&mut self) {
        self.license = None;
        self.main = None;
    }
}

impl Application<'_> {
    /// Собирает состояние настроек с учётом текущего размера и даты.
    pub(super) fn settings(&self) -> Settings {
        self.profile.settings(
            self.display.frame.size,
            self.calendar.checkbox(),
            self.display.visible,
            self.updates.worker.status(),
        )
    }

    /// Создаёт основное окно с настройками текущего экземпляра.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания окна настроек или его элементов управления.
    pub(super) fn open_main(&self) -> io::Result<Panel> {
        Panel::open_main(
            self.owner.0,
            self.display.frame,
            Content::Settings(self.settings()),
            self.profile.icon,
        )
    }

    /// Активирует единственное окно настроек или повторно открывает закрытое.
    pub(super) fn show_main(&mut self) {
        if let Some(main) = &self.panels.main {
            main.activate();
        } else {
            match self.open_main() {
                Ok(main) => self.panels.main = Some(main),
                Err(error) => show_error("settings.window", &error),
            }
        }
    }

    /// Завершает предпросмотр размера при закрытии всплывающей панели.
    pub(super) fn close_popup(&mut self) {
        if self.panels.popup.take().is_some() {
            self.profile.persist_size(self.display.frame.size);
        }
    }

    /// Обновляет кнопку проверки релиза во всех открытых панелях.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку обновления первой панели, в которой не удалось изменить кнопку.
    pub(super) fn sync_update_status(&self) -> io::Result<()> {
        for window in [self.panels.main.as_ref(), self.panels.popup.as_ref()]
            .into_iter()
            .flatten()
        {
            window.set_update_status(self.updates.worker.status())?;
        }
        Ok(())
    }

    /// Возвращает действие для сообщения одной из открытых панелей или пропускает чужое.
    pub(super) fn panel_event(&mut self, message: &MSG) -> Option<Step> {
        let main = self
            .panels
            .main
            .as_mut()
            .and_then(|panel| panel.event(message).map(|event| (panel, event)));
        let from_main = main.is_some();
        let (active, event) = main.or_else(|| {
            let panel = self.panels.popup.as_mut()?;
            panel.event(message).map(|event| (panel, event))
        })?;
        let frame = self.display.frame;
        let profile = &mut self.profile;
        let edit = SettingsEditor {
            profile,
            panel: active,
        };
        let step = match event {
            Event::Resize(size) | Event::CommitSize(size) => {
                if matches!(event, Event::CommitSize(_)) {
                    profile.persist_size(size);
                }
                let other = if from_main {
                    &self.panels.popup
                } else {
                    &self.panels.main
                };
                if let Some(other) = other {
                    other.set_size(size);
                }
                Step::Apply(Action::Resize(size))
            }
            Event::SetReactionInterval(next) => edit.reaction_interval(next),
            Event::SetReminderInterval(kind, minutes) => edit.reminder(kind, |previous| {
                ReminderSettings::new(previous.enabled, minutes)
            }),
            Event::SetReminderEnabled(kind, enabled) => edit.reminder(kind, |previous| {
                ReminderSettings::new(enabled, previous.minutes())
            }),
            Event::SetInactivityTimeout(timeout) => edit.inactivity_timeout(timeout),
            Event::SetInactivityPause(enabled) => edit.inactivity_pause(enabled),
            Event::SetNotifications(enabled) => edit.notifications(enabled),
            Event::SetCharacter(choice) => edit.character(choice),
            Event::SetNewYear(enabled) => {
                if !edit.new_year(&mut self.calendar, enabled) {
                    return Some(Step::Wait);
                }
                self.close_popup();
                Step::RefreshCalendar
            }
            Event::SetLanguage(choice) => {
                if !edit.language(choice) {
                    return Some(Step::Wait);
                }
                apply_language(choice);
                self.close_popup();
                if let Some(main) = &self.panels.main
                    && let Err(error) = main.relocalize_main(self.settings(), self.profile.icon)
                {
                    self.panels.close_main();
                    show_error("settings.language-layout", &error);
                }
                Step::Apply(Action::Tick)
            }
            Event::OpenLicense => {
                if let Some(window) = &self.panels.license {
                    window.show();
                } else {
                    match LicenseWindow::open(message.hwnd) {
                        Ok(window) => self.panels.license = Some(window),
                        Err(error) => show_error("settings.license", &error),
                    }
                }
                Step::Wait
            }
            Event::ToggleIcon => edit.toggle_icon(&mut self.tray),
            Event::Update => {
                self.updates.announce = false;
                if let Err(error) = self
                    .updates
                    .worker
                    .activate(self.owner.0)
                    .and_then(|()| self.sync_update_status())
                {
                    show_error("update.command", &error);
                }
                Step::Wait
            }
            Event::ToggleVisibility => {
                if !from_main {
                    self.panels.popup = None;
                }
                profile.persist_size(frame.size);
                self.toggle_visibility()
            }
            Event::Dismiss => {
                if from_main {
                    self.panels.close_main();
                } else {
                    self.panels.popup = None;
                }
                profile.persist_size(frame.size);
                Step::Wait
            }
            Event::ToggleAutostart => edit.toggle_autostart(),
            Event::Reveal | Event::OpenApp => {
                self.panels.popup = None;
                profile.persist_size(frame.size);
                self.show_main();
                Step::Apply(if matches!(event, Event::Reveal) {
                    Action::SetVisible(true)
                } else {
                    Action::Cancel
                })
            }
            Event::OpenSettings | Event::OpenActivities => {
                let (content, operation) = if matches!(event, Event::OpenSettings) {
                    (
                        Content::QuickSettings { size: frame.size },
                        "menu.quick-settings",
                    )
                } else {
                    (Content::Activities(self.calendar.year()), "menu.activities")
                };
                if let Err(error) = active.replace(content, profile.icon) {
                    self.panels.popup = None;
                    show_error(operation, &error);
                }
                Step::Apply(Action::Cancel)
            }
            Event::Activity(PetCommand::FoodHunt) if !self.pet.can_hunt_food() => {
                if let Err(error) = active.set_activity_status(resource!(FOOD_UNAVAILABLE)) {
                    show_error("menu.activity-status", &error);
                }
                Step::Apply(Action::Cancel)
            }
            Event::Activity(command) => {
                self.panels.popup = None;
                Step::Apply(Action::Command(command))
            }
            Event::Restart => Step::Exit(Exit::Restart),
            Event::Close => Step::Exit(Exit::Close),
        };
        Some(step)
    }

    fn toggle_visibility(&mut self) -> Step {
        if self.display.visible && !self.tray.is_ready() {
            self.tray.register();
            if !self.tray.is_ready() {
                show_error(
                    "tray.registration",
                    &io::Error::other(resource!(ERROR_TRAY_UNAVAILABLE)),
                );
                return Step::Wait;
            }
        }
        Step::Apply(Action::SetVisible(!self.display.visible))
    }
}

// На одно событие связываем контролы отправителя с сохранёнными значениями.
// Редактор возвращает действие основному циклу и не обращается к модели напрямую.
struct SettingsEditor<'a> {
    profile: &'a mut Profile,
    panel: &'a mut Panel,
}

impl SettingsEditor<'_> {
    fn reaction_interval(self, next: ReactionInterval) -> Step {
        if next == self.profile.reaction_interval {
            return Step::Wait;
        }
        self.profile.reaction_interval = next;
        if let Err(error) = preferences::save_reaction_interval(next) {
            show_error("settings.reaction-interval", &error);
        }
        Step::Apply(Action::SetReactionInterval(next))
    }

    fn reminder(
        self,
        kind: Speech,
        change: impl FnOnce(ReminderSettings) -> ReminderSettings,
    ) -> Step {
        let current = &mut self.profile.breaks.reminders[kind.index()];
        let next = change(*current);
        let was_enabled = current.enabled;
        let changed = save_change(
            current,
            next,
            |value| preferences::save_reminder(kind, value),
            |old| {
                self.panel.set_reminder_enabled(kind, old.enabled);
                self.panel.set_reminder_interval(kind, old.minutes());
            },
            "settings.reminder",
        );
        if !changed {
            return Step::Wait;
        }
        if next.enabled != was_enabled {
            self.panel.set_reminder_enabled(kind, next.enabled);
        }
        Step::Apply(Action::SetReminder(kind, next))
    }

    fn inactivity_timeout(self, timeout: InactivityTimeout) -> Step {
        if save_change(
            &mut self.profile.breaks.inactivity,
            timeout,
            preferences::save_inactivity,
            |old| self.panel.set_inactivity(old),
            "settings.inactivity",
        ) {
            Step::Apply(Action::SetInactivityPause(
                self.profile.breaks.inactivity_limit(),
            ))
        } else {
            Step::Wait
        }
    }

    fn inactivity_pause(self, enabled: bool) -> Step {
        if save_change(
            &mut self.profile.breaks.inactivity_pause,
            enabled,
            preferences::save_inactivity_pause,
            |old| self.panel.set_inactivity_pause(old),
            "settings.inactivity-pause",
        ) {
            self.panel.set_inactivity_pause(enabled);
            Step::Apply(Action::SetInactivityPause(
                self.profile.breaks.inactivity_limit(),
            ))
        } else {
            Step::Wait
        }
    }

    fn notifications(self, enabled: bool) -> Step {
        save_change(
            &mut self.profile.breaks.notifications,
            enabled,
            preferences::save_notifications,
            |old| self.panel.set_notifications(old),
            "settings.notifications",
        );
        Step::Wait
    }

    fn new_year(self, calendar: &mut Calendar, enabled: bool) -> bool {
        if !save_change(
            &mut calendar.enabled,
            enabled,
            preferences::save_new_year,
            |old| self.panel.set_new_year(old),
            "settings.new-year",
        ) {
            return false;
        }
        self.panel.set_new_year(enabled);
        true
    }

    fn character(self, choice: Character) -> Step {
        if save_change(
            &mut self.profile.character,
            choice,
            preferences::save_character,
            |old| self.panel.set_character(old),
            "settings.appearance",
        ) {
            self.panel.set_character(choice);
            Step::Apply(Action::Tick)
        } else {
            Step::Wait
        }
    }

    fn language(self, choice: Option<Locale>) -> bool {
        save_change(
            &mut self.profile.language,
            choice,
            preferences::save_language,
            |old| self.panel.set_language(old),
            "settings.language",
        )
    }

    fn toggle_icon(self, tray: &mut Tray) -> Step {
        let next = self.profile.icon.other();
        if let Err(error) = tray.set_icon(next) {
            show_error("tray.icon", &error);
            return Step::Wait;
        }
        self.profile.icon = next;
        let updated = self.panel.set_icon(next);
        if let Err(error) = preferences::save_icon(next).and(updated) {
            show_error("settings.icon", &error);
        }
        Step::Wait
    }

    fn toggle_autostart(self) -> Step {
        match autostart::is_enabled().and_then(|enabled| {
            autostart::set_enabled(!enabled)?;
            Ok(!enabled)
        }) {
            Ok(enabled) => self.panel.set_autostart(enabled),
            Err(error) => show_error("settings.autostart", &error),
        }
        Step::Wait
    }
}

// При ошибке записи возвращаем контролу сохранённое значение из профиля.
fn save_change<T: Copy + Eq>(
    current: &mut T,
    next: T,
    write: impl FnOnce(T) -> io::Result<()>,
    restore: impl FnOnce(T),
    operation: &'static str,
) -> bool {
    if *current == next {
        return false;
    }
    if let Err(error) = write(next) {
        restore(*current);
        show_error(operation, &error);
        return false;
    }
    *current = next;
    true
}
