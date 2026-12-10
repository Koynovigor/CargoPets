use std::time::Duration;

use crate::pet::{
    Point, Pose, Side, Size,
    animation::{self, Animation},
    physics::{WindowSupport, between},
};

/// Шаги по одной открытой части кромки, привязанные к левому углу окна.
#[derive(Clone, Copy)]
pub(in crate::pet) struct Walk {
    from: i32,
    to: i32,
    side: Side,
    start: Duration,
    stop: Animation,
    peek: Option<Animation>,
    return_to: i32,
}

impl Walk {
    /// Выбирает ближайший безопасный конец коридора для короткой прогулки.
    pub(in crate::pet) fn new(support: WindowSupport, size: Size, start: Duration) -> Option<Self> {
        let x = support.position.x;
        let clearance = size.scale(32);
        let left = support.left + clearance;
        let right = support.right - 1 - clearance;
        if !(left..=right).contains(&x) {
            return None;
        }
        let minimum = size.scale(20);
        let travel = size.scale(120);
        let (limit, side) = [(left, Side::Left), (right, Side::Right)]
            .into_iter()
            .filter(|(end, _)| end.abs_diff(x) >= minimum as u32)
            .min_by_key(|(end, _)| end.abs_diff(x))?;
        let target = limit.clamp(x - travel, x + travel);
        let duration =
            Duration::from_secs_f64(f64::from(target.abs_diff(x)) / f64::from(size.scale(72)));
        let stop = Animation::new(start.saturating_add(duration), animation::LEDGE_STOP);
        let look = target == limit && support.corner(side).is_some();
        let peek = look.then(|| Animation::new(stop.ends_at(), animation::LOOK_DOWN));
        let window_x = support.window_origin.x;
        Some(Self {
            from: x - window_x,
            to: target - window_x,
            side,
            start,
            stop,
            peek,
            return_to: target - side.sign() * size.scale(24) - window_x,
        })
    }

    /// Возвращает текущую точку лап и позу, пока маршрут остаётся открытым.
    pub(in crate::pet) fn step(
        self,
        support: WindowSupport,
        size: Size,
        now: Duration,
    ) -> Option<(Point, Option<Pose>)> {
        let window_x = support.window_origin.x;
        let from = window_x + self.from;
        let to = window_x + self.to;
        let return_to = window_x + self.return_to;
        let clearance = size.scale(32);
        let corridor = support.left + clearance..=support.right - 1 - clearance;
        if !corridor.contains(&from) || !corridor.contains(&to) {
            return None;
        }

        let stop_start = self.stop.starts_pose(Pose::LedgeStopPlant)?;
        let (x, pose) = if now < stop_start {
            let elapsed = now.saturating_sub(self.start);
            let duration = stop_start.saturating_sub(self.start);
            (
                between(from, to, elapsed, duration),
                Some(animation::loop_pose(
                    animation::LEDGE_WALK,
                    elapsed.as_millis(),
                )),
            )
        } else if let Some(frame) = self.stop.frame_at(now) {
            (to, Some(frame.pose))
        } else if let Some(peek) = self.peek {
            let edge = if self.mirrored() {
                to - clearance
            } else {
                to + clearance + 1
            };
            if support.corner(self.side) != Some(edge) || !corridor.contains(&return_to) {
                return None;
            }
            let back_start = peek.starts_pose(Pose::LookDownBackStep)?;
            let back_end = peek.starts_pose(Pose::LookDownSafe)?;
            let x = between(
                to,
                return_to,
                now.saturating_sub(back_start),
                back_end - back_start,
            );
            (x, peek.frame_at(now).map(|frame| frame.pose))
        } else {
            (to, None)
        };
        Some((Point::new(x, support.position.y), pose))
    }

    /// Указывает, что питомец смотрит влево, в том числе при отступлении.
    pub(in crate::pet) fn mirrored(self) -> bool {
        self.side == Side::Left
    }
}
