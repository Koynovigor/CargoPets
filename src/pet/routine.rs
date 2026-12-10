use std::time::Duration;

use crate::text::resource;

const USAGE_GRACE: Duration = Duration::from_secs(180);
const BREAK_INTERVAL: Duration = Duration::from_secs(3600);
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

/// Текст реплики или напоминания, которое отображается рядом с питомцем.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Speech {
    /// Короткая реплика питомца.
    Line(&'static str),
    /// Предлагает встать и размяться.
    Stretch,
    /// Предлагает сделать паузу для глаз.
    RestEyes,
}

impl Speech {
    /// Возвращает текст для облачка реплики.
    pub(crate) const fn text(self) -> &'static str {
        match self {
            Self::Line(text) => text,
            Self::Stretch => resource!(REMINDER_STRETCH),
            Self::RestEyes => resource!(REMINDER_EYES),
        }
    }
}

/// Учитывает активное время и сроки реакций по времени, переданному адаптером.
pub(super) struct Routine {
    reaction_interval: ReactionInterval,
    reaction_at: Option<Duration>,
    active_until: Option<Duration>,
    accounted_at: Duration,
    remaining: Duration,
    reminder: Speech,
    speech: Option<(Speech, Duration)>,
    paused: bool,
}

impl Default for Routine {
    fn default() -> Self {
        Self {
            reaction_interval: ReactionInterval::DEFAULT,
            reaction_at: Some(ReactionInterval::DEFAULT.duration()),
            active_until: None,
            accounted_at: Duration::ZERO,
            remaining: BREAK_INTERVAL,
            reminder: Speech::Stretch,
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
        self.active_until = Some(now.saturating_add(USAGE_GRACE));
    }

    /// Завершает текущий интервал использования при блокировке сеанса или сне системы.
    pub(super) fn set_paused(&mut self, paused: bool, now: Duration) {
        if self.paused != paused {
            self.account(now);
            self.active_until = None;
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

    /// Показывает реплику на ограниченное время.
    pub(super) fn speak(&mut self, speech: Speech, now: Duration) {
        self.speech = Some((speech, now.saturating_add(SPEECH_TIME)));
    }

    /// Возвращает текущий видимый текст до истечения срока.
    pub(super) fn speech_at(&self, now: Duration) -> Option<Speech> {
        self.speech
            .filter(|&(_, until)| now < until)
            .map(|(speech, _)| speech)
    }

    /// Убирает истёкшую реплику и показывает очередное напоминание при активном сеансе.
    pub(super) fn advance(&mut self, now: Duration, visible: bool) {
        self.account(now);
        if !visible || self.speech_at(now).is_none() {
            self.speech = None;
        }
        if visible && !self.paused && self.remaining.is_zero() {
            self.speak(self.reminder, now);
            self.reminder = match self.reminder {
                Speech::Stretch => Speech::RestEyes,
                _ => Speech::Stretch,
            };
            self.remaining = BREAK_INTERVAL;
        }
    }

    /// Возвращает ближайший срок, для которого достаточно однократного пробуждения.
    pub(super) fn wake_at(&self, visible: bool) -> Option<Duration> {
        let due = self.accounted_at.saturating_add(self.remaining);
        let reminder = (visible
            && !self.paused
            && (self.remaining.is_zero() || self.active_until.is_some_and(|until| due <= until)))
        .then_some(due);
        self.reaction_at
            .into_iter()
            .chain(reminder)
            .chain(self.speech.map(|(_, until)| until))
            .min()
    }

    fn account(&mut self, now: Duration) {
        if let Some(until) = self.active_until {
            let elapsed = now.min(until).saturating_sub(self.accounted_at);
            self.remaining = self.remaining.saturating_sub(elapsed);
        }
        self.accounted_at = now;
        if self.active_until.is_some_and(|until| now > until) {
            self.active_until = None;
        }
    }
}
