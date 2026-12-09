use std::time::Duration;

use super::{
    Point, Pose, Prop, Props, Size,
    animation::{self, Animation},
};

const PLANE_FLIGHT: Duration = Duration::from_millis(1900);
const PLANE_CHASE: Duration = Duration::from_millis(700);

/// Детерминированные случайные числа для раскладки раундов.
#[derive(Clone, Copy)]
pub(super) struct GameRandom(u64);

impl GameRandom {
    /// Использует начальное значение, переданное адаптером или тестом.
    pub(super) const fn new(seed: u64) -> Self {
        Self(seed)
    }

    /// Возвращает следующее число генератора SplitMix64.
    pub(super) fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let bits = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        let bits = (bits ^ (bits >> 27)).wrapping_mul(0x94d049bb133111eb);
        bits ^ (bits >> 31)
    }
}

/// Физические границы опоры и области, в которой виден реквизит.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Playfield {
    /// Точка лап при запуске.
    pub(super) home: Point,
    /// Доступные положения лап на непрерывной опоре.
    pub(super) support: (i32, i32),
    /// Границы рабочей области монитора с исключёнными правой и нижней координатами.
    pub(super) screen: (Point, Point),
}

impl Playfield {
    fn safe_support(self, size: Size) -> (i32, i32) {
        let margin = size.scale(28);
        let (left, right) = self.support;
        (
            (left + margin).min(self.home.x),
            (right - margin).max(self.home.x),
        )
    }
}

/// Видимое состояние раунда и положение лап без привязки к Win32.
pub(super) struct GameScene {
    /// Точка лап на опоре.
    pub(super) feet: Point,
    /// Текущий кадр тела.
    pub(super) pose: Pose,
    /// Направление движения и взгляда налево.
    pub(super) mirrored: bool,
    /// Реквизит и доступные для указателя цели.
    pub(super) props: Props,
    /// Есть движение или ожидается завершение видимой реакции.
    pub(super) animated: bool,
    /// Раунд достиг последней позиции и завершился.
    pub(super) finished: bool,
}

/// Полёт самолётика и короткая погоня по исходной опоре.
pub(super) struct Game {
    home: Point,
    size: Size,
    plane: Plane,
}

#[derive(Clone, Copy)]
struct Plane {
    from: Point,
    to: Point,
    mirrored: bool,
    chase: Path,
    watch: Animation,
}

impl Plane {
    fn new(field: Playfield, size: Size, now: Duration) -> Option<Self> {
        let home = field.home;
        let (min, max) = Self::anchor_bounds(field.screen, size);
        if min.x > max.x || min.y > max.y {
            return None;
        }
        let (left, right) = field.safe_support(size);
        let launch_y = (home.y - size.scale(118)).clamp(min.y, max.y) - home.y;
        let end_y = (home.y - size.scale(138)).clamp(min.y, max.y) - home.y;
        let watch = Animation::new(now, animation::PLANE_WATCH);
        let start = watch.ends_at();
        let chase_end = start.saturating_add(PLANE_CHASE);
        let flight_end = start.saturating_add(PLANE_FLIGHT);
        [(-1, home.x - left), (1, right - home.x)]
            .into_iter()
            .filter_map(|(direction, support)| {
                let launch = (home.x + direction * size.scale(46)).clamp(min.x, max.x) - home.x;
                let end =
                    (home.x + launch + direction * size.scale(400)).clamp(min.x, max.x) - home.x;
                let distance = direction * (end - launch);
                if distance < size.scale(44) || direction * end < size.scale(90) {
                    return None;
                }
                let lead = direction * interpolate(launch, end, start, flight_end, chase_end);
                let travel = support
                    .min(size.scale(90))
                    .min((lead - size.scale(12)).max(0));
                Some(Self {
                    from: Point::new(launch, launch_y),
                    to: Point::new(end, end_y),
                    mirrored: direction < 0,
                    chase: Path {
                        from: 0,
                        to: direction * travel,
                        start,
                        end: if travel == 0 { start } else { chase_end },
                    },
                    watch,
                })
            })
            .max_by_key(|plane| {
                (
                    plane.from.x.abs_diff(plane.to.x),
                    plane.chase.to.unsigned_abs(),
                )
            })
    }

    fn anchor_bounds(screen: (Point, Point), size: Size) -> (Point, Point) {
        let x = size.scale(28);
        let y = size.scale(20);
        (
            Point::new(screen.0.x + x, screen.0.y + y),
            Point::new(screen.1.x - x - 1, screen.1.y - y - 1),
        )
    }
}

#[derive(Clone, Copy)]
struct Path {
    from: i32,
    to: i32,
    start: Duration,
    end: Duration,
}

impl Path {
    fn at(self, now: Duration) -> i32 {
        interpolate(self.from, self.to, self.start, self.end, now)
    }
}

impl Game {
    /// Размещает самолётик на опоре при наличии свободного места для полёта.
    pub(super) fn start(field: Playfield, size: Size, now: Duration) -> Option<Self> {
        Some(Self {
            home: field.home,
            size,
            plane: Plane::new(field, size, now)?,
        })
    }

    /// Переносит погоню вместе с неизменившейся опорой, пока полёт целиком виден.
    pub(super) fn relocated(mut self, previous: Playfield, field: Playfield) -> Option<Self> {
        if previous == field {
            return Some(self);
        }
        let dx = field.home.x - previous.home.x;
        let dy = field.home.y - previous.home.y;
        self.home.x += dx;
        self.home.y += dy;
        let (min, max) = Plane::anchor_bounds(field.screen, self.size);
        ((previous.support.0 + dx, previous.support.1 + dx) == field.support
            && [self.plane.from, self.plane.to].into_iter().all(|point| {
                (min.x..=max.x).contains(&(self.home.x + point.x))
                    && (min.y..=max.y).contains(&(self.home.y + point.y))
            }))
        .then_some(self)
    }

    /// Возвращает кадр, положение самолётика и необходимость будить таймер.
    pub(super) fn scene(&self, now: Duration) -> GameScene {
        let mut scene = GameScene {
            feet: self.home,
            pose: Pose::Idle,
            mirrored: false,
            props: [None; 5],
            animated: false,
            finished: false,
        };
        self.plane_scene(&mut scene, now, self.plane);
        scene
    }

    fn plane_scene(&self, scene: &mut GameScene, now: Duration, plane: Plane) {
        scene.mirrored = plane.mirrored;
        let start = plane.watch.ends_at();
        let leaving = start.saturating_add(PLANE_FLIGHT);
        let finish = Animation::new(leaving, animation::PLANE_FINISH);
        scene.feet.x = self.home.x + plane.chase.at(now);
        scene.finished = now >= finish.ends_at();
        scene.animated = !scene.finished;
        if now < leaving {
            let plane_x = interpolate(plane.from.x, plane.to.x, start, leaving, now);
            let plane_y = interpolate(plane.from.y, plane.to.y, start, leaving, now);
            scene.props[0] =
                Some(self.prop(Pose::PlaneFxGlide, plane_x, plane_y, false, scene.mirrored));
        }
        scene.pose = if let Some(frame) = plane.watch.frame_at(now) {
            frame.pose
        } else if now < plane.chase.end {
            walk_pose(plane.chase, now)
        } else if now < leaving {
            Pose::PlaneWatchReady
        } else {
            finish.frame_at(now).map_or(Pose::Idle, |frame| frame.pose)
        };
    }

    fn prop(&self, pose: Pose, x: i32, y: i32, interactive: bool, mirrored: bool) -> Prop {
        Prop {
            pose,
            anchor: Point::new(self.home.x + x, self.home.y + y),
            size: self.size,
            mirrored,
            interactive,
        }
    }
}

fn interpolate(from: i32, to: i32, start: Duration, end: Duration, now: Duration) -> i32 {
    if now >= end {
        return to;
    }
    let span = end.saturating_sub(start).as_millis().max(1) as i64;
    let elapsed = now.saturating_sub(start).as_millis() as i64;
    (i64::from(from) + (i64::from(to) - i64::from(from)) * elapsed / span) as i32
}

fn walk_pose(path: Path, now: Duration) -> Pose {
    animation::loop_pose(
        animation::LEDGE_WALK,
        now.saturating_sub(path.start).as_millis(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn field() -> Playfield {
        Playfield {
            home: Point::new(400, 500),
            support: (100, 700),
            screen: (Point::new(0, 0), Point::new(960, 720)),
        }
    }

    #[test]
    fn selecting_the_plane_automatically_launches_and_finishes_near_home() {
        let game = Game::start(field(), Size::NORMAL, at(100)).expect("wide ledge");
        let ready = game.scene(at(150));
        assert_eq!(ready.feet, field().home);
        assert!(ready.animated);
        let plane = ready.props[0].expect("plane during anticipation");
        let flight = game.scene(at(1800));
        assert!(flight.feet.x > field().home.x);
        assert!(flight.props[0].is_some_and(|prop| !prop.interactive
            && prop.anchor.x - plane.anchor.x > 240
            && prop.anchor.x > flight.feet.x));
        let late_flight = game.scene(at(2150));
        assert_eq!(late_flight.feet, flight.feet);
        assert!(late_flight.props[0].is_some_and(|prop| prop.anchor.x - field().home.x > 360));
        let finished = game.scene(at(2700));
        assert!(finished.finished && !finished.animated);
        assert_eq!(finished.feet.y, field().home.y);
        assert!(finished.feet.x.abs_diff(field().home.x) <= 90);
        assert!(finished.props.into_iter().all(|prop| prop.is_none()));
    }

    #[test]
    fn a_plane_launched_beside_a_side_dock_remains_in_the_work_area() {
        let docked = Playfield {
            home: Point::new(100, 500),
            support: (0, 960),
            screen: (Point::new(180, 0), Point::new(960, 720)),
        };
        let game = Game::start(docked, Size::NORMAL, at(0)).unwrap();
        let plane_positions = (0..2200)
            .step_by(50)
            .filter_map(|time| game.scene(at(time)).props[0]);
        assert!(
            plane_positions
                .clone()
                .all(|plane| (208..932).contains(&plane.anchor.x))
        );
        assert!(plane_positions.count() > 38);
    }

    #[test]
    fn the_plane_is_still_watched_during_flight_on_a_narrow_ledge() {
        let narrow = Playfield {
            support: (395, 405),
            ..field()
        };
        let game = Game::start(narrow, Size::NORMAL, at(0)).unwrap();
        let in_flight = game.scene(at(650));
        assert_eq!(in_flight.feet, field().home);
        assert_eq!(in_flight.pose, Pose::PlaneWatchReady);
        assert!(in_flight.props[0].is_some());
        assert_eq!(game.scene(at(2250)).pose, Pose::PlaneWatchFinish);
    }
}
