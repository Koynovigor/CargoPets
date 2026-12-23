//! Сохранённые параметры пользователя и их представление в модели и настройках.
use std::time::Duration;

use windows_sys::Win32::Globalization::GetUserDefaultUILanguage;

use crate::{
    pet::{Action, Pet, ReactionInterval, Size, Speech},
    text::{self, Locale},
    windows::{
        autostart,
        brand::IconVariant,
        diagnostics,
        menu::Settings,
        plush::Character,
        preferences::{self, BreakPreferences},
        show_error, update,
    },
};

/// Параметры текущего экземпляра.
/// При предпросмотре размера профиль сохраняет прежнее значение до завершения жеста.
pub(super) struct Profile {
    /// Последний сохранённый размер, используемый при запуске.
    pub(super) saved_size: Size,
    /// Оформление всех кадров питомца.
    pub(super) character: Character,
    /// Цвет значка трея и открываемых окон.
    pub(super) icon: IconVariant,
    /// Язык пользователя или автоматический выбор.
    pub(super) language: Option<Locale>,
    /// Период случайных действий.
    pub(super) reaction_interval: ReactionInterval,
    /// Настройки напоминаний, общей паузы и уведомлений.
    pub(super) breaks: BreakPreferences,
}

impl Profile {
    /// Загружает профиль после получения мьютекса с выбранным при запуске языком.
    pub(super) fn load(language: Option<Locale>) -> Self {
        Self {
            saved_size: preferences::load_size(),
            character: preferences::load_character(),
            icon: preferences::load_icon(),
            language,
            reaction_interval: preferences::load_reaction_interval(),
            breaks: BreakPreferences::load(),
        }
    }

    /// Задаёт исходные сроки до показа первого кадра.
    pub(super) fn configure(&self, pet: &mut Pet) {
        for (kind, settings) in Speech::ALL.into_iter().zip(self.breaks.reminders) {
            pet.update(Action::SetReminder(kind, settings), Duration::ZERO);
        }
        pet.update(
            Action::SetInactivityPause(self.breaks.inactivity_limit()),
            Duration::ZERO,
        );
        pet.update(
            Action::SetReactionInterval(self.reaction_interval),
            Duration::ZERO,
        );
    }

    /// Дополняет профиль значениями текущего кадра и состоянием внешних служб.
    pub(super) fn settings(
        &self,
        size: Size,
        new_year: Option<bool>,
        visible: bool,
        update: update::Status,
    ) -> Settings {
        Settings {
            character: self.character,
            new_year,
            size,
            reaction_interval: self.reaction_interval,
            reminders: self.breaks.reminders,
            inactivity_timeout: self.breaks.inactivity,
            inactivity_pause: self.breaks.inactivity_pause,
            notifications: self.breaks.notifications,
            language: self.language,
            autostart: autostart::is_enabled()
                .inspect_err(|error| diagnostics::failure("settings.read-autostart", error))
                .ok(),
            visible,
            update,
        }
    }

    /// Записывает размер в конце жеста или при закрытии панели с незавершённым жестом.
    pub(super) fn persist_size(&mut self, size: Size) {
        if size != self.saved_size {
            match preferences::save_size(size) {
                Ok(()) => self.saved_size = size,
                Err(error) => show_error("settings.size", &error),
            }
        }
    }
}

/// Выбирает язык для всех окон, включая сообщения об ошибках запуска.
pub(super) fn apply_language(language: Option<Locale>) {
    text::set_locale(language.or(text::BUILD_LOCALE).unwrap_or_else(|| {
        // SAFETY: Windows возвращает числовой LANGID без дополнительных аргументов.
        Locale::from_windows_language_id(unsafe { GetUserDefaultUILanguage() })
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::{Desktop, InactivityTimeout, Monitor, Point, ReminderSettings};

    #[test]
    fn saved_reminders_apply_to_the_first_session_and_keep_their_own_deadlines() {
        preferences::save_reaction_interval(ReactionInterval::from_minutes(7)).unwrap();
        preferences::save_inactivity(InactivityTimeout::from_minutes(1)).unwrap();
        preferences::save_inactivity_pause(false).unwrap();
        preferences::save_reminder(Speech::Stretch, ReminderSettings::new(true, 3)).unwrap();
        preferences::save_reminder(Speech::RestEyes, ReminderSettings::new(true, 2)).unwrap();
        let desktop = Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(1280, 720), 680),
            vec![],
            vec![],
        );
        let mut pet = Pet::new(
            Point::new(300, 524),
            Point::new(4, 4),
            Size::NORMAL,
            desktop,
        );
        Profile::load(None).configure(&mut pet);

        for (seconds, kind) in [(120, Speech::RestEyes), (180, Speech::Stretch)] {
            let now = Duration::from_secs(seconds);
            let until = now + Duration::from_secs(12);
            assert_eq!(pet.wake_at(), Some(now));
            pet.update(Action::Tick, now);
            assert_eq!(pet.view(now).speech, Some((kind, until)));
            pet.update(Action::Tick, until);
            assert!(pet.view(until).speech.is_none());
        }
        assert_eq!(pet.wake_at(), Some(Duration::from_secs(240)));
    }
}
