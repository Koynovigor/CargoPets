use std::{ops::Range, time::Duration};

use super::{Point, Size};

const GRAVITY: f64 = 1800.0;
const MAX_SPEED: f64 = 700.0;
const JUMP_APEX_RISE: i32 = 115;
const JUMP_APEX_CLEARANCE: i32 = 33;
const JUMP_MAX_HORIZONTAL_SPEED: i32 = 820;

const JUMP_BASE_ASCENT: Duration = Duration::from_millis(280);

/// Непрозрачный идентификатор наблюдаемого окна, назначенный адаптером.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct WindowId(u64);

impl WindowId {
    /// Создаёт идентификатор из уникального номера наблюдения в текущем сеансе.
    pub(crate) const fn new(observation: u64) -> Self {
        Self(observation)
    }
}

#[derive(Clone, Copy)]
struct WindowTop {
    id: WindowId,
    origin: Point,
    right: i32,
}

/// Точка контакта с видимым участком верхней кромки конкретного окна.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct WindowSupport {
    /// Идентификатор окна, сохраняющийся при перемещении.
    pub(crate) id: WindowId,
    /// Точка контакта в физических пикселях.
    pub(crate) position: Point,
    /// Левая граница непрерывного открытого участка в пределах монитора.
    pub(crate) left: i32,
    /// Исключённая правая граница открытого участка в пределах монитора.
    pub(crate) right: i32,
    /// Физический верхний левый угол окна до учёта перекрытий.
    pub(crate) window_origin: Point,
    /// Исключённая правая граница окна до учёта перекрытий.
    pub(crate) window_right: i32,
}

impl WindowSupport {
    /// Возвращает горизонтальное смещение контакта от физического угла окна.
    pub(crate) const fn offset_x(self) -> i32 {
        self.position.x - self.window_origin.x
    }

    /// Возвращает границу, если открытая кромка доходит до угла окна.
    pub(super) fn corner(self, side: Side) -> Option<i32> {
        match side {
            Side::Left => (self.left == self.window_origin.x).then_some(self.left),
            Side::Right => (self.right == self.window_right).then_some(self.right),
        }
    }
}

/// Боковая сторона физической рамки окна.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    /// Левая граница окна.
    Left,
    /// Правая граница окна.
    Right,
}

impl Side {
    /// Знак смещения наружу от центра окна.
    pub(super) const fn sign(self) -> i32 {
        match self {
            Self::Left => -1,
            Self::Right => 1,
        }
    }
}

/// Верхняя кромка окна в физических пикселях с исключённой правой границей.
#[derive(Clone, Copy)]
pub(crate) struct Ledge {
    left: i32,
    right: i32,
    y: i32,
    window: Option<WindowTop>,
}

impl Ledge {
    /// Создаёт кромку без сведений об окне для проверки приземления.
    #[cfg(test)]
    pub(crate) const fn new(left: i32, right: i32, y: i32) -> Self {
        Self {
            left,
            right,
            y,
            window: None,
        }
    }

    /// Создаёт непустой открытый участок внутри физической кромки окна.
    pub(crate) const fn for_window(
        left: i32,
        right: i32,
        window_origin: Point,
        window_right: i32,
        id: WindowId,
    ) -> Self {
        Self {
            left,
            right,
            y: window_origin.y,
            window: Some(WindowTop {
                id,
                origin: window_origin,
                right: window_right,
            }),
        }
    }

    fn support_at(self, feet: Point, monitor: Monitor, headroom: i32) -> Option<WindowSupport> {
        let window = self.window?;
        let span = monitor.visible_top(self, headroom)?;
        (self.y == feet.y && span.contains(&feet.x)).then_some(WindowSupport {
            id: window.id,
            position: feet,
            left: span.start,
            right: span.end,
            window_origin: window.origin,
            window_right: window.right,
        })
    }
}

/// Физический экран и отрезок нижней опоры в глобальных координатах.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Screen {
    /// Верхний левый угол монитора.
    pub(crate) origin: Point,
    /// Исключённый нижний правый угол.
    pub(crate) end: Point,
    /// Начало рабочей области по горизонтали.
    pub(crate) left: i32,
    /// Правая граница рабочей области.
    pub(crate) right: i32,
    /// Верх панели задач или низ рабочей области.
    pub(crate) floor: i32,
}

/// Физические границы монитора, рабочая область и высота нижней опоры.
#[derive(Clone, Copy)]
pub(crate) struct Monitor {
    top_left: Point,
    bottom_right: Point,
    floor_y: i32,
    work: (Point, Point),
}

impl Monitor {
    fn screen(self) -> Screen {
        Screen {
            origin: self.top_left,
            end: self.bottom_right,
            left: self.work.0.x,
            right: self.work.1.x,
            floor: self.floor_y,
        }
    }

    /// Создаёт монитор с рабочим прямоугольником от физических границ до нижней опоры.
    pub(crate) const fn new(top_left: Point, bottom_right: Point, floor_y: i32) -> Self {
        Self {
            top_left,
            bottom_right,
            floor_y,
            work: (top_left, Point::new(bottom_right.x, floor_y)),
        }
    }

    /// Уточняет рабочий прямоугольник с включённым верхним левым и исключённым нижним правым углом.
    pub(crate) const fn with_work_bounds(self, top_left: Point, bottom_right: Point) -> Self {
        Self {
            work: (top_left, bottom_right),
            ..self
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

    fn contains(self, point: Point) -> bool {
        (self.top_left.x..self.bottom_right.x).contains(&point.x)
            && (self.top_left.y..self.bottom_right.y).contains(&point.y)
    }

    fn visible_top(self, ledge: Ledge, headroom: i32) -> Option<Range<i32>> {
        let left = self.top_left.x.max(ledge.left);
        let right = self.bottom_right.x.min(ledge.right);
        (left < right
            && ledge.y >= self.top_left.y + headroom
            && ledge.y <= self.floor_y
            && ledge.y < self.bottom_right.y)
            .then_some(left..right)
    }
}

/// Снимок мониторов и открытых верхних кромок окон для расчёта приземления.
pub(crate) struct Desktop {
    primary: Monitor,
    other: Vec<Monitor>,
    ledges: Vec<Ledge>,
    headroom: i32,
}

impl Desktop {
    /// Создаёт снимок с обязательной рабочей областью основного монитора.
    pub(crate) fn new(primary: Monitor, other: Vec<Monitor>, ledges: Vec<Ledge>) -> Self {
        Self {
            primary,
            other,
            ledges,
            headroom: 1,
        }
    }

    /// Устанавливает минимальный просвет от физического верха монитора до лап на кромке.
    pub(super) fn set_headroom(&mut self, pixels: i32) {
        self.headroom = pixels.max(1);
    }

    /// Ограничивает точку лап ближайшим монитором и определяет первую опору под ней.
    pub(super) fn ground(&self, feet: Point) -> (Point, i32) {
        let monitor = self.monitor_at(feet);
        let feet = monitor.clamp(feet);
        let floor = monitor.floor_y;
        let landing_y = self
            .ledges
            .iter()
            .filter(|&&edge| {
                edge.y >= feet.y
                    && monitor
                        .visible_top(edge, self.headroom)
                        .is_some_and(|span| span.contains(&feet.x))
            })
            .map(|edge| edge.y)
            .min()
            .unwrap_or(floor);
        (feet, landing_y)
    }

    /// Возвращает опору окна точно в точке лап, если она видима в пределах монитора.
    pub(crate) fn support_at(&self, feet: Point) -> Option<WindowSupport> {
        let monitor = self.monitor_at(feet);
        self.ledges
            .iter()
            .find_map(|ledge| ledge.support_at(feet, monitor, self.headroom))
    }

    /// Ищет открытую опору того же окна по смещению от его физической левой границы.
    pub(crate) fn translated_support(&self, id: WindowId, offset_x: i32) -> Option<WindowSupport> {
        self.ledges.iter().find_map(|ledge| {
            let window = ledge.window.filter(|window| window.id == id)?;
            let feet = Point::new(window.origin.x.checked_add(offset_x)?, ledge.y);
            ledge.support_at(feet, self.monitor_at(feet), self.headroom)
        })
    }

    /// Перечисляет достижимые кромки в пределах трёх высот питомца.
    pub(super) fn jump_destinations(
        &self,
        start: Point,
        source: Option<WindowId>,
        approach: Option<WindowSupport>,
        size: Size,
    ) -> impl Iterator<Item = JumpTarget> + '_ {
        self.ledges.iter().flat_map(move |&ledge| {
            self.monitors().filter_map(move |monitor| {
                self.plan_jump_to(start, source, approach, size, monitor, ledge)
            })
        })
    }

    /// Перечисляет прыжки, к которым можно сначала подойти по нижней опоре.
    pub(super) fn jumps_after_floor_walk(
        &self,
        start: Point,
        size: Size,
    ) -> impl Iterator<Item = JumpTarget> + '_ {
        let (floor, walk) = self.walkable_floor(start);
        let clearance = size.scale(32);
        self.ledges.iter().flat_map(move |&ledge| {
            let walk = walk.clone();
            self.monitors().filter_map(move |monitor| {
                let top = monitor.visible_top(ledge, self.headroom)?;
                let min = top.start + clearance;
                let max = top.end - 1 - clearance;
                if floor != start.y || !walk.contains(&start.x) || min > max {
                    return None;
                }
                let x = start.x.clamp(min, max).clamp(walk.start, walk.end - 1);
                if x == start.x {
                    return None;
                }
                self.plan_jump_to(Point::new(x, floor), None, None, size, monitor, ledge)
            })
        })
    }

    fn plan_jump_to(
        &self,
        start: Point,
        source: Option<WindowId>,
        approach: Option<WindowSupport>,
        size: Size,
        monitor: Monitor,
        ledge: Ledge,
    ) -> Option<JumpTarget> {
        let window = ledge.window?;
        if source == Some(window.id) {
            return None;
        }
        let span = monitor.visible_top(ledge, self.headroom)?;
        let clearance = size.scale(32);
        let reach = 3 * size.height();
        let dy = i64::from(start.y.abs_diff(ledge.y));
        let gap = approach.map_or(0, |source| {
            (i64::from(span.start) - i64::from(source.right))
                .max(i64::from(source.left) - i64::from(span.end))
                .max(0)
        });
        if gap > i64::from(reach) || dy > i64::from(reach) {
            return None;
        }
        let gap_sq = gap.pow(2) + dy.pow(2);
        if gap_sq > i64::from(reach).pow(2) || span.end - span.start <= 2 * clearance {
            return None;
        }
        // Полёт покрывает зазоры для копыт по обеим сторонам допустимого промежутка.
        let flight_reach = reach + approach.map_or(0, |_| 2 * clearance + 1);
        let horizontal = ((i64::from(flight_reach).pow(2) - dy.pow(2)) as u64).isqrt() as i32;
        let origin_monitor = self.monitor_at(start);
        let plan_from = |x| {
            let min = (span.start + clearance).max(x - horizontal);
            let end = (span.end - clearance).min(x + horizontal + 1);
            if min >= end {
                return None;
            }
            let origin = Point::new(x, start.y);
            let top = origin_monitor.top_left.y.min(monitor.top_left.y) + 1;
            let arc = JumpArc::new(origin, ledge.y, top, size)?;
            let goal_x = self.clear_jump_x(origin.x, min..end, arc, ledge.y, |x| {
                let goal = Point::new(x, ledge.y);
                (origin_monitor.contains(goal)
                    && arc.descent.origin_y() > origin_monitor.top_left.y)
                    || self.visible_flight(origin, goal, arc)
            })?;
            let support = ledge.support_at(Point::new(goal_x, ledge.y), monitor, self.headroom)?;
            Some(JumpTarget {
                support,
                origin,
                apex_y: arc.descent.origin_y(),
                ascent: arc.ascent_at(goal_x),
                gap_sq: if approach.is_some() {
                    gap_sq
                } else {
                    distance_squared(origin, support.position)
                },
            })
        };
        let Some(source) = approach else {
            return plan_from(start.x);
        };
        let left = source.left + clearance;
        let right = source.right - 1 - clearance;
        if left > right {
            return plan_from(start.x);
        }
        let preferred = if span.end <= source.left {
            Some(left)
        } else if source.right <= span.start {
            Some(right)
        } else {
            None
        };
        if let Some(x) = preferred.filter(|x| x.abs_diff(start.x) > size.height() as u32)
            && let Some(plan) = plan_from(x)
        {
            return Some(plan);
        }
        if let Some(plan) = plan_from(start.x) {
            return Some(plan);
        }
        [left, right]
            .into_iter()
            .filter(|&x| x != start.x)
            .filter_map(plan_from)
            .min_by_key(|target| (target.origin.x.abs_diff(start.x), target.score()))
    }

    fn clear_jump_x(
        &self,
        start: i32,
        allowed: Range<i32>,
        arc: JumpArc,
        y: i32,
        visible: impl Fn(i32) -> bool,
    ) -> Option<i32> {
        let mut blocked: Vec<_> = self
            .ledges
            .iter()
            .filter(|edge| (arc.descent.origin_y()..y).contains(&edge.y))
            .flat_map(|&edge| {
                self.monitors().filter_map(move |monitor| {
                    monitor
                        .visible_top(edge, self.headroom)
                        .map(|span| (edge.y, span))
                })
            })
            .chain(
                self.floor_spans()
                    .filter(|(floor, _)| (arc.descent.origin_y()..y).contains(floor)),
            )
            .filter_map(|(height, edge)| {
                let crossing = arc.descent.impact_at(height).0;
                let x_at = |goal| arc.x_at_crossing(goal, crossing);
                if x_at(allowed.start) >= edge.end || x_at(allowed.end - 1) < edge.start {
                    return None;
                }
                // Чем дальше цель, тем дальше лапы на любой промежуточной высоте.
                let left = first_target_at_least(&allowed, edge.start, x_at);
                let right = first_target_at_least(&allowed, edge.end, x_at);
                (left < right).then_some(left..right)
            })
            .collect();
        blocked.sort_unstable_by_key(|range| range.start);
        let mut free = allowed.start;
        let mut closest: Option<i32> = None;
        for blocked in blocked
            .into_iter()
            .chain(std::iter::once(allowed.end..allowed.end))
        {
            if free < blocked.start {
                let nearest = start.clamp(free, blocked.start - 1);
                let extent = (nearest - free).max(blocked.start - 1 - nearest);
                let candidate = std::iter::once(nearest)
                    .chain((1..=extent).flat_map(|offset| [nearest - offset, nearest + offset]))
                    .filter(|&x| (free..blocked.start).contains(&x))
                    .find(|&x| {
                        closest.is_none_or(|old| x.abs_diff(start) < old.abs_diff(start))
                            && visible(x)
                    });
                if let Some(x) = candidate {
                    closest = Some(x);
                }
            }
            free = free.max(blocked.end);
        }
        closest
    }

    /// Проверяет весь интервал движения вниз, включая контакт с нижней опорой.
    pub(super) fn landing_along(
        &self,
        fall: Fall,
        from: Duration,
        to: Duration,
        x_at: impl Fn(Duration) -> i32,
    ) -> Option<Point> {
        let crossing = |y| {
            if y < fall.origin_y() {
                return None;
            }
            let at = fall.impact_at(y).0;
            (from..=to)
                .contains(&at)
                .then(|| (at, Point::new(x_at(at), y)))
        };
        self.ledges
            .iter()
            .filter_map(|ledge| {
                let (at, point) = crossing(ledge.y)?;
                self.monitors()
                    .any(|monitor| {
                        monitor
                            .visible_top(*ledge, self.headroom)
                            .is_some_and(|span| span.contains(&point.x))
                    })
                    .then_some((at, point))
            })
            .chain(self.monitors().filter_map(|monitor| {
                let (at, point) = crossing(monitor.floor_y)?;
                let in_monitor = (monitor.top_left.x..monitor.bottom_right.x).contains(&point.x);
                let seam = monitor.floor_y == monitor.bottom_right.y
                    && self
                        .monitors()
                        .any(|other| other.top_left.y == monitor.floor_y && other.contains(point));
                (in_monitor && !seam).then_some((at, point))
            }))
            .min_by_key(|(at, _)| *at)
            .map(|(_, point)| point)
    }

    fn floor_spans(&self) -> impl Iterator<Item = (i32, Range<i32>)> + '_ {
        self.monitors().flat_map(|monitor| {
            let mut exposed =
                Vec::from_iter(std::iter::once(monitor.top_left.x..monitor.bottom_right.x));
            if monitor.floor_y == monitor.bottom_right.y {
                // Стык с нижним монитором оставляет проход в его видимую область.
                for below in self
                    .monitors()
                    .filter(|other| other.top_left.y == monitor.floor_y)
                {
                    let mut visible = Vec::new();
                    for span in exposed {
                        if span.end <= below.top_left.x || below.bottom_right.x <= span.start {
                            visible.push(span);
                        } else {
                            if span.start < below.top_left.x {
                                visible.push(span.start..below.top_left.x);
                            }
                            if below.bottom_right.x < span.end {
                                visible.push(below.bottom_right.x..span.end);
                            }
                        }
                    }
                    exposed = visible;
                }
            }
            exposed.into_iter().map(move |span| (monitor.floor_y, span))
        })
    }

    /// Проверяет точку лап на физическом экране, включая нижнюю границу опоры.
    pub(super) fn contains_feet(&self, feet: Point) -> bool {
        self.monitors().any(|monitor| {
            monitor.contains(feet)
                || (feet.y == monitor.floor_y
                    && (monitor.top_left.x..monitor.bottom_right.x).contains(&feet.x))
        })
    }

    fn visible_flight(&self, origin: Point, goal: Point, arc: JumpArc) -> bool {
        let ascent = arc.ascent_at(goal.x);
        let flight = ascent + arc.drop;
        let apex = arc.descent.origin_y();
        let dx = f64::from(goal.x - origin.x);
        let mut cuts = vec![Duration::ZERO, ascent, flight];
        for monitor in self.monitors() {
            for x in [monitor.top_left.x, monitor.bottom_right.x] {
                let fraction = (f64::from(x - origin.x) - 0.5) / dx;
                if (0.0..1.0).contains(&fraction) {
                    cuts.push(flight.mul_f64(fraction));
                }
            }
            for y in [monitor.top_left.y, monitor.bottom_right.y] {
                if (apex + 1..=origin.y).contains(&y) {
                    let remaining = (f64::from(y - apex) - 0.5) / f64::from(origin.y - apex);
                    cuts.push(ascent.mul_f64(1.0 - remaining.sqrt()));
                }
                if (apex..=goal.y).contains(&y) {
                    cuts.push(ascent + arc.descent.impact_at(y).0);
                }
            }
        }
        cuts.sort_unstable();
        // Между пересечениями всех границ принадлежность мониторам постоянна.
        cuts.windows(2).all(|cut| {
            let time = cut[0] + (cut[1] - cut[0]) / 2;
            let x = between(origin.x, goal.x, time, flight);
            let y = if time < ascent {
                rising_y(origin.y, apex, time, ascent)
            } else {
                arc.descent.y_at(time - ascent)
            };
            self.contains_feet(Point::new(x, y))
        })
    }

    /// Возвращает высоту и открытый горизонтальный диапазон нижней опоры монитора.
    pub(super) fn walkable_floor(&self, point: Point) -> (i32, Range<i32>) {
        let monitor = self.monitor_at(point);
        (monitor.floor_y, monitor.work.0.x..monitor.work.1.x)
    }

    /// Перечисляет точки видимых кромок с запасом для лап, ближайшие к заданному столбцу.
    pub(super) fn window_sites(
        &self,
        x: i32,
        size: Size,
    ) -> impl Iterator<Item = WindowSupport> + '_ {
        let clearance = size.scale(32);
        self.ledges.iter().flat_map(move |&ledge| {
            self.monitors().filter_map(move |monitor| {
                let span = monitor.visible_top(ledge, self.headroom)?;
                let min = span.start + clearance;
                let max = span.end - 1 - clearance;
                if min > max {
                    return None;
                }
                ledge.support_at(
                    Point::new(x.clamp(min, max), ledge.y),
                    monitor,
                    self.headroom,
                )
            })
        })
    }

    /// Возвращает высоту нижней опоры рабочего стола на ближайшем мониторе.
    pub(super) fn floor_y(&self, feet: Point) -> i32 {
        self.monitor_at(feet).floor_y
    }

    /// Возвращает площадку ближайшего монитора для постановки у нижней опоры.
    pub(super) fn screen(&self, feet: Point) -> Screen {
        self.monitor_at(feet).screen()
    }

    /// Перечисляет физические экраны вместе с нижними опорами.
    pub(super) fn screens(&self) -> impl Iterator<Item = Screen> + '_ {
        self.monitors().map(Monitor::screen)
    }

    fn monitor_at(&self, feet: Point) -> Monitor {
        self.monitors()
            // На стыке мониторов сохраняем опору, если лапы уже на её высоте.
            .min_by_key(|monitor| (monitor.distance(feet), feet.y != monitor.floor_y))
            .unwrap_or(self.primary)
    }

    fn monitors(&self) -> impl Iterator<Item = Monitor> + '_ {
        std::iter::once(self.primary).chain(self.other.iter().copied())
    }
}

/// Проверенная точка контакта и параметры пути к ней из текущего снимка рабочего стола.
#[derive(Clone, Copy)]
pub(super) struct JumpTarget {
    /// Окно и положение лап в открытом участке.
    pub(super) support: WindowSupport,
    /// Точка отрыва на исходной кромке после подхода.
    pub(super) origin: Point,
    /// Физическая высота вершины прыжка.
    pub(super) apex_y: i32,
    /// Время от отрыва до начала снижения с учётом длины прыжка.
    pub(super) ascent: Duration,
    gap_sq: i64,
}

impl JumpTarget {
    /// Сравнивает зазор между кромками и длину полёта при равном зазоре.
    pub(super) fn score(&self) -> (i64, i64) {
        (
            self.gap_sq,
            distance_squared(self.origin, self.support.position),
        )
    }
}

fn distance_squared(from: Point, to: Point) -> i64 {
    i64::from(to.x.abs_diff(from.x)).pow(2) + i64::from(to.y.abs_diff(from.y)).pow(2)
}

#[derive(Clone, Copy)]
struct JumpArc {
    start_x: i32,
    descent: Fall,
    drop: Duration,
    ascent: Duration,
    speed_x: f64,
}

impl JumpArc {
    fn new(start: Point, goal_y: i32, monitor_top: i32, size: Size) -> Option<Self> {
        let base_rise = size.scale(JUMP_APEX_RISE);
        let requested_rise = base_rise.max(start.y - goal_y + size.scale(JUMP_APEX_CLEARANCE));
        let apex_y = (start.y - requested_rise).max(monitor_top);
        let rise = start.y - apex_y;
        if rise < size.scale(20) || goal_y <= apex_y {
            return None;
        }
        let descent = Fall::new(apex_y, Duration::ZERO);
        let ascent =
            JUMP_BASE_ASCENT.mul_f64(f64::from(rise.max(base_rise)) / f64::from(base_rise));
        Some(Self {
            start_x: start.x,
            descent,
            drop: descent.impact_at(goal_y).0,
            ascent,
            speed_x: f64::from(size.scale(JUMP_MAX_HORIZONTAL_SPEED)),
        })
    }

    fn ascent_at(self, x: i32) -> Duration {
        let flight = Duration::from_secs_f64(f64::from(self.start_x.abs_diff(x)) / self.speed_x);
        self.ascent.max(flight.saturating_sub(self.drop))
    }

    fn x_at_crossing(self, goal_x: i32, crossing: Duration) -> i32 {
        let ascent = self.ascent_at(goal_x);
        between(self.start_x, goal_x, ascent + crossing, ascent + self.drop)
    }
}

fn first_target_at_least(range: &Range<i32>, x: i32, project: impl Fn(i32) -> i32) -> i32 {
    let mut left = range.start;
    let mut right = range.end;
    while left < right {
        let middle = left + (right - left) / 2;
        if project(middle) < x {
            left = middle + 1;
        } else {
            right = middle;
        }
    }
    left
}

/// Линейно интерполирует экранную координату с точным последним пикселем.
pub(super) fn between(from: i32, to: i32, elapsed: Duration, total: Duration) -> i32 {
    if elapsed >= total {
        return to;
    }
    let proportion = elapsed.as_secs_f64() / total.as_secs_f64();
    from + (f64::from(to - from) * proportion).round() as i32
}

/// Вычисляет высоту на параболическом подъёме от опоры к вершине.
pub(super) fn rising_y(from: i32, apex: i32, elapsed: Duration, total: Duration) -> i32 {
    let remaining = 1.0 - elapsed.as_secs_f64() / total.as_secs_f64();
    apex + (f64::from(from - apex) * remaining * remaining).round() as i32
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

    /// Возвращает высоту лап в момент начала падения.
    pub(super) const fn origin_y(self) -> i32 {
        self.origin_y
    }

    /// Вычисляет положение лап без учёта опор для любой отметки времени.
    pub(super) fn y_at(self, now: Duration) -> i32 {
        let seconds = now.saturating_sub(self.start).as_secs_f64();
        let accelerating = seconds.min(MAX_SPEED / GRAVITY);
        let distance =
            0.5 * GRAVITY * accelerating * accelerating + MAX_SPEED * (seconds - accelerating);
        (f64::from(self.origin_y) + distance).floor() as i32
    }

    /// Вычисляет момент и скорость контакта на заданной высоте.
    pub(super) fn impact_at(self, landing_y: i32) -> (Duration, f64) {
        let distance = (f64::from(landing_y) - f64::from(self.origin_y)).max(0.0);
        let speed = (2.0 * GRAVITY * distance).sqrt().min(MAX_SPEED);
        let accelerating = speed / GRAVITY;
        let remaining = (distance - 0.5 * GRAVITY * accelerating * accelerating).max(0.0);
        let elapsed = Duration::from_secs_f64(accelerating + remaining / MAX_SPEED);
        (self.start.saturating_add(elapsed), speed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docked_app_bars_reduce_only_the_work_rectangle_of_the_selected_monitor() {
        let primary = Monitor::new(Point::new(0, 0), Point::new(1400, 1000), 950);
        let secondary = Monitor::new(Point::new(-1200, -100), Point::new(0, 950), 910)
            .with_work_bounds(Point::new(-1140, -55), Point::new(-35, 910));
        let left_top = Ledge::new(-1190, -1150, -80);
        let desktop = Desktop::new(primary, vec![secondary], vec![left_top]);

        let feet = Point::new(-1160, -95);
        assert_eq!(desktop.walkable_floor(feet), (910, -1140..-35));
        assert_eq!(desktop.ground(feet), (feet, -80));
        assert_eq!(desktop.floor_y(feet), 910);
        assert_eq!(desktop.walkable_floor(Point::new(100, 100)), (950, 0..1400));
    }
}
