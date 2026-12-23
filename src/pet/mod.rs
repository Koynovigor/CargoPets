mod activity;
mod animation;
mod food;
mod gesture;
mod model;
mod new_year;
mod physics;
mod random;
mod routine;
mod traversal;

use std::time::Duration;

pub(crate) use animation::{HAT, Pose};
pub(crate) use model::Pet;
pub(crate) use new_year::{Celebration, Gift, Scene, Season, Snow};
pub(crate) use physics::{Desktop, Ledge, Monitor, Screen, Side, WindowId};
pub(crate) use routine::{InactivityTimeout, ReactionInterval, ReminderSettings, Speech};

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
    /// Соседняя поза и её вес от 0 до 255 для связи ключевых положений.
    pub(crate) blend: Option<(Pose, u8)>,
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
    /// Нажатие левой кнопки на питомце или доступном для перетаскивания угощении.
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
    /// Заменяет параметры одного напоминания и при изменении начинает его отсчёт заново.
    SetReminder(Speech, ReminderSettings),
    /// Меняет время до паузы обоих напоминаний или отключает паузу при отсутствии ввода.
    SetInactivityPause(Option<InactivityTimeout>),
    /// Применяет местный сезон с учётом флажка в полных настройках.
    SetSeason(Option<Season>),
    /// Прекращает праздничную сцену и возвращает обычный кадр.
    EndScene,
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PetCommand {
    /// Предлагает питомцу угощение на два укуса.
    Feed,
    /// Укладывает питомца спать на текущей опоре.
    Sleep,
    /// Прыгает на другую доступную кромку или подпрыгивает на месте.
    WindowJump,
    /// Самостоятельно прокладывает путь к угощению на доступной опоре.
    FoodHunt,
    /// Открывает подарок и съедает угощение.
    Gift,
    /// Сразу запускает снегопад на всех экранах и погоню за снежинками.
    Snowfall,
    /// Собирает всех питомцев у ёлки.
    Celebrate,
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
    /// Текущая праздничная сцена и её состояние в момент показа.
    pub(crate) scene: Option<Scene>,
    /// Оставшееся время для отдельной декабрьской реплики без системного уведомления.
    pub(crate) countdown: Option<Duration>,
    /// Оформление питомца в разрешённый период.
    pub(crate) festive: bool,
    /// Кадр, который должен быть видим пользователю.
    pub(crate) frame: Frame,
    /// Потребность в таймере для падения или видимой покадровой реакции.
    pub(crate) needs_timer: bool,
    /// Видимость питомца на рабочем столе.
    pub(crate) visible: bool,
    /// Наличие активности, во время которой поглаживание не распознаётся.
    pub(in crate::pet) activity_active: bool,
    /// Видимый реквизит и временные эффекты.
    pub(crate) props: Props,
    /// Видимое напоминание и срок окончания его показа от общей точки отсчёта.
    pub(crate) speech: Option<(Speech, Duration)>,
}

#[cfg(test)]
mod tests;
