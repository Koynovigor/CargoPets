mod activity;
mod animation;
mod games;
mod gesture;
mod leaf;
mod physics;
mod routine;
mod traversal;

use std::time::Duration;

use crate::text::resource;

pub(crate) use animation::Pose;

use activity::{Affection, Feeding, Stroking, sleeping_prop};
use animation::{Animation, CLICK_JUMP, LAND_HARD, LAND_SOFT};
use games::{Game, GameRandom, Playfield};
use gesture::{Drag, Stroke};
use leaf::{LeafRun, LeafWalk};
use physics::{Fall, WindowSupport};
use routine::Routine;
use traversal::{Jump, LeafSite, LeafStep, Walk, plan_leaf_route, random_leaf_site};

pub(crate) use physics::{Desktop, Ledge, Monitor, Side, WindowId};
pub(crate) use routine::{ReactionInterval, Speech};

// Координаты опоры лап в исходном холсте совпадают у всех поз.
const PAWS_X: i32 = 68;
const PAWS_Y: i32 = 156;
const HARD_IMPACT_SPEED: f64 = 500.0;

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

    /// Переводит неотрицательный размер исходного кадра в физические пиксели.
    pub(crate) const fn scale(self, pixels: i32) -> i32 {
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
    /// Отражает спрайт для движения влево.
    pub(crate) mirrored: bool,
}

impl Frame {
    /// Возвращает начало вывода с поправкой на зеркальную точку опоры.
    pub(crate) fn draw_origin(self) -> Point {
        let mirrored_anchor = Size::NORMAL.width() - 1 - PAWS_X;
        let mirrored_offset = self.size.scale(mirrored_anchor) - self.size.scale(PAWS_X);
        Point::new(
            self.origin.x - if self.mirrored { mirrored_offset } else { 0 },
            self.origin.y,
        )
    }
}

/// Входные события пользователя, рабочего стола и таймера.
pub(crate) enum Action {
    /// Нажатие левой кнопки на питомце или доступном для перетаскивания листе.
    Press(Point),
    /// Движение курсора при удержании кнопки.
    Move(Point),
    /// Движение указателя над питомцем без нажатой кнопки.
    Hover(Point),
    /// Выход указателя из видимой области питомца.
    Leave,
    /// Отпускание левой кнопки в указанной точке.
    Release(Point),
    /// Потеря захвата указателя или прерывание жеста.
    Cancel,
    /// Изменение размера из настроек питомца.
    Resize(Size),
    /// Устанавливает период случайных действий и начинает новый отсчёт при его изменении.
    SetReactionInterval(ReactionInterval),
    /// Показывает или скрывает питомца в текущем сеансе.
    SetVisible(bool),
    /// Заменяет геометрию опор снимком рабочего стола.
    SetDesktop(Desktop),
    /// Предлагает питомцу выполнить действие из панели.
    Command(PetCommand),
    /// Сигнал ввода от текущего сеанса без данных клавиатуры или мыши.
    UserInput,
    /// Приостанавливает или возобновляет учёт времени использования компьютера.
    UsagePaused(bool),
    /// Приостанавливает случайные действия, пока открыта панель.
    MenuOpen(bool),
    /// Наступление очередного момента проверки кадра.
    Tick,
}

/// Команды, которые можно запустить из панели активностей.
#[derive(Clone, Copy)]
pub(crate) enum PetCommand {
    /// Предлагает питомцу веточку с двумя листьями.
    Feed,
    /// Укладывает питомца спать на текущей опоре.
    Sleep,
    /// Прыгает на ближайшую доступную кромку другого окна.
    WindowJump,
    /// Готовит и автоматически запускает бумажный самолётик.
    PaperPlane,
    /// Самостоятельно прокладывает путь к листу на доступной опоре.
    HiddenLeaf,
}

/// Один независимо расположенный слой на рабочем столе.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Prop {
    /// Растровый кадр реквизита.
    pub(crate) pose: Pose,
    /// Экранное положение точки крепления.
    pub(crate) anchor: Point,
    /// Масштаб исходного холста.
    pub(crate) size: Size,
    /// Отражает спрайт вместе с координатой крепления.
    pub(crate) mirrored: bool,
    /// Разрешает ввод мыши по видимым пикселям игровой цели.
    pub(crate) interactive: bool,
}

/// Слои в порядке от ближайшего к питомцу к переднему.
pub(crate) type Props = [Option<Prop>; 5];

/// Состояние, необходимое адаптеру для отображения и планирования следующего кадра.
pub(crate) struct View {
    /// Кадр, который должен быть видим пользователю.
    pub(crate) frame: Frame,
    /// Потребность в таймере для падения или видимой покадровой реакции.
    pub(crate) needs_timer: bool,
    /// Видимость питомца на рабочем столе.
    pub(crate) visible: bool,
    /// Наличие активности, во время которой поглаживание не распознаётся.
    activity_active: bool,
    /// Видимый реквизит и временные эффекты.
    pub(crate) props: Props,
    /// Видимая реплика с ограниченным сроком показа.
    pub(crate) speech: Option<Speech>,
}

enum Press {
    Pending {
        position: Point,
        at: Duration,
        during_game: bool,
    },
    Leaf {
        cursor_start: Point,
        anchor_start: Point,
        preview: Option<Point>,
    },
    Dragging(Drag),
}

enum Motion {
    Resting,
    Falling(Fall, Option<Animation>),
    Reaction(Animation),
    Landing {
        animation: Animation,
        walk_after: bool,
    },
    Riding(Animation, bool),
    Sleeping(Animation),
    Stroking(Stroking),
    Feeding(Feeding),
    Walk(Walk),
    LeafWalk(LeafWalk),
    Jump(Jump),
}

/// Модель жестов, гравитации и покадровой реакции без зависимостей от оконного API.
pub(crate) struct Pet {
    feet: Point,
    size: Size,
    visible: bool,
    drag_threshold: Point,
    press: Option<Press>,
    stroke: Option<Stroke>,
    restore_stretch: bool,
    motion: Motion,
    game: Option<Game>,
    leaf: Option<LeafRun>,
    game_random: GameRandom,
    reaction_random: GameRandom,
    routine: Routine,
    menu_open: bool,
    affection: Affection,
    support: Option<WindowSupport>,
    walk_allowed_at: Duration,
    desktop: Desktop,
}

impl Pet {
    /// Помещает питомца в `origin` при заданном снимке рабочего стола и порогах перетаскивания.
    #[cfg(test)]
    pub(crate) fn new(origin: Point, drag_threshold: Point, size: Size, desktop: Desktop) -> Self {
        Self::with_seed(origin, drag_threshold, size, desktop, 0)
    }

    /// Создаёт питомца с заданной геометрией, порогами перетаскивания и начальным числом для игр.
    pub(crate) fn with_seed(
        origin: Point,
        drag_threshold: Point,
        size: Size,
        mut desktop: Desktop,
        seed: u64,
    ) -> Self {
        desktop.set_headroom(size.scale(PAWS_Y));
        let mut pet = Self {
            feet: Point::new(origin.x + size.scale(PAWS_X), origin.y + size.scale(PAWS_Y)),
            size,
            visible: true,
            drag_threshold,
            press: None,
            stroke: None,
            restore_stretch: false,
            motion: Motion::Resting,
            game: None,
            leaf: None,
            game_random: GameRandom::new(seed),
            reaction_random: GameRandom::new(seed),
            routine: Routine::default(),
            menu_open: false,
            affection: Affection::default(),
            support: None,
            walk_allowed_at: Duration::ZERO,
            desktop,
        };
        pet.apply_gravity(Duration::ZERO);
        pet
    }

    /// Применяет событие с отметкой времени от общего монотонного начала отсчёта.
    pub(crate) fn update(&mut self, action: Action, now: Duration) {
        if matches!(action, Action::UserInput) {
            self.routine.input(now);
            return;
        }
        if let Action::MenuOpen(open) = action {
            self.menu_open = open;
            self.sync_reactions(now);
            return;
        }
        if matches!(
            action,
            Action::Press(_)
                | Action::Move(_)
                | Action::Hover(_)
                | Action::Release(_)
                | Action::Command(_)
        ) {
            self.routine.input(now);
        }
        self.affection.advance(now);
        if matches!(self.motion, Motion::Stroking(stroking) if stroking.ends_at() <= now) {
            self.stroke = None;
            self.motion = Motion::Resting;
        }
        self.advance_game(now);
        self.advance_leaf_walk(now);
        match action {
            Action::Press(cursor) => self.press(cursor, now),
            Action::Move(cursor) => self.move_pointer(cursor, now),
            Action::Hover(cursor) => self.hover(cursor, now),
            Action::Leave => self.stroke = None,
            Action::Release(cursor) => self.release(cursor, now),
            Action::Cancel => {
                self.press = None;
                self.stroke = None;
            }
            Action::Resize(size) => self.resize(size, now),
            Action::SetReactionInterval(interval) => {
                self.routine.set_reaction_interval(interval, now)
            }
            Action::SetVisible(visible) => {
                self.restore_stretch = visible && (!self.visible || self.restore_stretch);
                self.visible = visible;
                if !visible {
                    self.press = None;
                    self.stroke = None;
                    self.motion = Motion::Resting;
                    self.game = None;
                    self.leaf = None;
                    self.support = None;
                    self.affection.interrupt(true);
                }
            }
            Action::SetDesktop(desktop) => self.set_desktop(desktop, now),
            Action::UsagePaused(paused) => self.routine.set_paused(paused, now),
            Action::Command(command @ (PetCommand::Sleep | PetCommand::Feed))
                if self.visible
                    && self.press.is_none()
                    && !matches!(self.motion, Motion::Falling(..) | Motion::Jump(_)) =>
            {
                self.stroke = None;
                self.affection.interrupt(true);
                self.game = None;
                self.leaf = None;
                self.motion = match command {
                    PetCommand::Feed => {
                        let care = Feeding::new(now);
                        self.affection.after(care.ends_at());
                        Motion::Feeding(care)
                    }
                    _ => Motion::Sleeping(Animation::new(now, animation::SLEEP_ENTER)),
                };
            }
            Action::Command(command @ PetCommand::WindowJump) => {
                if let Some(activity) = self.navigation_command(command, now) {
                    self.stroke = None;
                    self.affection.interrupt(true);
                    self.game = None;
                    self.leaf = None;
                    self.motion = activity;
                }
            }
            Action::Command(PetCommand::PaperPlane) => {
                if let Some(game) = self.start_plane(now) {
                    self.stroke = None;
                    self.affection.interrupt(true);
                    self.restore_stretch = false;
                    self.motion = Motion::Resting;
                    self.leaf = None;
                    self.game = Some(game);
                }
            }
            Action::Command(PetCommand::HiddenLeaf) => {
                let mut random = self.game_random;
                let seed = random.next();
                if let Some(site) = self.choose_leaf(now, seed) {
                    self.game_random = random;
                    self.stroke = None;
                    self.affection.interrupt(true);
                    self.restore_stretch = false;
                    self.motion = Motion::Resting;
                    self.game = None;
                    self.leaf = Some(LeafRun::new(site));
                }
            }
            Action::Command(_) => {}
            Action::Tick | Action::UserInput | Action::MenuOpen(_) => {}
        }
        self.advance_game(now);
        self.apply_gravity(now);
        self.advance_window_activity(now);
        self.advance_leaf(now);
        self.affection.advance(now);
        if self.restore_stretch {
            self.stretch_after_restore(now);
        }
        self.advance_routine(now);
    }

    /// Возвращает ближайший срок некадрового события от той же точки отсчёта.
    pub(crate) fn wake_at(&self) -> Option<Duration> {
        self.routine.wake_at(self.visible)
    }

    /// Проверяет доступность команды перемещения по открытому краю в текущем снимке.
    pub(crate) fn can_navigate(&self, command: PetCommand, now: Duration) -> bool {
        self.navigation_command(command, now).is_some()
    }

    /// Проверяет наличие места для полёта или достижимого места для листа.
    pub(crate) fn can_play(&self, command: PetCommand, now: Duration) -> bool {
        match command {
            PetCommand::PaperPlane => self.start_plane(now).is_some(),
            PetCommand::HiddenLeaf => {
                let mut random = self.game_random;
                self.choose_leaf(now, random.next()).is_some()
            }
            _ => false,
        }
    }

    /// Возвращает состояние для экрана без изменения модели.
    pub(crate) fn view(&self, now: Duration) -> View {
        let (mut pose, mut lift, mut mirrored, mut animated) = self.presentation(now);
        let game = self.game.as_ref().map(|game| game.scene(now));
        if let Some(scene) = &game {
            (pose, lift, mirrored, animated) = (scene.pose, 0, scene.mirrored, scene.animated);
        }
        if matches!(self.motion, Motion::Resting)
            && self.press.is_none()
            && let Some((leaf_pose, leaf_animated)) = self
                .leaf
                .as_ref()
                .and_then(|leaf| leaf.stationary_pose(now))
        {
            (pose, lift, mirrored, animated) = (leaf_pose, 0, false, leaf_animated);
        }
        let activity_active = matches!(
            self.motion,
            Motion::Sleeping(_) | Motion::Walk(_) | Motion::LeafWalk(_) | Motion::Jump(_)
        ) || matches!(self.motion, Motion::Feeding(care) if care.pose(now).is_some())
            || self.leaf.is_some()
            || game.as_ref().is_some_and(|scene| !scene.finished);
        if !animated
            && !activity_active
            && self.press.is_none()
            && let Some(reaction) = self.affection.pose(now)
        {
            pose = reaction;
        }
        let feet = game.as_ref().map_or(self.feet, |scene| scene.feet);
        let frame = Frame {
            origin: Point::new(
                feet.x - self.size.scale(PAWS_X),
                feet.y - self.size.scale(PAWS_Y) - self.size.scale(lift),
            ),
            pose,
            size: self.size,
            mirrored,
        };
        let mut props = [None; 5];
        if self.visible {
            if let Some(scene) = game {
                props = scene.props;
            }
            if let Motion::Feeding(care) = self.motion {
                care.show_props(now, frame, &mut props);
            }
            if let Motion::Sleeping(body) = self.motion {
                props[0] = sleeping_prop(frame, body, now);
            }
            if let Some(leaf) = &self.leaf {
                let held = match self.press {
                    Some(Press::Leaf {
                        anchor_start,
                        preview,
                        ..
                    }) => Some(preview.unwrap_or(anchor_start)),
                    _ => None,
                };
                props[0] = leaf.prop(self.size, held, now);
            }
            props[4] = self.affection.prop(now, frame);
        }
        View {
            frame,
            needs_timer: self.visible
                && (animated
                    || props[4].is_some()
                    || self.leaf.as_ref().is_some_and(LeafRun::falling)),
            visible: self.visible,
            activity_active: self.visible && activity_active,
            props,
            speech: self.visible.then(|| self.routine.speech_at(now)).flatten(),
        }
    }

    fn advance_routine(&mut self, now: Duration) {
        self.sync_reactions(now);
        if self.routine.reaction_due(now)
            && self.press.is_none()
            && self.game.is_none()
            && self.leaf.is_none()
            && self.seated_site().is_some()
            && self.presentation(now).0 == Pose::Idle
        {
            match self.reaction_random.next() % 3 {
                0 => {
                    self.motion = Motion::Reaction(Animation::new(now, animation::RESTORE_STRETCH))
                }
                1 => self.motion = Motion::Reaction(Animation::new(now, CLICK_JUMP)),
                _ => self.speak(now),
            }
        }
        self.routine.advance(now, self.visible);
    }

    fn sync_reactions(&mut self, now: Duration) {
        let awake = !matches!(self.motion, Motion::Sleeping(_));
        self.routine
            .set_reactions_enabled(self.visible && awake && !self.menu_open, now);
    }

    fn speak(&mut self, now: Duration) {
        let lines = [
            resource!(SPEECH_HELLO),
            resource!(SPEECH_HOW_ARE_YOU),
            resource!(SPEECH_LEAVES),
        ];
        let index = (self.reaction_random.next() % lines.len() as u64) as usize;
        self.routine.speak(Speech::Line(lines[index]), now);
    }

    fn press(&mut self, cursor: Point, now: Duration) {
        if self.visible && self.press.is_none() {
            self.affection.interrupt(false);
            self.stroke = None;
            self.restore_stretch = false;
            if let Some(leaf) = self
                .leaf
                .as_ref()
                .and_then(|leaf| leaf.prop(self.size, None, now))
                .filter(|prop| {
                    let radius = u64::from(self.size.scale(16).unsigned_abs());
                    let x = u64::from(prop.anchor.x.abs_diff(cursor.x));
                    let y = u64::from(prop.anchor.y.abs_diff(cursor.y));
                    prop.interactive
                        && x <= radius
                        && y <= radius
                        && x * x + y * y <= radius * radius
                })
            {
                self.press = Some(Press::Leaf {
                    cursor_start: cursor,
                    anchor_start: leaf.anchor,
                    preview: None,
                });
                if let Some(leaf) = &mut self.leaf {
                    leaf.retry(now);
                }
                if matches!(self.motion, Motion::LeafWalk(_))
                    || matches!(self.motion, Motion::Jump(jump) if !jump.airborne(now))
                {
                    self.motion = Motion::Resting;
                }
                return;
            }
            self.press = Some(Press::Pending {
                position: cursor,
                at: now,
                during_game: self.game.is_some() || self.leaf.is_some(),
            });
            if !matches!(self.motion, Motion::Sleeping(_)) {
                self.motion = Motion::Resting;
            }
            if let Some(leaf) = &mut self.leaf {
                leaf.retry(now);
            }
        }
    }

    fn move_pointer(&mut self, cursor: Point, now: Duration) {
        match self.press {
            Some(Press::Pending {
                position: start,
                at,
                ..
            }) if self.crossed_threshold(start, cursor) => {
                self.press = Some(Press::Dragging(Drag::new(
                    start, self.feet, at, cursor, now, self.size,
                )));
                self.motion = Motion::Resting;
                self.game = None;
                self.support = None;
                self.affection.interrupt(true);
            }
            Some(Press::Leaf {
                cursor_start,
                anchor_start,
                preview,
            }) if preview.is_some() || self.crossed_threshold(cursor_start, cursor) => {
                self.press = Some(Press::Leaf {
                    cursor_start,
                    anchor_start,
                    preview: Some(Point::new(
                        anchor_start.x + (cursor.x - cursor_start.x),
                        anchor_start.y + (cursor.y - cursor_start.y),
                    )),
                });
                if let Some(leaf) = &mut self.leaf {
                    leaf.retry(now);
                }
            }
            _ => {}
        }
        if let Some(Press::Dragging(drag)) = &mut self.press {
            drag.move_to(cursor, now, self.size);
            self.feet = drag.feet();
        }
    }

    fn release(&mut self, cursor: Point, now: Duration) {
        self.move_pointer(cursor, now);
        let press = self.press.take();
        if let Some(Press::Leaf {
            preview: Some(anchor),
            ..
        }) = press
            && let Some(leaf) = &mut self.leaf
        {
            leaf.place(&self.desktop, anchor, self.size, now);
        }
        if matches!(
            press,
            Some(Press::Pending {
                during_game: false,
                ..
            })
        ) {
            let frames = if matches!(self.motion, Motion::Sleeping(_)) {
                animation::SLEEP_WAKE
            } else {
                CLICK_JUMP
            };
            self.motion = Motion::Reaction(Animation::new(now, frames));
        }
    }

    fn resize(&mut self, size: Size, now: Duration) {
        if self.size == size {
            return;
        }
        self.size = size;
        self.desktop.set_headroom(size.scale(PAWS_Y));
        self.press = None;
        self.stroke = None;
        self.game = None;
        if matches!(self.motion, Motion::Walk(_) | Motion::LeafWalk(_))
            || (self.leaf.is_some()
                && matches!(self.motion, Motion::Jump(jump) if !jump.airborne(now)))
        {
            self.motion = Motion::Resting;
        }
        if let Some(leaf) = &mut self.leaf {
            leaf.refresh_site(&self.desktop, size, now);
            leaf.retry(now);
        }
    }

    fn crossed_threshold(&self, start: Point, end: Point) -> bool {
        start.x.abs_diff(end.x) >= self.drag_threshold.x.unsigned_abs()
            || start.y.abs_diff(end.y) >= self.drag_threshold.y.unsigned_abs()
    }

    fn seated_site(&self) -> Option<LeafSite> {
        let (grounded, floor) = self.desktop.ground(self.feet);
        if grounded != self.feet
            || self.feet.y != floor
            || (self.support.is_none() && self.feet.y != self.desktop.floor_y(self.feet))
        {
            return None;
        }
        Some(LeafSite {
            position: self.feet,
            support: self.support,
        })
    }

    fn ready_to_play(&self) -> bool {
        self.visible
            && self.press.is_none()
            && !matches!(self.motion, Motion::Falling(..) | Motion::Jump(_))
    }

    fn start_plane(&self, now: Duration) -> Option<Game> {
        self.ready_to_play().then(|| self.seated_site()).flatten()?;
        Game::start(self.playfield(self.feet), self.size, now)
    }

    fn choose_leaf(&self, now: Duration, seed: u64) -> Option<LeafSite> {
        let from = self.ready_to_play().then(|| self.seated_site()).flatten()?;
        random_leaf_site(&self.desktop, from, self.size, now, seed)
    }

    fn playfield(&self, home: Point) -> Playfield {
        Self::field_at(&self.desktop, home, self.support)
    }

    fn field_at(desktop: &Desktop, home: Point, support: Option<WindowSupport>) -> Playfield {
        let (top_left, bottom_right) = desktop.screen_bounds(home);
        let (left, right) = support.map_or((top_left.x, bottom_right.x), |support| {
            (support.left, support.right)
        });
        Playfield {
            home,
            support: (left, right - 1),
            screen: desktop.work_bounds(home),
        }
    }

    fn advance_game(&mut self, now: Duration) {
        if let Some(game) = &self.game {
            let scene = game.scene(now);
            if let Some(support) = self.support {
                let updated = self.desktop.support_at(scene.feet);
                if updated.is_none_or(|updated| updated.id != support.id) {
                    self.game = None;
                    return;
                }
                self.support = updated;
            }
            self.feet = scene.feet;
            if scene.finished {
                self.game = None;
            }
        }
    }

    fn advance_leaf_walk(&mut self, now: Duration) {
        if let Motion::LeafWalk(walk) = self.motion {
            let (feet, finished) = walk.step(now);
            self.feet = feet;
            self.support = self.desktop.support_at(feet);
            if finished {
                self.motion = Motion::Resting;
            }
        }
    }

    fn advance_leaf(&mut self, now: Duration) {
        if let Some(leaf) = &mut self.leaf {
            leaf.advance_fall(now);
        }
        if self.leaf.as_ref().is_some_and(|leaf| leaf.finished(now)) {
            self.leaf = None;
        }
        if self.press.is_some() || !matches!(self.motion, Motion::Resting) {
            return;
        }
        let Some(from) = self.seated_site() else {
            return;
        };
        let Some(leaf) = &mut self.leaf else { return };
        if !leaf.seeking() {
            return;
        }
        let goal = leaf.site();
        if from.position == goal.position
            && from.support.map(|support| support.id) == goal.support.map(|support| support.id)
        {
            leaf.eat(now);
            return;
        }
        match plan_leaf_route(&self.desktop, from, goal, self.size, now) {
            Some(LeafStep::Walk(to)) => {
                self.motion = Motion::LeafWalk(LeafWalk::new(self.feet, to, self.size, now))
            }
            Some(LeafStep::Jump(jump)) => self.motion = Motion::Jump(jump),
            Some(LeafStep::Drop(from)) => {
                self.feet = from;
                self.support = None;
                self.motion = Motion::Falling(Fall::new(from.y, now), None);
            }
            None => leaf.block(),
        }
    }

    fn hover(&mut self, cursor: Point, now: Duration) {
        let view = self.view(now);
        let origin = view.frame.draw_origin();
        // Адаптер получает наведение только по видимым пикселям многослойного окна.
        let on_sprite = (0..self.size.width()).contains(&(cursor.x - origin.x))
            && (0..self.size.height()).contains(&(cursor.y - origin.y));
        if !self.visible || self.press.is_some() || !on_sprite {
            self.stroke = None;
            return;
        }
        if let Motion::Stroking(stroking) = &mut self.motion {
            let stroke = self.stroke.get_or_insert_with(|| Stroke::new(cursor));
            if stroke.moved(cursor, self.size) && stroking.renew(now) {
                self.affection.after(stroking.ends_at());
            }
            return;
        }
        if view.needs_timer || view.activity_active {
            self.stroke = None;
            return;
        }
        let stroke = self.stroke.get_or_insert_with(|| Stroke::new(cursor));
        if stroke.advance(cursor, self.size) {
            let stroking = Stroking::new(now);
            self.affection.after(stroking.ends_at());
            self.motion = Motion::Stroking(stroking);
        }
    }

    fn stretch_after_restore(&mut self, now: Duration) {
        let start = match self.motion {
            Motion::Resting => now,
            Motion::Reaction(reaction)
            | Motion::Landing {
                animation: reaction,
                ..
            } if reaction.ends_at() <= now => reaction.ends_at(),
            _ => return,
        };
        self.restore_stretch = false;
        self.motion = Motion::Reaction(Animation::new(start, animation::RESTORE_STRETCH));
    }

    fn set_desktop(&mut self, mut desktop: Desktop, now: Duration) {
        desktop.set_headroom(self.size.scale(PAWS_Y));
        let last_field = self.game.as_ref().map(|_| self.playfield(self.feet));
        let last_feet = self.feet;
        let target_moved = self
            .leaf
            .as_mut()
            .is_some_and(|leaf| leaf.refresh_site(&desktop, self.size, now));
        if self.support.is_none() && self.game.is_some() {
            let (feet, floor) = desktop.ground(self.feet);
            if feet != self.feet || floor != self.feet.y || desktop.floor_y(feet) != floor {
                self.game = None;
            }
        }
        if self.visible
            && !matches!(self.press, Some(Press::Dragging(_) | Press::Pending { .. }))
            // После отрыва исходное окно уже не сдвигает траекторию.
            && !matches!(self.motion, Motion::Jump(jump) if jump.airborne(now))
            && let Some(support) = self.support.take()
        {
            if let Some(translated) = desktop.translated_support(support.id, support.offset_x()) {
                if let Motion::Jump(jump) = self.motion {
                    let plan = (!target_moved)
                        .then(|| jump.replan(&desktop, translated, self.size, now))
                        .flatten();
                    self.motion = plan.map_or(Motion::Resting, Motion::Jump);
                } else if translated.position != self.feet
                    && self.game.is_none()
                    && self.leaf.is_none()
                    && !matches!(
                        self.motion,
                        Motion::Sleeping(_) | Motion::Stroking(_) | Motion::Walk(_)
                    )
                    && !matches!(self.motion, Motion::Feeding(care) if care.pose(now).is_some())
                    && !matches!(self.motion, Motion::Reaction(reaction)
                        | Motion::Landing { animation: reaction, .. } if reaction.frame_at(now).is_some())
                {
                    let moved_left = translated.position.x < self.feet.x;
                    self.motion =
                        Motion::Riding(Animation::new(now, animation::WINDOW_RIDE), moved_left);
                }
                self.feet = translated.position;
                self.support = Some(translated);
            } else {
                self.game = None;
                self.affection.interrupt(true);
                self.motion = Motion::Falling(
                    Fall::new(self.feet.y, now),
                    Some(Animation::new(now, animation::SUPPORT_SURPRISE)),
                );
            }
        } else if self.support.is_none()
            && let Motion::Jump(jump) = self.motion
            && !jump.airborne(now)
        {
            let plan = (!target_moved
                && desktop.floor_y(self.feet) == self.feet.y
                && desktop.ground(self.feet).0 == self.feet)
                .then(|| jump.replan_from(&desktop, self.feet, None, self.size))
                .flatten();
            self.motion = plan.map_or(Motion::Resting, Motion::Jump);
        }
        self.desktop = desktop;
        if let Some(old) = last_field
            && let Some(game) = self.game.take()
        {
            let field = self.playfield(self.feet);
            self.game = game.relocated(old, field);
        }
        if let Motion::LeafWalk(walk) = self.motion
            && (target_moved
                || last_feet != self.feet
                || !walk.can_continue(
                    &self.desktop,
                    LeafSite {
                        position: self.feet,
                        support: self.support,
                    },
                ))
        {
            self.motion = Motion::Resting;
        }
        if let Some(leaf) = &mut self.leaf
            && (leaf.site().position != self.feet
                || leaf.site().support.map(|support| support.id)
                    != self.support.map(|support| support.id))
        {
            leaf.retry(now);
        }
    }

    fn apply_gravity(&mut self, now: Duration) {
        if !self.visible
            || self
                .press
                .as_ref()
                .is_some_and(|press| !matches!(press, Press::Leaf { .. }))
        {
            return;
        }

        if let Motion::Jump(mut jump) = self.motion {
            let airborne = jump.airborne(now);
            if airborne {
                self.support = None;
            }
            if let Some((contact, fall)) = jump.advance(&self.desktop, now) {
                self.feet = contact;
                self.support = self.desktop.support_at(contact);
                self.land(fall, contact.y, false);
                return;
            }
            self.feet = jump.feet(now);
            let on_display = if airborne {
                self.desktop.contains_flight_feet(self.feet)
            } else {
                self.support = self.desktop.support_at(self.feet);
                self.desktop.ground(self.feet).0 == self.feet
            };
            if on_display {
                self.motion = Motion::Jump(jump);
                return;
            }
            self.motion = Motion::Resting;
        }

        let (feet, mut landing_y) = self.desktop.ground(self.feet);
        if let Motion::Falling(fall, Some(_)) = self.motion
            && feet.y == fall.origin_y()
            && feet.y == landing_y
            && self.desktop.support_at(feet).is_some()
        {
            // Выпавшая опора не переходит к другому окну на той же высоте.
            landing_y = self.desktop.ground(Point::new(feet.x, feet.y + 1)).1;
        }
        if feet != self.feet {
            self.feet = feet;
            self.motion = Motion::Resting;
        }
        if self.feet.y == landing_y {
            if let Motion::Falling(fall, _) = self.motion {
                self.land(fall, landing_y, true);
            }
            self.support = self.desktop.support_at(self.feet);
            return;
        }

        let Motion::Falling(fall, _) = self.motion else {
            self.support = None;
            self.game = None;
            let (_, lift, _, _) = self.presentation(now);
            self.feet.y -= self.size.scale(lift);
            let (feet, _) = self.desktop.ground(self.feet);
            self.feet = feet;
            self.affection.interrupt(true);
            self.motion = Motion::Falling(Fall::new(self.feet.y, now), None);
            return;
        };
        // Ограничиваем весь пройденный отрезок первой опорой даже при редких тиках.
        self.feet.y = fall.y_at(now).min(landing_y);
        if self.feet.y == landing_y {
            self.land(fall, landing_y, true);
            self.support = self.desktop.support_at(self.feet);
        }
    }

    fn land(&mut self, fall: Fall, y: i32, walk_after: bool) {
        let (contact, speed) = fall.impact_at(y);
        let frames = if speed >= HARD_IMPACT_SPEED {
            LAND_HARD
        } else {
            LAND_SOFT
        };
        let landing = Animation::new(contact, frames);
        self.affection.after(landing.ends_at());
        self.motion = Motion::Landing {
            animation: landing,
            walk_after,
        };
    }

    fn navigation_command(&self, command: PetCommand, now: Duration) -> Option<Motion> {
        if !matches!(command, PetCommand::WindowJump)
            || !self.visible
            || self.press.is_some()
            || matches!(self.motion, Motion::Falling(..) | Motion::Jump(_))
        {
            return None;
        }
        Jump::new(&self.desktop, self.support?, self.size, now).map(Motion::Jump)
    }

    fn advance_window_activity(&mut self, now: Duration) {
        if let Motion::Landing {
            animation,
            walk_after,
        } = self.motion
            && animation.ends_at() <= now
            && !self.restore_stretch
        {
            let start = animation.ends_at();
            self.motion = Motion::Resting;
            if walk_after
                && self.leaf.is_none()
                && start >= self.walk_allowed_at
                && let Some(support) = self.support
                && let Some(walk) = Walk::new(support, self.size, start)
            {
                // Ограничиваем частоту прогулок, не планируя пробуждение в покое.
                self.walk_allowed_at = start.saturating_add(Duration::from_secs(12));
                self.motion = Motion::Walk(walk);
            }
        }
        if let Motion::Walk(walk) = self.motion {
            let phase = self
                .support
                .and_then(|support| walk.step(support, self.size, now));
            if let Some((feet, pose)) = phase {
                self.feet = feet;
                self.support = self.desktop.support_at(feet);
                if pose.is_some() {
                    return;
                }
            }
            self.motion = Motion::Resting;
        }
    }

    fn presentation(&self, now: Duration) -> (Pose, i32, bool, bool) {
        if let Some(Press::Dragging(drag)) = &self.press {
            let (pose, mirrored, animated) = drag.view(now);
            return (pose, 0, mirrored, animated);
        }
        match self.motion {
            Motion::Reaction(animation) | Motion::Landing { animation, .. } => animation
                .frame_at(now)
                .map_or((Pose::Idle, 0, false, false), |cel| {
                    (cel.pose, cel.lift, false, true)
                }),
            Motion::Riding(animation, mirrored) => animation
                .frame_at(now)
                .map_or((Pose::Idle, 0, false, false), |cel| {
                    (cel.pose, 0, mirrored, true)
                }),
            Motion::Sleeping(animation) => animation
                .frame_at(now)
                .map_or((Pose::SleepEnterCurl, 0, false, false), |cel| {
                    (cel.pose, cel.lift, false, true)
                }),
            Motion::Stroking(stroking) => stroking
                .pose(now)
                .map_or((Pose::Idle, 0, false, false), |pose| (pose, 0, false, true)),
            Motion::Feeding(care) => care
                .pose(now)
                .map_or((Pose::Idle, 0, false, false), |pose| (pose, 0, false, true)),
            Motion::Falling(_, surprise) => (
                surprise
                    .and_then(|clip| clip.frame_at(now))
                    .map_or(Pose::Descent, |cel| cel.pose),
                0,
                false,
                true,
            ),
            Motion::Walk(walk) => self
                .support
                .and_then(|support| walk.step(support, self.size, now))
                .and_then(|(_, pose)| pose)
                .map_or((Pose::Idle, 0, false, false), |pose| {
                    (pose, 0, walk.mirrored(), true)
                }),
            Motion::LeafWalk(walk) => {
                let (pose, mirrored) = walk.pose(now);
                (pose, 0, mirrored, true)
            }
            Motion::Jump(jump) => (jump.pose(now), 0, jump.mirrored(now), true),
            Motion::Resting => (Pose::Idle, 0, false, false),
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
        pet.update(Action::Tick, at(700));
        assert!(!pet.view(at(700)).needs_timer);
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
        assert_eq!(view.frame.origin, origin);
        assert!(view.needs_timer);
        let settled = pet.view(at(1250));
        assert_eq!(
            (settled.frame.origin, settled.frame.pose),
            (origin, Pose::Idle)
        );
        assert!(!settled.needs_timer);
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
            (230, Pose::Takeoff, 488),
            (310, Pose::Airborne, 475),
            (425, Pose::Descent, 489),
            (500, Pose::Landing, 500),
            (620, Pose::Recovery, 500),
            (750, Pose::Idle, 500),
        ] {
            assert_eq!(
                pet.view(at(now)).frame,
                Frame {
                    origin: Point::new(700, y),
                    pose,
                    size: Size::NORMAL,
                    mirrored: false,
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
                mirrored: false,
            }
        );
    }

    #[test]
    fn a_moving_pointer_runs_then_brakes_to_a_static_grab() {
        let mut pet = seated(Point::new(100, 500));
        pet.update(Action::Press(Point::new(130, 580)), at(0));
        pet.update(Action::Move(Point::new(166, 580)), at(40));

        let running = pet.view(at(40));
        let next_step = pet.view(at(110));
        assert_eq!(running.frame.origin, Point::new(136, 500));
        assert_eq!(next_step.frame.origin, running.frame.origin);
        assert_ne!(next_step.frame.pose, running.frame.pose);
        assert!(next_step.needs_timer);

        pet.update(Action::Tick, at(175));
        let slowing = pet.view(at(175));
        assert_eq!(slowing.frame.origin, running.frame.origin);
        assert!(slowing.needs_timer);

        pet.update(Action::Tick, at(600));
        let holding = pet.view(at(600));
        assert_eq!(holding.frame.origin, running.frame.origin);
        assert!(!holding.needs_timer);
        assert_eq!(holding.frame, pet.view(at(850)).frame);
    }

    #[test]
    fn a_vertical_drag_uses_distinct_poses_without_moving_the_grab_point() {
        let mut up = seated(Point::new(100, 500));
        let mut down = seated(Point::new(100, 500));
        for pet in [&mut up, &mut down] {
            pet.update(Action::Press(Point::new(130, 580)), at(0));
        }
        up.update(Action::Move(Point::new(132, 540)), at(40));
        down.update(Action::Move(Point::new(132, 620)), at(40));

        let up = up.view(at(40));
        let down = down.view(at(40));
        assert_eq!(up.frame.origin, Point::new(102, 460));
        assert_eq!(down.frame.origin, Point::new(102, 540));
        assert_ne!(up.frame.pose, down.frame.pose);
        assert!(up.needs_timer && down.needs_timer);
    }

    #[test]
    fn diagonal_drag_keeps_facing_and_advances_steps_between_alternating_pixel_slopes() {
        let grab = Point::new(230, 580);
        for (x_sign, y_sign) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let mut pet = seated(Point::new(200, 500));
            let mut cursor = Point::new(grab.x + x_sign * 12, grab.y + y_sign * 12);
            pet.update(Action::Press(grab), at(0));
            pet.update(Action::Move(cursor), at(24));
            let mut observed = vec![pet.view(at(24)).frame.pose];

            for step in 0..15 {
                let (dx, dy) = if step % 2 == 0 { (5, 6) } else { (6, 5) };
                cursor.x += x_sign * dx;
                cursor.y += y_sign * dy;
                let time = at(39 + step * 15);
                pet.update(Action::Move(cursor), time);
                let frame = pet.view(time).frame;
                assert_eq!(frame.origin, Point::new(cursor.x - 30, cursor.y - 80),);
                assert_eq!(frame.mirrored, x_sign < 0);
                if !observed.contains(&frame.pose) {
                    observed.push(frame.pose);
                }
            }
            assert!(observed.len() >= 3, "the gait should keep progressing");

            cursor.y += y_sign * 42;
            pet.update(Action::Move(cursor), at(280));
            let steep = pet.view(at(280)).frame;
            assert!(!steep.mirrored);
            assert!(!observed.contains(&steep.pose));
        }
    }

    #[test]
    fn waking_a_sleeping_pet_consumes_one_completed_click() {
        let origin = Point::new(100, 500);
        let mut pet = seated(origin);
        let head = Point::new(157, 571);
        pet.update(Action::Command(PetCommand::Sleep), at(0));
        pet.update(Action::Tick, at(900));
        let sleeping = pet.view(at(900));
        assert!(sleeping.activity_active);
        assert!(!sleeping.needs_timer);
        assert_eq!(sleeping.frame.origin, origin);
        assert!(sleeping.props[0].is_some_and(|prop| !prop.interactive));

        pet.update(Action::Press(head), at(915));
        pet.update(Action::Cancel, at(940));
        assert_eq!(pet.view(at(980)).frame, sleeping.frame);

        pet.update(Action::Press(head), at(1000));
        pet.update(Action::Release(head), at(1030));
        let waking = pet.view(at(1130));
        assert!(waking.needs_timer);
        assert_ne!(waking.frame.pose, sleeping.frame.pose);
        assert_eq!(waking.frame.origin, origin);
        assert!(waking.props[0].is_none());

        pet.update(Action::Tick, at(1700));
        assert!(!pet.view(at(1700)).needs_timer);
        pet.update(Action::Press(head), at(1800));
        pet.update(Action::Release(head), at(1810));
        assert!(pet.view(at(2060)).frame.origin.y < origin.y);
    }

    #[test]
    fn an_awake_pet_chooses_between_different_random_reactions() {
        let origin = Point::new(100, 744);
        let mut outcomes = Vec::new();
        for seed in 0..12 {
            let mut pet = Pet::with_seed(
                origin,
                Point::new(4, 4),
                Size::NORMAL,
                desktop(vec![]),
                seed,
            );
            let rest = pet.view(at(0)).frame;
            pet.update(Action::UserInput, at(20_000));
            for millis in [179_999, 359_999] {
                pet.update(Action::Tick, at(millis));
                let before = pet.view(at(millis));
                assert_eq!(before.frame, rest);
                assert!(before.speech.is_none());
                assert!(!before.needs_timer);
                assert_eq!(pet.wake_at(), Some(at(millis + 1)));

                pet.update(Action::Tick, at(millis + 1));
                let reaction = pet.view(at(millis + 101));
                let outcome = (reaction.frame.pose, reaction.speech);
                assert_ne!(outcome, (rest.pose, None));
                if !outcomes.contains(&outcome) {
                    outcomes.push(outcome);
                }
                pet.update(Action::Tick, at(millis + 20_000));
            }
        }
        assert!(
            outcomes.len() > 1,
            "the pet chooses among different visible reactions"
        );
    }

    #[test]
    fn random_reactions_stay_on_schedule_during_session_input() {
        let mut pet = Pet::new(
            Point::new(100, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![]),
        );
        for millis in [30_000, 60_000, 90_000, 120_000, 150_000, 179_999] {
            pet.update(Action::UserInput, at(millis));
        }

        assert_eq!(pet.wake_at(), Some(at(180_000)));
        pet.update(Action::Tick, at(180_000));
        let view = pet.view(at(180_100));
        assert!(view.frame.pose != Pose::Idle || view.speech.is_some());
        pet.update(Action::Tick, at(200_000));
        assert_eq!(pet.wake_at(), Some(at(360_000)));
    }

    #[test]
    fn changing_the_random_reaction_interval_restarts_the_countdown() {
        let mut pet = Pet::new(
            Point::new(100, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![]),
        );
        pet.update(
            Action::SetReactionInterval(ReactionInterval::from_minutes(2)),
            at(70_000),
        );
        assert_eq!(pet.wake_at(), Some(at(190_000)));
        pet.update(Action::Tick, at(189_999));
        assert_eq!(pet.view(at(189_999)).frame.pose, Pose::Idle);
        assert!(pet.view(at(189_999)).speech.is_none());
        pet.update(Action::Tick, at(190_000));
        let view = pet.view(at(190_100));
        assert!(view.frame.pose != Pose::Idle || view.speech.is_some());
        pet.update(Action::Tick, at(210_000));
        assert_eq!(pet.wake_at(), Some(at(310_000)));
    }

    #[test]
    fn the_random_reaction_countdown_restarts_when_the_menu_closes() {
        let mut pet = seated(Point::new(100, 500));
        pet.update(Action::MenuOpen(true), at(10_000));
        pet.update(
            Action::SetReactionInterval(ReactionInterval::from_minutes(1)),
            at(20_000),
        );
        assert_eq!(pet.wake_at(), None);
        pet.update(Action::MenuOpen(false), at(220_000));
        assert_eq!(pet.wake_at(), Some(at(280_000)));
    }

    #[test]
    fn putting_the_pet_to_sleep_disables_random_reactions_until_after_waking() {
        let mut pet = Pet::new(
            Point::new(100, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![]),
        );
        pet.update(Action::Command(PetCommand::Sleep), at(0));
        pet.update(Action::Tick, at(1000));
        let sleeping = pet.view(at(1000)).frame;
        assert!(pet.wake_at().is_none());
        pet.update(Action::Tick, at(540_000));
        assert_eq!(pet.view(at(540_000)).frame, sleeping);
        assert!(pet.view(at(540_000)).speech.is_none());

        let head = Point::new(157, 815);
        pet.update(Action::Press(head), at(600_000));
        pet.update(Action::Release(head), at(600_000));
        pet.update(Action::Tick, at(779_999));
        assert_eq!(pet.view(at(779_999)).frame.pose, Pose::Idle);
        assert_eq!(pet.wake_at(), Some(at(780_000)));
        pet.update(Action::Tick, at(780_000));
        let reaction = pet.view(at(780_100));
        assert!(reaction.frame.pose != Pose::Idle || reaction.speech.is_some());
    }

    #[test]
    fn the_pet_can_show_a_line_without_starting_a_frame_timer() {
        let reaction_deadline = at(180_000);
        let mut pet = (0..12)
            .find_map(|seed| {
                let mut pet = Pet::with_seed(
                    Point::new(100, 744),
                    Point::new(4, 4),
                    Size::NORMAL,
                    desktop(vec![]),
                    seed,
                );
                pet.update(Action::Tick, reaction_deadline);
                pet.view(reaction_deadline).speech.map(|_| pet)
            })
            .expect("a random reaction can show a line");
        let speaking = pet.view(reaction_deadline);
        assert!(
            speaking
                .speech
                .is_some_and(|speech| !speech.text().is_empty())
        );
        assert!(!speaking.needs_timer);
        let expires = pet.wake_at().unwrap();
        assert!(pet.view(expires - at(1)).speech.is_some());
        pet.update(Action::Tick, expires);
        assert!(pet.view(expires).speech.is_none());
    }

    #[test]
    fn break_reminders_alternate_after_hours_of_use_across_a_locked_session() {
        let mut pet = seated(Point::new(100, 500));
        // Учитываются 30 минут до блокировки и 30 минут после разблокировки.
        for minute in 0..30 {
            pet.update(Action::UserInput, at(minute * 60_000));
        }
        pet.update(Action::UsagePaused(true), at(30 * 60_000));
        pet.update(Action::Tick, at(150 * 60_000));
        assert!(pet.view(at(150 * 60_000)).speech.is_none());

        pet.update(Action::UsagePaused(false), at(150 * 60_000));
        for minute in 150..180 {
            pet.update(Action::UserInput, at(minute * 60_000));
        }
        pet.update(Action::Tick, at(180 * 60_000 - 1));
        assert!(pet.view(at(180 * 60_000 - 1)).speech.is_none());
        pet.update(Action::Tick, at(180 * 60_000));
        let first = pet.view(at(180 * 60_000));
        assert_eq!(first.speech, Some(Speech::Stretch));
        assert!(!first.needs_timer);

        for minute in 180..240 {
            pet.update(Action::UserInput, at(minute * 60_000));
        }
        pet.update(Action::Tick, at(240 * 60_000));
        assert_eq!(pet.view(at(240 * 60_000)).speech, Some(Speech::RestEyes));
    }

    #[test]
    fn a_late_tick_still_shows_the_break_earned_at_the_end_of_an_active_interval() {
        let mut pet = seated(Point::new(100, 500));
        pet.update(Action::Command(PetCommand::Sleep), at(0));
        for minute in 0..=57 {
            pet.update(Action::UserInput, at(minute * 60_000));
        }
        assert_eq!(pet.wake_at(), Some(at(3_600_000)));
        pet.update(Action::Tick, at(3_600_001));
        assert_eq!(pet.view(at(3_600_001)).speech, Some(Speech::Stretch));
    }

    #[test]
    fn occasional_input_separated_by_hours_does_not_count_as_continuous_use() {
        let mut pet = seated(Point::new(100, 500));
        for hour in 0..5 {
            pet.update(Action::UserInput, at(hour * 3_600_000));
            pet.update(Action::Tick, at(hour * 3_600_000 + 179_999));
            assert!(pet.view(at(hour * 3_600_000 + 179_999)).speech.is_none());
        }
    }

    #[test]
    fn three_body_movements_trigger_a_stroke_at_fast_and_slow_speeds() {
        for percent in [20, 100, 200] {
            for times in [[100, 101, 102, 103], [100, 1700, 5300, 8900]] {
                let size = Size::from_percent(percent);
                let origin = Point::new(100, 600 - size.scale(156));
                let mut pet = Pet::new(
                    origin,
                    Point::new(4, 4),
                    size,
                    desktop(vec![top(1, 0, 800, 600)]),
                );
                for (index, (x, time)) in [44, 60, 75, 58].into_iter().zip(times).enumerate() {
                    let cursor = Point::new(origin.x + size.scale(x), origin.y + size.scale(127));
                    pet.update(Action::Hover(cursor), at(time));
                    assert_eq!(pet.view(at(time)).needs_timer, index == 3);
                    assert_eq!(pet.view(at(time)).frame.origin, origin);
                }
                assert!(!pet.view(at(times[3] + 2500)).needs_timer);
            }
        }
    }

    #[test]
    fn repeated_hover_does_not_count_and_leaving_resets_the_stroke() {
        let mut pet = seated(Point::new(100, 500));
        for (time, x) in [(10, 145), (20, 145), (30, 145), (40, 160), (50, 173)] {
            pet.update(Action::Hover(Point::new(x, 575)), at(time));
            assert!(!pet.view(at(time)).needs_timer);
        }
        pet.update(Action::Leave, at(60));
        for (time, x) in [(70, 145), (80, 160), (90, 173)] {
            pet.update(Action::Hover(Point::new(x, 575)), at(time));
            assert!(!pet.view(at(time)).needs_timer);
        }
        pet.update(Action::Hover(Point::new(155, 575)), at(100));
        assert!(pet.view(at(100)).needs_timer);
    }

    #[test]
    fn movement_renews_a_stroke_and_leaving_lets_the_reaction_finish() {
        let mut pet = seated(Point::new(100, 500));
        for (now, x) in [(100, 145), (110, 160), (120, 173), (130, 155)] {
            pet.update(Action::Hover(Point::new(x, 575)), at(now));
        }
        let waiting = pet.view(at(180));
        assert_eq!(waiting.frame.pose, Pose::Idle);
        assert!(waiting.needs_timer);
        assert_eq!(pet.view(at(420)).frame.pose, Pose::PetStrokeNotice);

        pet.update(Action::Hover(Point::new(180, 575)), at(850));
        pet.update(Action::Leave, at(860));
        let lingering = pet.view(at(1020));
        assert_eq!(lingering.frame.pose, Pose::PetStrokeEnjoy);
        assert!(lingering.needs_timer);
        assert_eq!(pet.view(at(1300)).frame.pose, Pose::PetStrokeRelease);
        pet.update(Action::Tick, at(1500));
        assert_eq!(pet.view(at(1500)).frame.pose, Pose::Idle);
        assert!(!pet.view(at(1500)).needs_timer);
    }

    #[test]
    fn showing_the_pet_from_the_tray_stretches_once() {
        let origin = Point::new(100, 500);
        let mut pet = seated(origin);
        pet.update(Action::SetVisible(false), at(100));
        pet.update(Action::SetVisible(true), at(200));
        assert_eq!(pet.view(at(220)).frame.origin, origin);
        assert!(pet.view(at(220)).needs_timer);

        pet.update(Action::SetVisible(true), at(700));
        assert!(!pet.view(at(1400)).needs_timer);
        assert_eq!(pet.view(at(1400)).frame.origin, origin);
    }

    #[test]
    fn a_branch_stays_attached_and_loses_one_leaf_at_each_bite() {
        let mut pet = seated(Point::new(700, 500));
        pet.update(Action::Command(PetCommand::Feed), at(100));
        let before = pet.view(at(540)).props[0].expect("branch before the first bite");
        pet.update(Action::Tick, at(585));
        let first = pet.view(at(585)).props[0].expect("branch after the first bite");
        pet.update(Action::Tick, at(1250));
        let second = pet.view(at(1250)).props[0].expect("bare branch after the second bite");
        assert_ne!(before.pose, first.pose);
        assert_ne!(first.pose, second.pose);
        assert_ne!(before.pose, second.pose);
        assert_eq!(before.anchor, Point::new(789, 616));
        assert_eq!(first.anchor, before.anchor);
        assert_eq!(second.anchor, before.anchor);
        assert!(!before.interactive);
        pet.update(Action::Tick, at(1900));
        assert!(
            pet.view(at(1900))
                .props
                .into_iter()
                .all(|prop| prop.is_none())
        );
        assert!(!pet.view(at(1900)).needs_timer);
    }

    #[test]
    fn a_reachable_leaf_is_carried_to_by_the_pet_and_clears_after_the_bite() {
        let mut pet = Pet::new(
            Point::new(332, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 200, 540, 840)]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let leaf = pet.view(at(0)).props[0].expect("visible leaf on a ledge");
        assert_eq!(leaf.pose, Pose::LeafFxLeaf);
        assert!(leaf.interactive);
        assert_eq!(leaf.anchor.y, 822);
        let mut bit_at = None;
        for millis in (20..4000).step_by(20) {
            pet.update(Action::Tick, at(millis));
            let view = pet.view(at(millis));
            if view.frame.pose == Pose::LeafFoundBite {
                let bite_mouth = Point::new(view.frame.origin.x + 104, view.frame.origin.y + 138);
                assert_eq!(bite_mouth, leaf.anchor);
                assert!(view.props[0].is_none());
                bit_at = Some(millis);
            }
        }
        assert!(bit_at.is_some());
        assert_eq!(pet.view(at(4000)).frame.pose, Pose::Idle);
        assert!(!pet.view(at(4000)).needs_timer);
    }

    fn leaf_corridor(bridge: Option<Ledge>) -> Desktop {
        let windows = [top(1, 100, 240, 500), top(3, 1130, 1260, 500)];
        Desktop::new(
            Monitor::new(Point::new(-600, 0), Point::new(1900, 1050), 1000),
            Vec::new(),
            windows.into_iter().chain(bridge).collect(),
        )
    }

    fn place_corridor_leaf(pet: &mut Pet) -> Point {
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let original = pet.view(at(0)).props[0].unwrap().anchor;
        let target = Point::new(1226, 482);
        pet.update(Action::Press(original), at(5));
        pet.update(Action::Move(target), at(10));
        let held = pet.view(at(10)).props[0].expect("leaf under capture");
        assert_eq!(held.anchor, target);
        assert!(held.interactive);
        pet.update(Action::Release(target), at(20));
        assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, target);
        target
    }

    #[test]
    fn removing_and_restoring_the_bridge_restarts_the_same_leaf_route() {
        let bridge = top(2, 620, 750, 500);
        let mut pet = Pet::new(
            Point::new(132, 344),
            Point::new(4, 4),
            Size::NORMAL,
            leaf_corridor(Some(bridge)),
        );
        let target = place_corridor_leaf(&mut pet);
        pet.update(Action::SetDesktop(leaf_corridor(None)), at(30));
        for millis in [30, 80, 2000] {
            pet.update(Action::Tick, at(millis));
            let blocked = pet.view(at(millis));
            assert_eq!(blocked.frame.pose, Pose::LeafBlockedSad);
            assert_eq!(blocked.props[0].unwrap().anchor, target);
            assert!(!blocked.needs_timer);
        }

        pet.update(Action::SetDesktop(leaf_corridor(Some(bridge))), at(2050));
        assert!(pet.view(at(2050)).needs_timer);
        let mut crossed_bridge = false;
        let mut reached_target = false;
        for millis in (2070..8000).step_by(20) {
            pet.update(Action::Tick, at(millis));
            let view = pet.view(at(millis));
            let feet = Point::new(view.frame.origin.x + 68, view.frame.origin.y + 156);
            crossed_bridge |= feet.y == 500 && (620..750).contains(&feet.x);
            if view.frame.pose == Pose::LeafFoundBite {
                assert!(crossed_bridge);
                assert_eq!(feet, Point::new(1190, 500));
                assert!(view.props[0].is_none());
                reached_target = true;
            }
        }
        assert!(reached_target);
        assert!(!pet.view(at(8000)).needs_timer);
    }

    #[test]
    fn dragging_the_pet_past_a_gap_retries_the_leaf_route_after_landing() {
        let mut pet = Pet::new(
            Point::new(132, 344),
            Point::new(4, 4),
            Size::NORMAL,
            leaf_corridor(None),
        );
        let target = place_corridor_leaf(&mut pet);
        assert_eq!(pet.view(at(20)).frame.pose, Pose::LeafBlockedSad);
        let grab = Point::new(182, 414);
        let release = Point::new(1172, 334);
        pet.update(Action::Press(grab), at(100));
        pet.update(Action::Move(release), at(150));
        assert_eq!(pet.view(at(150)).props[0].unwrap().anchor, target);
        pet.update(Action::Release(release), at(180));
        let mut bit = false;
        for millis in (200..3500).step_by(20) {
            pet.update(Action::Tick, at(millis));
            let view = pet.view(at(millis));
            if view.frame.pose == Pose::LeafFoundBite {
                assert_eq!(view.frame.origin, Point::new(1122, 344));
                bit = true;
            }
        }
        assert!(bit);
        assert!(!pet.view(at(3500)).needs_timer);
    }

    #[test]
    fn capture_loss_restores_the_original_leaf_and_the_pet_resumes() {
        let mut pet = Pet::new(
            Point::new(332, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 200, 540, 840)]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let original = pet.view(at(0)).props[0].unwrap();
        let cursor = Point::new(original.anchor.x + 80, original.anchor.y + 40);
        pet.update(Action::Press(original.anchor), at(10));
        pet.update(Action::Move(cursor), at(20));
        assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, cursor);
        pet.update(Action::Cancel, at(30));
        let resumed = pet.view(at(30));
        assert_eq!(resumed.props[0], Some(original));
        assert!(resumed.needs_timer);
    }

    #[test]
    fn the_leaf_follows_its_window_and_can_relink_to_a_nearby_replacement() {
        let mut pet = Pet::new(
            Point::new(332, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 200, 540, 840)]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let initial = pet.view(at(0)).props[0].unwrap().anchor;
        pet.update(
            Action::SetDesktop(desktop(vec![top(1, 225, 565, 850)])),
            at(20),
        );
        let shifted = pet.view(at(20)).props[0].unwrap().anchor;
        assert_eq!(shifted, Point::new(initial.x + 25, initial.y + 10));
        pet.update(
            Action::SetDesktop(desktop(vec![top(2, 225, 565, 860)])),
            at(40),
        );
        assert_eq!(
            pet.view(at(40)).props[0].unwrap().anchor,
            Point::new(shifted.x, shifted.y + 10)
        );
    }

    #[test]
    fn a_held_leaf_is_not_consumed_while_the_player_still_has_capture() {
        let mut pet = Pet::new(
            Point::new(332, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let original = pet.view(at(0)).props[0].unwrap().anchor;
        let at_mouth = Point::new(436, 882);
        pet.update(Action::Press(original), at(5));
        pet.update(Action::Release(at_mouth), at(20));
        pet.update(Action::Tick, at(90));
        assert_eq!(pet.view(at(90)).frame.pose, Pose::LeafSniffLower);
        pet.update(Action::Press(at_mouth), at(500));
        pet.update(Action::Tick, at(1700));
        let held = pet.view(at(1700)).props[0].expect("capture keeps the leaf until release");
        assert_eq!(held.anchor, at_mouth);
        assert!(held.interactive);
    }

    #[test]
    fn unchanged_desktop_updates_preserve_the_leaf_walk_gait() {
        let start = || {
            let mut pet = Pet::new(
                Point::new(332, 744),
                Point::new(4, 4),
                Size::NORMAL,
                desktop(vec![]),
            );
            pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
            let original = pet.view(at(0)).props[0].unwrap().anchor;
            pet.update(Action::Press(original), at(5));
            pet.update(Action::Release(Point::new(736, 882)), at(20));
            pet
        };
        let (mut stable, mut notified) = (start(), start());
        for millis in [250, 400, 600] {
            stable.update(Action::Tick, at(millis));
            notified.update(Action::SetDesktop(desktop(vec![])), at(millis));
            assert_eq!(
                notified.view(at(millis)).frame,
                stable.view(at(millis)).frame
            );
        }
    }

    #[test]
    fn holding_the_leaf_during_a_jump_still_lets_the_pet_land() {
        let mut pet = Pet::new(
            Point::new(332, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 200, 540, 840)]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let airborne = (20..800)
            .step_by(20)
            .find(|&millis| {
                pet.update(Action::Tick, at(millis));
                pet.view(at(millis)).frame.origin.y + 156 < 880
            })
            .expect("pet jumping to the window");
        let initial = pet.view(at(airborne)).props[0].unwrap();
        pet.update(Action::Press(initial.anchor), at(airborne + 5));
        pet.update(Action::Tick, at(1800));
        let landed = pet.view(at(1800));
        assert_eq!(landed.frame.origin.y + 156, 840);
        assert_eq!(landed.props[0], Some(initial));
        assert!(!landed.needs_timer);
    }

    #[test]
    fn a_leaf_dragged_to_the_floor_makes_the_pet_step_off_and_land() {
        let mut pet = Pet::new(
            Point::new(132, 344),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 100, 240, 500)]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let initial = pet.view(at(0)).props[0].unwrap().anchor;
        let at_floor = Point::new(336, 882);
        pet.update(Action::Press(initial), at(5));
        pet.update(Action::Release(at_floor), at(20));
        assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, at_floor);
        let mut saw_drop = false;
        let mut saw_bite = false;
        for millis in (40..4800).step_by(20) {
            pet.update(Action::Tick, at(millis));
            let view = pet.view(at(millis));
            let feet = Point::new(view.frame.origin.x + 68, view.frame.origin.y + 156);
            saw_drop |= matches!(feet.x, 99 | 240) && (501..900).contains(&feet.y);
            if view.frame.pose == Pose::LeafFoundBite {
                assert_eq!(feet, Point::new(300, 900));
                saw_bite = true;
            }
        }
        assert!(saw_drop && saw_bite);
        assert!(!pet.view(at(4800)).needs_timer);
    }

    #[test]
    fn hiding_an_automatically_launched_plane_clears_its_layers_and_timer() {
        let mut pet = Pet::new(
            Point::new(700, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![]),
        );
        pet.update(Action::Command(PetCommand::PaperPlane), at(100));
        assert!(pet.view(at(500)).props[0].is_some());
        assert!(pet.view(at(500)).needs_timer);
        pet.update(Action::SetVisible(false), at(600));
        let hidden = pet.view(at(700));
        assert!(hidden.props.into_iter().all(|prop| prop.is_none()));
        assert!(!hidden.needs_timer);
        pet.update(Action::SetVisible(true), at(800));
        assert!(
            pet.view(at(1000))
                .props
                .into_iter()
                .all(|prop| prop.is_none())
        );
    }

    #[test]
    fn the_third_completed_treat_can_raise_a_click_through_heart() {
        let mut pet = seated(Point::new(700, 500));
        for start in [100, 3100] {
            pet.update(Action::Command(PetCommand::Feed), at(start));
            pet.update(Action::Tick, at(start + 1400));
            assert!(pet.view(at(start + 1400)).props[4].is_none());
            assert!(!pet.view(at(start + 2000)).needs_timer);
        }
        pet.update(Action::Command(PetCommand::Feed), at(6100));
        pet.update(Action::Tick, at(7817));
        let first = pet.view(at(7817)).props[4].expect("heart after the third treat");
        let risen = pet.view(at(8050)).props[4].expect("heart rising above the head");
        assert_eq!(first.anchor.x, 771);
        assert!(risen.anchor.y < first.anchor.y);
        assert!(!risen.interactive);
        pet.update(Action::Tick, at(8600));
        assert!(pet.view(at(8600)).props[4].is_none());
        assert!(!pet.view(at(8600)).needs_timer);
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
        pet.update(Action::Tick, at(2300));
        assert_eq!(pet.view(at(2300)).frame.origin, Point::new(-76, 744));
        assert!(!pet.view(at(2300)).needs_timer);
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
                mirrored: false,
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
    fn a_short_drop_plays_a_brief_settling_reaction_on_the_ledge() {
        let mut pet = Pet::new(
            Point::new(100, 308),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![Ledge::new(100, 300, 500)]),
        );

        pet.update(Action::Tick, at(230));
        let contact = pet.view(at(230));
        assert_eq!(contact.frame.origin, Point::new(100, 344));
        assert!(contact.needs_timer, "the pet should still be settling");

        pet.update(Action::Tick, at(450));
        let resting = pet.view(at(450));
        assert_eq!(resting.frame.origin, Point::new(100, 344));
        assert!(!resting.needs_timer);
    }

    #[test]
    fn a_tall_drop_settles_longer_even_when_a_frame_is_late() {
        let new_pet = || {
            Pet::new(
                Point::new(100, 119),
                Point::new(4, 4),
                Size::NORMAL,
                desktop(vec![Ledge::new(100, 300, 500)]),
            )
        };
        let (mut dense, mut late) = (new_pet(), new_pet());

        for milliseconds in (10..=760).step_by(10) {
            dense.update(Action::Tick, at(milliseconds));
        }
        late.update(Action::Tick, at(760));

        let dense = dense.view(at(760));
        let late_view = late.view(at(760));
        assert_eq!(late_view.frame.origin, Point::new(100, 344));
        assert_eq!(late_view.frame, dense.frame);
        assert!(late_view.needs_timer, "the heavier impact settles longer");

        late.update(Action::Tick, at(1200));
        assert!(!late.view(at(1200)).needs_timer);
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
    fn a_landing_starts_a_walk_that_stops_before_an_occluded_gap() {
        let id = WindowId::new(1);
        let origin = Point::new(100, 400);
        let mut pet = Pet::new(
            Point::new(302, 224),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![
                Ledge::for_window(100, 440, origin, 650, id),
                Ledge::for_window(447, 650, origin, 650, id),
            ]),
        );

        pet.update(Action::Tick, at(450));
        let walking = pet.view(at(450));
        assert!(walking.needs_timer);
        assert!(walking.frame.origin.x > 302);
        assert_eq!(walking.frame.origin.y + 156, 400);

        pet.update(Action::Tick, at(1800));
        let stopped = pet.view(at(1800));
        assert!(stopped.frame.origin.x > walking.frame.origin.x);
        assert!(stopped.frame.origin.x + 68 < 420);
        assert_eq!(stopped.frame.origin.y + 156, 400);
        assert!(!stopped.needs_timer);
    }

    #[test]
    fn a_walk_to_the_physical_corner_retreats_to_the_same_top() {
        let mut pet = Pet::new(
            Point::new(302, 224),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![Ledge::for_window(
                100,
                440,
                Point::new(100, 400),
                440,
                WindowId::new(1),
            )]),
        );

        pet.update(Action::Tick, at(1250));
        let at_corner = pet.view(at(1250));
        assert!(at_corner.needs_timer);
        assert!(at_corner.frame.origin.x + 68 > 395);
        assert_eq!(at_corner.frame.origin.y + 156, 400);

        pet.update(Action::Tick, at(2200));
        let retreated = pet.view(at(2200));
        assert!(retreated.frame.origin.x + 16 < at_corner.frame.origin.x);
        assert_eq!(retreated.frame.origin.y + 156, 400);
        assert!(!retreated.needs_timer);
    }

    #[test]
    fn a_window_jump_passes_over_the_gap_and_lands_on_the_closest_window() {
        let windows = || {
            vec![
                top(1, 100, 260, 400),
                top(2, 285, 410, 400),
                top(3, 410, 540, 420),
            ]
        };
        let mut pet = Pet::new(
            Point::new(162, 244),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(windows()),
        );
        pet.update(Action::Command(PetCommand::WindowJump), at(0));
        let airborne_at = (0..1200)
            .step_by(20)
            .find(|&time| {
                pet.update(Action::Tick, at(time));
                pet.view(at(time)).frame.origin.y < 240
            })
            .expect("the pet leaves the source ledge");
        let airborne = pet.view(at(airborne_at));
        assert!(airborne.needs_timer);
        assert!(airborne.frame.origin.x > 162);
        assert!(airborne.frame.origin.y < 244);

        pet.update(Action::Tick, at(1800));
        let landed = pet.view(at(1800));
        assert!((310..385).contains(&(landed.frame.origin.x + 68)));
        assert_eq!(landed.frame.origin.y + 156, 400);
    }

    #[test]
    fn a_jump_descends_to_the_first_exposed_replacement() {
        let source = top(1, 100, 260, 400);
        let mut pet = Pet::new(
            Point::new(162, 244),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![source, top(2, 285, 420, 430)]),
        );
        pet.update(Action::Command(PetCommand::WindowJump), at(0));
        let airborne = (0..1000)
            .step_by(20)
            .find(|&time| {
                pet.update(Action::Tick, at(time));
                pet.view(at(time)).frame.origin.y + 156 < 370
            })
            .expect("the takeoff has started");
        pet.update(
            Action::SetDesktop(desktop(vec![
                source,
                top(3, 275, 405, 470),
                top(4, 280, 420, 550),
            ])),
            at(airborne + 20),
        );
        pet.update(Action::Tick, at(1700));
        assert_eq!(pet.view(at(1700)).frame.origin.y + 156, 470);
    }

    #[test]
    fn a_jump_can_clear_the_source_to_reach_a_farther_point_on_the_same_target() {
        let mut pet = Pet::new(
            Point::new(32, 144),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 0, 250, 300), top(2, 250, 600, 400)]),
        );
        pet.update(Action::Command(PetCommand::WindowJump), at(0));
        pet.update(Action::Tick, at(1800));
        let landed = pet.view(at(1800)).frame.origin;
        assert_eq!(landed.y + 156, 400);
        assert!((250..600).contains(&(landed.x + 68)));
    }

    #[test]
    fn removing_the_monitor_under_a_waiting_game_clears_its_offscreen_targets() {
        let primary = Monitor::new(Point::new(0, 0), Point::new(1100, 950), 900);
        let secondary = Monitor::new(Point::new(-1000, 0), Point::new(0, 950), 900);
        let mut pet = Pet::new(
            Point::new(-630, 744),
            Point::new(4, 4),
            Size::NORMAL,
            Desktop::new(primary, vec![secondary], vec![]),
        );
        pet.update(Action::Command(PetCommand::PaperPlane), at(0));
        assert!(pet.view(at(0)).activity_active);
        pet.update(
            Action::SetDesktop(Desktop::new(primary, vec![], vec![])),
            at(100),
        );
        let view = pet.view(at(100));
        assert!(!view.activity_active);
        assert!(view.props.into_iter().all(|prop| prop.is_none()));
        assert!(view.frame.origin.x + 68 >= 0);
    }

    #[test]
    fn a_winding_up_jump_moves_with_its_source_and_takes_off_on_time() {
        let mut pet = Pet::new(
            Point::new(162, 244),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 100, 260, 400), top(2, 285, 420, 430)]),
        );
        pet.update(Action::Command(PetCommand::WindowJump), at(0));
        pet.update(
            Action::SetDesktop(desktop(vec![top(1, 130, 290, 420), top(2, 320, 460, 450)])),
            at(60),
        );
        assert_eq!(pet.view(at(60)).frame.origin, Point::new(192, 264));
        let moved_to_air = (80..1000).step_by(20).any(|time| {
            pet.update(Action::Tick, at(time));
            pet.view(at(time)).frame.origin.y < 264
        });
        assert!(moved_to_air);
        pet.update(Action::Tick, at(1800));
        let landing = pet.view(at(1800)).frame.origin;
        assert!((320..460).contains(&(landing.x + 68)));
        assert_eq!(landing.y + 156, 450);
    }

    #[test]
    fn an_early_contact_replaces_the_airborne_frame() {
        let mut pet = Pet::new(
            Point::new(162, 244),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 100, 260, 400), top(2, 285, 420, 430)]),
        );
        pet.update(Action::Command(PetCommand::WindowJump), at(0));
        let rising = (0..1000)
            .step_by(15)
            .find(|&time| {
                pet.update(Action::Tick, at(time));
                pet.view(at(time)).frame.origin.y + 156 < 345
            })
            .expect("takeoff before the replacement window opens");
        pet.update(
            Action::SetDesktop(desktop(vec![top(3, 250, 405, 287)])),
            at(rising + 10),
        );
        let caught = (rising + 20..1300).step_by(15).any(|time| {
            pet.update(Action::Tick, at(time));
            let frame = pet.view(at(time)).frame;
            frame.origin.y + 156 == 287 && frame.pose == Pose::LandSoftContact
        });
        assert!(caught, "the early contact should replace the airborne pose");
    }

    #[test]
    fn a_narrow_target_or_a_gap_between_displays_leaves_the_jump_unavailable() {
        let desktop = Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(300, 900), 850),
            vec![Monitor::new(Point::new(700, 0), Point::new(1200, 900), 850)],
            vec![
                top(1, 75, 235, 400),
                top(2, 240, 280, 400),
                top(3, 700, 830, 400),
            ],
        );
        let origin = Point::new(132, 244);
        let mut pet = Pet::new(origin, Point::new(4, 4), Size::NORMAL, desktop);
        assert!(!pet.can_navigate(PetCommand::WindowJump, at(0)));
        pet.update(Action::Command(PetCommand::WindowJump), at(0));
        pet.update(Action::Tick, at(300));
        let resting = pet.view(at(300));
        assert_eq!(resting.frame.origin, origin);
        assert!(!resting.needs_timer);
    }

    fn top(id: u64, left: i32, right: i32, y: i32) -> Ledge {
        Ledge::for_window(left, right, Point::new(left, y), right, WindowId::new(id))
    }

    #[test]
    fn a_drop_skips_edges_without_room_for_the_scaled_pet() {
        for (percent, height, landing_y) in [(50, 78, 140), (100, 156, 450), (200, 312, 450)] {
            let size = Size::from_percent(percent);
            let mut pet = Pet::new(
                Point::new(280, 20 - height),
                Point::new(4, 4),
                size,
                desktop(vec![top(1, 200, 650, 140), top(2, 200, 650, 450)]),
            );
            pet.update(Action::Tick, at(1300));
            assert_eq!(pet.view(at(1300)).frame.origin.y + height, landing_y);
        }
    }

    #[test]
    fn moving_the_perch_too_close_to_the_screen_top_makes_the_pet_drop() {
        let mut pet = Pet::new(
            Point::new(280, 244),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 200, 650, 400), top(2, 200, 650, 600)]),
        );
        pet.update(
            Action::SetDesktop(desktop(vec![top(1, 200, 650, 155), top(2, 200, 650, 600)])),
            at(100),
        );
        pet.update(Action::Tick, at(900));
        assert_eq!(pet.view(at(900)).frame.origin.y + 156, 600);
    }

    #[test]
    fn a_window_jump_requires_enough_headroom_at_the_destination() {
        for (destination_y, reachable) in [(155, false), (156, true)] {
            let pet = Pet::new(
                Point::new(105, 174),
                Point::new(4, 4),
                Size::NORMAL,
                desktop(vec![top(1, 100, 250, 330), top(2, 300, 480, destination_y)]),
            );
            assert_eq!(pet.can_navigate(PetCommand::WindowJump, at(0)), reachable);
        }
    }

    #[test]
    fn a_released_leaf_falls_through_intermediate_positions_to_the_first_ledge() {
        let mut pet = Pet::new(
            Point::new(332, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 200, 540, 650), top(2, 200, 540, 780)]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let original = pet.view(at(0)).props[0].unwrap().anchor;
        let release = Point::new(336, 300);
        pet.update(Action::Press(original), at(5));
        pet.update(Action::Release(release), at(20));
        assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, release);
        assert!(pet.view(at(20)).needs_timer);

        let mut previous = release.y;
        for millis in [120, 220, 320] {
            pet.update(Action::Tick, at(millis));
            let leaf = pet.view(at(millis)).props[0].unwrap();
            assert_eq!(leaf.anchor.x, release.x);
            assert!((previous + 1..632).contains(&leaf.anchor.y));
            previous = leaf.anchor.y;
        }

        pet.update(Action::Tick, at(1000));
        let landed = pet.view(at(1000)).props[0].unwrap();
        assert_eq!(landed.anchor, Point::new(336, 632));
        assert!(landed.interactive);
    }

    #[test]
    fn a_leaf_released_at_the_left_work_area_edge_glides_to_a_reachable_floor_column() {
        let screen = Monitor::new(Point::new(0, 0), Point::new(1000, 950), 900)
            .with_work_bounds(Point::new(64, 0), Point::new(1000, 900));
        let mut pet = Pet::new(
            Point::new(632, 744),
            Point::new(4, 4),
            Size::NORMAL,
            Desktop::new(screen, vec![], vec![]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let original = pet.view(at(0)).props[0].unwrap().anchor;
        let release = Point::new(0, 300);
        pet.update(Action::Press(original), at(5));
        pet.update(Action::Release(release), at(20));
        assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, release);
        pet.update(Action::Tick, at(600));
        let flying = pet.view(at(600)).props[0].unwrap().anchor;
        assert!((1..100).contains(&flying.x));
        assert!((301..882).contains(&flying.y));
        pet.update(Action::Tick, at(1400));
        assert_eq!(
            pet.view(at(1400)).props[0].unwrap().anchor,
            Point::new(100, 882)
        );

        assert!((1420..6900).step_by(20).any(|millis| {
            pet.update(Action::Tick, at(millis));
            pet.view(at(millis)).frame.pose == Pose::LeafFoundBite
        }));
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
    fn a_pet_rides_the_same_window_with_its_original_offset() {
        let support = WindowId::new(1);
        let mut pet = Pet::new(
            Point::new(134, 144),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![Ledge::for_window(
                100,
                400,
                Point::new(100, 300),
                400,
                support,
            )]),
        );
        pet.update(
            Action::SetDesktop(desktop(vec![Ledge::for_window(
                143,
                443,
                Point::new(143, 326),
                443,
                support,
            )])),
            at(100),
        );
        assert_eq!(pet.view(at(100)).frame.origin, Point::new(177, 170));

        pet.update(Action::Tick, at(600));
        let balanced = pet.view(at(600));
        assert_eq!(balanced.frame.origin, Point::new(177, 170));
        assert!(!balanced.needs_timer);
    }

    #[test]
    fn a_different_window_at_the_same_extent_does_not_inherit_the_attachment() {
        let window = |id| Ledge::for_window(100, 400, Point::new(100, 300), 400, id);
        let mut pet = Pet::new(
            Point::new(134, 144),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![window(WindowId::new(1))]),
        );

        pet.update(
            Action::SetDesktop(desktop(vec![
                window(WindowId::new(2)),
                Ledge::new(100, 400, 500),
            ])),
            at(100),
        );
        pet.update(Action::Tick, at(250));
        let falling = pet.view(at(250));
        assert_eq!(falling.frame.origin.x, 134);
        assert!(falling.frame.origin.y > 144);
        assert!(falling.needs_timer);

        pet.update(Action::Tick, at(1100));
        assert_eq!(pet.view(at(1100)).frame.origin, Point::new(134, 344));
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
        assert!(
            pet.view(at(5000)).needs_timer,
            "the landed pet should stretch"
        );

        pet.update(Action::Tick, at(6000));
        assert_eq!(pet.view(at(6000)).frame.origin, Point::new(100, 744));
        assert!(!pet.view(at(6000)).needs_timer);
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
        assert_eq!(pet.view(at(250)).frame.pose, Pose::Airborne);

        pet.update(Action::Press(grab), at(250));
        pet.update(Action::Release(grab), at(260));
        assert_eq!(pet.view(at(260)).frame.pose, Pose::Crouch);
        assert_eq!(pet.view(at(900)).frame.origin, origin);
    }
}
