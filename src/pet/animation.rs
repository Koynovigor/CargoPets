use std::time::Duration;

use super::{Point, Size};

include!("animation_catalog.rs");

/// Точка кадра и его растровая привязка в нормализованной ориентации.
#[derive(Clone, Copy)]
pub(super) struct Landmark {
    point: Point,
    anchor: Point,
    width: i32,
}

impl Landmark {
    const fn new(point: Point, anchor: Point, width: i32) -> Self {
        Self {
            point,
            anchor,
            width,
        }
    }

    /// Возвращает координаты в нормализованном холсте при масштабе 100%.
    pub(super) const fn point(self) -> Point {
        self.point
    }

    /// Возвращает экранное смещение от привязки с учётом ориентации и масштаба.
    pub(super) const fn offset(self, size: Size, mirrored: bool) -> Point {
        let (x, anchor_x) = if mirrored {
            (
                self.width - 1 - self.point.x,
                self.width - 1 - self.anchor.x,
            )
        } else {
            (self.point.x, self.anchor.x)
        };
        Point::new(
            size.scale(x) - size.scale(anchor_x),
            size.scale(self.point.y) - size.scale(self.anchor.y),
        )
    }
}

/// Однократная последовательность кадров, выбранных по монотонному времени.
#[derive(Clone, Copy)]
pub(super) struct Animation {
    start: Duration,
    frames: &'static [Cel],
}

impl Animation {
    /// Запускает заданную последовательность с её первого кадра.
    pub(super) const fn new(start: Duration, frames: &'static [Cel]) -> Self {
        Self { start, frames }
    }

    /// Возвращает кадр для указанного времени или отсутствие после завершения.
    pub(super) fn frame_at(self, now: Duration) -> Option<Cel> {
        let mut elapsed = now.saturating_sub(self.start);
        for &frame in self.frames {
            let duration = Duration::from_millis(frame.milliseconds);
            if elapsed < duration {
                return Some(frame);
            }
            elapsed -= duration;
        }
        None
    }

    /// Возвращает первую отметку времени после последнего кадра.
    pub(super) fn ends_at(self) -> Duration {
        let length = self.frames.iter().fold(0_u64, |total, frame| {
            total.saturating_add(frame.milliseconds)
        });
        self.start.saturating_add(Duration::from_millis(length))
    }

    /// Находит момент начала указанной фазы этого клипа.
    pub(super) fn starts_pose(self, pose: Pose) -> Option<Duration> {
        let mut start = self.start;
        for frame in self.frames {
            if frame.pose == pose {
                return Some(start);
            }
            start = start.saturating_add(Duration::from_millis(frame.milliseconds));
        }
        None
    }
}

/// Продолжительность и смещение одного кадра относительно опоры лап.
#[derive(Clone, Copy)]
pub(super) struct Cel {
    /// Поза для отрисовки.
    pub(super) pose: Pose,
    /// Подъём кадра относительно опоры в пикселях при масштабе 100%.
    pub(super) lift: i32,
    milliseconds: u64,
}

const fn cel(pose: Pose, milliseconds: u64, lift: i32) -> Cel {
    Cel {
        pose,
        lift,
        milliseconds,
    }
}

/// Выбирает позу повторяющегося движения с учётом времени и темпа.
pub(super) fn loop_pose(frames: &[Cel], elapsed_ms: u128) -> Pose {
    let length: u128 = frames
        .iter()
        .map(|frame| u128::from(frame.milliseconds))
        .sum();
    let mut time = elapsed_ms % length;
    for frame in frames {
        let duration = u128::from(frame.milliseconds);
        if time < duration {
            return frame.pose;
        }
        time -= duration;
    }
    Pose::Idle
}
