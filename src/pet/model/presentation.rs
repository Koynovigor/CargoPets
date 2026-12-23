use std::time::Duration;

use crate::pet::{
    Frame, PAWS_X, PAWS_Y, Point, Pose, View, activity::sleeping_prop, animation::Sample,
    food::FoodRun,
};

use super::{Arrival, Motion, Pet, Press};

impl Pet {
    /// Возвращает состояние для экрана без изменения модели.
    pub(crate) fn view(&self, now: Duration) -> View {
        let (mut sample, mut mirrored, mut animated) = self.presentation(now);
        if matches!(self.motion, Motion::Resting)
            && self.press.is_none()
            && let Some(eating) = self
                .food
                .as_ref()
                .and_then(|food| food.stationary_pose(now))
        {
            (sample, mirrored, animated) = eating;
        }
        let activity_active = matches!(
            self.motion,
            Motion::Sleeping(_) | Motion::Walk(_) | Motion::FoodWalk(_) | Motion::Jump(_)
        ) || matches!(self.motion, Motion::Feeding(care) if care.pose(now).is_some())
            || self.food.is_some();
        if !animated
            && !activity_active
            && self.press.is_none()
            && let Some(reaction) = self.affection.pose(now)
        {
            sample = reaction;
        }
        let frame = Frame {
            origin: Point::new(
                self.feet.x - self.size.scale(PAWS_X),
                self.feet.y - self.size.scale(PAWS_Y) - self.size.scale(sample.lift),
            ),
            pose: sample.pose,
            blend: sample.blend,
            size: self.size,
            mirrored,
        };
        let festive = self.winter.festive();
        let mut props = [None; 5];
        if self.visible {
            if let Motion::Feeding(care) = self.motion {
                care.show_props(now, frame, &mut props);
            }
            if let Motion::Sleeping(body) = self.motion {
                props[0] = sleeping_prop(frame, body, now, festive);
            }
            if let Some(food) = &self.food {
                let held = match self.press {
                    Some(Press::Food {
                        anchor_start,
                        preview,
                        ..
                    }) => Some(preview.unwrap_or(anchor_start)),
                    _ => None,
                };
                props[0] = food.prop(self.size, held, now);
            }
            props[4] = self.affection.prop(now, frame, festive);
        }
        let mut view = View {
            scene: None,
            countdown: None,
            festive,
            frame,
            needs_timer: self.visible
                && (animated
                    || props[4].is_some()
                    || self.food.as_ref().is_some_and(FoodRun::falling)),
            visible: self.visible,
            activity_active: self.visible && activity_active,
            props,
            speech: self.visible.then(|| self.routine.speech_at(now)).flatten(),
        };
        self.present_winter(&mut view, now);
        view
    }

    /// Выбирает позу, подъём, направление и наличие анимации для текущего движения.
    pub(super) fn presentation(&self, now: Duration) -> (Sample, bool, bool) {
        if let Some(Press::Dragging(drag)) = &self.press {
            return drag.view(now);
        }
        match self.motion {
            Motion::Reaction(animation)
            | Motion::Landing {
                animation,
                arrival: Arrival::Fall,
            } => animation
                .frame_at(now)
                .map_or((Pose::Idle.into(), false, false), |cel| (cel, false, true)),
            Motion::Riding(animation, mirrored)
            | Motion::Landing {
                animation,
                arrival: Arrival::Jump { mirrored },
            } => animation
                .frame_at(now)
                .map_or((Pose::Idle.into(), false, false), |cel| {
                    (cel, mirrored, true)
                }),
            Motion::Sleeping(animation) => animation
                .frame_at(now)
                .map_or((Pose::SleepEnterCurl.into(), false, false), |cel| {
                    (cel, false, true)
                }),
            Motion::Stroking(stroking) => stroking
                .pose(now)
                .map_or((Pose::Idle.into(), false, false), |pose| {
                    (pose, false, true)
                }),
            Motion::Feeding(care) => care
                .pose(now)
                .map_or((Pose::Idle.into(), false, false), |pose| {
                    (pose, false, true)
                }),
            Motion::Falling(_, surprise) => (
                surprise
                    .and_then(|clip| clip.frame_at(now))
                    .unwrap_or_else(|| Pose::Descent.into()),
                false,
                true,
            ),
            Motion::Walk(walk) => self
                .support
                .and_then(|support| walk.step(support, self.size, now))
                .and_then(|(_, pose)| pose)
                .map_or((Pose::Idle.into(), false, false), |pose| {
                    (pose, walk.mirrored(), true)
                }),
            Motion::FoodWalk(walk) => {
                let (pose, mirrored) = walk.pose(now);
                (pose, mirrored, true)
            }
            Motion::Jump(jump) => (jump.pose(now), jump.mirrored(now), true),
            Motion::Resting => (Pose::Idle.into(), false, false),
        }
    }
}
