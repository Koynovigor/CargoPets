use std::time::Duration;

use crate::pet::{
    Desktop, PAWS_Y, Point, Size,
    animation::{self, Animation, CLICK_JUMP, LAND_HARD, LAND_SOFT},
    physics::Fall,
    traversal::{FoodSite, Jump, Walk},
};

const HARD_IMPACT_SPEED: f64 = 500.0;

use super::{Arrival, Motion, Pet, Press};

impl Pet {
    /// Меняет масштаб и пересчитывает требования к высоте над опорой.
    pub(super) fn resize(&mut self, size: Size, now: Duration) {
        if self.size == size {
            return;
        }
        self.size = size;
        self.desktop.set_headroom(size.scale(PAWS_Y));
        self.press = None;
        self.stroke = None;
        if matches!(self.motion, Motion::Walk(_) | Motion::FoodWalk(_))
            || (self.food.is_some()
                && matches!(self.motion, Motion::Jump(jump) if !jump.airborne(now)))
        {
            self.motion = Motion::Resting;
        }
        if let Some(food) = &mut self.food {
            food.refresh_site(&self.desktop, size, now);
            food.retry(now);
        }
    }

    /// Переносит контакт и активные маршруты на новый снимок рабочего стола.
    pub(super) fn set_desktop(&mut self, mut desktop: Desktop, now: Duration) {
        desktop.set_headroom(self.size.scale(PAWS_Y));
        let last_feet = self.feet;
        let target_moved = self
            .food
            .as_mut()
            .is_some_and(|food| food.refresh_site(&desktop, self.size, now));
        if self.visible
            && !matches!(self.press, Some(Press::Dragging(_) | Press::Pending { .. }))
            // После отрыва исходное окно уже не сдвигает траекторию.
            && !matches!(self.motion, Motion::Jump(jump) if jump.airborne(now))
            && let Some(support) = self.support.take()
        {
            if let Some(translated) = desktop.translated_support(support.id, support.offset_x()) {
                if let Motion::Jump(jump) = self.motion {
                    let plan = (!target_moved)
                        .then(|| jump.replan(&desktop, translated, self.size, now))
                        .flatten();
                    self.motion = plan.map_or(Motion::Resting, Motion::Jump);
                } else if translated.position != self.feet
                    && self.food.is_none()
                    && !matches!(
                        self.motion,
                        Motion::Sleeping(_) | Motion::Stroking(_) | Motion::Walk(_)
                    )
                    && !matches!(self.motion, Motion::Feeding(care) if care.pose(now).is_some())
                    && !matches!(self.motion, Motion::Reaction(reaction)
                        | Motion::Landing { animation: reaction, .. } if reaction.frame_at(now).is_some())
                {
                    let moving_left = translated.position.x < self.feet.x;
                    let vertical = translated.position.x == self.feet.x;
                    self.motion = match self.motion {
                        Motion::Riding(clip, mirrored) if now < clip.ends_at() => {
                            Motion::Riding(clip, if vertical { mirrored } else { moving_left })
                        }
                        _ => {
                            Motion::Riding(Animation::new(now, animation::WINDOW_RIDE), moving_left)
                        }
                    };
                }
                self.feet = translated.position;
                self.support = Some(translated);
            } else {
                self.affection.interrupt(true);
                self.motion = Motion::Falling(
                    Fall::new(self.feet.y, now),
                    Some(Animation::new(now, animation::SUPPORT_SURPRISE)),
                );
            }
        } else if self.support.is_none()
            && let Motion::Jump(jump) = self.motion
            && !jump.airborne(now)
        {
            let plan = (!target_moved
                && desktop.floor_y(self.feet) == self.feet.y
                && desktop.ground(self.feet).0 == self.feet)
                .then(|| jump.replan_from(&desktop, self.feet, None, self.size))
                .flatten();
            self.motion = plan.map_or(Motion::Resting, Motion::Jump);
        }
        self.desktop = desktop;
        if self
            .food
            .as_ref()
            .is_some_and(|food| !self.desktop.contains_feet(food.site().position))
        {
            self.food = None;
            if matches!(self.press, Some(Press::Food { .. })) {
                self.press = None;
            }
            if matches!(self.motion, Motion::FoodWalk(_)) {
                self.motion = Motion::Resting;
            }
        }
        if let Motion::FoodWalk(walk) = self.motion
            && (target_moved
                || last_feet != self.feet
                || !walk.can_continue(
                    &self.desktop,
                    FoodSite {
                        position: self.feet,
                        support: self.support,
                    },
                ))
        {
            self.motion = Motion::Resting;
        }
        if let Some(food) = &mut self.food
            && (food.site().position != self.feet
                || food.site().support.map(|support| support.id)
                    != self.support.map(|support| support.id))
        {
            food.retry(now);
        }
    }

    /// Продвигает траекторию до первой доступной опоры.
    pub(super) fn apply_gravity(&mut self, now: Duration) {
        if !self.visible
            || self
                .press
                .as_ref()
                .is_some_and(|press| !matches!(press, Press::Food { .. }))
        {
            return;
        }

        if let Motion::Jump(mut jump) = self.motion {
            let airborne = jump.airborne(now);
            if airborne {
                self.support = None;
            }
            if let Some((contact, fall)) = jump.advance(&self.desktop, now) {
                self.feet = contact;
                self.support = self.desktop.support_at(contact);
                self.land(
                    fall,
                    contact.y,
                    Arrival::Jump {
                        mirrored: jump.mirrored(now),
                    },
                );
                return;
            }
            self.feet = jump.feet(now);
            let on_display = if airborne {
                self.desktop.contains_feet(self.feet)
            } else {
                self.support = self.desktop.support_at(self.feet);
                self.desktop.ground(self.feet).0 == self.feet
            };
            if on_display {
                self.motion = Motion::Jump(jump);
                return;
            }
            self.motion = Motion::Resting;
        }

        let (feet, mut landing_y) = self.desktop.ground(self.feet);
        if let Motion::Falling(fall, Some(_)) = self.motion
            && feet.y == fall.origin_y()
            && feet.y == landing_y
            && self.desktop.support_at(feet).is_some()
        {
            // Выпавшая опора не переходит к другому окну на той же высоте.
            landing_y = self.desktop.ground(Point::new(feet.x, feet.y + 1)).1;
        }
        if feet != self.feet {
            self.feet = feet;
            self.motion = Motion::Resting;
        }
        if self.feet.y == landing_y {
            if let Motion::Falling(fall, _) = self.motion {
                self.land(fall, landing_y, Arrival::Fall);
            }
            self.support = self.desktop.support_at(self.feet);
            return;
        }

        let Motion::Falling(fall, _) = self.motion else {
            self.support = None;
            let (sample, _, _) = self.presentation(now);
            self.feet.y -= self.size.scale(sample.lift);
            let (feet, _) = self.desktop.ground(self.feet);
            self.feet = feet;
            self.affection.interrupt(true);
            self.motion = Motion::Falling(Fall::new(self.feet.y, now), None);
            return;
        };
        // Ограничиваем весь пройденный отрезок первой опорой даже при редких тиках.
        self.feet.y = fall.y_at(now).min(landing_y);
        if self.feet.y == landing_y {
            self.land(fall, landing_y, Arrival::Fall);
            self.support = self.desktop.support_at(self.feet);
        }
    }

    fn land(&mut self, fall: Fall, y: i32, arrival: Arrival) {
        let (contact, speed) = fall.impact_at(y);
        let frames = if speed >= HARD_IMPACT_SPEED {
            LAND_HARD
        } else {
            LAND_SOFT
        };
        let landing = Animation::new(contact, frames);
        self.affection.after(landing.ends_at());
        self.motion = Motion::Landing {
            animation: landing,
            arrival,
        };
    }

    /// Выполняет запрошенный прыжок с текущей опоры или прыгает на месте.
    pub(super) fn start_requested_jump(&mut self, now: Duration) {
        if !self.jump_pending
            || self.press.is_some()
            || matches!(self.motion, Motion::Falling(..) | Motion::Jump(_))
        {
            return;
        }
        self.jump_pending = false;
        self.stroke = None;
        self.affection.interrupt(true);
        self.food = None;
        self.restore_stretch = false;
        self.motion = Jump::new(&self.desktop, self.feet, self.support, self.size, now)
            .map_or_else(
                || Motion::Reaction(Animation::new(now, CLICK_JUMP)),
                Motion::Jump,
            );
    }

    /// Продвигает прогулку или начинает её по окончании реакции на посадку.
    pub(super) fn advance_window_activity(&mut self, now: Duration) {
        if let Motion::Landing { animation, arrival } = self.motion
            && animation.ends_at() <= now
            && !self.restore_stretch
        {
            let start = animation.ends_at();
            self.motion = Motion::Resting;
            if matches!(arrival, Arrival::Fall)
                && self.food.is_none()
                && start >= self.walk_allowed_at
                && let Some(support) = self.support
                && let Some(walk) = Walk::new(support, self.size, start)
            {
                // Ограничиваем частоту прогулок, не планируя пробуждение в покое.
                self.walk_allowed_at = start.saturating_add(Duration::from_secs(12));
                self.motion = Motion::Walk(walk);
            }
        }
        if let Motion::Walk(walk) = self.motion {
            let phase = self
                .support
                .and_then(|support| walk.step(support, self.size, now));
            if let Some((feet, pose)) = phase {
                self.feet = feet;
                self.support = self.desktop.support_at(feet);
                if pose.is_some() {
                    return;
                }
            }
            self.motion = Motion::Resting;
        }
    }
}
