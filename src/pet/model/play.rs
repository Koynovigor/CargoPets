use std::time::Duration;

use crate::pet::{
    food::FoodWalk,
    physics::Fall,
    traversal::{FoodSite, FoodStep, plan_food_route, random_food_site},
};

use super::{Motion, Pet};

impl Pet {
    /// Возвращает текущую опору, если питомец полностью на ней стоит.
    pub(super) fn seated_site(&self) -> Option<FoodSite> {
        let (grounded, floor) = self.desktop.ground(self.feet);
        if grounded != self.feet
            || self.feet.y != floor
            || (self.support.is_none() && self.feet.y != self.desktop.floor_y(self.feet))
        {
            return None;
        }
        Some(FoodSite {
            position: self.feet,
            support: self.support,
        })
    }

    fn ready_to_play(&self) -> bool {
        self.visible
            && self.press.is_none()
            && !matches!(self.motion, Motion::Falling(..) | Motion::Jump(_))
    }

    /// Выбирает достижимую точку для угощения с заданным начальным числом.
    pub(super) fn choose_food(&self, now: Duration, seed: u64) -> Option<FoodSite> {
        let from = self.ready_to_play().then(|| self.seated_site()).flatten()?;
        random_food_site(&self.desktop, from, self.size, now, seed)
    }

    /// Перемещает питомца по текущему участку пути к угощению.
    pub(super) fn advance_food_walk(&mut self, now: Duration) {
        if let Motion::FoodWalk(walk) = self.motion {
            let (feet, finished) = walk.step(now);
            self.feet = feet;
            self.support = self.desktop.support_at(feet);
            if finished {
                self.motion = Motion::Resting;
            }
        }
    }

    /// Обновляет угощение и выбирает следующий участок пути с текущей опоры.
    pub(super) fn advance_food(&mut self, now: Duration) {
        if let Some(food) = &mut self.food {
            food.advance_fall(now);
        }
        if self.food.as_ref().is_some_and(|food| food.finished(now)) {
            self.food = None;
        }
        if self.press.is_some() || !matches!(self.motion, Motion::Resting) {
            return;
        }
        let Some(from) = self.seated_site() else {
            return;
        };
        let Some(food) = &mut self.food else { return };
        if !food.seeking() {
            return;
        }
        let goal = food.approach(&self.desktop, from, self.size);
        if from.position == goal.position
            && from.support.map(|support| support.id) == goal.support.map(|support| support.id)
        {
            food.eat(now);
            return;
        }
        match plan_food_route(&self.desktop, from, goal, self.size, now) {
            Some(FoodStep::Walk(to)) => {
                self.motion = Motion::FoodWalk(FoodWalk::new(self.feet, to, self.size, now))
            }
            Some(FoodStep::Jump(jump)) => self.motion = Motion::Jump(jump),
            Some(FoodStep::Drop(from)) => {
                self.feet = from;
                self.support = None;
                self.motion = Motion::Falling(Fall::new(from.y, now), None);
            }
            None => food.block(),
        }
    }
}
