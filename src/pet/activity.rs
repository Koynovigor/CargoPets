use std::time::Duration;

use super::{
    Frame, Point, Pose, Prop, Props, Size,
    animation::{self, Animation, Landmark, LandmarkName},
};

const STROKE_ONSET: Duration = Duration::from_millis(160);
const STROKE_LINGER: Duration = Duration::from_millis(430);
const LIFT_CHIN: Landmark = Pose::DrinkLift.landmark(LandmarkName::Chin);
const BOWL_WATER: Landmark = Pose::BowlFxStill.landmark(LandmarkName::WaterSurface);

/// Отложенная реакция на поглаживание с удержанием позы до паузы указателя.
#[derive(Clone, Copy)]
pub(super) struct Stroking {
    body: Animation,
    begins_at: Duration,
    authored_release: Duration,
    release_at: Duration,
}

impl Stroking {
    /// Запускает короткую паузу после распознанного жеста.
    pub(super) fn new(now: Duration) -> Self {
        let begins_at = now.saturating_add(STROKE_ONSET);
        let body = Animation::new(begins_at, animation::PET_STROKE);
        let authored_release = body
            .starts_pose(Pose::PetStrokeRelease)
            .unwrap_or(body.ends_at());
        Self {
            body,
            begins_at,
            authored_release,
            release_at: authored_release.max(now.saturating_add(STROKE_LINGER)),
        }
    }

    /// Продлевает ещё открытый жест после нового движения.
    pub(super) fn renew(&mut self, now: Duration) -> bool {
        if now >= self.release_at {
            return false;
        }
        self.release_at = self.release_at.max(now.saturating_add(STROKE_LINGER));
        true
    }

    /// Показывает покой до начала, затем сохраняет позу удовольствия до отпускания.
    pub(super) fn pose(self, now: Duration) -> Option<Pose> {
        if now < self.begins_at {
            return Some(Pose::Idle);
        }
        let time = if now < self.release_at {
            now.min(
                self.authored_release
                    .saturating_sub(Duration::from_nanos(1)),
            )
        } else {
            self.authored_release
                .saturating_add(now.saturating_sub(self.release_at))
        };
        self.body.frame_at(time).map(|frame| frame.pose)
    }

    /// Возвращает момент окончания финальной фазы.
    pub(super) fn ends_at(self) -> Duration {
        self.release_at
            .saturating_add(self.body.ends_at().saturating_sub(self.authored_release))
    }
}

/// Действие ухода с предметом, который остаётся рядом с питомцем.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum CareKind {
    /// Кормление веточкой.
    Feed,
    /// Питьё из миски.
    Drink,
}

/// Воспроизведение ухода относительно текущей опоры.
#[derive(Clone, Copy)]
pub(super) struct Care {
    kind: CareKind,
    body: Animation,
}

impl Care {
    /// Строит последовательность с началом в момент принятия команды.
    pub(super) const fn new(kind: CareKind, now: Duration) -> Self {
        let frames = match kind {
            CareKind::Feed => animation::FEED,
            CareKind::Drink => animation::DRINK,
        };
        Self {
            kind,
            body: Animation::new(now, frames),
        }
    }

    /// Возвращает текущую позу или отсутствие после завершения действия.
    pub(super) fn pose(self, now: Duration) -> Option<Pose> {
        self.body.frame_at(now).map(|frame| frame.pose)
    }

    /// Возвращает момент окончания ухода по таймингу клипа.
    pub(super) fn ends_at(self) -> Duration {
        self.body.ends_at()
    }

    /// Выбирает слой ветки или воды, сохраняя регистрацию при редких кадрах.
    pub(super) fn show_props(self, now: Duration, body: Frame, props: &mut Props) {
        let Some(body_pose) = self.pose(now) else {
            return;
        };
        match self.kind {
            CareKind::Feed if body_pose == Pose::FeedSwallow => {}
            CareKind::Feed => {
                let pose = if self.reached(Pose::FeedBiteSecond, now) {
                    Pose::BranchFxBare
                } else if self.reached(Pose::FeedBiteFirst, now) {
                    Pose::BranchFxOneLeaf
                } else {
                    Pose::BranchFxTwoLeaves
                };
                props[0] = Some(attached(body, pose, animation::BRANCH_FX_ATTACHMENT));
            }
            CareKind::Drink => {
                let lift = self
                    .body
                    .starts_pose(Pose::DrinkLift)
                    .filter(|time| *time <= now);
                let bowl_pose = if lift.is_none() && self.reached(Pose::DrinkSip, now) {
                    Pose::BowlFxRipple
                } else {
                    Pose::BowlFxStill
                };
                let bowl = attached(body, bowl_pose, animation::BOWL_FX_ATTACHMENT);
                props[0] = Some(bowl);
                if let Some(start) = lift {
                    props[1] = water_drop(body, bowl, start, now);
                }
            }
        }
    }

    fn reached(self, pose: Pose, now: Duration) -> bool {
        self.body.starts_pose(pose).is_some_and(|time| time <= now)
    }
}

fn water_drop(body: Frame, bowl: Prop, start: Duration, now: Duration) -> Option<Prop> {
    let flight = Animation::new(start, animation::WATER_DROP_FX);
    let drop = flight.frame_at(now)?;
    let mut prop = attached(body, drop.pose, LIFT_CHIN.point());
    let water = BOWL_WATER.offset(bowl.size, bowl.mirrored);
    let end = Point::new(bowl.anchor.x + water.x, bowl.anchor.y + water.y);
    let splash = flight.starts_pose(Pose::WaterDropFxSplash)?;
    let duration = splash.saturating_sub(start).as_millis().max(1);
    let elapsed = now.saturating_sub(start).as_millis().min(duration);
    let interpolate =
        |from, to| from + (i128::from(to - from) * elapsed as i128 / duration as i128) as i32;
    prop.anchor = Point::new(
        interpolate(prop.anchor.x, end.x),
        interpolate(prop.anchor.y, end.y),
    );
    Some(prop)
}

fn attached(frame: Frame, pose: Pose, local: Point) -> Prop {
    let origin = frame.draw_origin();
    let x = if frame.mirrored {
        Size::NORMAL.width() - 1 - local.x
    } else {
        local.x
    };
    Prop {
        pose,
        anchor: Point::new(
            origin.x + frame.size.scale(x),
            origin.y + frame.size.scale(local.y),
        ),
        size: frame.size,
        mirrored: frame.mirrored,
        interactive: false,
    }
}

/// Поднимает знак сна во время сворачивания и оставляет его над спящим питомцем.
pub(super) fn sleeping_prop(body: Frame, sleep: Animation, now: Duration) -> Option<Prop> {
    let curl = sleep
        .starts_pose(Pose::SleepEnterCurl)
        .filter(|&curl| curl <= now)?;
    let rise_time = sleep.ends_at().saturating_sub(curl).as_millis().max(1);
    let elapsed = now.saturating_sub(curl).as_millis().min(rise_time);
    let mut sign = attached(body, Pose::SleepFxZ, animation::SLEEP_FX_ATTACHMENT);
    sign.anchor.y -= body.size.scale((elapsed * 10 / rise_time) as i32);
    Some(sign)
}

/// Редкая реакция на завершённые действия и её независимый слой.
#[derive(Default)]
pub(super) struct Affection {
    completed: u8,
    next_allowed: Duration,
    pending: Option<Duration>,
    started: Option<Duration>,
}

impl Affection {
    /// Ожидает успешного завершения подходящего действия.
    pub(super) fn after(&mut self, completed_at: Duration) {
        self.pending = Some(completed_at);
    }

    /// Регистрирует каждое завершение один раз и соблюдает паузу между эффектами.
    pub(super) fn advance(&mut self, now: Duration) {
        if let Some(completed_at) = self.pending.filter(|time| *time <= now) {
            self.pending = None;
            self.completed = (self.completed + 1).min(3);
            if self.completed == 3 && completed_at >= self.next_allowed {
                self.completed = 0;
                self.started = Some(completed_at);
                self.next_allowed = completed_at.saturating_add(Duration::from_secs(8));
            }
        }
    }

    /// Отменяет незавершённое действие и, по необходимости, видимое сердечко.
    pub(super) fn interrupt(&mut self, clear_effect: bool) {
        self.pending = None;
        if clear_effect {
            self.started = None;
        }
    }

    /// Возвращает мимику, если другой клип не занимает тело.
    pub(super) fn pose(&self, now: Duration) -> Option<Pose> {
        let start = self.started?;
        Animation::new(start, animation::HEART_REACTION)
            .frame_at(now)
            .map(|frame| frame.pose)
    }

    /// Возвращает поднимающееся над головой сердце, пропускающее ввод.
    pub(super) fn prop(&self, now: Duration, body: Frame) -> Option<Prop> {
        let start = self.started?;
        let effect = Animation::new(start, animation::HEART_FX);
        let frame = effect.frame_at(now)?;
        let elapsed = now.saturating_sub(start).as_millis();
        let length = (effect.ends_at() - start).as_millis().max(1);
        let rise = (elapsed * 24 / length) as i32;
        let mut heart = attached(body, frame.pose, animation::HEART_FX_ATTACHMENT);
        heart.anchor.y -= body.size.scale(rise);
        Some(heart)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_empty_branch_clears_when_the_pet_swallows() {
        let feeding = Care::new(CareKind::Feed, Duration::ZERO);
        let body = Frame {
            origin: Point::new(0, 0),
            pose: Pose::FeedChewSecond,
            size: Size::NORMAL,
            mirrored: false,
        };
        let mut chewing = [None; 5];
        feeding.show_props(Duration::from_millis(1430), body, &mut chewing);
        assert_eq!(chewing[0].unwrap().pose, Pose::BranchFxBare);

        let mut swallowing = [None; 5];
        let swallow = Duration::from_millis(1510);
        assert_eq!(feeding.pose(swallow), Some(Pose::FeedSwallow));
        feeding.show_props(swallow, body, &mut swallowing);
        assert!(swallowing[0].is_none());
    }

    #[test]
    fn stroking_waits_before_start_and_lingers_after_the_last_movement() {
        let mut stroke = Stroking::new(Duration::from_millis(100));
        assert_eq!(stroke.pose(Duration::from_millis(250)), Some(Pose::Idle));
        assert_eq!(
            stroke.pose(Duration::from_millis(270)),
            Some(Pose::PetStrokeNotice)
        );
        assert!(stroke.renew(Duration::from_millis(730)));
        assert_eq!(
            stroke.pose(Duration::from_millis(1150)),
            Some(Pose::PetStrokeEnjoy)
        );
        assert_eq!(
            stroke.pose(Duration::from_millis(1170)),
            Some(Pose::PetStrokeRelease)
        );
        assert!(stroke.pose(Duration::from_millis(1420)).is_none());
    }
}
