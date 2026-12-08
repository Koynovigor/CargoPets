use std::time::Duration;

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
    /// Снижение перед касанием.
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
    /// Экранная точка вывода кадра с учётом высоты прыжка.
    pub(crate) origin: Point,
    /// Поза, которую необходимо показать в этой точке.
    pub(crate) pose: Pose,
    /// Масштаб холста и позы.
    pub(crate) size: Size,
}

/// Входные события мыши и таймера, доступные модели.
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
    /// Наступление очередного момента проверки кадра.
    Tick,
}

/// Состояние, необходимое адаптеру для отображения и планирования следующего кадра.
pub(crate) struct View {
    /// Кадр, который должен быть видим пользователю.
    pub(crate) frame: Frame,
    /// Потребность в таймере для видимой покадровой реакции.
    pub(crate) needs_timer: bool,
    /// Видимость питомца на рабочем столе.
    pub(crate) visible: bool,
}

enum Press {
    Pending(Point),
    Dragging(Point),
}

/// Модель жестов и покадровой реакции без зависимостей от оконного API.
pub(crate) struct Pet {
    origin: Point,
    size: Size,
    visible: bool,
    drag_threshold: Point,
    press: Option<Press>,
    reaction_started: Option<Duration>,
}

impl Pet {
    /// Помещает питомца заданного размера в origin и задаёт положительные пороги перетаскивания.
    pub(crate) fn new(origin: Point, drag_threshold: Point, size: Size) -> Self {
        Self {
            origin,
            size,
            visible: true,
            drag_threshold,
            press: None,
            reaction_started: None,
        }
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
                    self.reaction_started = None;
                }
            }
            Action::Tick => {}
        }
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
            self.reaction_started = None;
        }
    }

    fn move_pointer(&mut self, cursor: Point) {
        let offset = match self.press {
            Some(Press::Pending(start))
                if cursor.x.abs_diff(start.x) >= self.drag_threshold.x.unsigned_abs()
                    || cursor.y.abs_diff(start.y) >= self.drag_threshold.y.unsigned_abs() =>
            {
                let offset = Point::new(start.x - self.origin.x, start.y - self.origin.y);
                self.press = Some(Press::Dragging(offset));
                offset
            }
            Some(Press::Dragging(offset)) => offset,
            _ => return,
        };
        self.origin = Point::new(cursor.x - offset.x, cursor.y - offset.y);
    }

    fn release(&mut self, cursor: Point, now: Duration) {
        self.move_pointer(cursor);
        if matches!(self.press.take(), Some(Press::Pending(_))) {
            self.reaction_started = Some(now);
        }
    }

    fn resize(&mut self, size: Size) {
        // Координаты опоры лап в исходном холсте совпадают у всех поз.
        const PAWS_X: i32 = 68;
        const PAWS_Y: i32 = 156;
        self.origin.x += self.size.scale(PAWS_X) - size.scale(PAWS_X);
        self.origin.y += self.size.scale(PAWS_Y) - size.scale(PAWS_Y);
        self.size = size;
        self.press = None;
    }

    fn frame(&self, now: Duration) -> Frame {
        let (pose, lift) = match self.reaction_started {
            Some(start) => match now.saturating_sub(start).as_millis() {
                0..80 => (Pose::Crouch, 0),
                80..135 => (Pose::Takeoff, 12),
                135..230 => (Pose::Airborne, 25),
                230..285 => (Pose::Descent, 11),
                285..370 => (Pose::Landing, 0),
                370..465 => (Pose::Recovery, 0),
                _ => (Pose::Idle, 0),
            },
            None => (Pose::Idle, 0),
        };
        Frame {
            origin: Point::new(self.origin.x, self.origin.y - self.size.scale(lift)),
            pose,
            size: self.size,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_timer_is_needed_only_until_the_reaction_finishes() {
        let grab = Point::new(72, 81);
        let mut pet = Pet::new(Point::new(40, 50), Point::new(4, 4), Size::NORMAL);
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
        let mut pet = Pet::new(Point::new(700, 500), Point::new(4, 4), Size::NORMAL);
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
        let mut pet = Pet::new(origin, Point::new(4, 4), Size::NORMAL);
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
        let mut pet = Pet::new(origin, Point::new(4, 4), Size::NORMAL);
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
        let mut pet = Pet::new(origin, Point::new(4, 4), Size::NORMAL);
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
    fn drag_preserves_the_grab_offset_and_stays_where_released() {
        let mut pet = Pet::new(Point::new(80, 120), Point::new(4, 4), Size::NORMAL);
        pet.update(Action::Press(Point::new(101, 152)), at(10));
        pet.update(Action::Move(Point::new(-16, 230)), at(35));
        assert_eq!(pet.view(at(40)).frame.origin, Point::new(-37, 198));

        pet.update(Action::Release(Point::new(-55, 246)), at(60));
        assert_eq!(pet.view(at(60)).frame.pose, Pose::Idle);
        pet.update(Action::Move(Point::new(70, 120)), at(80));
        assert_eq!(
            pet.view(at(600)).frame,
            Frame {
                origin: Point::new(-76, 214),
                pose: Pose::Idle,
                size: Size::NORMAL,
            }
        );
    }

    #[test]
    fn release_beyond_the_threshold_moves_even_without_a_motion_event() {
        let mut pet = Pet::new(Point::new(100, 200), Point::new(4, 4), Size::NORMAL);
        pet.update(Action::Press(Point::new(130, 224)), at(100));
        pet.update(Action::Release(Point::new(130, 241)), at(120));

        assert_eq!(
            pet.view(at(120)).frame,
            Frame {
                origin: Point::new(100, 217),
                pose: Pose::Idle,
                size: Size::NORMAL,
            }
        );
    }

    #[test]
    fn a_drag_can_return_to_its_start_without_becoming_a_click() {
        let origin = Point::new(60, 110);
        let grab = Point::new(90, 150);
        let mut pet = Pet::new(origin, Point::new(4, 4), Size::NORMAL);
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
    fn cancellation_keeps_the_last_position_and_discards_the_release() {
        let mut pet = Pet::new(Point::new(40, 50), Point::new(4, 4), Size::NORMAL);
        pet.update(Action::Press(Point::new(50, 70)), at(20));
        pet.update(Action::Move(Point::new(80, 90)), at(40));
        pet.update(Action::Cancel, at(50));
        pet.update(Action::Release(Point::new(91, 123)), at(100));

        assert_eq!(
            pet.view(at(100)).frame,
            Frame {
                origin: Point::new(70, 70),
                pose: Pose::Idle,
                size: Size::NORMAL,
            }
        );
    }

    #[test]
    fn a_second_click_restarts_the_reaction_without_moving_the_resting_spot() {
        let origin = Point::new(300, 400);
        let grab = Point::new(335, 439);
        let mut pet = Pet::new(origin, Point::new(4, 4), Size::NORMAL);
        pet.update(Action::Press(grab), at(20));
        pet.update(Action::Release(grab), at(50));
        assert_eq!(pet.view(at(215)).frame.pose, Pose::Airborne);

        pet.update(Action::Press(grab), at(215));
        pet.update(Action::Release(grab), at(220));
        assert_eq!(pet.view(at(220)).frame.pose, Pose::Crouch);
        assert_eq!(pet.view(at(700)).frame.origin, origin);
    }
}
