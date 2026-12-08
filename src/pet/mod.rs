mod physics;

use std::time::Duration;

use physics::Fall;

pub(crate) use physics::{Desktop, Ledge, Monitor};

// Координаты опоры лап в исходном холсте совпадают у всех поз.
const PAWS_X: i32 = 68;
const PAWS_Y: i32 = 156;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Точка в экранных пикселях с координатами рабочего стола Windows.
pub(crate) struct Point {
    /// Горизонтальная координата.
    pub(crate) x: i32,
    /// Вертикальная координата.
    pub(crate) y: i32,
}

impl Point {
    /// Создаёт точку по горизонтальной и вертикальной координатам.
    pub(crate) const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Позы питомца в покое и на последовательных этапах реакции.
pub(crate) enum Pose {
    /// Положение покоя.
    Idle,
    /// Подготовка к отрыву.
    Crouch,
    /// Отрыв лап от опоры.
    Takeoff,
    /// Верхняя точка прыжка.
    Airborne,
    /// Снижение при прыжке или падении.
    Descent,
    /// Касание опоры.
    Landing,
    /// Выпрямление после приземления.
    Recovery,
}

/// Масштаб питомца в процентах от исходного холста.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Size(u32);

impl Size {
    /// Нижняя граница ползунка.
    pub(crate) const MIN_PERCENT: u32 = 20;
    /// Верхняя граница ползунка.
    pub(crate) const MAX_PERCENT: u32 = 200;
    /// Исходный масштаб рисунка.
    pub(crate) const NORMAL: Self = Self(100);

    /// Ограничивает процент поддерживаемым диапазоном.
    pub(crate) fn from_percent(percent: u32) -> Self {
        Self(percent.clamp(Self::MIN_PERCENT, Self::MAX_PERCENT))
    }

    /// Возвращает процент, который следует показать пользователю.
    pub(crate) const fn percent(self) -> u32 {
        self.0
    }

    /// Возвращает ширину холста в физических пикселях.
    pub(crate) const fn width(self) -> i32 {
        self.scale(144)
    }

    /// Возвращает высоту холста в физических пикселях.
    pub(crate) const fn height(self) -> i32 {
        self.scale(160)
    }

    const fn scale(self, pixels: i32) -> i32 {
        (pixels * self.0 as i32 + 50) / 100
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// Положение верхнего левого угла спрайта и его текущая поза.
pub(crate) struct Frame {
    /// Экранная точка вывода кадра с учётом прыжка и падения.
    pub(crate) origin: Point,
    /// Поза, которую необходимо показать в этой точке.
    pub(crate) pose: Pose,
    /// Масштаб холста и позы.
    pub(crate) size: Size,
}

/// Входные события пользователя, рабочего стола и таймера.
pub(crate) enum Action {
    /// Нажатие левой кнопки на питомце.
    Press(Point),
    /// Движение курсора при удержании кнопки.
    Move(Point),
    /// Отпускание левой кнопки в указанной точке.
    Release(Point),
    /// Потеря захвата указателя или прерывание жеста.
    Cancel,
    /// Изменение размера из настроек питомца.
    Resize(Size),
    /// Показывает или скрывает питомца в текущем сеансе.
    SetVisible(bool),
    /// Заменяет геометрию опор снимком рабочего стола.
    SetDesktop(Desktop),
    /// Наступление очередного момента проверки кадра.
    Tick,
}

/// Состояние, необходимое адаптеру для отображения и планирования следующего кадра.
pub(crate) struct View {
    /// Кадр, который должен быть видим пользователю.
    pub(crate) frame: Frame,
    /// Потребность в таймере для падения или видимой покадровой реакции.
    pub(crate) needs_timer: bool,
    /// Видимость питомца на рабочем столе.
    pub(crate) visible: bool,
}

enum Press {
    Pending(Point),
    Dragging(Point),
}

enum Motion {
    Resting,
    Falling(Fall),
    Reaction(Duration),
}

/// Модель жестов, гравитации и покадровой реакции без зависимостей от оконного API.
pub(crate) struct Pet {
    feet: Point,
    size: Size,
    visible: bool,
    drag_threshold: Point,
    press: Option<Press>,
    motion: Motion,
    desktop: Desktop,
}

impl Pet {
    /// Помещает питомца в `origin` при заданном снимке рабочего стола и порогах перетаскивания.
    pub(crate) fn new(origin: Point, drag_threshold: Point, size: Size, desktop: Desktop) -> Self {
        let mut pet = Self {
            feet: Point::new(origin.x + size.scale(PAWS_X), origin.y + size.scale(PAWS_Y)),
            size,
            visible: true,
            drag_threshold,
            press: None,
            motion: Motion::Resting,
            desktop,
        };
        pet.apply_gravity(Duration::ZERO);
        pet
    }

    /// Применяет событие с отметкой времени от общего монотонного начала отсчёта.
    pub(crate) fn update(&mut self, action: Action, now: Duration) {
        match action {
            Action::Press(cursor) => self.press(cursor),
            Action::Move(cursor) => self.move_pointer(cursor),
            Action::Release(cursor) => self.release(cursor, now),
            Action::Cancel => self.press = None,
            Action::Resize(size) => self.resize(size),
            Action::SetVisible(visible) => {
                self.visible = visible;
                if !visible {
                    self.press = None;
                    self.motion = Motion::Resting;
                }
            }
            Action::SetDesktop(desktop) => self.desktop = desktop,
            Action::Tick => {}
        }
        self.apply_gravity(now);
    }

    /// Возвращает состояние для экрана без изменения модели.
    pub(crate) fn view(&self, now: Duration) -> View {
        let frame = self.frame(now);
        View {
            frame,
            needs_timer: self.visible && frame.pose != Pose::Idle,
            visible: self.visible,
        }
    }

    fn press(&mut self, cursor: Point) {
        if self.visible && self.press.is_none() {
            self.press = Some(Press::Pending(cursor));
            self.motion = Motion::Resting;
        }
    }

    fn move_pointer(&mut self, cursor: Point) {
        let offset = match self.press {
            Some(Press::Pending(start))
                if cursor.x.abs_diff(start.x) >= self.drag_threshold.x.unsigned_abs()
                    || cursor.y.abs_diff(start.y) >= self.drag_threshold.y.unsigned_abs() =>
            {
                let offset = Point::new(start.x - self.feet.x, start.y - self.feet.y);
                self.press = Some(Press::Dragging(offset));
                offset
            }
            Some(Press::Dragging(offset)) => offset,
            _ => return,
        };
        self.feet = Point::new(cursor.x - offset.x, cursor.y - offset.y);
    }

    fn release(&mut self, cursor: Point, now: Duration) {
        self.move_pointer(cursor);
        if matches!(self.press.take(), Some(Press::Pending(_))) {
            self.motion = Motion::Reaction(now);
        }
    }

    fn resize(&mut self, size: Size) {
        self.size = size;
        self.press = None;
    }

    fn apply_gravity(&mut self, now: Duration) {
        if !self.visible || self.press.is_some() {
            return;
        }

        let (feet, landing_y) = self.desktop.ground(self.feet);
        if feet != self.feet {
            self.feet = feet;
            self.motion = Motion::Resting;
        }
        if self.feet.y == landing_y {
            if matches!(self.motion, Motion::Falling(_)) {
                self.motion = Motion::Resting;
            }
            return;
        }

        let Motion::Falling(fall) = self.motion else {
            let (_, lift) = self.pose(now);
            self.feet.y -= self.size.scale(lift);
            let (feet, _) = self.desktop.ground(self.feet);
            self.feet = feet;
            self.motion = Motion::Falling(Fall::new(self.feet.y, now));
            return;
        };
        // Ограничиваем весь пройденный отрезок первой опорой даже при редких тиках.
        self.feet.y = fall.y_at(now).min(landing_y);
        if self.feet.y == landing_y {
            self.motion = Motion::Resting;
        }
    }

    fn frame(&self, now: Duration) -> Frame {
        let (pose, lift) = self.pose(now);
        Frame {
            origin: Point::new(
                self.feet.x - self.size.scale(PAWS_X),
                self.feet.y - self.size.scale(PAWS_Y) - self.size.scale(lift),
            ),
            pose,
            size: self.size,
        }
    }

    fn pose(&self, now: Duration) -> (Pose, i32) {
        match self.motion {
            Motion::Reaction(start) => match now.saturating_sub(start).as_millis() {
                0..80 => (Pose::Crouch, 0),
                80..135 => (Pose::Takeoff, 12),
                135..230 => (Pose::Airborne, 25),
                230..285 => (Pose::Descent, 11),
                285..370 => (Pose::Landing, 0),
                370..465 => (Pose::Recovery, 0),
                _ => (Pose::Idle, 0),
            },
            Motion::Falling(_) => (Pose::Descent, 0),
            Motion::Resting => (Pose::Idle, 0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    fn desktop(ledges: Vec<Ledge>) -> Desktop {
        Desktop::new(
            Monitor::new(Point::new(-500, 0), Point::new(1200, 940), 900),
            Vec::new(),
            ledges,
        )
    }

    fn seated(origin: Point) -> Pet {
        let feet = Point::new(origin.x + 68, origin.y + 156);
        Pet::new(
            origin,
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![Ledge::new(feet.x - 20, feet.x + 20, feet.y)]),
        )
    }

    #[test]
    fn a_timer_is_needed_only_until_the_reaction_finishes() {
        let grab = Point::new(72, 81);
        let mut pet = seated(Point::new(40, 50));
        assert!(!pet.view(at(0)).needs_timer);
        pet.update(Action::Press(grab), at(10));
        assert!(!pet.view(at(10)).needs_timer);

        pet.update(Action::Release(grab), at(20));
        assert!(pet.view(at(20)).needs_timer);
        pet.update(Action::Tick, at(600));
        assert!(!pet.view(at(600)).needs_timer);
    }

    #[test]
    fn resizing_keeps_the_pet_seated_at_the_same_spot() {
        let mut pet = seated(Point::new(700, 500));
        pet.update(Action::Resize(Size::from_percent(150)), at(10));

        let frame = pet.view(at(10)).frame;
        assert_eq!((frame.size.width(), frame.size.height()), (216, 240));
        assert_eq!(frame.origin, Point::new(666, 422));
        assert!(!pet.view(at(10)).needs_timer);

        pet.update(Action::Resize(Size::NORMAL), at(20));
        assert_eq!(pet.view(at(20)).frame.origin, Point::new(700, 500));
    }

    #[test]
    fn hiding_stops_the_reaction_and_revealing_keeps_the_same_resting_spot() {
        let origin = Point::new(700, 500);
        let mut pet = seated(origin);
        let grab = Point::new(770, 580);
        pet.update(Action::Press(grab), at(10));
        pet.update(Action::Release(grab), at(20));
        assert!(pet.view(at(30)).needs_timer);

        pet.update(Action::SetVisible(false), at(40));
        assert!(!pet.view(at(40)).visible);
        assert!(!pet.view(at(40)).needs_timer);

        pet.update(Action::SetVisible(true), at(50));
        let view = pet.view(at(50));
        assert!(view.visible);
        assert_eq!((view.frame.origin, view.frame.pose), (origin, Pose::Idle));
    }

    #[test]
    fn the_minimum_and_maximum_scales_produce_drawable_frames() {
        let small = Size::from_percent(0);
        let large = Size::from_percent(u32::MAX);
        assert_eq!(
            (small.percent(), small.width(), small.height()),
            (20, 29, 32)
        );
        assert_eq!(
            (large.percent(), large.width(), large.height()),
            (200, 288, 320)
        );
    }

    #[test]
    fn short_click_plays_each_pose_and_returns_to_the_same_spot() {
        let origin = Point::new(700, 500);
        let mut pet = seated(origin);
        pet.update(Action::Press(Point::new(725, 534)), at(90));
        pet.update(Action::Release(Point::new(727, 533)), at(100));

        for (now, pose, y) in [
            (100, Pose::Crouch, 500),
            (190, Pose::Takeoff, 488),
            (280, Pose::Airborne, 475),
            (345, Pose::Descent, 489),
            (420, Pose::Landing, 500),
            (500, Pose::Recovery, 500),
            (600, Pose::Idle, 500),
        ] {
            assert_eq!(
                pet.view(at(now)).frame,
                Frame {
                    origin: Point::new(700, y),
                    pose,
                    size: Size::NORMAL,
                }
            );
        }
    }

    #[test]
    fn movement_below_the_drag_threshold_keeps_the_pet_still() {
        let origin = Point::new(80, 120);
        let mut pet = seated(origin);
        pet.update(Action::Press(Point::new(100, 150)), at(20));
        pet.update(Action::Move(Point::new(103, 148)), at(30));

        assert_eq!(
            pet.view(at(40)).frame,
            Frame {
                origin,
                pose: Pose::Idle,
                size: Size::NORMAL,
            }
        );
    }

    #[test]
    fn drag_preserves_the_grab_offset_and_falls_after_release() {
        let mut pet = seated(Point::new(80, 120));
        pet.update(Action::Press(Point::new(101, 152)), at(10));
        pet.update(Action::Move(Point::new(-16, 230)), at(35));
        pet.update(Action::Tick, at(500));
        assert_eq!(pet.view(at(500)).frame.origin, Point::new(-37, 198));

        pet.update(Action::Release(Point::new(-55, 246)), at(560));
        assert_eq!(pet.view(at(560)).frame.origin, Point::new(-76, 214));
        pet.update(Action::Move(Point::new(70, 120)), at(580));
        pet.update(Action::Tick, at(740));
        let first = pet.view(at(740)).frame.origin.y;
        pet.update(Action::Tick, at(920));
        let second = pet.view(at(920)).frame.origin.y;
        assert!(second - first > first - 214, "falling should accelerate");
        pet.update(Action::Tick, at(1100));
        let origin = pet.view(at(1100)).frame.origin;
        assert_eq!(origin.x, -76);
        assert!(origin.y > 214, "a released pet should fall");
        assert!(origin.y < 744, "the pet should move through the air");
        pet.update(Action::Tick, at(2000));
        assert_eq!(pet.view(at(2000)).frame.origin, Point::new(-76, 744));
        assert!(!pet.view(at(2000)).needs_timer);
    }

    #[test]
    fn release_beyond_the_threshold_moves_even_without_a_motion_event() {
        let mut pet = seated(Point::new(100, 200));
        pet.update(Action::Press(Point::new(130, 224)), at(100));
        pet.update(Action::Release(Point::new(130, 241)), at(120));

        assert_eq!(pet.view(at(120)).frame.origin, Point::new(100, 217));
        assert!(pet.view(at(120)).needs_timer);
    }

    #[test]
    fn a_drag_can_return_to_its_start_without_becoming_a_click() {
        let origin = Point::new(60, 110);
        let grab = Point::new(90, 150);
        let mut pet = seated(origin);
        pet.update(Action::Press(grab), at(90));
        pet.update(Action::Move(Point::new(104, 150)), at(120));
        pet.update(Action::Release(grab), at(125));

        assert_eq!(
            pet.view(at(125)).frame,
            Frame {
                origin,
                pose: Pose::Idle,
                size: Size::NORMAL,
            }
        );
    }

    #[test]
    fn capture_loss_drops_the_pet_from_the_last_drag_position() {
        let mut pet = seated(Point::new(40, 50));
        pet.update(Action::Press(Point::new(50, 70)), at(20));
        pet.update(Action::Move(Point::new(80, 90)), at(40));
        pet.update(Action::Cancel, at(50));
        assert_eq!(pet.view(at(50)).frame.origin, Point::new(70, 70));
        pet.update(Action::Release(Point::new(91, 123)), at(100));
        let origin = pet.view(at(100)).frame.origin;
        assert_eq!(origin.x, 70);
        assert!(origin.y > 70, "losing capture should let the pet fall");
    }

    #[test]
    fn a_long_frame_lands_on_the_first_edge_below_the_paws() {
        let mut pet = Pet::new(
            Point::new(100, 80),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![
                Ledge::new(100, 200, 580),
                Ledge::new(120, 168, 300),
                Ledge::new(150, 300, 450),
                Ledge::new(100, 200, 200),
            ]),
        );
        pet.update(Action::Tick, at(2000));
        let view = pet.view(at(2000));
        assert_eq!(view.frame.origin, Point::new(100, 294));
        assert!(!view.needs_timer);
    }

    #[test]
    fn a_long_fall_keeps_screen_steps_small_before_landing() {
        let mut pet = Pet::new(
            Point::new(100, 80),
            Point::new(4, 4),
            Size::NORMAL,
            Desktop::new(
                Monitor::new(Point::new(0, 0), Point::new(1200, 2200), 2160),
                Vec::new(),
                Vec::new(),
            ),
        );
        pet.update(Action::Tick, at(800));
        let mut previous = pet.view(at(800)).frame.origin.y;
        for milliseconds in (816..=1008).step_by(16) {
            pet.update(Action::Tick, at(milliseconds));
            let y = pet.view(at(milliseconds)).frame.origin.y;
            assert!(
                (1..=12).contains(&(y - previous)),
                "screen step: {}",
                y - previous
            );
            previous = y;
        }
        pet.update(Action::Tick, at(5000));
        assert_eq!(pet.view(at(5000)).frame.origin.y, 2004);
        assert!(!pet.view(at(5000)).needs_timer);
    }

    #[test]
    fn losing_a_window_support_causes_another_fall() {
        let mut pet = seated(Point::new(100, 80));
        pet.update(
            Action::SetDesktop(desktop(vec![Ledge::new(100, 200, 480)])),
            at(100),
        );
        assert_eq!(pet.view(at(100)).frame.origin, Point::new(100, 80));
        assert!(pet.view(at(100)).needs_timer);
        pet.update(Action::Tick, at(2000));
        assert_eq!(pet.view(at(2000)).frame.origin, Point::new(100, 324));
        assert!(!pet.view(at(2000)).needs_timer);
    }

    #[test]
    fn revealing_the_pet_after_its_support_disappears_resumes_gravity() {
        let mut pet = seated(Point::new(100, 80));
        pet.update(Action::SetVisible(false), at(100));
        pet.update(Action::SetDesktop(desktop(Vec::new())), at(200));
        pet.update(Action::Tick, at(2000));
        assert!(!pet.view(at(2000)).needs_timer);
        assert_eq!(pet.view(at(2000)).frame.origin, Point::new(100, 80));

        pet.update(Action::SetVisible(true), at(3000));
        assert!(pet.view(at(3000)).needs_timer);
        pet.update(Action::Tick, at(5000));
        assert_eq!(pet.view(at(5000)).frame.origin, Point::new(100, 744));
        assert!(!pet.view(at(5000)).needs_timer);
    }

    #[test]
    fn a_drop_above_a_secondary_monitor_lands_at_its_own_work_area_bottom() {
        let mut pet = Pet::new(
            Point::new(500, 744),
            Point::new(4, 4),
            Size::NORMAL,
            Desktop::new(
                Monitor::new(Point::new(0, 0), Point::new(1200, 940), 900),
                vec![Monitor::new(
                    Point::new(-800, -100),
                    Point::new(0, 680),
                    680,
                )],
                Vec::new(),
            ),
        );
        pet.update(Action::Press(Point::new(550, 800)), at(0));
        pet.update(Action::Release(Point::new(-350, 80)), at(50));
        pet.update(Action::Tick, at(2000));
        assert_eq!(pet.view(at(2000)).frame.origin, Point::new(-400, 524));
        assert!(!pet.view(at(2000)).needs_timer);
    }

    #[test]
    fn a_pet_seated_at_the_seam_of_stacked_monitors_stays_on_its_floor() {
        let mut pet = Pet::new(
            Point::new(100, 200),
            Point::new(4, 4),
            Size::NORMAL,
            Desktop::new(
                Monitor::new(Point::new(0, 400), Point::new(1000, 1200), 1160),
                vec![Monitor::new(Point::new(0, 0), Point::new(1000, 400), 400)],
                Vec::new(),
            ),
        );
        pet.update(Action::Tick, at(2000));
        pet.update(Action::Tick, at(2100));
        assert_eq!(pet.view(at(2100)).frame.origin, Point::new(100, 244));
        assert!(!pet.view(at(2100)).needs_timer);
    }

    #[test]
    fn a_second_click_restarts_the_reaction_without_moving_the_resting_spot() {
        let origin = Point::new(300, 400);
        let grab = Point::new(335, 439);
        let mut pet = seated(origin);
        pet.update(Action::Press(grab), at(20));
        pet.update(Action::Release(grab), at(50));
        assert_eq!(pet.view(at(215)).frame.pose, Pose::Airborne);

        pet.update(Action::Press(grab), at(215));
        pet.update(Action::Release(grab), at(220));
        assert_eq!(pet.view(at(220)).frame.pose, Pose::Crouch);
        assert_eq!(pet.view(at(700)).frame.origin, origin);
    }
}
