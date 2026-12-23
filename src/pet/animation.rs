use std::time::Duration;

use super::{Point, Size};

include!("animation_catalog.rs");

impl Pose {
    /// Возвращает точку рта для фаз, синхронизированных с реквизитом.
    pub(crate) fn mouth(self) -> Option<Point> {
        LANDMARKS.iter().find_map(|&(pose, role, landmark)| {
            (pose == self && matches!(role, LandmarkName::Mouth)).then_some(landmark.point)
        })
    }
}

/// Точка кадра и его растровая привязка в нормализованной ориентации.
#[derive(Clone, Copy)]
pub(super) struct Landmark {
    point: Point,
    anchor: Point,
    width: i32,
}

impl Landmark {
    /// Возвращает точку до отражения и масштабирования.
    pub(super) const fn local(self) -> Point {
        self.point
    }

    const fn new(point: Point, anchor: Point, width: i32) -> Self {
        Self {
            point,
            anchor,
            width,
        }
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
    pub(super) fn frame_at(self, now: Duration) -> Option<Sample> {
        sample(
            self.frames,
            now.saturating_sub(self.start).as_millis(),
            false,
        )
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

/// Текущая фаза и доля соседней позы для плавного движения.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Sample {
    /// Логическая поза для событий и контактов.
    pub(super) pose: Pose,
    /// Соседняя поза и её вклад в диапазоне 0–255.
    pub(super) blend: Option<(Pose, u8)>,
    /// Подъём над опорой в логических пикселях.
    pub(super) lift: i32,
}

impl From<Pose> for Sample {
    fn from(pose: Pose) -> Self {
        Self {
            pose,
            blend: None,
            lift: 0,
        }
    }
}

/// Скорость прогулки в логических пикселях в секунду при исходном темпе клипа.
pub(super) const WALK_SPEED: i32 = 72;

/// Согласует темп шага с горизонтальной скоростью движения по опоре.
pub(super) fn walking(elapsed: Duration, speed: i32) -> Sample {
    let time = elapsed.as_millis() * speed as u128 / WALK_SPEED as u128;
    loop_pose(LEDGE_WALK, time)
}

/// Выбирает фазу повторяющегося движения с учётом времени и темпа.
pub(super) fn loop_pose(frames: &[Cel], elapsed_ms: u128) -> Sample {
    let length: u128 = frames
        .iter()
        .map(|frame| u128::from(frame.milliseconds))
        .sum();
    sample(frames, elapsed_ms % length, true).unwrap_or_else(|| Pose::Idle.into())
}

fn sample(frames: &[Cel], mut time: u128, looping: bool) -> Option<Sample> {
    let mut previous = if looping {
        frames.last()?.pose
    } else {
        match frames.first()?.pose {
            Pose::SleepWakeBlink => Pose::SleepEnterCurl,
            Pose::FoodFoundNotice => Pose::FoodSniffSniffB,
            Pose::LedgeStopPlant => Pose::LedgeWalkNearPlace,
            Pose::DragBrakePlant => Pose::DragRunNearContact,
            _ => Pose::Idle,
        }
    };
    for (index, cel) in frames.iter().enumerate() {
        let duration = u128::from(cel.milliseconds);
        if time >= duration {
            previous = cel.pose;
            time -= duration;
            continue;
        }
        let pose = cel.pose;
        let t = time as f32 / duration as f32;
        let next = frames.get(index + 1).map(|cel| cel.pose);
        // Укус и контакт с опорой должны наступать точно в начале фазы.
        let contact = matches!(
            pose,
            Pose::FeedBiteFirst
                | Pose::SnowLeapCatch
                | Pose::FeedBiteSecond
                | Pose::FoodFoundBite
                | Pose::LandHardContact
                | Pose::LandSoftContact
                | Pose::Landing
        );
        let (other, weight) = if contact {
            (pose, 0.0)
        } else if !looping
            && next.is_none()
            && t >= 0.5
            && !matches!(
                pose,
                Pose::SleepEnterCurl
                    | Pose::DragBrakeHeld
                    | Pose::LedgeJumpReach
                    | Pose::FoodSniffSniffB
                    | Pose::SupportSurpriseTuck
            )
        {
            (Pose::Idle, t * 2.0 - 1.0)
        } else {
            let span = if looping {
                1.0
            } else if next.is_none() {
                0.5
            } else {
                0.85
            };
            (previous, (1.0 - t / span).max(0.0))
        };
        // На непрерывном шаге опорная лапа перемещается равномерно между ключами.
        let eased = if looping {
            weight
        } else {
            weight * weight * (3.0 - 2.0 * weight)
        };
        let blend =
            (other != pose && eased > 0.0).then_some((other, (255.0 * eased).round() as u8));
        let lift = if cel.lift > 0 {
            jump_lift(frames, index, t)
        } else {
            0
        };
        return Some(Sample { pose, blend, lift });
    }
    None
}

// Ключи высоты заданы внутри фаз полёта. Вершина дуги имеет горизонтальную касательную.
fn jump_lift(frames: &[Cel], index: usize, t: f32) -> i32 {
    let key = frames[index];
    let before = index.checked_sub(1).map_or(0, |i| frames[i].lift);
    let after = frames.get(index + 1).map_or(0, |cel| cel.lift);
    // В первой трети достигаем высоты ключа, на границе фаз берём среднее.
    let midpoint = |other: i32| {
        if other == 0 {
            0.0
        } else {
            (other as f32 + key.lift as f32) * 0.5
        }
    };
    let (neighbor, distance) = if t < 1.0 / 3.0 {
        (before, 1.0 - t * 3.0)
    } else {
        (after, (t * 3.0 - 1.0) * 0.5)
    };
    let distance = if key.lift > before && key.lift > after {
        distance * distance
    } else {
        distance
    };
    (key.lift as f32 + (midpoint(neighbor) - key.lift as f32) * distance).round() as i32
}
