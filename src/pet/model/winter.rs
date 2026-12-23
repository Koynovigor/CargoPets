//! Расписание праздничных сцен независимо от счётчиков перерывов.
use super::{Motion, Pet};
use crate::pet::{
    Action, PAWS_X, PAWS_Y, PetCommand, Point, Pose, Season, View, new_year::Show, random::Random,
};
use std::time::Duration;

const IDLE: Duration = Duration::from_secs(600);
const BUBBLE: Duration = Duration::from_secs(12);

enum Snowfall {
    Inactive,
    At(Duration),
    Ready,
}

/// Отдельные сроки бездействия, реплики и текущей постановки.
pub(super) struct Winter {
    season: Option<Season>,
    paused: bool,
    snow: Snowfall,
    until: Option<Duration>,
    show: Option<(Show, Duration)>,
    random: Random,
}

impl Winter {
    /// Создаёт выключенное расписание до получения местной даты от платформы.
    pub(super) fn new(seed: u64) -> Self {
        Self {
            season: None,
            paused: false,
            snow: Snowfall::Inactive,
            until: None,
            show: None,
            random: Random::new(seed),
        }
    }

    /// Показывает, нужно ли учитывать колпак при размещении тела и реквизита.
    pub(super) fn festive(&self) -> bool {
        self.season.is_some()
    }

    /// Возвращает ближайший однократный срок для снега или удаления облачка.
    pub(super) fn deadline(&self, enabled: bool) -> Option<Duration> {
        match self.snow {
            Snowfall::At(at) if enabled && !self.paused => {
                Some(self.until.map_or(at, |t| t.min(at)))
            }
            _ => self.until,
        }
    }

    /// Начинает следующий интервал бездействия с факта ввода, без информации об устройстве.
    pub(super) fn input(&mut self, now: Duration) {
        if self.season.is_some() && !self.paused {
            self.snow = Snowfall::At(now.saturating_add(IDLE));
        }
    }

    /// Показывает декабрьскую реплику на месте одной из случайных реакций.
    pub(super) fn announce(&mut self, now: Duration) -> bool {
        if let Some(left) = self.season.and_then(|s| s.remaining(now)) {
            self.until = Some(now.saturating_add(left.min(BUBBLE)));
            true
        } else {
            false
        }
    }

    /// Проверяет, занята ли площадка постановкой.
    pub(super) fn playing(&self) -> bool {
        self.show.is_some()
    }

    fn snowfall(&mut self) -> Show {
        Show::Snow(self.random.next())
    }
}

impl Pet {
    /// Обновляет сезон и снимает эффекты до обработки прерывающего действия.
    pub(super) fn prepare_winter(&mut self, action: &Action, now: Duration) {
        if matches!(action, Action::Press(_) | Action::MenuOpen(true))
            && let Some((show @ Show::Snow(_), start)) = self.winter.show
            && !show.finished(now.saturating_sub(start))
        {
            // Захват и меню относятся к видимому бегущему питомцу, даже если его исходная опора выше.
            let frame = self.view(now).frame;
            self.feet = Point::new(
                frame.origin.x + self.size.scale(PAWS_X),
                frame.origin.y + self.size.scale(PAWS_Y),
            );
            self.support = None;
            self.motion = Motion::Resting;
            self.winter.show = None;
            if matches!(action, Action::MenuOpen(true)) {
                self.apply_gravity(now);
            }
        }
        let winter = &mut self.winter;
        if winter
            .show
            .is_some_and(|(show, start)| show.finished(now.saturating_sub(start)))
        {
            winter.show = None;
        }
        if winter.until.is_some_and(|end| now >= end) {
            winter.until = None;
        }
        match *action {
            Action::SetSeason(next) => {
                let old = winter.season;
                winter.season = next;
                if old.map(|s| s.year) != next.map(|s| s.year) {
                    winter.show = None;
                    winter.snow = Snowfall::Inactive;
                    winter.input(now);
                }
                if next.and_then(|s| s.remaining(now)).is_none() {
                    winter.until = None;
                }
            }
            Action::UsagePaused(paused) if winter.paused != paused => {
                winter.paused = paused;
                winter.show = None;
                winter.until = None;
                winter.snow = Snowfall::Inactive;
                winter.input(now);
            }
            Action::SetVisible(false)
            | Action::EndScene
            | Action::Press(_)
            | Action::Command(_) => {
                winter.show = None;
                winter.until = None;
            }
            Action::SetVisible(true) if !self.visible => winter.input(now),
            _ => {}
        }
    }

    /// Запускает явную команду только в доступном сезоне и активном сеансе.
    pub(super) fn start_winter(&mut self, command: PetCommand, now: Duration) {
        let Some(season) = self.winter.season else {
            return;
        };
        if self.winter.paused || !self.visible || self.press.is_some() {
            return;
        }
        let show = match command {
            PetCommand::Gift => Show::Gift,
            PetCommand::Snowfall => self.winter.snowfall(),
            PetCommand::Celebrate => Show::Party(season.year),
            _ => return,
        };
        self.stroke = None;
        self.food = None;
        self.jump_pending = false;
        self.restore_stretch = false;
        self.affection.interrupt(true);
        if !matches!(self.motion, Motion::Jump(_) | Motion::Falling(..)) {
            self.motion = Motion::Resting;
        }
        self.winter.show = Some((show, now));
    }

    /// Выполняет один снегопад за непрерывный период бездействия.
    pub(super) fn advance_snow(&mut self, now: Duration) {
        if matches!(self.winter.snow, Snowfall::At(at) if now >= at) {
            // Если питомец занят, следующий кадр его движения проверит готовность.
            // Истёкший срок больше не должен пробуждать приложение.
            self.winter.snow = Snowfall::Ready;
        }
        if matches!(self.winter.snow, Snowfall::Ready)
            && self.visible
            && !self.menu_open
            && !self.winter.paused
            && !matches!(self.motion, Motion::Sleeping(_))
            && !self.winter.playing()
            && self.press.is_none()
            && self.food.is_none()
            && self.seated_site().is_some()
            && self.presentation(now).0.pose == Pose::Idle
        {
            self.winter.snow = Snowfall::Inactive;
            self.winter.until = None;
            self.winter.show = Some((self.winter.snowfall(), now));
        }
    }

    /// Подставляет декоративный слой или свободное от напоминания облачко.
    pub(super) fn present_winter(&self, view: &mut View, now: Duration) {
        if !self.visible {
            return;
        }
        if let Some((show, start)) = self.winter.show {
            show.present(view, now.saturating_sub(start), self.feet, &self.desktop);
        } else if view.speech.is_none() && self.winter.until.is_some_and(|end| now < end) {
            view.countdown = self.winter.season.and_then(|s| s.remaining(now));
        }
    }
}
