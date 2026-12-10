use std::time::Duration;

use crate::pet::{
    Frame, PAWS_X, PAWS_Y, Point, Pose, View, activity::sleeping_prop, leaf::LeafRun,
};

use super::{Motion, Pet, Press};

impl Pet {
    /// Возвращает состояние для экрана без изменения модели.
    pub(crate) fn view(&self, now: Duration) -> View {
        let (mut pose, mut lift, mut mirrored, mut animated) = self.presentation(now);
        let game = self.game.as_ref().map(|game| game.scene(now));
        if let Some(scene) = &game {
            (pose, lift, mirrored, animated) = (scene.pose, 0, scene.mirrored, scene.animated);
        }
        if matches!(self.motion, Motion::Resting)
            && self.press.is_none()
            && let Some((leaf_pose, leaf_animated)) = self
                .leaf
                .as_ref()
                .and_then(|leaf| leaf.stationary_pose(now))
        {
            (pose, lift, mirrored, animated) = (leaf_pose, 0, false, leaf_animated);
        }
        let activity_active = matches!(
            self.motion,
            Motion::Sleeping(_) | Motion::Walk(_) | Motion::LeafWalk(_) | Motion::Jump(_)
        ) || matches!(self.motion, Motion::Feeding(care) if care.pose(now).is_some())
            || self.leaf.is_some()
            || game.as_ref().is_some_and(|scene| !scene.finished);
        if !animated
            && !activity_active
            && self.press.is_none()
            && let Some(reaction) = self.affection.pose(now)
        {
            pose = reaction;
        }
        let feet = game.as_ref().map_or(self.feet, |scene| scene.feet);
        let frame = Frame {
            origin: Point::new(
                feet.x - self.size.scale(PAWS_X),
                feet.y - self.size.scale(PAWS_Y) - self.size.scale(lift),
            ),
            pose,
            size: self.size,
            mirrored,
        };
        let mut props = [None; 5];
        if self.visible {
            if let Some(scene) = game {
                props = scene.props;
            }
            if let Motion::Feeding(care) = self.motion {
                care.show_props(now, frame, &mut props);
            }
            if let Motion::Sleeping(body) = self.motion {
                props[0] = sleeping_prop(frame, body, now);
            }
            if let Some(leaf) = &self.leaf {
                let held = match self.press {
                    Some(Press::Leaf {
                        anchor_start,
                        preview,
                        ..
                    }) => Some(preview.unwrap_or(anchor_start)),
                    _ => None,
                };
                props[0] = leaf.prop(self.size, held, now);
            }
            props[4] = self.affection.prop(now, frame);
        }
        View {
            frame,
            needs_timer: self.visible
                && (animated
                    || props[4].is_some()
                    || self.leaf.as_ref().is_some_and(LeafRun::falling)),
            visible: self.visible,
            activity_active: self.visible && activity_active,
            props,
            speech: self.visible.then(|| self.routine.speech_at(now)).flatten(),
        }
    }

    /// Выбирает позу, подъём, направление и наличие анимации для текущего движения.
    pub(super) fn presentation(&self, now: Duration) -> (Pose, i32, bool, bool) {
        if let Some(Press::Dragging(drag)) = &self.press {
            let (pose, mirrored, animated) = drag.view(now);
            return (pose, 0, mirrored, animated);
        }
        match self.motion {
            Motion::Reaction(animation) | Motion::Landing { animation, .. } => animation
                .frame_at(now)
                .map_or((Pose::Idle, 0, false, false), |cel| {
                    (cel.pose, cel.lift, false, true)
                }),
            Motion::Riding(animation, mirrored) => animation
                .frame_at(now)
                .map_or((Pose::Idle, 0, false, false), |cel| {
                    (cel.pose, 0, mirrored, true)
                }),
            Motion::Sleeping(animation) => animation
                .frame_at(now)
                .map_or((Pose::SleepEnterCurl, 0, false, false), |cel| {
                    (cel.pose, cel.lift, false, true)
                }),
            Motion::Stroking(stroking) => stroking
                .pose(now)
                .map_or((Pose::Idle, 0, false, false), |pose| (pose, 0, false, true)),
            Motion::Feeding(care) => care
                .pose(now)
                .map_or((Pose::Idle, 0, false, false), |pose| (pose, 0, false, true)),
            Motion::Falling(_, surprise) => (
                surprise
                    .and_then(|clip| clip.frame_at(now))
                    .map_or(Pose::Descent, |cel| cel.pose),
                0,
                false,
                true,
            ),
            Motion::Walk(walk) => self
                .support
                .and_then(|support| walk.step(support, self.size, now))
                .and_then(|(_, pose)| pose)
                .map_or((Pose::Idle, 0, false, false), |pose| {
                    (pose, 0, walk.mirrored(), true)
                }),
            Motion::LeafWalk(walk) => {
                let (pose, mirrored) = walk.pose(now);
                (pose, 0, mirrored, true)
            }
            Motion::Jump(jump) => (jump.pose(now), 0, jump.mirrored(now), true),
            Motion::Resting => (Pose::Idle, 0, false, false),
        }
    }
}
