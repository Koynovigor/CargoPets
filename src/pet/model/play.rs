use std::time::Duration;

use crate::pet::{
    Desktop, Point,
    games::{Game, Playfield},
    leaf::LeafWalk,
    physics::{Fall, WindowSupport},
    traversal::{LeafSite, LeafStep, plan_leaf_route, random_leaf_site},
};

use super::{Motion, Pet};

impl Pet {
    /// Возвращает текущую опору, если питомец полностью на ней стоит.
    pub(super) fn seated_site(&self) -> Option<LeafSite> {
        let (grounded, floor) = self.desktop.ground(self.feet);
        if grounded != self.feet
            || self.feet.y != floor
            || (self.support.is_none() && self.feet.y != self.desktop.floor_y(self.feet))
        {
            return None;
        }
        Some(LeafSite {
            position: self.feet,
            support: self.support,
        })
    }

    fn ready_to_play(&self) -> bool {
        self.visible
            && self.press.is_none()
            && !matches!(self.motion, Motion::Falling(..) | Motion::Jump(_))
    }

    /// Создаёт сцену самолётика, если текущая опора подходит для игры.
    pub(super) fn start_plane(&self, now: Duration) -> Option<Game> {
        self.ready_to_play().then(|| self.seated_site()).flatten()?;
        Game::start(self.playfield(self.feet), self.size, now)
    }

    /// Выбирает достижимую точку для листа с заданным начальным числом.
    pub(super) fn choose_leaf(&self, now: Duration, seed: u64) -> Option<LeafSite> {
        let from = self.ready_to_play().then(|| self.seated_site()).flatten()?;
        random_leaf_site(&self.desktop, from, self.size, now, seed)
    }

    /// Возвращает границы игровой области вокруг питомца.
    pub(super) fn playfield(&self, home: Point) -> Playfield {
        Self::field_at(&self.desktop, home, self.support)
    }

    fn field_at(desktop: &Desktop, home: Point, support: Option<WindowSupport>) -> Playfield {
        let (top_left, bottom_right) = desktop.screen_bounds(home);
        let (left, right) = support.map_or((top_left.x, bottom_right.x), |support| {
            (support.left, support.right)
        });
        Playfield {
            home,
            support: (left, right - 1),
            screen: desktop.work_bounds(home),
        }
    }

    /// Обновляет сцену игры и завершает её после последней фазы.
    pub(super) fn advance_game(&mut self, now: Duration) {
        if let Some(game) = &self.game {
            let scene = game.scene(now);
            if let Some(support) = self.support {
                let updated = self.desktop.support_at(scene.feet);
                if updated.is_none_or(|updated| updated.id != support.id) {
                    self.game = None;
                    return;
                }
                self.support = updated;
            }
            self.feet = scene.feet;
            if scene.finished {
                self.game = None;
            }
        }
    }

    /// Перемещает питомца по текущему участку пути к листу.
    pub(super) fn advance_leaf_walk(&mut self, now: Duration) {
        if let Motion::LeafWalk(walk) = self.motion {
            let (feet, finished) = walk.step(now);
            self.feet = feet;
            self.support = self.desktop.support_at(feet);
            if finished {
                self.motion = Motion::Resting;
            }
        }
    }

    /// Обновляет лист и выбирает следующий участок пути с текущей опоры.
    pub(super) fn advance_leaf(&mut self, now: Duration) {
        if let Some(leaf) = &mut self.leaf {
            leaf.advance_fall(now);
        }
        if self.leaf.as_ref().is_some_and(|leaf| leaf.finished(now)) {
            self.leaf = None;
        }
        if self.press.is_some() || !matches!(self.motion, Motion::Resting) {
            return;
        }
        let Some(from) = self.seated_site() else {
            return;
        };
        let Some(leaf) = &mut self.leaf else { return };
        if !leaf.seeking() {
            return;
        }
        let goal = leaf.site();
        if from.position == goal.position
            && from.support.map(|support| support.id) == goal.support.map(|support| support.id)
        {
            leaf.eat(now);
            return;
        }
        match plan_leaf_route(&self.desktop, from, goal, self.size, now) {
            Some(LeafStep::Walk(to)) => {
                self.motion = Motion::LeafWalk(LeafWalk::new(self.feet, to, self.size, now))
            }
            Some(LeafStep::Jump(jump)) => self.motion = Motion::Jump(jump),
            Some(LeafStep::Drop(from)) => {
                self.feet = from;
                self.support = None;
                self.motion = Motion::Falling(Fall::new(from.y, now), None);
            }
            None => leaf.block(),
        }
    }
}
