use std::time::Duration;

use crate::pet::{
    Pose,
    animation::{self, Animation, CLICK_JUMP},
};

use super::{Motion, Pet};

impl Pet {
    /// Применяет наступившую случайную реакцию и обновляет учёт времени.
    pub(super) fn advance_routine(&mut self, now: Duration) {
        self.advance_snow(now);
        self.sync_reactions(now);
        self.routine
            .advance(now, self.visible && !self.winter.playing());
        if self.routine.reaction_due(now)
            && self.press.is_none()
            && self.food.is_none()
            && self.seated_site().is_some()
            && self.presentation(now).0.pose == Pose::Idle
        {
            let roll = self.reaction_random.next();
            if roll.is_multiple_of(3)
                && self.routine.speech_at(now).is_none()
                && self.winter.announce(now)
            {
                return;
            }
            let reaction = if roll.is_multiple_of(2) {
                animation::RESTORE_STRETCH
            } else {
                CLICK_JUMP
            };
            self.motion = Motion::Reaction(Animation::new(now, reaction));
        }
    }

    /// Обновляет расписание реакций с учётом видимости, сна и меню.
    pub(super) fn sync_reactions(&mut self, now: Duration) {
        let awake = !matches!(self.motion, Motion::Sleeping(_));
        self.routine.set_reactions_enabled(
            self.visible && awake && !self.menu_open && !self.winter.playing(),
            now,
        );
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
