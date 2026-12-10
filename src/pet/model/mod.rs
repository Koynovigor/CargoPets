mod movement;
mod play;
mod pointer;
mod presentation;
mod reactions;

use std::time::Duration;

use super::{
    Action, Desktop, PAWS_X, PAWS_Y, PetCommand, Point, Size,
    activity::{Affection, Feeding, Stroking},
    animation::{self, Animation},
    games::{Game, GameRandom},
    gesture::{Drag, Stroke},
    leaf::{LeafRun, LeafWalk},
    physics::{Fall, WindowSupport},
    routine::Routine,
    traversal::{Jump, Walk},
};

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
}
