use std::time::Duration;

use crate::pet::{
    Desktop, Point, Pose, Size, WindowId,
    animation::{self, Animation, Sample},
    physics::{Fall, JumpTarget, WindowSupport, between, rising_y},
};

/// Прыжок на другую кромку с аналитической траекторией отрыва и снижения.
#[derive(Clone, Copy)]
pub(in crate::pet) struct Jump {
    origin: Point,
    approach: Option<JumpApproach>,
    goal: WindowSupport,
    keep_destination: bool,
    body: Animation,
    takeoff: Duration,
    descent: Fall,
    apex_at: Duration,
    goal_at: Duration,
    checked_at: Duration,
}

#[derive(Clone, Copy)]
struct JumpApproach {
    from: i32,
    start: Duration,
    end: Duration,
}

impl Jump {
    const APPROACH_SPEED: i32 = 120;

    /// Находит ближайшую цель, до которой траектория не пересекает другую опору.
    pub(in crate::pet) fn new(
        desktop: &Desktop,
        feet: Point,
        support: Option<WindowSupport>,
        size: Size,
        start: Duration,
    ) -> Option<Self> {
        let target = desktop
            .jump_destinations(feet, support.map(|source| source.id), support, size)
            .min_by_key(JumpTarget::score)?;
        Self::plan(feet, target, size, start, false)
    }

    /// Начинает выбранный участок маршрута к угощению, сохраняя цель при пересчёте.
    /// Возвращает `None`, если в клипе прыжка нет фазы отрыва.
    pub(in crate::pet) fn for_food(
        feet: Point,
        target: JumpTarget,
        size: Size,
        start: Duration,
    ) -> Option<Self> {
        Self::plan(feet, target, size, start, true)
    }

    /// Пересчитывает путь до отрыва, сохраняя начатую фазу подготовки.
    pub(in crate::pet) fn replan(
        self,
        desktop: &Desktop,
        support: WindowSupport,
        size: Size,
        now: Duration,
    ) -> Option<Self> {
        let feet = support.position;
        let target = desktop
            .jump_destinations(feet, Some(support.id), Some(support), size)
            .filter(|target| !self.keep_destination || target.support.id == self.goal.id)
            .min_by_key(JumpTarget::score)?;
        if target.origin == self.origin && target.support == self.goal {
            return Some(self);
        }
        let start = if target.origin == feet && self.walking(now).is_none() {
            self.body.starts_pose(Pose::LedgeJumpAnticipate)?
        } else {
            now
        };
        Self::plan(feet, target, size, start, self.keep_destination)
    }

    /// Уточняет маршрут с указанной опоры, сохраняя отдельно выбранное окно.
    pub(in crate::pet) fn replan_from(
        self,
        desktop: &Desktop,
        feet: Point,
        source: Option<WindowId>,
        size: Size,
    ) -> Option<Self> {
        let target = desktop
            .jump_destinations(feet, source, None, size)
            .filter(|target| !self.keep_destination || target.support.id == self.goal.id)
            .min_by_key(JumpTarget::score)?;
        let start = self.body.starts_pose(Pose::LedgeJumpAnticipate)?;
        Self::plan(feet, target, size, start, self.keep_destination)
    }

    fn plan(
        feet: Point,
        target: JumpTarget,
        size: Size,
        start: Duration,
        keep_destination: bool,
    ) -> Option<Self> {
        let origin = target.origin;
        let distance = feet.x.abs_diff(origin.x);
        let approach = (distance > 0).then(|| JumpApproach {
            from: feet.x,
            start,
            end: start.saturating_add(Duration::from_secs_f64(
                f64::from(distance) / f64::from(size.scale(Self::APPROACH_SPEED)),
            )),
        });
        let body = Animation::new(
            approach.map_or(start, |walk| walk.end),
            animation::LEDGE_JUMP,
        );
        let takeoff = body.starts_pose(Pose::LedgeJumpLaunch)?;
        let apex_at = takeoff.saturating_add(target.ascent);
        let descent = Fall::new(target.apex_y, apex_at);
        Some(Self {
            origin,
            approach,
            goal: target.support,
            keep_destination,
            body,
            takeoff,
            descent,
            apex_at,
            goal_at: descent.impact_at(target.support.position.y).0,
            checked_at: apex_at,
        })
    }

    /// Проверяет, завершились ли подход по опоре и подготовка к отрыву.
    pub(in crate::pet) fn airborne(self, now: Duration) -> bool {
        now >= self.takeoff
    }

    /// Возвращает текущий кадр подхода, прыжка или падения.
    pub(in crate::pet) fn pose(self, now: Duration) -> Sample {
        if let Some(walk) = self.walking(now) {
            return animation::walking(now.saturating_sub(walk.start), Self::APPROACH_SPEED);
        }
        let time = self
            .body
            .starts_pose(Pose::LedgeJumpReach)
            .map_or(now, |reach| {
                let reach_at = self.apex_at.saturating_sub(Duration::from_millis(20));
                if now < reach_at {
                    now.min(reach - Duration::from_nanos(1))
                } else {
                    reach.saturating_add(now - reach_at)
                }
            });
        self.body
            .frame_at(time)
            .unwrap_or_else(|| Pose::LedgeJumpReach.into())
    }

    /// Отражает спрайт влево по направлению подхода или прыжка.
    pub(in crate::pet) fn mirrored(self, now: Duration) -> bool {
        if let Some(walk) = self.walking(now) {
            self.origin.x < walk.from
        } else {
            self.goal.position.x < self.origin.x
        }
    }

    /// Вычисляет текущую точку лап в воздухе или на исходной опоре.
    pub(in crate::pet) fn feet(self, now: Duration) -> Point {
        if let Some(walk) = self.walking(now) {
            let x = between(
                walk.from,
                self.origin.x,
                now.saturating_sub(walk.start),
                walk.end - walk.start,
            );
            return Point::new(x, self.origin.y);
        }
        let y = if now < self.apex_at {
            rising_y(
                self.origin.y,
                self.descent.origin_y(),
                now.saturating_sub(self.takeoff),
                self.apex_at - self.takeoff,
            )
        } else {
            self.descent.y_at(now)
        };
        Point::new(self.x_at(now), y)
    }

    fn walking(self, now: Duration) -> Option<JumpApproach> {
        self.approach.filter(|walk| now < walk.end)
    }

    /// Находит первую новую точку контакта на снижении по текущим кромкам.
    pub(in crate::pet) fn advance(
        &mut self,
        desktop: &Desktop,
        now: Duration,
    ) -> Option<(Point, Fall)> {
        let contact = self.contact(desktop, now);
        self.checked_at = now.max(self.apex_at);
        contact.map(|point| (point, self.descent))
    }

    fn x_at(self, now: Duration) -> i32 {
        between(
            self.origin.x,
            self.goal.position.x,
            now.saturating_sub(self.takeoff),
            self.goal_at - self.takeoff,
        )
    }

    fn contact(self, desktop: &Desktop, now: Duration) -> Option<Point> {
        desktop.landing_along(self.descent, self.checked_at, now, |time| self.x_at(time))
    }
}
