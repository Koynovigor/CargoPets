use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::Duration,
};

use super::{
    Desktop, Point, Pose, Side, Size, WindowId,
    animation::{self, Animation},
    physics::{Fall, JumpTarget, WindowSupport, between, rising_y},
};

/// Шаги по одной открытой части кромки, привязанные к левому углу окна.
#[derive(Clone, Copy)]
pub(super) struct Walk {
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
    pub(super) fn new(support: WindowSupport, size: Size, start: Duration) -> Option<Self> {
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
    pub(super) fn step(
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
    pub(super) fn mirrored(self) -> bool {
        self.side == Side::Left
    }
}

/// Прыжок на другую кромку с аналитической траекторией отрыва и снижения.
#[derive(Clone, Copy)]
pub(super) struct Jump {
    origin: Point,
    approach: Option<JumpApproach>,
    goal: WindowSupport,
    keep_destination: bool,
    body: Animation,
    takeoff: Duration,
    descent: Fall,
    apex_at: Duration,
    goal_at: Duration,
    checked_at: Duration,
}

#[derive(Clone, Copy)]
struct JumpApproach {
    from: i32,
    start: Duration,
    end: Duration,
}

/// Положение листа или лап на видимой оконной кромке либо нижней опоре.
#[derive(Clone, Copy)]
pub(super) struct LeafSite {
    /// Экранная точка в физических пикселях.
    pub(super) position: Point,
    /// Непрерывная опора окна, если эта точка находится на кромке.
    pub(super) support: Option<WindowSupport>,
}

/// Следующий безопасный участок пути к листу в текущем снимке рабочего стола.
#[derive(Clone, Copy)]
#[expect(
    clippy::large_enum_variant,
    reason = "Шаг передаётся по значению, очередь маршрута хранит индекс шага"
)]
pub(super) enum LeafStep {
    /// Пройти по непрерывной опоре до этой точки.
    Walk(Point),
    /// Выполнить прыжок с проверкой опор на снижении.
    Jump(Jump),
    /// Сойти с последнего пикселя физического края и продолжить падение.
    Drop(Point),
}

/// Возвращает первый участок пути или отсутствие доступного пути.
pub(super) fn plan_leaf_route(
    desktop: &Desktop,
    from: LeafSite,
    goal: LeafSite,
    size: Size,
    now: Duration,
) -> Option<LeafStep> {
    let (from, from_span) = from.checked(desktop)?;
    let (goal, goal_span) = goal.checked(desktop)?;
    if from_span == goal_span {
        return (from.position != goal.position).then_some(LeafStep::Walk(goal.position));
    }
    let mut result = None;
    search_leaf_sites(desktop, from, from_span, size, now, |span, _, step| {
        if span == goal_span {
            result = Some(step);
            return false;
        }
        true
    });
    result
}

/// Выбирает доступное окно по переданному случайному числу или место на текущей опоре.
pub(super) fn random_leaf_site(
    desktop: &Desktop,
    from: LeafSite,
    size: Size,
    now: Duration,
    entropy: u64,
) -> Option<LeafSite> {
    let (from, span) = from.checked(desktop)?;
    let source = from.support.map(|support| support.id);
    let clearance = size.scale(32);
    let mut windows = BTreeMap::new();
    search_leaf_sites(desktop, from, span, size, now, |_, site, _| {
        if let Some(support) = site.support.filter(|support| {
            Some(support.id) != source && support.right - support.left > 2 * clearance
        }) {
            windows.entry(support.id).or_insert(site);
        }
        true
    });
    if !windows.is_empty() {
        let index = (entropy % windows.len() as u64) as usize;
        let site = windows.into_values().nth(index)?;
        let support = site.support?;
        return leaf_at_random_column(
            desktop,
            site,
            support.left + clearance,
            support.right - 1 - clearance,
            entropy >> 32,
        );
    }
    let (left, right) = span.columns();
    let first = (left + clearance).max(from.position.x - 3 * size.height());
    let last = (right - 1 - clearance).min(from.position.x + 3 * size.height());
    leaf_at_random_column(desktop, from, first, last, entropy)
}

fn leaf_at_random_column(
    desktop: &Desktop,
    site: LeafSite,
    first: i32,
    last: i32,
    entropy: u64,
) -> Option<LeafSite> {
    if first > last {
        return None;
    }
    let width = i64::from(last) - i64::from(first) + 1;
    let x = first + (entropy % width as u64) as i32;
    LeafSite {
        position: Point::new(x, site.position.y),
        ..site
    }
    .checked(desktop)
    .map(|(site, _)| site)
}

/// Выбирает ближайшую доступную точку на видимой кромке или нижней опоре.
pub(super) fn nearest_leaf_site(
    desktop: &Desktop,
    preferred_feet: Point,
    size: Size,
) -> Option<LeafSite> {
    let reach = i128::from(3 * size.height());
    let distance = |point: Point| {
        i128::from(point.x.abs_diff(preferred_feet.x)).pow(2)
            + i128::from(point.y.abs_diff(preferred_feet.y)).pow(2)
    };
    let window = desktop
        .window_sites(preferred_feet.x, size)
        .filter(|support| distance(support.position) <= reach.pow(2))
        .min_by_key(|support| distance(support.position))
        .map(|support| LeafSite {
            position: support.position,
            support: Some(support),
        });
    let (floor, span) = desktop.walkable_floor(preferred_feet);
    let min = span.start + size.scale(32);
    let max = span.end - 1 - size.scale(32);
    let ground = (min <= max).then(|| LeafSite {
        position: Point::new(preferred_feet.x.clamp(min, max), floor),
        support: None,
    });
    window
        .into_iter()
        .chain(ground)
        .min_by_key(|site| distance(site.position))
}

/// Узел маршрута соответствует непрерывной опоре, а не произвольному пикселю.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum LeafSpan {
    Window(WindowId, i32, i32, i32),
    Floor(i32, i32, i32),
}

impl LeafSpan {
    fn columns(self) -> (i32, i32) {
        match self {
            Self::Window(_, left, right, _) | Self::Floor(left, right, _) => (left, right),
        }
    }
}

impl LeafSite {
    fn at(desktop: &Desktop, position: Point) -> Self {
        Self {
            position,
            support: desktop.support_at(position),
        }
    }

    fn checked(self, desktop: &Desktop) -> Option<(Self, LeafSpan)> {
        if let Some(previous) = self.support {
            let support = desktop
                .support_at(self.position)
                .filter(|live| live.id == previous.id)?;
            let span =
                LeafSpan::Window(support.id, support.left, support.right, support.position.y);
            return Some((
                Self {
                    support: Some(support),
                    ..self
                },
                span,
            ));
        }
        let (floor, span) = desktop.walkable_floor(self.position);
        (floor == self.position.y && span.contains(&self.position.x))
            .then_some((self, LeafSpan::Floor(span.start, span.end, floor)))
    }
}

fn search_leaf_sites(
    desktop: &Desktop,
    from: LeafSite,
    start_span: LeafSpan,
    size: Size,
    now: Duration,
    mut found: impl FnMut(LeafSpan, LeafSite, LeafStep) -> bool,
) {
    let mut seen = BTreeSet::from([start_span]);
    let mut pending = VecDeque::from([(from, None)]);
    let mut initial_steps = Vec::new();
    while let Some((site, first)) = pending.pop_front() {
        let jumps = desktop
            .jump_destinations(
                site.position,
                site.support.map(|support| support.id),
                site.support,
                size,
            )
            .filter_map(|target| {
                let step = Jump::plan(site.position, target, size, now, true)?;
                let support = step.destination();
                let arrival = LeafSite {
                    position: support.position,
                    support: Some(support),
                };
                Some((arrival, LeafStep::Jump(step)))
            });
        let mut drops = [Side::Left, Side::Right].map(|side| leaf_drop(desktop, site, side));
        drops.sort_by_key(|drop| match drop {
            Some((_, LeafStep::Drop(_))) => 0,
            Some((_, LeafStep::Walk(to))) => to.x.abs_diff(site.position.x),
            _ => u32::MAX,
        });
        let floor_walks = site
            .support
            .is_none()
            .then(|| desktop.jumps_after_floor_walk(site.position, size))
            .into_iter()
            .flatten()
            .map(|target| {
                let arrival = LeafSite {
                    position: target.support.position,
                    support: Some(target.support),
                };
                (arrival, LeafStep::Walk(target.origin))
            });
        for (next, step) in jumps.chain(drops.into_iter().flatten()).chain(floor_walks) {
            let Some((next, span)) = next.checked(desktop) else {
                continue;
            };
            if !seen.insert(span) {
                continue;
            }
            let index = first.unwrap_or_else(|| {
                initial_steps.push(step);
                initial_steps.len() - 1
            });
            if !found(span, next, initial_steps[index]) {
                return;
            }
            pending.push_back((next, Some(index)));
        }
    }
}

fn leaf_drop(desktop: &Desktop, site: LeafSite, side: Side) -> Option<(LeafSite, LeafStep)> {
    let support = site.support?;
    let x = support.corner(side)?;
    let y = site.position.y;
    let (edge, off) = match side {
        Side::Left => (Point::new(x, y), Point::new(x.checked_sub(1)?, y)),
        Side::Right => (Point::new(x.checked_sub(1)?, y), Point::new(x, y)),
    };
    let (point, ground) = desktop.ground(off);
    if point != off || ground <= y {
        return None;
    }
    let arrival = LeafSite::at(desktop, Point::new(off.x, ground));
    let step = if site.position == edge {
        LeafStep::Drop(off)
    } else {
        LeafStep::Walk(edge)
    };
    Some((arrival, step))
}

impl Jump {
    /// Находит ближайшую цель, до которой траектория не пересекает другую опору.
    pub(super) fn new(
        desktop: &Desktop,
        support: WindowSupport,
        size: Size,
        start: Duration,
    ) -> Option<Self> {
        let feet = support.position;
        let target = desktop
            .jump_destinations(feet, Some(support.id), Some(support), size)
            .min_by_key(JumpTarget::score)?;
        Self::plan(feet, target, size, start, false)
    }

    /// Возвращает выбранное окно и рассчитанную точку посадки до отрыва.
    pub(super) fn destination(self) -> WindowSupport {
        self.goal
    }

    /// Пересчитывает путь до отрыва, сохраняя начатую фазу подготовки.
    pub(super) fn replan(
        self,
        desktop: &Desktop,
        support: WindowSupport,
        size: Size,
        now: Duration,
    ) -> Option<Self> {
        let feet = support.position;
        let target = desktop
            .jump_destinations(feet, Some(support.id), Some(support), size)
            .filter(|target| !self.keep_destination || target.support.id == self.goal.id)
            .min_by_key(JumpTarget::score)?;
        if target.origin == self.origin && target.support == self.goal {
            return Some(self);
        }
        let start = if target.origin == feet && self.walking(now).is_none() {
            self.body.starts_pose(Pose::LedgeJumpAnticipate)?
        } else {
            now
        };
        Self::plan(feet, target, size, start, self.keep_destination)
    }

    /// Уточняет маршрут с указанной опоры, сохраняя отдельно выбранное окно.
    pub(super) fn replan_from(
        self,
        desktop: &Desktop,
        feet: Point,
        source: Option<WindowId>,
        size: Size,
    ) -> Option<Self> {
        let target = desktop
            .jump_destinations(feet, source, None, size)
            .filter(|target| !self.keep_destination || target.support.id == self.goal.id)
            .min_by_key(JumpTarget::score)?;
        let start = self.body.starts_pose(Pose::LedgeJumpAnticipate)?;
        Self::plan(feet, target, size, start, self.keep_destination)
    }

    fn plan(
        feet: Point,
        target: JumpTarget,
        size: Size,
        start: Duration,
        keep_destination: bool,
    ) -> Option<Self> {
        let origin = target.origin;
        let distance = feet.x.abs_diff(origin.x);
        let approach = (distance > 0).then(|| JumpApproach {
            from: feet.x,
            start,
            end: start.saturating_add(Duration::from_secs_f64(
                f64::from(distance) / f64::from(size.scale(120)),
            )),
        });
        let body = Animation::new(
            approach.map_or(start, |walk| walk.end),
            animation::LEDGE_JUMP,
        );
        let takeoff = body.starts_pose(Pose::LedgeJumpLaunch)?;
        let apex_at = takeoff.saturating_add(target.ascent);
        let descent = Fall::new(target.apex_y, apex_at);
        Some(Self {
            origin,
            approach,
            goal: target.support,
            keep_destination,
            body,
            takeoff,
            descent,
            apex_at,
            goal_at: descent.impact_at(target.support.position.y).0,
            checked_at: apex_at,
        })
    }

    /// Проверяет, завершились ли подход по опоре и подготовка к отрыву.
    pub(super) fn airborne(self, now: Duration) -> bool {
        now >= self.takeoff
    }

    /// Возвращает текущий кадр подхода, прыжка или падения.
    pub(super) fn pose(self, now: Duration) -> Pose {
        if let Some(walk) = self.walking(now) {
            return animation::loop_pose(
                animation::LEDGE_WALK,
                now.saturating_sub(walk.start).as_millis(),
            );
        }
        let time = self
            .body
            .starts_pose(Pose::LedgeJumpReach)
            .map_or(now, |reach| {
                let reach_at = self.apex_at.saturating_sub(Duration::from_millis(20));
                if now < reach_at {
                    now.min(reach - Duration::from_nanos(1))
                } else {
                    reach.saturating_add(now - reach_at)
                }
            });
        self.body
            .frame_at(time)
            .map_or(Pose::Descent, |frame| frame.pose)
    }

    /// Отражает спрайт влево по направлению подхода или прыжка.
    pub(super) fn mirrored(self, now: Duration) -> bool {
        if let Some(walk) = self.walking(now) {
            self.origin.x < walk.from
        } else {
            self.goal.position.x < self.origin.x
        }
    }

    /// Вычисляет текущую точку лап в воздухе или на исходной опоре.
    pub(super) fn feet(self, now: Duration) -> Point {
        if let Some(walk) = self.walking(now) {
            let x = between(
                walk.from,
                self.origin.x,
                now.saturating_sub(walk.start),
                walk.end - walk.start,
            );
            return Point::new(x, self.origin.y);
        }
        let y = if now < self.apex_at {
            rising_y(
                self.origin.y,
                self.descent.origin_y(),
                now.saturating_sub(self.takeoff),
                self.apex_at - self.takeoff,
            )
        } else {
            self.descent.y_at(now)
        };
        Point::new(self.x_at(now), y)
    }

    fn walking(self, now: Duration) -> Option<JumpApproach> {
        self.approach.filter(|walk| now < walk.end)
    }

    /// Находит первую новую точку контакта на снижении по текущим кромкам.
    pub(super) fn advance(&mut self, desktop: &Desktop, now: Duration) -> Option<(Point, Fall)> {
        let contact = self.contact(desktop, now);
        self.checked_at = now.max(self.apex_at);
        contact.map(|point| (point, self.descent))
    }

    fn x_at(self, now: Duration) -> i32 {
        between(
            self.origin.x,
            self.goal.position.x,
            now.saturating_sub(self.takeoff),
            self.goal_at - self.takeoff,
        )
    }

    fn contact(self, desktop: &Desktop, now: Duration) -> Option<Point> {
        desktop.landing_along(self.descent, self.checked_at, now, |time| self.x_at(time))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::{Ledge, Monitor, WindowId};

    fn window(id: u64, left: i32, right: i32, y: i32) -> Ledge {
        Ledge::for_window(left, right, Point::new(left, y), right, WindowId::new(id))
    }

    fn layout(ledges: Vec<Ledge>) -> Desktop {
        Desktop::new(
            Monitor::new(Point::new(-600, 0), Point::new(1900, 1050), 1000),
            Vec::new(),
            ledges,
        )
    }

    fn site(desktop: &Desktop, x: i32, y: i32) -> LeafSite {
        let position = Point::new(x, y);
        LeafSite {
            position,
            support: desktop.support_at(position),
        }
    }

    #[test]
    fn a_leaf_route_crosses_an_intermediate_window_and_walks_the_last_span() {
        let desktop = layout(vec![
            window(1, 100, 240, 500),
            window(2, 620, 750, 500),
            window(3, 1130, 1260, 500),
        ]);
        let from = site(&desktop, 200, 500);
        let goal = site(&desktop, 1190, 500);
        let Some(LeafStep::Jump(mut first)) =
            plan_leaf_route(&desktop, from, goal, Size::NORMAL, Duration::ZERO)
        else {
            panic!("the route should jump via the intermediate window");
        };
        let contact = first.advance(&desktop, Duration::from_secs(8)).unwrap().0;
        assert_eq!(contact, Point::new(652, 500));

        let middle = site(&desktop, contact.x, contact.y);
        let start = Duration::from_secs(8);
        let Some(LeafStep::Jump(mut second)) =
            plan_leaf_route(&desktop, middle, goal, Size::NORMAL, start)
        else {
            panic!("the route should continue to the goal window");
        };
        let contact = second.advance(&desktop, Duration::from_secs(16)).unwrap().0;
        assert_eq!(contact, Point::new(1162, 500));
        let adjacent = site(&desktop, contact.x, contact.y);
        let Some(LeafStep::Walk(foot)) = plan_leaf_route(
            &desktop,
            adjacent,
            goal,
            Size::NORMAL,
            Duration::from_secs(16),
        ) else {
            panic!("the leaf lies on the same contiguous span");
        };
        assert_eq!(foot, Point::new(1190, 500));
    }

    #[test]
    fn a_missing_intermediate_window_disconnects_the_leaf_route() {
        let desktop = layout(vec![window(1, 100, 240, 500), window(3, 1130, 1260, 500)]);
        let from = site(&desktop, 200, 500);
        let goal = site(&desktop, 1190, 500);
        assert!(plan_leaf_route(&desktop, from, goal, Size::NORMAL, Duration::ZERO).is_none());
    }

    #[test]
    fn a_recomputed_leaf_route_uses_a_different_intermediate_window() {
        let desktop = layout(vec![
            window(1, 100, 240, 500),
            window(4, 550, 690, 430),
            window(3, 1130, 1260, 500),
        ]);
        let from = site(&desktop, 200, 500);
        let goal = site(&desktop, 1190, 500);
        let Some(LeafStep::Jump(mut first)) =
            plan_leaf_route(&desktop, from, goal, Size::NORMAL, Duration::ZERO)
        else {
            panic!("the route should use the visible replacement connection");
        };
        assert_eq!(
            first.advance(&desktop, Duration::from_secs(8)).unwrap().0,
            Point::new(582, 430)
        );
    }

    #[test]
    fn a_replaced_window_does_not_inherit_the_leaf_at_its_screen_coordinates() {
        let previous = layout(vec![window(1, 100, 240, 500), window(2, 300, 450, 480)]);
        let goal = site(&previous, 350, 480);
        let current = layout(vec![window(1, 100, 240, 500), window(3, 300, 450, 480)]);
        let from = site(&current, 200, 500);
        assert!(plan_leaf_route(&current, from, goal, Size::NORMAL, Duration::ZERO).is_none());
    }

    #[test]
    fn a_seed_can_select_the_end_of_a_window_chain_or_a_spot_on_current_support() {
        let desktop = layout(vec![
            window(1, 100, 240, 500),
            window(2, 620, 750, 500),
            window(3, 1130, 1260, 500),
        ]);
        let from = site(&desktop, 200, 500);
        let seeded = random_leaf_site(&desktop, from, Size::NORMAL, Duration::ZERO, 1).unwrap();
        assert_eq!(seeded.support.unwrap().id, WindowId::new(3));
        assert_eq!(seeded.position.y, 500);
        assert!((1162..1228).contains(&seeded.position.x));

        let isolated = layout(vec![window(1, 100, 240, 500)]);
        let fallback = random_leaf_site(&isolated, from, Size::NORMAL, Duration::ZERO, 0).unwrap();
        assert_eq!(fallback.support.unwrap().id, WindowId::new(1));
        assert_eq!(fallback.position, Point::new(132, 500));
    }

    #[test]
    fn a_single_reachable_window_gets_different_seeded_leaf_columns() {
        let desktop = layout(vec![window(1, 100, 240, 500), window(2, 620, 760, 500)]);
        let from = site(&desktop, 200, 500);
        let choose = |entropy| {
            random_leaf_site(&desktop, from, Size::NORMAL, Duration::ZERO, entropy).unwrap()
        };
        let a = choose(1 << 32);
        let b = choose(7 << 32);
        for selected in [a, b] {
            assert_eq!(selected.support.unwrap().id, WindowId::new(2));
            assert!((652..728).contains(&selected.position.x));
        }
        assert_ne!(a.position.x, b.position.x);
    }

    #[test]
    fn leaf_retargeting_uses_a_clear_visible_column_and_falls_back_to_the_floor() {
        let desktop = layout(vec![window(1, 100, 200, 300)]);
        let ledge = nearest_leaf_site(&desktop, Point::new(105, 310), Size::NORMAL).unwrap();
        assert_eq!(ledge.position, Point::new(132, 300));
        assert_eq!(ledge.support.unwrap().id, WindowId::new(1));
        let floor = nearest_leaf_site(&desktop, Point::new(1000, 1000), Size::NORMAL).unwrap();
        assert_eq!(floor.position, Point::new(1000, 1000));
        assert!(floor.support.is_none());
    }

    #[test]
    fn a_leaf_retargeted_near_the_floor_prefers_it_to_a_distant_window_above() {
        let desktop = layout(vec![window(1, 100, 240, 800)]);
        let floor = nearest_leaf_site(&desktop, Point::new(160, 995), Size::NORMAL).unwrap();
        assert_eq!(floor.position, Point::new(160, 1000));
        assert!(floor.support.is_none());
    }

    #[test]
    fn a_leaf_route_walks_to_a_physical_corner_before_stepping_off() {
        let desktop = layout(vec![window(1, 100, 300, 450)]);
        let from = site(&desktop, 170, 450);
        let goal = site(&desktop, 330, 1000);
        let Some(LeafStep::Walk(edge)) =
            plan_leaf_route(&desktop, from, goal, Size::NORMAL, Duration::ZERO)
        else {
            panic!("the route should walk to an exposed physical corner");
        };
        assert_eq!(edge, Point::new(100, 450));
        let Some(LeafStep::Drop(off)) = plan_leaf_route(
            &desktop,
            site(&desktop, edge.x, edge.y),
            goal,
            Size::NORMAL,
            Duration::ZERO,
        ) else {
            panic!("the route should step off the corner into gravity");
        };
        assert_eq!(off, Point::new(99, 450));
        assert_eq!(desktop.ground(off), (off, 1000));
    }

    #[test]
    fn a_leaf_route_steps_off_the_corner_it_has_already_reached() {
        let desktop = layout(vec![window(1, 100, 300, 450)]);
        let from = site(&desktop, 299, 450);
        let goal = site(&desktop, 330, 1000);
        let Some(LeafStep::Drop(off)) =
            plan_leaf_route(&desktop, from, goal, Size::NORMAL, Duration::ZERO)
        else {
            panic!("the adjacent physical edge is already reachable");
        };
        assert_eq!(off, Point::new(300, 450));
    }

    #[test]
    fn a_leaf_route_can_walk_the_floor_to_make_a_distant_window_jump_reachable() {
        let desktop = layout(vec![window(1, 1100, 1300, 700)]);
        let from = site(&desktop, 100, 1000);
        let goal = site(&desktop, 1160, 700);
        let Some(LeafStep::Walk(to)) =
            plan_leaf_route(&desktop, from, goal, Size::NORMAL, Duration::ZERO)
        else {
            panic!("the route should walk before jumping from the floor");
        };
        assert_eq!(to, Point::new(1132, 1000));
        let Some(LeafStep::Jump(mut jump)) = plan_leaf_route(
            &desktop,
            site(&desktop, to.x, to.y),
            goal,
            Size::NORMAL,
            Duration::ZERO,
        ) else {
            panic!("the jump is doable from underneath the window");
        };
        assert_eq!(
            jump.advance(&desktop, Duration::from_secs(3)).unwrap().0,
            Point::new(1132, 700)
        );
    }

    #[test]
    fn a_wide_ledge_is_walked_before_a_jump_within_the_edge_gap() {
        let start = Point::new(-200, 500);
        for (left, landing_x) in [(310, 342), (780, 812)] {
            let desktop = layout(vec![window(1, -500, 300, 500), window(2, left, 1000, 500)]);
            let support = desktop.support_at(start).unwrap();
            let mut jump = Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO)
                .expect("the exposed edges are within 480 pixels");
            assert_eq!(jump.feet(Duration::ZERO), start);
            let middle = jump.feet(Duration::from_secs(1));
            assert!((-199..267).contains(&middle.x));
            assert_eq!(middle.y, 500);
            assert!(!jump.airborne(Duration::from_secs(1)));
            assert_eq!(
                jump.advance(&desktop, Duration::from_secs(8)).unwrap().0,
                Point::new(landing_x, 500)
            );
        }
    }

    #[test]
    fn a_diagonal_gap_is_measured_between_edges() {
        let start = Point::new(205, 500);
        for (height, expected) in [(288, true), (289, false)] {
            let desktop = layout(vec![
                window(1, 100, 240, 500),
                window(2, 624, 800, 500 - height),
            ]);
            let support = desktop.support_at(start).unwrap();
            assert_eq!(
                Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO).is_some(),
                expected
            );
        }
    }

    #[test]
    fn a_jump_reaches_an_exposed_destination_across_a_wide_horizontal_gap() {
        let desktop = layout(vec![window(1, 100, 240, 550), window(2, 628, 800, 550)]);
        let feet = Point::new(200, 550);
        let support = desktop.support_at(feet).unwrap();
        let mut jump = Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO)
            .expect("an open destination 460 pixels away");
        let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
        assert_eq!(contact, Point::new(660, 550));
    }

    #[test]
    fn a_jump_reaches_upper_and_lower_windows_at_the_vertical_limit() {
        let feet = Point::new(200, 550);
        for (start, target_y) in [(feet, 70), (Point::new(200, 350), 830)] {
            let desktop = layout(vec![
                window(1, 100, 240, start.y),
                window(2, 180, 520, target_y),
            ]);
            let support = desktop.support_at(start).unwrap();
            let mut jump = Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO)
                .expect("a reachable upper or lower window");
            let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
            assert_eq!(contact.y, target_y);
            assert!((212..488).contains(&contact.x));
        }
    }

    #[test]
    fn a_window_outside_the_scaled_limits_is_unavailable() {
        let feet = Point::new(200, 550);
        for (x, y) in [(721, 550), (180, 69), (180, 1000)] {
            let desktop = layout(vec![window(1, 100, 240, 550), window(2, x, x + 120, y)]);
            let support = desktop.support_at(feet).unwrap();
            assert!(Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO).is_none());
        }
    }

    #[test]
    fn a_jump_moves_its_goal_past_the_projected_source_edge() {
        let desktop = layout(vec![window(1, 0, 250, 300), window(2, 250, 600, 400)]);
        let support = desktop.support_at(Point::new(100, 300)).unwrap();
        let mut jump = Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO).unwrap();
        // На высоте исходной опоры пройдено около 81,5% пути. Для x=283
        // лапы ещё на x=249, а для x=284 они выходят на x=250.
        let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
        assert_eq!(contact, Point::new(284, 400));
    }

    #[test]
    fn an_adjoining_monitor_is_reachable_but_a_physical_gap_blocks_the_jump() {
        for gap in [0, 60] {
            let desktop = Desktop::new(
                Monitor::new(Point::new(0, 0), Point::new(500, 900), 850),
                vec![Monitor::new(
                    Point::new(500 + gap, 0),
                    Point::new(1200, 900),
                    850,
                )],
                vec![
                    window(1, 370, 480, 500),
                    window(2, 540 + gap, 740 + gap, 530),
                ],
            );
            let support = desktop.support_at(Point::new(450, 500)).unwrap();
            let jump = Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO);
            if gap == 0 {
                let contact = jump
                    .unwrap()
                    .advance(&desktop, Duration::from_secs(2))
                    .unwrap()
                    .0;
                assert_eq!(contact, Point::new(572, 530));
            } else {
                assert!(jump.is_none());
            }
        }
    }

    #[test]
    fn a_jump_can_descend_to_an_adjoining_lower_monitor() {
        let desktop = Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(1000, 500), 500),
            vec![Monitor::new(
                Point::new(0, 500),
                Point::new(1000, 1050),
                1000,
            )],
            vec![window(1, 100, 220, 360), window(2, 260, 440, 680)],
        );
        let support = desktop.support_at(Point::new(190, 360)).unwrap();
        let mut jump = Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO).unwrap();
        let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
        assert_eq!(contact, Point::new(292, 680));
    }

    #[test]
    fn a_long_rising_jump_bounds_screen_steps_and_holds_its_airborne_pose() {
        let desktop = layout(vec![window(1, 100, 240, 550), window(2, 628, 800, 395)]);
        let support = desktop.support_at(Point::new(200, 550)).unwrap();
        let mut jump = Jump::new(&desktop, support, Size::NORMAL, Duration::ZERO).unwrap();
        let mut previous = 200;
        for milliseconds in (116..=580).step_by(16) {
            let point = jump.feet(Duration::from_millis(milliseconds));
            assert!((0..=14).contains(&(point.x - previous)));
            previous = point.x;
        }
        assert_eq!(jump.pose(Duration::from_millis(430)), Pose::LedgeJumpTuck);
        let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
        assert_eq!(contact, Point::new(660, 395));
    }

    #[test]
    fn the_same_horizontal_limit_scales_across_negative_screen_coordinates() {
        let desktop = layout(vec![window(1, -480, -250, 550), window(2, 556, 790, 550)]);
        let support = desktop.support_at(Point::new(-300, 550)).unwrap();
        let mut jump =
            Jump::new(&desktop, support, Size::from_percent(200), Duration::ZERO).unwrap();
        let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
        assert_eq!(contact, Point::new(620, 550));
    }

    #[test]
    fn random_window_choice_accepts_floor_takeoff_and_counts_split_spans_once() {
        let split = |left, right| {
            Ledge::for_window(left, right, Point::new(70, 900), 360, WindowId::new(2))
        };
        let desktop = layout(vec![
            split(70, 195),
            split(235, 360),
            window(4, 420, 560, 900),
        ]);
        let from = site(&desktop, 200, 1000);
        let choose = |entropy| {
            random_leaf_site(&desktop, from, Size::NORMAL, Duration::ZERO, entropy).unwrap()
        };
        assert_eq!(choose(0).support.unwrap().id, WindowId::new(2));
        assert_eq!(choose(1).support.unwrap().id, WindowId::new(4));
        assert_eq!(choose(2).support.unwrap().id, WindowId::new(2));
        let Some(LeafStep::Jump(mut jump)) =
            plan_leaf_route(&desktop, from, choose(1), Size::NORMAL, Duration::ZERO)
        else {
            panic!("chosen window is reachable from the floor");
        };
        let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
        assert_eq!(contact, Point::new(452, 900));
    }

    #[test]
    fn a_selected_window_is_replanned_without_switching_to_a_closer_window() {
        let desktop = layout(vec![
            window(1, 100, 240, 550),
            window(2, 300, 440, 550),
            window(3, 500, 650, 550),
        ]);
        let from = site(&desktop, 200, 550);
        let goal = site(&desktop, 550, 550);
        let Some(LeafStep::Jump(mut jump)) =
            plan_leaf_route(&desktop, from, goal, Size::NORMAL, Duration::ZERO)
        else {
            panic!("chosen window is reachable from the current ledge");
        };
        let moved = layout(vec![
            window(1, 100, 240, 550),
            window(2, 300, 440, 550),
            window(3, 550, 690, 530),
        ]);
        jump = jump
            .replan(&moved, from.support.unwrap(), Size::NORMAL, Duration::ZERO)
            .unwrap();
        assert_eq!(jump.destination().id, WindowId::new(3));
        assert_eq!(
            jump.advance(&moved, Duration::from_secs(2)).unwrap().0,
            Point::new(582, 530)
        );
        let removed = layout(vec![window(1, 100, 240, 550), window(2, 300, 440, 550)]);
        assert!(
            jump.replan(
                &removed,
                from.support.unwrap(),
                Size::NORMAL,
                Duration::ZERO
            )
            .is_none()
        );
    }
}
