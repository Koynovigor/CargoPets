use std::time::Duration;

use crate::pet::{
    Pose,
    animation::{self, Animation, CLICK_JUMP},
};

use super::{Motion, Pet};

impl Pet {
    /// Применяет наступившую случайную реакцию и обновляет учёт времени.
    pub(super) fn advance_routine(&mut self, now: Duration) {
        self.sync_reactions(now);
        if self.routine.reaction_due(now)
            && self.press.is_none()
            && self.game.is_none()
            && self.leaf.is_none()
            && self.seated_site().is_some()
            && self.presentation(now).0 == Pose::Idle
        {
            let reaction = if self.reaction_random.next().is_multiple_of(2) {
                animation::RESTORE_STRETCH
            } else {
                CLICK_JUMP
            };
            self.motion = Motion::Reaction(Animation::new(now, reaction));
        }
        self.routine.advance(now, self.visible);
    }

    /// Обновляет расписание реакций с учётом видимости, сна и меню.
    pub(super) fn sync_reactions(&mut self, now: Duration) {
        let awake = !matches!(self.motion, Motion::Sleeping(_));
        self.routine
            .set_reactions_enabled(self.visible && awake && !self.menu_open, now);
    }

    /// Запускает потягивание после возвращения питомца на рабочий стол.
    pub(super) fn stretch_after_restore(&mut self, now: Duration) {
        let start = match self.motion {
            Motion::Resting => now,
            Motion::Reaction(reaction)
            | Motion::Landing {
                animation: reaction,
                ..
            } if reaction.ends_at() <= now => reaction.ends_at(),
            _ => return,
        };
        self.restore_stretch = false;
        self.motion = Motion::Reaction(Animation::new(start, animation::RESTORE_STRETCH));
    }
}
