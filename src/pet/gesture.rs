use std::time::Duration;

use super::{
    Point, Pose, Size,
    animation::{self, Animation, Sample},
};

const BRAKE_AFTER: Duration = Duration::from_millis(110);
const SAMPLE_AFTER: Duration = Duration::from_millis(55);

/// Последовательность движений указателя в пределах спрайта.
pub(super) struct Stroke {
    last: Point,
    movements: u8,
}

impl Stroke {
    /// Использует первое попадание на спрайт как начало отсчёта.
    pub(super) const fn new(cursor: Point) -> Self {
        Self {
            last: cursor,
            movements: 0,
        }
    }

    /// Завершает жест после трёх заметных смещений без ограничения скорости.
    pub(super) fn advance(&mut self, cursor: Point, size: Size) -> bool {
        if !self.moved(cursor, size) {
            return false;
        }
        self.movements += 1;
        self.movements == 3
    }

    /// Запоминает заметное смещение, чтобы продлить уже начатое поглаживание.
    pub(super) fn moved(&mut self, cursor: Point, size: Size) -> bool {
        if distance(self.last, cursor) < f64::from(size.scale(4).max(1)) {
            return false;
        }
        self.last = cursor;
        true
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Left,
    Right,
    Up,
    Down,
}

impl Direction {
    fn between(from: Point, to: Point, previous: Option<Self>) -> Self {
        let dx = u64::from(from.x.abs_diff(to.x));
        let dy = u64::from(from.y.abs_diff(to.y));
        // Около диагонали сохраняем выбранную ось, чтобы дискретные координаты
        // указателя не переключали клип на каждом пикселе.
        let horizontal = if matches!(previous, Some(Self::Up | Self::Down)) {
            dx * 4 > dy * 5
        } else {
            dx * 5 >= dy * 4
        };
        if horizontal {
            if from.x > to.x {
                Self::Left
            } else {
                Self::Right
            }
        } else if from.y > to.y {
            Self::Up
        } else {
            Self::Down
        }
    }

    fn reverses(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Left, Self::Right) | (Self::Right, Self::Left)
        )
    }
}

/// Положение захвата и история движения указателя для покадровой реакции.
pub(super) struct Drag {
    offset: Point,
    cursor: Point,
    direction: Direction,
    sample_cursor: Point,
    sample_at: Duration,
    moved_at: Duration,
    playhead: u128,
    turn: Option<Animation>,
    cadence: u128,
}

impl Drag {
    /// Запоминает исходное смещение между указателем и лапами.
    pub(super) fn new(
        start: Point,
        feet: Point,
        pressed_at: Duration,
        cursor: Point,
        now: Duration,
        size: Size,
    ) -> Self {
        Self {
            offset: Point::new(start.x - feet.x, start.y - feet.y),
            cursor,
            direction: Direction::between(start, cursor, None),
            sample_cursor: cursor,
            sample_at: now,
            moved_at: now,
            playhead: 0,
            turn: None,
            cadence: cadence(
                distance(start, cursor),
                now.saturating_sub(pressed_at),
                size,
            ),
        }
    }

    /// Переносит захват и обновляет темп шага по последнему ненулевому смещению.
    pub(super) fn move_to(&mut self, cursor: Point, now: Duration, size: Size) {
        if self.cursor == cursor {
            return;
        }

        let elapsed = now.saturating_sub(self.moved_at);
        if elapsed >= BRAKE_AFTER {
            self.sample_cursor = self.cursor;
            self.sample_at = self.moved_at;
            self.playhead = 0;
            self.turn = None;
        } else {
            self.playhead += elapsed.as_millis() * self.cadence;
        }

        let sample_elapsed = now.saturating_sub(self.sample_at);
        let displacement = distance(self.sample_cursor, cursor);
        if displacement >= f64::from(size.scale(8).max(3)) || sample_elapsed >= SAMPLE_AFTER {
            if displacement > 0.0 {
                let next = Direction::between(self.sample_cursor, cursor, Some(self.direction));
                if next != self.direction {
                    self.turn = self
                        .direction
                        .reverses(next)
                        .then(|| Animation::new(now, animation::DRAG_TURN));
                    self.direction = next;
                    self.playhead = 0;
                }
                self.cadence = cadence(displacement, sample_elapsed, size);
            }
            self.sample_cursor = cursor;
            self.sample_at = now;
        }
        self.cursor = cursor;
        self.moved_at = now;
    }

    /// Возвращает экранную точку лап, сохраняя исходное смещение захвата.
    pub(super) fn feet(&self) -> Point {
        Point::new(self.cursor.x - self.offset.x, self.cursor.y - self.offset.y)
    }

    /// Возвращает видимую позу, направление зеркала и потребность в следующем кадре.
    pub(super) fn view(&self, now: Duration) -> (Sample, bool, bool) {
        let mirror = self.direction == Direction::Left;
        let brake_start = self.moved_at.saturating_add(BRAKE_AFTER);
        if now >= brake_start {
            return Animation::new(brake_start, animation::DRAG_BRAKE)
                .frame_at(now)
                .map_or((Pose::DragBrakeHeld.into(), mirror, false), |cel| {
                    (cel, mirror, true)
                });
        }
        if let Some(frame) = self.turn.and_then(|turn| turn.frame_at(now)) {
            return (frame, mirror, true);
        }
        let frames = match self.direction {
            Direction::Left | Direction::Right => animation::DRAG_RUN,
            Direction::Up => animation::DRAG_UP,
            Direction::Down => animation::DRAG_DOWN,
        };
        let elapsed = now.saturating_sub(self.moved_at).as_millis();
        let pose = animation::loop_pose(frames, (self.playhead + elapsed * self.cadence) / 100);
        (pose, mirror, true)
    }
}

fn distance(from: Point, to: Point) -> f64 {
    f64::from(from.x.abs_diff(to.x)).hypot(f64::from(from.y.abs_diff(to.y)))
}

fn cadence(displacement: f64, elapsed: Duration, size: Size) -> u128 {
    let speed = displacement / elapsed.as_secs_f64().max(0.001);
    if speed <= f64::from(size.scale(300)) {
        75
    } else if speed <= f64::from(size.scale(750)) {
        100
    } else {
        130
    }
}
