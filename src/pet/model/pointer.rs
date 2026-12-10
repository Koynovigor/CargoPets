use std::time::Duration;

use crate::pet::{
    Point,
    activity::Stroking,
    animation::{self, Animation, CLICK_JUMP},
    gesture::{Drag, Stroke},
};

use super::{Motion, Pet, Press};

impl Pet {
    /// Начинает захват доступного листа или жест над телом питомца.
    pub(super) fn press(&mut self, cursor: Point, now: Duration) {
        if self.visible && self.press.is_none() {
            self.affection.interrupt(false);
            self.stroke = None;
            self.restore_stretch = false;
            if let Some(leaf) = self
                .leaf
                .as_ref()
                .and_then(|leaf| leaf.prop(self.size, None, now))
                .filter(|prop| {
                    let radius = u64::from(self.size.scale(16).unsigned_abs());
                    let x = u64::from(prop.anchor.x.abs_diff(cursor.x));
                    let y = u64::from(prop.anchor.y.abs_diff(cursor.y));
                    prop.interactive
                        && x <= radius
                        && y <= radius
                        && x * x + y * y <= radius * radius
                })
            {
                self.press = Some(Press::Leaf {
                    cursor_start: cursor,
                    anchor_start: leaf.anchor,
                    preview: None,
                });
                if let Some(leaf) = &mut self.leaf {
                    leaf.retry(now);
                }
                if matches!(self.motion, Motion::LeafWalk(_))
                    || matches!(self.motion, Motion::Jump(jump) if !jump.airborne(now))
                {
                    self.motion = Motion::Resting;
                }
                return;
            }
            self.press = Some(Press::Pending {
                position: cursor,
                at: now,
                during_game: self.game.is_some() || self.leaf.is_some(),
            });
            if !matches!(self.motion, Motion::Sleeping(_)) {
                self.motion = Motion::Resting;
            }
            if let Some(leaf) = &mut self.leaf {
                leaf.retry(now);
            }
        }
    }

    /// Применяет перемещение после достижения порога перетаскивания.
    pub(super) fn move_pointer(&mut self, cursor: Point, now: Duration) {
        match self.press {
            Some(Press::Pending {
                position: start,
                at,
                ..
            }) if self.crossed_threshold(start, cursor) => {
                self.press = Some(Press::Dragging(Drag::new(
                    start, self.feet, at, cursor, now, self.size,
                )));
                self.motion = Motion::Resting;
                self.game = None;
                self.support = None;
                self.affection.interrupt(true);
            }
            Some(Press::Leaf {
                cursor_start,
                anchor_start,
                preview,
            }) if preview.is_some() || self.crossed_threshold(cursor_start, cursor) => {
                self.press = Some(Press::Leaf {
                    cursor_start,
                    anchor_start,
                    preview: Some(Point::new(
                        anchor_start.x + (cursor.x - cursor_start.x),
                        anchor_start.y + (cursor.y - cursor_start.y),
                    )),
                });
                if let Some(leaf) = &mut self.leaf {
                    leaf.retry(now);
                }
            }
            _ => {}
        }
        if let Some(Press::Dragging(drag)) = &mut self.press {
            drag.move_to(cursor, now, self.size);
            self.feet = drag.feet();
        }
    }

    /// Завершает жест, размещает лист или запускает реакцию на щелчок.
    pub(super) fn release(&mut self, cursor: Point, now: Duration) {
        self.move_pointer(cursor, now);
        let press = self.press.take();
        if let Some(Press::Leaf {
            preview: Some(anchor),
            ..
        }) = press
            && let Some(leaf) = &mut self.leaf
        {
            leaf.place(&self.desktop, anchor, self.size, now);
        }
        if matches!(
            press,
            Some(Press::Pending {
                during_game: false,
                ..
            })
        ) {
            let frames = if matches!(self.motion, Motion::Sleeping(_)) {
                animation::SLEEP_WAKE
            } else {
                CLICK_JUMP
            };
            self.motion = Motion::Reaction(Animation::new(now, frames));
        }
    }

    fn crossed_threshold(&self, start: Point, end: Point) -> bool {
        start.x.abs_diff(end.x) >= self.drag_threshold.x.unsigned_abs()
            || start.y.abs_diff(end.y) >= self.drag_threshold.y.unsigned_abs()
    }

    /// Распознаёт поглаживание при движении указателя над доступным спрайтом.
    pub(super) fn hover(&mut self, cursor: Point, now: Duration) {
        let view = self.view(now);
        let origin = view.frame.draw_origin();
        // Адаптер получает наведение только по видимым пикселям многослойного окна.
        let on_sprite = (0..self.size.width()).contains(&(cursor.x - origin.x))
            && (0..self.size.height()).contains(&(cursor.y - origin.y));
        if !self.visible || self.press.is_some() || !on_sprite {
            self.stroke = None;
            return;
        }
        if let Motion::Stroking(stroking) = &mut self.motion {
            let stroke = self.stroke.get_or_insert_with(|| Stroke::new(cursor));
            if stroke.moved(cursor, self.size) && stroking.renew(now) {
                self.affection.after(stroking.ends_at());
            }
            return;
        }
        if view.needs_timer || view.activity_active {
            self.stroke = None;
            return;
        }
        let stroke = self.stroke.get_or_insert_with(|| Stroke::new(cursor));
        if stroke.advance(cursor, self.size) {
            let stroking = Stroking::new(now);
            self.affection.after(stroking.ends_at());
            self.motion = Motion::Stroking(stroking);
        }
    }
}
