//! Год сезона и постановка праздничных сцен по монотонному времени.
use std::time::Duration;

use super::{
    Frame, PAWS_X, PAWS_Y, Point, Pose, Screen, Size, View,
    activity::{Feeding, attached},
    animation::{self, Animation, LandmarkName, Sample, loop_pose},
    random::Random,
};

/// Год, который встречают в этом сезоне, и ещё не наступившая полночь.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Season {
    /// Наступающий год в декабре или начавшийся год в январе.
    pub(crate) year: u16,
    midnight: Option<Duration>,
}

impl Season {
    /// Принимает местную дату и монотонную отметку ближайшей следующей полуночи.
    pub(crate) fn local(year: u16, month: u16, day: u16, next_day: Duration) -> Option<Self> {
        match (month, day) {
            (12, 15..=31) => Some(Self {
                year: year.checked_add(1)?,
                midnight: Some(
                    next_day.saturating_add(Duration::from_secs(u64::from(31 - day) * 86400)),
                ),
            }),
            (1, 1..=15) => Some(Self {
                year,
                midnight: None,
            }),
            _ => None,
        }
    }

    /// Возвращает оставшееся время только до наступления января.
    pub(super) fn remaining(self, now: Duration) -> Option<Duration> {
        self.midnight.filter(|&at| at > now).map(|at| at - now)
    }
}

/// Декоративная сцена поверх рабочего стола.
pub(crate) enum Scene {
    /// Ёлка, лента и раскрывающаяся коробка.
    Gift(Gift),
    /// Снег на всех экранах и одна цель на экране питомца.
    Snow(Snow),
    /// Совместная встреча с курантами на экране питомца.
    Party(Celebration),
}

/// Состояние подарка в координатах исходного холста тела до отражения.
#[derive(Clone, Copy)]
pub(crate) struct Gift {
    /// Прошедшее время в секундах для огоньков.
    pub(crate) seconds: f32,
    /// Доля роста ёлки и её ухода в конце.
    pub(crate) tree: f32,
    /// Доля движения лапы к ленте.
    pub(crate) reach: f32,
    /// Точка банта на коробке до снятия крышки.
    pub(crate) ribbon: Point,
    /// Доля открытия крышки.
    pub(crate) open: f32,
    /// Доля появления угощения и исчезновения упаковки.
    pub(crate) reveal: f32,
}

/// Состояние снегопада и отдельной снежинки, за которой бежит питомец.
pub(crate) struct Snow {
    /// Мониторы для фонового снега.
    pub(crate) screens: Vec<Screen>,
    /// Экран ловли.
    pub(crate) stage: Screen,
    /// Начальное число для неизменных траекторий частиц одной сцены.
    pub(crate) seed: u64,
    /// Время от начала снегопада в секундах.
    pub(crate) seconds: f32,
    /// Общая непрозрачность на входе и выходе.
    pub(crate) opacity: f32,
    /// Экранная точка снежинки и время в секундах относительно касания рта.
    pub(crate) flake: Option<(Point, f32)>,
}

/// Кадр встречи Нового года с отсчётом по общим часам.
#[derive(Clone, Copy)]
pub(crate) struct Celebration {
    /// Площадка для ёлки и гостей.
    pub(crate) stage: Screen,
    /// Цифры для финала.
    pub(crate) year: u16,
    /// Время от начала в секундах.
    pub(crate) seconds: f32,
    /// Номер текущего удара и прошедшая доля такта.
    pub(crate) strike: Option<(u8, f32)>,
    /// Секунды с двенадцатого удара.
    pub(crate) finale: Option<f32>,
    /// Непрозрачность сцены на входе и выходе.
    pub(crate) opacity: f32,
    /// Восемь кадров в порядке обликов с точками захвата ножек бокалов.
    pub(crate) guests: [(Frame, Point); 8],
}

/// Вид и начало временной постановки, не меняющей постоянную точку опоры.
#[derive(Clone, Copy)]
pub(super) enum Show {
    /// Подарок у питомца.
    Gift,
    /// Погоня со случайным маршрутом.
    Snow(u64),
    /// Общая сцена у ёлки.
    Party(u16),
}

const LEGS: u64 = 5;
const RETURN: u64 = animation::SNOW_ENTRY_MS + LEGS * animation::SNOW_LEG_MS;
const SNOW_END: u64 = RETURN + animation::SNOW_RETURN_MS;
const MIDNIGHT: u64 = animation::PARTY_ENTRY_MS + 4 * animation::CHIME_MS;
const PARTY_END: u64 = MIDNIGHT + animation::FIREWORKS_MS;

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn mix(a: i32, b: i32, t: f32) -> i32 {
    a + ((b - a) as f32 * t).round() as i32
}

fn between(a: Point, b: Point, t: f32) -> Point {
    Point::new(mix(a.x, b.x, t), mix(a.y, b.y, t))
}

fn frame(feet: Point, size: Size, mirrored: bool, sample: Sample) -> Frame {
    Frame {
        origin: Point::new(
            feet.x - size.scale(PAWS_X),
            feet.y - size.scale(PAWS_Y + sample.lift),
        ),
        size,
        mirrored,
        pose: sample.pose,
        blend: sample.blend,
    }
}

impl Show {
    /// Проверяет конец клипа без необходимости проигрывать пропущенные кадры.
    pub(super) fn finished(self, elapsed: Duration) -> bool {
        match self {
            Self::Gift => elapsed >= Feeding::new(opening().ends_at()).ends_at(),
            Self::Snow(_) => elapsed.as_millis() >= SNOW_END as u128,
            Self::Party(_) => elapsed.as_millis() >= PARTY_END as u128,
        }
    }

    /// Подменяет представление на время постановки, не меняя состояние физики.
    pub(super) fn present(
        self,
        view: &mut View,
        elapsed: Duration,
        feet: Point,
        desktop: &super::Desktop,
    ) {
        if self.finished(elapsed) {
            return;
        }
        let stage = desktop.screen(feet);
        let ms = elapsed.as_millis() as u64;
        view.props.fill(None);
        view.activity_active = true;
        view.needs_timer = true;
        view.scene = Some(match self {
            Self::Gift => Scene::Gift(gift(view, feet, stage, elapsed)),
            Self::Snow(seed) => {
                let (body, flake) = chase(feet, view.frame.size, stage, seed, ms);
                view.frame = body;
                Scene::Snow(Snow {
                    screens: desktop.screens().collect(),
                    stage,
                    seed,
                    seconds: ms as f32 / 1000.,
                    opacity: smooth(ms as f32 / 900.) * smooth((SNOW_END - ms) as f32 / 1300.),
                    flake,
                })
            }
            Self::Party(year) => Scene::Party(celebration(stage, year, ms)),
        });
    }
}

fn opening() -> Animation {
    Animation::new(Duration::ZERO, animation::GIFT_OPEN)
}

fn gift(view: &mut View, feet: Point, stage: Screen, elapsed: Duration) -> Gift {
    let clip = opening();
    let care = Feeding::new(clip.ends_at());
    let phase = |from, to| {
        let start = clip.starts_pose(from).unwrap_or_default();
        let end = clip.starts_pose(to).unwrap_or(clip.ends_at());
        smooth(
            elapsed.saturating_sub(start).as_secs_f32()
                / end.saturating_sub(start).as_secs_f32().max(0.001),
        )
    };
    let size = view.frame.size;
    let mirrored = stage.right - feet.x < feet.x - stage.left;
    let body = clip
        .frame_at(elapsed)
        .or_else(|| care.pose(elapsed))
        .unwrap_or_else(|| Pose::Idle.into());
    view.frame = frame(feet, size, mirrored, body);
    let pull = phase(Pose::GiftOpenPull, Pose::GiftOpenUnwrap);
    let reveal = phase(Pose::GiftOpenDelight, Pose::Idle);
    let ribbon = between(
        Pose::GiftOpenReach.landmark(LandmarkName::Ribbon).local(),
        Pose::GiftOpenPull.landmark(LandmarkName::Ribbon).local(),
        pull,
    );
    if elapsed >= clip.ends_at() {
        care.show_props(elapsed, view.frame, &mut view.props);
    } else if reveal > 0. {
        let mut point = between(ribbon, animation::MEAL_FX_ATTACHMENT, reveal);
        point.y -= (46. * 4. * reveal * (1. - reveal)).round() as i32;
        let mut prop = attached(view.frame, Pose::MealFxWhole, point);
        prop.size = Size::from_percent((size.percent() as f32 * reveal.sqrt()).round() as u32);
        view.props[0] = Some(prop);
    }
    Gift {
        seconds: elapsed.as_secs_f32(),
        tree: phase(Pose::GiftOpenWatch, Pose::GiftOpenReach)
            * smooth((care.ends_at() - elapsed).as_secs_f32() / 0.62),
        reach: phase(Pose::GiftOpenReach, Pose::GiftOpenPull),
        ribbon,
        open: phase(Pose::GiftOpenUnwrap, Pose::GiftOpenDelight),
        reveal,
    }
}

// На высокой опоре растягиваем полёт, сохраняя фазы толчка и приземления из обычного прыжка.
fn transfer(from: Point, to: Point, size: Size, mirrored: bool, time: u64, duration: u64) -> Frame {
    let jump = Animation::new(Duration::ZERO, animation::CLICK_JUMP);
    let clip = jump.ends_at().as_millis() as u64;
    let elapsed = Duration::from_millis(time.saturating_mul(clip) / duration.max(1));
    let start = jump.starts_pose(Pose::Takeoff).unwrap_or_default();
    let end = jump.starts_pose(Pose::Landing).unwrap_or(jump.ends_at());
    let t = (elapsed.saturating_sub(start).as_secs_f32()
        / end.saturating_sub(start).as_secs_f32().max(0.001))
    .min(1.);
    let vertical = if to.y >= from.y {
        t * t
    } else {
        1. - (1. - t).powi(2)
    };
    let feet = Point::new(mix(from.x, to.x, smooth(t)), mix(from.y, to.y, vertical));
    frame(
        feet,
        size,
        mirrored,
        jump.frame_at(elapsed).unwrap_or_else(|| Pose::Idle.into()),
    )
}

fn run_pose(distance: u32, size: Size) -> Sample {
    loop_pose(
        animation::DRAG_RUN,
        u128::from(distance) * 1000 / u128::from(size.scale(157) as u32),
    )
}

fn chase(
    home: Point,
    size: Size,
    stage: Screen,
    seed: u64,
    ms: u64,
) -> (Frame, Option<(Point, f32)>) {
    let margin = size.scale(78).min((stage.right - stage.left) / 2);
    let left = stage.left + margin;
    let right = stage.right - margin;
    let start = home.x.clamp(left, right);
    let floor = Point::new(start, stage.floor);
    if ms < animation::SNOW_ENTRY_MS {
        return (
            transfer(home, floor, size, false, ms, animation::SNOW_ENTRY_MS),
            None,
        );
    }
    let mut rng = Random::new(seed);
    let mut from = start;
    let leg = (ms - animation::SNOW_ENTRY_MS) / animation::SNOW_LEG_MS;
    let mut to = start;
    for i in 0..=leg.min(LEGS) {
        from = to;
        let direction = if right - from > from - left { 1 } else { -1 };
        let distance = size.scale(440 + (rng.next() % 281) as i32);
        to = if i == LEGS {
            start
        } else {
            (from + direction * distance).clamp(left, right)
        };
    }
    let mirrored = from > to;
    if ms >= RETURN {
        let time = ms - RETURN;
        let until_jump = animation::SNOW_RETURN_MS * 2 / 3;
        if time >= until_jump {
            return (
                transfer(
                    floor,
                    home,
                    size,
                    mirrored,
                    time - until_jump,
                    animation::SNOW_RETURN_MS - until_jump,
                ),
                None,
            );
        }
        let t = time as f32 / until_jump.max(1) as f32;
        let feet = Point::new(mix(from, start, smooth(t)), stage.floor);
        let body = run_pose(from.abs_diff(feet.x), size);
        return (frame(feet, size, mirrored, body), None);
    }
    let time = Duration::from_millis((ms - animation::SNOW_ENTRY_MS) % animation::SNOW_LEG_MS);
    let jump = Animation::new(Duration::ZERO, animation::SNOW_LEAP);
    let run = Duration::from_millis(animation::SNOW_LEG_MS).saturating_sub(jump.ends_at());
    let t = smooth(time.as_secs_f32() / run.as_secs_f32().max(0.001));
    let feet = Point::new(mix(from, to, t), stage.floor);
    let sample = if time < run {
        run_pose(from.abs_diff(feet.x), size)
    } else {
        jump.frame_at(time - run)
            .unwrap_or_else(|| Pose::Idle.into())
    };
    let catch = jump.starts_pose(Pose::SnowLeapCatch).unwrap_or_default()
        + Duration::from_millis(animation::SNOW_CATCH_DELAY_MS);
    let age = time.as_secs_f32() - (run + catch).as_secs_f32();
    let contact = jump
        .frame_at(catch)
        .unwrap_or_else(|| Pose::SnowLeapCatch.into());
    let mouth = Pose::SnowLeapCatch
        .landmark(LandmarkName::Mouth)
        .offset(size, mirrored);
    let mut point = Point::new(
        to + mouth.x,
        stage.floor - size.scale(contact.lift) + mouth.y,
    );
    let fall = (-age / (run + catch).as_secs_f32().max(0.001)).clamp(0., 1.);
    point.y = mix(point.y, stage.origin.y - 30, fall);
    point.x += (size.scale(50) as f32 * (fall * 8.).sin()) as i32;
    (frame(feet, size, mirrored, sample), Some((point, age)))
}

fn celebration(stage: Screen, year: u16, ms: u64) -> Celebration {
    let beat = ms.checked_sub(animation::PARTY_ENTRY_MS);
    let strike = beat.map(|elapsed| {
        let count = elapsed / animation::CHIME_MS;
        (
            8 + count.min(4) as u8,
            ((elapsed - count.min(4) * animation::CHIME_MS) as f32 / animation::CHIME_MS as f32)
                .min(1.),
        )
    });
    let finale = ms.checked_sub(MIDNIGHT).map(|t| t as f32 / 1000.);
    let center = stage.left + (stage.right - stage.left) / 2;
    let scale = ((stage.right - stage.left) as f32 / 1380.)
        .min((stage.floor - stage.origin.y) as f32 / 780.)
        .min(2.);
    let size = Size::from_percent((100. * scale).round() as u32);
    let guests = std::array::from_fn(|i| {
        let mirror = i >= 4;
        let side = if mirror { 1 } else { -1 };
        let slot = (i % 4) as i32;
        let delay = slot as u64 * 180 + u64::from(mirror) * 85;
        let enter = smooth(ms.saturating_sub(delay) as f32 / 2050.);
        let distance = (stage.right - stage.left) / 2 + size.width();
        let walked = (enter * distance as f32).round() as i32;
        let x = center + side * (size.scale(175 + slot * 136) + distance - walked);
        let cheer = finale.map_or(0., |t| smooth(t / 0.38));
        let dance = finale.map_or(0., |t| (t * 6.3 - i as f32 * 0.36).sin().max(0.) * cheer);
        let feet = Point::new(x, stage.floor - (dance * size.scale(25) as f32) as i32);
        let sample = if enter < 1. {
            run_pose(walked as u32, size)
        } else {
            loop_pose(animation::TOAST, u128::from(ms + i as u64 * 133))
        };
        let body = frame(feet, size, mirror, sample);
        let hand = between(
            Pose::ToastLeft
                .landmark(LandmarkName::Glass)
                .offset(size, mirror),
            Pose::ToastCheer
                .landmark(LandmarkName::Glass)
                .offset(size, mirror),
            cheer,
        );
        (body, Point::new(feet.x + hand.x, feet.y + hand.y))
    });
    Celebration {
        stage,
        year,
        seconds: ms as f32 / 1000.,
        strike,
        finale,
        guests,
        opacity: smooth(ms as f32 / 520.) * smooth((PARTY_END - ms) as f32 / 1100.),
    }
}
