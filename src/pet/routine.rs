use std::time::Duration;

use crate::text::resource;

const SPEECH_TIME: Duration = Duration::from_secs(12);

/// Период случайных действий питомца в целых минутах.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReactionInterval(u32);

impl ReactionInterval {
    /// Минимальный период в минутах.
    pub(crate) const MIN_MINUTES: u32 = 1;
    /// Максимальный период в минутах.
    pub(crate) const MAX_MINUTES: u32 = 60;
    /// Три минуты при первом запуске или при отсутствии сохранённого значения.
    pub(crate) const DEFAULT: Self = Self(3);

    /// Ограничивает период поддерживаемым диапазоном.
    pub(crate) fn from_minutes(minutes: u32) -> Self {
        Self(minutes.clamp(Self::MIN_MINUTES, Self::MAX_MINUTES))
    }

    /// Возвращает период в целых минутах.
    pub(crate) const fn minutes(self) -> u32 {
        self.0
    }

    fn duration(self) -> Duration {
        Duration::from_secs(u64::from(self.minutes()) * 60)
    }
}

/// Время без ввода до приостановки отсчёта обоих напоминаний.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct InactivityTimeout(u32);

impl InactivityTimeout {
    /// Минимальный интервал бездействия в минутах.
    pub(crate) const MIN_MINUTES: u32 = 1;
    /// Максимальный интервал бездействия в минутах.
    pub(crate) const MAX_MINUTES: u32 = 60;
    /// Пятнадцать минут при отсутствии сохранённого значения.
    pub(crate) const DEFAULT: Self = Self(15);

    /// Ограничивает интервал бездействия поддерживаемым диапазоном.
    pub(crate) fn from_minutes(minutes: u32) -> Self {
        Self(minutes.clamp(Self::MIN_MINUTES, Self::MAX_MINUTES))
    }

    /// Возвращает интервал бездействия в целых минутах.
    pub(crate) const fn minutes(self) -> u32 {
        self.0
    }

    fn duration(self) -> Duration {
        Duration::from_secs(u64::from(self.minutes()) * 60)
    }
}

/// Вид напоминания, которое отображается рядом с питомцем.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Speech {
    /// Предлагает встать и размяться.
    Stretch,
    /// Предлагает сделать паузу для глаз.
    RestEyes,
}

impl Speech {
    /// Виды напоминаний в порядке показа при совпадении сроков.
    pub(crate) const ALL: [Self; 2] = [Self::Stretch, Self::RestEyes];

    /// Возвращает текст для облачка реплики.
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::Stretch => resource!(REMINDER_STRETCH),
            Self::RestEyes => resource!(REMINDER_EYES),
        }
    }

    /// Исходные параметры напоминания при отсутствии сохранённого значения.
    pub(crate) fn default_settings(self) -> ReminderSettings {
        ReminderSettings::new(
            true,
            match self {
                Self::Stretch => 60,
                Self::RestEyes => 20,
            },
        )
    }

    fn index(self) -> usize {
        match self {
            Self::Stretch => 0,
            Self::RestEyes => 1,
        }
    }
}

/// Сохранённое состояние и интервал одного напоминания.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReminderSettings {
    /// Включён ли отсчёт для этого напоминания.
    pub(crate) enabled: bool,
    minutes: u32,
}

impl ReminderSettings {
    /// Минимальный интервал активного использования в минутах.
    pub(crate) const MIN_MINUTES: u32 = 1;
    /// Максимальный интервал активного использования в минутах.
    pub(crate) const MAX_MINUTES: u32 = 120;

    /// Создаёт настройки, ограничивая интервал поддерживаемым диапазоном.
    pub(crate) fn new(enabled: bool, minutes: u32) -> Self {
        Self {
            enabled,
            minutes: minutes.clamp(Self::MIN_MINUTES, Self::MAX_MINUTES),
        }
    }

    /// Возвращает интервал в минутах, включая сохранённый интервал отключённого напоминания.
    pub(crate) const fn minutes(self) -> u32 {
        self.minutes
    }

    fn duration(self) -> Duration {
        Duration::from_secs(u64::from(self.minutes) * 60)
    }
}

struct ReminderClock {
    settings: ReminderSettings,
    remaining: Duration,
}

impl ReminderClock {
    fn new(settings: ReminderSettings) -> Self {
        Self {
            settings,
            remaining: settings.duration(),
        }
    }
}

/// Учитывает активное время и сроки реакций по времени, переданному адаптером.
pub(super) struct Routine {
    reaction_interval: ReactionInterval,
    reaction_at: Option<Duration>,
    inactivity_timeout: Option<InactivityTimeout>,
    last_input: Option<Duration>,
    accounted_at: Duration,
    reminders: [ReminderClock; 2],
    speech: Option<(Speech, Duration)>,
    paused: bool,
}

impl Default for Routine {
    fn default() -> Self {
        Self {
            reaction_interval: ReactionInterval::DEFAULT,
            reaction_at: Some(ReactionInterval::DEFAULT.duration()),
            inactivity_timeout: Some(InactivityTimeout::DEFAULT),
            last_input: None,
            accounted_at: Duration::ZERO,
            reminders: Speech::ALL.map(|kind| ReminderClock::new(kind.default_settings())),
            speech: None,
            paused: false,
        }
    }
}

impl Routine {
    /// Продлевает интервал учёта использования компьютера.
    pub(super) fn input(&mut self, now: Duration) {
        if self.paused {
            return;
        }
        self.account(now);
        self.last_input = Some(now);
    }

    /// Завершает текущий интервал использования при блокировке сеанса или сне системы.
    pub(super) fn set_paused(&mut self, paused: bool, now: Duration) {
        if self.paused != paused {
            self.account(now);
            self.last_input = None;
            self.speech = None;
            self.paused = paused;
        }
    }

    /// Меняет период и пересчитывает срок активного отсчёта.
    pub(super) fn set_reaction_interval(&mut self, interval: ReactionInterval, now: Duration) {
        if self.reaction_interval != interval {
            self.reaction_interval = interval;
            self.reaction_at = self
                .reaction_at
                .map(|_| now.saturating_add(interval.duration()));
        }
    }

    /// Запускает новый интервал при возвращении бодрствующего питомца в активный сеанс.
    pub(super) fn set_reactions_enabled(&mut self, enabled: bool, now: Duration) {
        if self.paused || !enabled {
            self.reaction_at = None;
        } else if self.reaction_at.is_none() {
            self.reaction_at = Some(now.saturating_add(self.reaction_interval.duration()));
        }
    }

    /// Отмечает наступивший срок и планирует следующий без воспроизведения пропущенных реакций.
    pub(super) fn reaction_due(&mut self, now: Duration) -> bool {
        if self.reaction_at.is_some_and(|at| now >= at) {
            self.reaction_at = Some(now.saturating_add(self.reaction_interval.duration()));
            return true;
        }
        false
    }

    /// Меняет один отсчёт, сохраняя накопленное время другого напоминания.
    pub(super) fn set_reminder(&mut self, kind: Speech, settings: ReminderSettings, now: Duration) {
        self.account(now);
        let clock = &mut self.reminders[kind.index()];
        if clock.settings != settings {
            *clock = ReminderClock::new(settings);
        }
        if !settings.enabled && self.speech.is_some_and(|(active, _)| active == kind) {
            self.speech = None;
        }
    }

    /// Меняет условие паузы, учитывая прошлое время по прежней настройке.
    pub(super) fn set_inactivity_pause(
        &mut self,
        timeout: Option<InactivityTimeout>,
        now: Duration,
    ) {
        self.account(now);
        self.inactivity_timeout = timeout;
    }

    /// Возвращает текущее напоминание и срок окончания его показа.
    pub(super) fn speech_at(&self, now: Duration) -> Option<(Speech, Duration)> {
        self.speech.filter(|&(_, until)| now < until)
    }

    /// Убирает истёкшую реплику и показывает очередное напоминание при активном сеансе.
    pub(super) fn advance(&mut self, now: Duration, visible: bool) {
        self.account(now);
        if !visible || self.speech_at(now).is_none() {
            self.speech = None;
        }
        if visible && !self.paused && self.speech.is_none() {
            for kind in Speech::ALL {
                let clock = &mut self.reminders[kind.index()];
                if clock.settings.enabled && clock.remaining.is_zero() {
                    self.speech = Some((kind, now.saturating_add(SPEECH_TIME)));
                    clock.remaining = clock.settings.duration();
                    break;
                }
            }
        }
    }

    /// Возвращает ближайший срок, для которого достаточно однократного пробуждения.
    pub(super) fn wake_at(&self, visible: bool) -> Option<Duration> {
        let active_until = self.active_until();
        let reminder = self.reminders.iter().filter_map(|clock| {
            if !visible || self.paused || self.speech.is_some() || !clock.settings.enabled {
                return None;
            }
            let due = self.accounted_at.saturating_add(clock.remaining);
            (clock.remaining.is_zero() || active_until.is_some_and(|until| due <= until))
                .then_some(due)
        });
        self.reaction_at
            .into_iter()
            .chain(reminder)
            .chain(self.speech.map(|(_, until)| until))
            .min()
    }

    fn active_until(&self) -> Option<Duration> {
        if self.paused {
            return None;
        }
        match self.inactivity_timeout {
            Some(timeout) => self
                .last_input
                .map(|input| input.saturating_add(timeout.duration())),
            None => Some(Duration::MAX),
        }
    }

    fn account(&mut self, now: Duration) {
        if let Some(until) = self.active_until() {
            let elapsed = now.min(until).saturating_sub(self.accounted_at);
            for clock in &mut self.reminders {
                if clock.settings.enabled {
                    clock.remaining = clock.remaining.saturating_sub(elapsed);
                }
            }
        }
        self.accounted_at = now;
    }
}
