//! Путь к угощению, перемещение цели и момент укуса.
use std::time::Duration;

use super::{
    Desktop, Point, Pose, Prop, Size,
    animation::{self, Animation, Landmark, LandmarkName, Sample},
    physics::{Fall, between},
    traversal::{FoodSite, nearest_food_site},
};

const BITE: Landmark = Pose::FoodFoundBite.landmark(LandmarkName::Mouth);
const CONTACT: Landmark = Pose::FoodFxTreat.landmark(LandmarkName::Contact);

enum Phase {
    Seeking,
    Falling(FoodFall),
    Blocked,
    Eating { sniff: Animation, eat: Animation },
}

#[derive(Clone, Copy)]
struct FoodFall {
    origin: Point,
    start: Duration,
    fall: Fall,
}

impl FoodFall {
    fn new(origin: Point, start: Duration) -> Self {
        Self {
            origin,
            start,
            fall: Fall::new(origin.y, start),
        }
    }

    fn position(self, goal: Point, now: Duration) -> Point {
        let glide = self.origin.x != goal.x || self.origin.y > goal.y;
        let elapsed = now.saturating_sub(self.start);
        let descent = self.fall.impact_at(goal.y).0.saturating_sub(self.start);
        let total = if glide {
            descent.max(Duration::from_millis(160))
        } else {
            descent
        };
        let y = if self.origin.y > goal.y {
            between(self.origin.y, goal.y, elapsed, total)
        } else {
            self.fall.y_at(now).min(goal.y)
        };
        Point::new(between(self.origin.x, goal.x, elapsed, total), y)
    }
}

/// Цель автономного поиска, её привязка к опоре и реакция на достижение или преграду.
pub(super) struct FoodRun {
    site: FoodSite,
    phase: Phase,
    mirrored: bool,
}

impl FoodRun {
    /// Начинает поиск угощения на выбранной опоре.
    pub(super) fn new(site: FoodSite) -> Self {
        Self {
            site,
            phase: Phase::Seeking,
            mirrored: false,
        }
    }

    /// Возвращает точку лап, в которой пасть совпадёт с угощением во время укуса.
    pub(super) fn site(&self) -> FoodSite {
        self.site
    }

    /// Подходит со своей стороны, оставляя угощение в той же экранной точке.
    pub(super) fn approach(&mut self, desktop: &Desktop, from: FoodSite, size: Size) -> FoodSite {
        let dx = Self::offset(size, self.mirrored).x - Self::offset(size, !self.mirrored).x;
        if let Some(site) = self.site.shifted_toward(desktop, from, dx) {
            self.site = site;
            self.mirrored = !self.mirrored;
        }
        self.site
    }

    /// Продолжает движение после изменения обстановки, пока угощение ещё можно подобрать.
    pub(super) fn retry(&mut self, now: Duration) {
        if !self.falling() && self.food_present(now) {
            self.phase = Phase::Seeking;
        }
    }

    /// Отпускает угощение из точки захвата до первой доступной опоры под ним.
    pub(super) fn place(&mut self, desktop: &Desktop, anchor: Point, size: Size, now: Duration) {
        self.mirrored = false;
        let offset = Self::offset(size, self.mirrored);
        let preferred = Point::new(anchor.x - offset.x, anchor.y - offset.y);
        self.site = Self::site_below(desktop, preferred);
        self.phase = if preferred != self.site.position {
            Phase::Falling(FoodFall::new(preferred, now))
        } else {
            Phase::Seeking
        };
    }

    /// Запрашивает кадры и откладывает поиск, пока угощение не достигло опоры.
    pub(super) fn falling(&self) -> bool {
        matches!(self.phase, Phase::Falling(_))
    }

    /// Разрешает питомцу начать поиск после приземления угощения.
    pub(super) fn advance_fall(&mut self, now: Duration) {
        if let Phase::Falling(fall) = self.phase
            && fall.position(self.site.position, now) == self.site.position
        {
            self.phase = Phase::Seeking;
        }
    }

    /// Сохраняет точку на том же окне или выбирает ближайшую замену у прежней точки.
    pub(super) fn refresh_site(&mut self, desktop: &Desktop, size: Size, now: Duration) -> bool {
        let previous = self.site;
        let point = previous.position;
        if let Phase::Falling(fall) = self.phase {
            let current = fall.position(point, now);
            self.site = Self::site_below(desktop, Point::new(fall.origin.x, current.y));
            if self.site.position != point && fall.origin.x != self.site.position.x {
                self.phase = Phase::Falling(FoodFall::new(current, now));
            }
            return self.site.position != point || self.site.support != previous.support;
        }
        let translated = if let Some(support) = previous.support {
            desktop
                .translated_support(support.id, support.offset_x())
                .map(|support| FoodSite {
                    position: support.position,
                    support: Some(support),
                })
        } else {
            let (feet, floor) = desktop.ground(point);
            (feet == point && floor == point.y && point.y == desktop.floor_y(point))
                .then_some(previous)
        };
        let nearby = || {
            nearest_food_site(desktop, point, size).filter(|site| {
                let dx = u64::from(site.position.x.abs_diff(point.x));
                let dy = u64::from(site.position.y.abs_diff(point.y));
                dx + dy <= size.scale(100) as u64
            })
        };
        if let Some(next) = translated.or_else(nearby) {
            self.site = next;
        }
        self.site.position != previous.position || self.site.support != previous.support
    }

    /// Проверяет, нужен ли новый маршрут до текущего угощения.
    pub(super) fn seeking(&self) -> bool {
        matches!(self.phase, Phase::Seeking)
    }

    /// Показывает статичную реакцию до следующего изменения рабочего стола или перетаскивания.
    pub(super) fn block(&mut self) {
        self.phase = Phase::Blocked;
    }

    /// На точной позиции запускает обнюхивание, укус и жевание.
    pub(super) fn eat(&mut self, now: Duration) {
        let sniff = Animation::new(now, animation::FOOD_SNIFF);
        let eat = Animation::new(sniff.ends_at(), animation::FOOD_FOUND);
        self.phase = Phase::Eating { sniff, eat };
    }

    /// Возвращает позу, направление и потребность в таймере, если движение отсутствует.
    pub(super) fn stationary_pose(&self, now: Duration) -> Option<(Sample, bool, bool)> {
        match self.phase {
            Phase::Seeking | Phase::Falling(_) => None,
            Phase::Blocked => Some((Pose::FoodBlockedSad.into(), false, false)),
            Phase::Eating { sniff, eat } => {
                let cel = if now < sniff.ends_at() {
                    sniff.frame_at(now)
                } else {
                    eat.frame_at(now)
                };
                cel.map(|cel| (cel, self.mirrored, true))
            }
        }
    }

    /// Проверяет окончание анимации после исчезновения угощения.
    pub(super) fn finished(&self, now: Duration) -> bool {
        matches!(self.phase, Phase::Eating { eat, .. } if eat.ends_at() <= now)
    }

    fn food_present(&self, now: Duration) -> bool {
        match self.phase {
            Phase::Eating { eat, .. } => {
                now < eat
                    .starts_pose(Pose::FoodFoundBite)
                    .unwrap_or(eat.ends_at())
            }
            _ => true,
        }
    }

    /// Возвращает видимое угощение до укуса и сохраняет доступность для ввода при перемещении.
    pub(super) fn prop(&self, size: Size, held: Option<Point>, now: Duration) -> Option<Prop> {
        if !self.food_present(now) {
            return None;
        }
        let offset = Self::offset(size, self.mirrored);
        let mut point = self.site.position;
        if let Phase::Falling(fall) = self.phase {
            point = fall.position(point, now);
        }
        Some(Prop {
            pose: Pose::FoodFxTreat,
            anchor: held.unwrap_or(Point::new(point.x + offset.x, point.y + offset.y)),
            size,
            mirrored: false,
            interactive: !self.falling(),
        })
    }

    fn site_below(desktop: &Desktop, point: Point) -> FoodSite {
        let (point, ground) = desktop.ground(point);
        let position = Point::new(point.x, ground);
        if let Some(support) = desktop.support_at(position) {
            return FoodSite {
                position,
                support: Some(support),
            };
        }
        let (floor, span) = desktop.walkable_floor(point);
        let x = point.x.clamp(span.start, span.end - 1);
        FoodSite {
            position: Point::new(x, floor),
            support: None,
        }
    }

    fn offset(size: Size, mirrored: bool) -> Point {
        let bite = BITE.offset(size, mirrored);
        let contact = CONTACT.offset(size, false);
        Point::new(bite.x - contact.x, bite.y - contact.y)
    }
}

/// Прямой шаг маршрута по одной непрерывной опоре.
#[derive(Clone, Copy)]
pub(super) struct FoodWalk {
    from: Point,
    to: Point,
    start: Duration,
    duration: Duration,
}

impl FoodWalk {
    const SPEED: i32 = 165;

    /// Задаёт скорость шага в физических пикселях с учётом масштаба тела.
    pub(super) fn new(from: Point, to: Point, size: Size, start: Duration) -> Self {
        let time = (1000 * u64::from(from.x.abs_diff(to.x)))
            .div_ceil(size.scale(Self::SPEED).max(80) as u64);
        Self {
            from,
            to,
            start,
            duration: Duration::from_millis(time),
        }
    }

    /// Вычисляет положение лап и завершение шага по времени.
    pub(super) fn step(self, now: Duration) -> (Point, bool) {
        let time = now.saturating_sub(self.start);
        let feet = Point::new(
            between(self.from.x, self.to.x, time, self.duration),
            self.from.y,
        );
        (feet, time >= self.duration)
    }

    /// Проверяет, осталась ли до конца шага непрерывная опора в новом снимке.
    pub(super) fn can_continue(self, desktop: &Desktop, from: FoodSite) -> bool {
        if let Some(support) = from.support {
            self.to.y == support.position.y && (support.left..support.right).contains(&self.to.x)
        } else {
            let (floor_y, columns) = desktop.walkable_floor(from.position);
            from.position.y == floor_y && self.to.y == floor_y && columns.contains(&self.to.x)
        }
    }

    /// Возвращает текущий кадр цикла шага и направление.
    pub(super) fn pose(self, now: Duration) -> (Sample, bool) {
        (
            animation::walking(now.saturating_sub(self.start), Self::SPEED),
            self.to.x < self.from.x,
        )
    }
}
