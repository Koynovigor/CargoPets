use std::time::Duration;

use crate::text::resource;

const IDLE_INTERVAL: Duration = Duration::from_secs(180);
const BREAK_INTERVAL: Duration = Duration::from_secs(3600);
const SPEECH_TIME: Duration = Duration::from_secs(12);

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
    idle_at: Option<Duration>,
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
            idle_at: Some(IDLE_INTERVAL),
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
    /// Продлевает время активности и начинает новый интервал ожидания реакции.
    pub(super) fn input(&mut self, now: Duration) {
        if self.paused {
            return;
        }
        self.account(now);
        let next = now.saturating_add(IDLE_INTERVAL);
        self.active_until = Some(next);
        if self.idle_at.is_some() {
            self.idle_at = Some(next);
        }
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

    /// Запускает новый интервал ожидания при появлении бодрствующего питомца.
    pub(super) fn set_idle_enabled(&mut self, enabled: bool, now: Duration) {
        if self.paused || !enabled {
            self.idle_at = None;
        } else if self.idle_at.is_none() {
            self.idle_at = Some(now.saturating_add(IDLE_INTERVAL));
        }
    }

    /// Отмечает наступивший срок и планирует следующий без воспроизведения пропущенных реакций.
    pub(super) fn idle_due(&mut self, now: Duration) -> bool {
        if self.idle_at.is_some_and(|at| now >= at) {
            self.idle_at = Some(now.saturating_add(IDLE_INTERVAL));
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
        self.idle_at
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
