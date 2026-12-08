use std::time::Duration;

use super::Point;

/// Верхняя кромка окна в физических пикселях с исключённой правой границей.
#[derive(Clone, Copy)]
pub(crate) struct Ledge {
    left: i32,
    right: i32,
    y: i32,
}

impl Ledge {
    /// Создаёт кромку с непустым горизонтальным интервалом.
    pub(crate) const fn new(left: i32, right: i32, y: i32) -> Self {
        Self { left, right, y }
    }

    fn contains_x(self, x: i32) -> bool {
        (self.left..self.right).contains(&x)
    }
}

/// Физические границы монитора и высота нижней опоры из рабочей области.
#[derive(Clone, Copy)]
pub(crate) struct Monitor {
    top_left: Point,
    bottom_right: Point,
    floor_y: i32,
}

impl Monitor {
    /// Создаёт монитор положительной ширины с высотой опоры в пределах монитора.
    pub(crate) const fn new(top_left: Point, bottom_right: Point, floor_y: i32) -> Self {
        Self {
            top_left,
            bottom_right,
            floor_y,
        }
    }

    fn clamp(self, feet: Point) -> Point {
        Point::new(
            feet.x.clamp(self.top_left.x, self.bottom_right.x - 1),
            feet.y.clamp(self.top_left.y + 1, self.floor_y),
        )
    }

    fn distance(self, feet: Point) -> u64 {
        let x = feet.x.clamp(self.top_left.x, self.bottom_right.x - 1);
        let y = feet.y.clamp(self.top_left.y, self.bottom_right.y);
        u64::from(feet.x.abs_diff(x)) + u64::from(feet.y.abs_diff(y))
    }
}

/// Снимок мониторов и открытых верхних кромок окон для расчёта приземления.
pub(crate) struct Desktop {
    primary: Monitor,
    other: Vec<Monitor>,
    ledges: Vec<Ledge>,
}

impl Desktop {
    /// Создаёт снимок с обязательной рабочей областью основного монитора.
    pub(crate) fn new(primary: Monitor, other: Vec<Monitor>, ledges: Vec<Ledge>) -> Self {
        Self {
            primary,
            other,
            ledges,
        }
    }

    /// Ограничивает точку лап ближайшим монитором и определяет первую опору под ней.
    pub(super) fn ground(&self, feet: Point) -> (Point, i32) {
        let monitor = std::iter::once(self.primary)
            .chain(self.other.iter().copied())
            // На стыке мониторов сохраняем опору, если лапы уже на её высоте.
            .min_by_key(|monitor| (monitor.distance(feet), feet.y != monitor.floor_y))
            .unwrap_or(self.primary);
        let feet = monitor.clamp(feet);
        let floor = monitor.floor_y;
        let landing_y = self
            .ledges
            .iter()
            .filter(|edge| edge.contains_x(feet.x) && (feet.y..floor).contains(&edge.y))
            .map(|edge| edge.y)
            .min()
            .unwrap_or(floor);
        (feet, landing_y)
    }
}

/// Падение из состояния покоя с постоянным ускорением до предельной скорости.
#[derive(Clone, Copy)]
pub(super) struct Fall {
    origin_y: i32,
    start: Duration,
}

impl Fall {
    /// Фиксирует высоту начала падения и монотонную отметку времени.
    pub(super) const fn new(origin_y: i32, start: Duration) -> Self {
        Self { origin_y, start }
    }

    /// Вычисляет положение лап без учёта опор для любой отметки времени.
    pub(super) fn y_at(self, now: Duration) -> i32 {
        const GRAVITY: f64 = 1800.0;
        const MAX_SPEED: f64 = 700.0;

        let seconds = now.saturating_sub(self.start).as_secs_f64();
        let accelerating = seconds.min(MAX_SPEED / GRAVITY);
        let distance =
            0.5 * GRAVITY * accelerating * accelerating + MAX_SPEED * (seconds - accelerating);
        (f64::from(self.origin_y) + distance).floor() as i32
    }
}
