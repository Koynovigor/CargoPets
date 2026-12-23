// Сгенерировано командой tools/pet_assets.py emit-rust.
// Форматирование массивов сохраняет порядок и одну запись на элемент.

/// Ключевые позы тела и состояния реквизита.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pose {
    /// Кадр `baseline/airborne`.
    Airborne,
    /// Кадр `baseline/crouch`.
    Crouch,
    /// Кадр `baseline/descent`.
    Descent,
    /// Кадр `baseline/idle`.
    Idle,
    /// Кадр `baseline/landing`.
    Landing,
    /// Кадр `baseline/recovery`.
    Recovery,
    /// Кадр `baseline/takeoff`.
    Takeoff,
    /// Кадр `drag_brake/gather`.
    DragBrakeGather,
    /// Кадр `drag_brake/held`.
    DragBrakeHeld,
    /// Кадр `drag_brake/plant`.
    DragBrakePlant,
    /// Кадр `drag_down/lean`.
    DragDownLean,
    /// Кадр `drag_down/recover`.
    DragDownRecover,
    /// Кадр `drag_down/tuck`.
    DragDownTuck,
    /// Кадр `drag_run/far_contact`.
    DragRunFarContact,
    /// Кадр `drag_run/far_flight`.
    DragRunFarFlight,
    /// Кадр `drag_run/far_load`.
    DragRunFarLoad,
    /// Кадр `drag_run/far_pass`.
    DragRunFarPass,
    /// Кадр `drag_run/near_contact`.
    DragRunNearContact,
    /// Кадр `drag_run/near_flight`.
    DragRunNearFlight,
    /// Кадр `drag_run/near_load`.
    DragRunNearLoad,
    /// Кадр `drag_run/near_pass`.
    DragRunNearPass,
    /// Кадр `drag_turn/center`.
    DragTurnCenter,
    /// Кадр `drag_turn/ready`.
    DragTurnReady,
    /// Кадр `drag_up/extend`.
    DragUpExtend,
    /// Кадр `drag_up/gather`.
    DragUpGather,
    /// Кадр `drag_up/reach`.
    DragUpReach,
    /// Кадр `feed/bite_first`.
    FeedBiteFirst,
    /// Кадр `feed/bite_second`.
    FeedBiteSecond,
    /// Кадр `feed/chew_close`.
    FeedChewClose,
    /// Кадр `feed/chew_first`.
    FeedChewFirst,
    /// Кадр `feed/chew_second`.
    FeedChewSecond,
    /// Кадр `feed/notice`.
    FeedNotice,
    /// Кадр `feed/reach_first`.
    FeedReachFirst,
    /// Кадр `feed/reach_second`.
    FeedReachSecond,
    /// Кадр `feed/swallow`.
    FeedSwallow,
    /// Кадр `food_blocked/sad`.
    FoodBlockedSad,
    /// Кадр `food_found/bite`.
    FoodFoundBite,
    /// Кадр `food_found/chew`.
    FoodFoundChew,
    /// Кадр `food_found/notice`.
    FoodFoundNotice,
    /// Кадр `food_found/reach`.
    FoodFoundReach,
    /// Кадр `food_found/swallow`.
    FoodFoundSwallow,
    /// Кадр `food_fx/treat`.
    FoodFxTreat,
    /// Кадр `food_sniff/lower`.
    FoodSniffLower,
    /// Кадр `food_sniff/sniff_a`.
    FoodSniffSniffA,
    /// Кадр `food_sniff/sniff_b`.
    FoodSniffSniffB,
    /// Кадр `gift_open/delight`.
    GiftOpenDelight,
    /// Кадр `gift_open/pull`.
    GiftOpenPull,
    /// Кадр `gift_open/reach`.
    GiftOpenReach,
    /// Кадр `gift_open/unwrap`.
    GiftOpenUnwrap,
    /// Кадр `gift_open/watch`.
    GiftOpenWatch,
    /// Кадр `heart_fx/fade`.
    HeartFxFade,
    /// Кадр `heart_fx/grow`.
    HeartFxGrow,
    /// Кадр `heart_fx/rise`.
    HeartFxRise,
    /// Кадр `heart_reaction/relax`.
    HeartReactionRelax,
    /// Кадр `heart_reaction/smile`.
    HeartReactionSmile,
    /// Кадр `land_hard/contact`.
    LandHardContact,
    /// Кадр `land_hard/recover`.
    LandHardRecover,
    /// Кадр `land_hard/shake_a`.
    LandHardShakeA,
    /// Кадр `land_hard/shake_b`.
    LandHardShakeB,
    /// Кадр `land_hard/squash`.
    LandHardSquash,
    /// Кадр `land_soft/contact`.
    LandSoftContact,
    /// Кадр `land_soft/spring_back`.
    LandSoftSpringBack,
    /// Кадр `ledge_jump/anticipate`.
    LedgeJumpAnticipate,
    /// Кадр `ledge_jump/launch`.
    LedgeJumpLaunch,
    /// Кадр `ledge_jump/reach`.
    LedgeJumpReach,
    /// Кадр `ledge_jump/tuck`.
    LedgeJumpTuck,
    /// Кадр `ledge_stop/plant`.
    LedgeStopPlant,
    /// Кадр `ledge_stop/settle`.
    LedgeStopSettle,
    /// Кадр `ledge_walk/far_load`.
    LedgeWalkFarLoad,
    /// Кадр `ledge_walk/far_pass`.
    LedgeWalkFarPass,
    /// Кадр `ledge_walk/far_place`.
    LedgeWalkFarPlace,
    /// Кадр `ledge_walk/far_reach`.
    LedgeWalkFarReach,
    /// Кадр `ledge_walk/near_load`.
    LedgeWalkNearLoad,
    /// Кадр `ledge_walk/near_pass`.
    LedgeWalkNearPass,
    /// Кадр `ledge_walk/near_place`.
    LedgeWalkNearPlace,
    /// Кадр `ledge_walk/near_reach`.
    LedgeWalkNearReach,
    /// Кадр `look_down/back_step`.
    LookDownBackStep,
    /// Кадр `look_down/lean`.
    LookDownLean,
    /// Кадр `look_down/look`.
    LookDownLook,
    /// Кадр `look_down/safe`.
    LookDownSafe,
    /// Кадр `look_down/withdraw`.
    LookDownWithdraw,
    /// Кадр `meal_fx/bitten`.
    MealFxBitten,
    /// Кадр `meal_fx/whole`.
    MealFxWhole,
    /// Кадр `pet_stroke/enjoy`.
    PetStrokeEnjoy,
    /// Кадр `pet_stroke/lean`.
    PetStrokeLean,
    /// Кадр `pet_stroke/notice`.
    PetStrokeNotice,
    /// Кадр `pet_stroke/release`.
    PetStrokeRelease,
    /// Кадр `restore_stretch/brace`.
    RestoreStretchBrace,
    /// Кадр `restore_stretch/relax`.
    RestoreStretchRelax,
    /// Кадр `restore_stretch/stretch`.
    RestoreStretchStretch,
    /// Кадр `restore_stretch/survey_left`.
    RestoreStretchSurveyLeft,
    /// Кадр `restore_stretch/survey_right`.
    RestoreStretchSurveyRight,
    /// Кадр `sleep_enter/curl`.
    SleepEnterCurl,
    /// Кадр `sleep_enter/fold`.
    SleepEnterFold,
    /// Кадр `sleep_enter/yawn`.
    SleepEnterYawn,
    /// Кадр `sleep_fx/z`.
    SleepFxZ,
    /// Кадр `sleep_wake/blink`.
    SleepWakeBlink,
    /// Кадр `sleep_wake/rise`.
    SleepWakeRise,
    /// Кадр `sleep_wake/stand`.
    SleepWakeStand,
    /// Кадр `snow_leap/catch`.
    SnowLeapCatch,
    /// Кадр `snow_leap/coil`.
    SnowLeapCoil,
    /// Кадр `snow_leap/float`.
    SnowLeapFloat,
    /// Кадр `snow_leap/land`.
    SnowLeapLand,
    /// Кадр `snow_leap/spring`.
    SnowLeapSpring,
    /// Кадр `support_surprise/startle`.
    SupportSurpriseStartle,
    /// Кадр `support_surprise/tuck`.
    SupportSurpriseTuck,
    /// Кадр `toast/cheer`.
    ToastCheer,
    /// Кадр `toast/left`.
    ToastLeft,
    /// Кадр `toast/right`.
    ToastRight,
    /// Кадр `window_ride/balance`.
    WindowRideBalance,
    /// Кадр `window_ride/lean`.
    WindowRideLean,
    /// Кадр `window_ride/recover`.
    WindowRideRecover,
}

impl Pose {
    /// Индекс кадра в таблицах ресурсов и регистрации окна.
    pub(crate) const fn asset_index(self) -> usize {
        self as usize
    }
}

/// Кадры клипа `click_jump` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const CLICK_JUMP: &[Cel] = &[
    cel(Pose::Crouch, 104, 0),
    cel(Pose::Takeoff, 72, 12),
    cel(Pose::Airborne, 124, 25),
    cel(Pose::Descent, 72, 11),
    cel(Pose::Landing, 111, 0),
    cel(Pose::Recovery, 124, 0),
];

/// Кадры клипа `drag_brake` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const DRAG_BRAKE: &[Cel] = &[
    cel(Pose::DragBrakePlant, 98, 0),
    cel(Pose::DragBrakeGather, 111, 0),
    cel(Pose::DragBrakeHeld, 104, 0),
];

/// Кадры клипа `drag_down` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const DRAG_DOWN: &[Cel] = &[
    cel(Pose::DragDownTuck, 111, 0),
    cel(Pose::DragDownLean, 117, 0),
    cel(Pose::DragDownRecover, 111, 0),
];

/// Кадры клипа `drag_run` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const DRAG_RUN: &[Cel] = &[
    cel(Pose::DragRunNearContact, 78, 0),
    cel(Pose::DragRunNearLoad, 78, 0),
    cel(Pose::DragRunNearPass, 68, 0),
    cel(Pose::DragRunNearFlight, 68, 0),
    cel(Pose::DragRunFarContact, 78, 0),
    cel(Pose::DragRunFarLoad, 78, 0),
    cel(Pose::DragRunFarPass, 68, 0),
    cel(Pose::DragRunFarFlight, 68, 0),
];

/// Кадры клипа `drag_turn` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const DRAG_TURN: &[Cel] = &[
    cel(Pose::DragTurnCenter, 91, 0),
    cel(Pose::DragTurnReady, 85, 0),
];

/// Кадры клипа `drag_up` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const DRAG_UP: &[Cel] = &[
    cel(Pose::DragUpReach, 124, 0),
    cel(Pose::DragUpGather, 111, 0),
    cel(Pose::DragUpExtend, 124, 0),
];

/// Кадры клипа `feed` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const FEED: &[Cel] = &[
    cel(Pose::FeedNotice, 234, 0),
    cel(Pose::FeedReachFirst, 221, 0),
    cel(Pose::FeedBiteFirst, 163, 0),
    cel(Pose::FeedChewFirst, 101, 0),
    cel(Pose::FeedChewClose, 62, 0),
    cel(Pose::FeedChewFirst, 77, 0),
    cel(Pose::FeedReachSecond, 228, 0),
    cel(Pose::FeedBiteSecond, 163, 0),
    cel(Pose::FeedChewSecond, 104, 0),
    cel(Pose::FeedChewClose, 65, 0),
    cel(Pose::FeedChewSecond, 78, 0),
    cel(Pose::FeedSwallow, 221, 0),
];

/// Кадры клипа `food_found` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const FOOD_FOUND: &[Cel] = &[
    cel(Pose::FoodFoundNotice, 182, 0),
    cel(Pose::FoodFoundReach, 163, 0),
    cel(Pose::FoodFoundBite, 156, 0),
    cel(Pose::FoodFoundChew, 221, 0),
    cel(Pose::FoodFoundSwallow, 195, 0),
];

/// Кадры клипа `food_sniff` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const FOOD_SNIFF: &[Cel] = &[
    cel(Pose::FoodSniffLower, 182, 0),
    cel(Pose::FoodSniffSniffA, 137, 0),
    cel(Pose::FoodSniffSniffB, 137, 0),
];

/// Кадры клипа `gift_open` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const GIFT_OPEN: &[Cel] = &[
    cel(Pose::GiftOpenWatch, 810, 0),
    cel(Pose::GiftOpenReach, 600, 0),
    cel(Pose::GiftOpenPull, 840, 0),
    cel(Pose::GiftOpenUnwrap, 540, 0),
    cel(Pose::GiftOpenDelight, 810, 0),
];

/// Привязка клипа `heart_fx` в исходном холсте тела.
pub(super) const HEART_FX_ATTACHMENT: Point = Point::new(71, 28);

/// Кадры клипа `heart_fx` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const HEART_FX: &[Cel] = &[
    cel(Pose::HeartFxGrow, 130, 0),
    cel(Pose::HeartFxRise, 306, 0),
    cel(Pose::HeartFxFade, 247, 0),
];

/// Кадры клипа `heart_reaction` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const HEART_REACTION: &[Cel] = &[
    cel(Pose::HeartReactionSmile, 163, 0),
    cel(Pose::HeartReactionRelax, 156, 0),
];

/// Кадры клипа `land_hard` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const LAND_HARD: &[Cel] = &[
    cel(Pose::LandHardContact, 124, 0),
    cel(Pose::LandHardSquash, 143, 0),
    cel(Pose::LandHardShakeA, 98, 0),
    cel(Pose::LandHardShakeB, 98, 0),
    cel(Pose::LandHardRecover, 143, 0),
];

/// Кадры клипа `land_soft` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const LAND_SOFT: &[Cel] = &[
    cel(Pose::LandSoftContact, 98, 0),
    cel(Pose::LandSoftSpringBack, 111, 0),
];

/// Кадры клипа `ledge_jump` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const LEDGE_JUMP: &[Cel] = &[
    cel(Pose::LedgeJumpAnticipate, 130, 0),
    cel(Pose::LedgeJumpLaunch, 91, 0),
    cel(Pose::LedgeJumpTuck, 169, 0),
    cel(Pose::LedgeJumpReach, 137, 0),
];

/// Кадры клипа `ledge_stop` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const LEDGE_STOP: &[Cel] = &[
    cel(Pose::LedgeStopPlant, 137, 0),
    cel(Pose::LedgeStopSettle, 163, 0),
];

/// Кадры клипа `ledge_walk` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const LEDGE_WALK: &[Cel] = &[
    cel(Pose::LedgeWalkNearPlace, 130, 0),
    cel(Pose::LedgeWalkNearLoad, 112, 0),
    cel(Pose::LedgeWalkFarPass, 113, 0),
    cel(Pose::LedgeWalkFarReach, 113, 0),
    cel(Pose::LedgeWalkFarPlace, 130, 0),
    cel(Pose::LedgeWalkFarLoad, 112, 0),
    cel(Pose::LedgeWalkNearPass, 113, 0),
    cel(Pose::LedgeWalkNearReach, 113, 0),
];

/// Кадры клипа `look_down` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const LOOK_DOWN: &[Cel] = &[
    cel(Pose::LookDownLean, 202, 0),
    cel(Pose::LookDownLook, 299, 0),
    cel(Pose::LookDownWithdraw, 163, 0),
    cel(Pose::LookDownBackStep, 169, 0),
    cel(Pose::LookDownSafe, 156, 0),
];

/// Привязка клипа `meal_fx` в исходном холсте тела.
pub(super) const MEAL_FX_ATTACHMENT: Point = Point::new(104, 130);

/// Кадры клипа `pet_stroke` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const PET_STROKE: &[Cel] = &[
    cel(Pose::PetStrokeNotice, 143, 0),
    cel(Pose::PetStrokeLean, 215, 0),
    cel(Pose::PetStrokeEnjoy, 273, 0),
    cel(Pose::PetStrokeRelease, 150, 0),
];

/// Кадры клипа `restore_stretch` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const RESTORE_STRETCH: &[Cel] = &[
    cel(Pose::RestoreStretchBrace, 182, 0),
    cel(Pose::RestoreStretchStretch, 293, 0),
    cel(Pose::RestoreStretchSurveyLeft, 215, 0),
    cel(Pose::RestoreStretchSurveyRight, 215, 0),
    cel(Pose::RestoreStretchRelax, 182, 0),
];

/// Кадры клипа `sleep_enter` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const SLEEP_ENTER: &[Cel] = &[
    cel(Pose::SleepEnterYawn, 286, 0),
    cel(Pose::SleepEnterFold, 260, 0),
    cel(Pose::SleepEnterCurl, 325, 0),
];

/// Привязка клипа `sleep_fx` в исходном холсте тела.
pub(super) const SLEEP_FX_ATTACHMENT: Point = Point::new(112, 53);

/// Кадры клипа `sleep_wake` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const SLEEP_WAKE: &[Cel] = &[
    cel(Pose::SleepWakeBlink, 169, 0),
    cel(Pose::SleepWakeRise, 221, 0),
    cel(Pose::SleepWakeStand, 189, 0),
];

/// Кадры клипа `snow_leap` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const SNOW_LEAP: &[Cel] = &[
    cel(Pose::SnowLeapCoil, 170, 0),
    cel(Pose::SnowLeapSpring, 150, 25),
    cel(Pose::SnowLeapCatch, 220, 45),
    cel(Pose::SnowLeapFloat, 160, 19),
    cel(Pose::SnowLeapLand, 210, 0),
];

/// Кадры клипа `support_surprise` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const SUPPORT_SURPRISE: &[Cel] = &[
    cel(Pose::SupportSurpriseStartle, 124, 0),
    cel(Pose::SupportSurpriseTuck, 150, 0),
];

/// Кадры клипа `toast` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const TOAST: &[Cel] = &[
    cel(Pose::ToastLeft, 430, 0),
    cel(Pose::ToastCheer, 240, 0),
    cel(Pose::ToastRight, 430, 0),
];

/// Кадры клипа `window_ride` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const WINDOW_RIDE: &[Cel] = &[
    cel(Pose::WindowRideLean, 130, 0),
    cel(Pose::WindowRideBalance, 156, 0),
    cel(Pose::WindowRideRecover, 156, 0),
];

/// Длительность этапа `snow_entry_ms` в миллисекундах.
pub(super) const SNOW_ENTRY_MS: u64 = 1250;

/// Длительность этапа `snow_leg_ms` в миллисекундах.
pub(super) const SNOW_LEG_MS: u64 = 3200;

/// Длительность этапа `snow_catch_delay_ms` в миллисекундах.
pub(super) const SNOW_CATCH_DELAY_MS: u64 = 73;

/// Длительность этапа `snow_return_ms` в миллисекундах.
pub(super) const SNOW_RETURN_MS: u64 = 2550;

/// Длительность этапа `party_entry_ms` в миллисекундах.
pub(super) const PARTY_ENTRY_MS: u64 = 3000;

/// Длительность этапа `chime_ms` в миллисекундах.
pub(super) const CHIME_MS: u64 = 1100;

/// Длительность этапа `fireworks_ms` в миллисекундах.
pub(super) const FIREWORKS_MS: u64 = 7400;

/// Привязка опушки к контуру туловища до преобразования позы.
pub(crate) const HAT: Point = Point::new(74, 69);

/// Привязка сердца над колпаком.
pub(super) const WINTER_HEART: Point = Point::new(71, 9);

/// Привязка знака сна сбоку от колпака.
pub(super) const WINTER_SLEEP: Point = Point::new(125, 44);

/// Именованная точка логического холста.
#[derive(Clone, Copy)]
pub(super) enum LandmarkName {
    /// Точка `contact`.
    Contact,
    /// Точка `first_bite`.
    FirstBite,
    /// Точка `glass`.
    Glass,
    /// Точка `head_top`.
    HeadTop,
    /// Точка `mouth`.
    Mouth,
    /// Точка `ribbon`.
    Ribbon,
    /// Точка `second_bite`.
    SecondBite,
}

#[rustfmt::skip]
const LANDMARKS: &[(Pose, LandmarkName, Landmark)] = &[
    (Pose::FeedBiteFirst, LandmarkName::Mouth, Landmark::new(Point::new(96, 132), Point::new(68, 156), 144)),
    (Pose::FeedBiteSecond, LandmarkName::Mouth, Landmark::new(Point::new(112, 128), Point::new(68, 156), 144)),
    (Pose::FeedReachFirst, LandmarkName::Mouth, Landmark::new(Point::new(94, 132), Point::new(68, 156), 144)),
    (Pose::FeedReachSecond, LandmarkName::Mouth, Landmark::new(Point::new(110, 128), Point::new(68, 156), 144)),
    (Pose::FoodFoundBite, LandmarkName::Mouth, Landmark::new(Point::new(104, 138), Point::new(68, 156), 144)),
    (Pose::FoodFoundReach, LandmarkName::Mouth, Landmark::new(Point::new(101, 134), Point::new(68, 156), 144)),
    (Pose::FoodFxTreat, LandmarkName::Contact, Landmark::new(Point::new(16, 16), Point::new(16, 16), 32)),
    (Pose::GiftOpenPull, LandmarkName::Ribbon, Landmark::new(Point::new(110, 128), Point::new(68, 156), 144)),
    (Pose::GiftOpenReach, LandmarkName::Ribbon, Landmark::new(Point::new(138, 128), Point::new(68, 156), 144)),
    (Pose::HeartReactionRelax, LandmarkName::HeadTop, Landmark::new(Point::new(71, 41), Point::new(68, 156), 144)),
    (Pose::HeartReactionSmile, LandmarkName::HeadTop, Landmark::new(Point::new(71, 41), Point::new(68, 156), 144)),
    (Pose::MealFxBitten, LandmarkName::SecondBite, Landmark::new(Point::new(33, 23), Point::new(25, 25), 50)),
    (Pose::MealFxWhole, LandmarkName::FirstBite, Landmark::new(Point::new(17, 27), Point::new(25, 25), 50)),
    (Pose::MealFxWhole, LandmarkName::SecondBite, Landmark::new(Point::new(33, 23), Point::new(25, 25), 50)),
    (Pose::SnowLeapCatch, LandmarkName::Mouth, Landmark::new(Point::new(84, 121), Point::new(68, 156), 144)),
    (Pose::ToastCheer, LandmarkName::Glass, Landmark::new(Point::new(124, 101), Point::new(68, 156), 144)),
    (Pose::ToastLeft, LandmarkName::Glass, Landmark::new(Point::new(121, 123), Point::new(68, 156), 144)),
];

impl Pose {
    /// Возвращает обязательную точку в холсте для правого направления.
    pub(super) const fn landmark(self, name: LandmarkName) -> Landmark {
        let mut index = 0;
        while index < LANDMARKS.len() {
            let (pose, role, point) = LANDMARKS[index];
            if pose as usize == self as usize && role as usize == name as usize {
                return point;
            }
            index += 1;
        }
        panic!("Каталог не содержит обязательную точку кадра.");
    }
}
