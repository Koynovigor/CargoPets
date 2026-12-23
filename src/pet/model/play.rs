use std::time::Duration;

use crate::pet::{
    food::{FoodRun, FoodWalk},
    physics::Fall,
    traversal::{FoodSite, FoodStep, Jump, plan_food_route, random_food_site},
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

    /// Проверяет достижимость следующего угощения без изменения последовательности целей.
    pub(crate) fn can_hunt_food(&self) -> bool {
        let mut random = self.food_random;
        self.choose_food(random.next()).is_some()
    }

    /// Начинает поиск и расходует случайное число только при наличии доступной цели.
    pub(super) fn start_food_hunt(&mut self) {
        let mut random = self.food_random;
        if let Some(site) = self.choose_food(random.next()) {
            self.food_random = random;
            self.stroke = None;
            self.affection.interrupt(true);
            self.restore_stretch = false;
            self.motion = Motion::Resting;
            self.food = Some(FoodRun::new(site));
        }
    }

    fn choose_food(&self, seed: u64) -> Option<FoodSite> {
        if !self.can_start_ground_action() {
            return None;
        }
        random_food_site(&self.desktop, self.seated_site()?, self.size, seed)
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
        match plan_food_route(&self.desktop, from, goal, self.size) {
            Some(FoodStep::Walk(to)) => {
                self.motion = Motion::FoodWalk(FoodWalk::new(self.feet, to, self.size, now))
            }
            Some(FoodStep::Jump(target)) => {
                if let Some(jump) = Jump::for_food(self.feet, target, self.size, now) {
                    self.motion = Motion::Jump(jump);
                } else {
                    food.block();
                }
            }
            Some(FoodStep::Drop(from)) => {
                self.feet = from;
                self.support = None;
                self.motion = Motion::Falling(Fall::new(from.y, now), None);
            }
            None => food.block(),
        }
    }
}
