use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::Duration,
};

use crate::pet::{Desktop, Point, Side, Size, WindowId, physics::WindowSupport};

use super::Jump;

/// Положение листа или лап на видимой оконной кромке либо нижней опоре.
#[derive(Clone, Copy)]
pub(in crate::pet) struct LeafSite {
    /// Экранная точка в физических пикселях.
    pub(in crate::pet) position: Point,
    /// Непрерывная опора окна, если эта точка находится на кромке.
    pub(in crate::pet) support: Option<WindowSupport>,
}

/// Следующий безопасный участок пути к листу в текущем снимке рабочего стола.
#[derive(Clone, Copy)]
#[expect(
    clippy::large_enum_variant,
    reason = "Шаг передаётся по значению, очередь маршрута хранит индекс шага"
)]
pub(in crate::pet) enum LeafStep {
    /// Пройти по непрерывной опоре до этой точки.
    Walk(Point),
    /// Выполнить прыжок с проверкой опор на снижении.
    Jump(Jump),
    /// Сойти с последнего пикселя физического края и продолжить падение.
    Drop(Point),
}

/// Возвращает первый участок пути или отсутствие доступного пути.
pub(in crate::pet) fn plan_leaf_route(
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
pub(in crate::pet) fn random_leaf_site(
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
pub(in crate::pet) fn nearest_leaf_site(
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
