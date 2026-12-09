// Сгенерировано командой tools/pet_assets.py emit-rust.
// Форматирование массивов сохраняет порядок и одну запись на элемент.

/// Кадры выбранного набора персонажа.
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
    /// Кадр `bowl_fx/ripple`.
    BowlFxRipple,
    /// Кадр `bowl_fx/still`.
    BowlFxStill,
    /// Кадр `branch_fx/bare`.
    BranchFxBare,
    /// Кадр `branch_fx/one_leaf`.
    BranchFxOneLeaf,
    /// Кадр `branch_fx/two_leaves`.
    BranchFxTwoLeaves,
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
    /// Кадр `drink/brace`.
    DrinkBrace,
    /// Кадр `drink/lift`.
    DrinkLift,
    /// Кадр `drink/lower`.
    DrinkLower,
    /// Кадр `drink/recover`.
    DrinkRecover,
    /// Кадр `drink/sip`.
    DrinkSip,
    /// Кадр `drink/sip_pause`.
    DrinkSipPause,
    /// Кадр `feed/bite_first`.
    FeedBiteFirst,
    /// Кадр `feed/bite_second`.
    FeedBiteSecond,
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
    /// Кадр `leaf_blocked/sad`.
    LeafBlockedSad,
    /// Кадр `leaf_found/bite`.
    LeafFoundBite,
    /// Кадр `leaf_found/chew`.
    LeafFoundChew,
    /// Кадр `leaf_found/notice`.
    LeafFoundNotice,
    /// Кадр `leaf_found/reach`.
    LeafFoundReach,
    /// Кадр `leaf_found/swallow`.
    LeafFoundSwallow,
    /// Кадр `leaf_fx/leaf`.
    LeafFxLeaf,
    /// Кадр `leaf_sniff/lower`.
    LeafSniffLower,
    /// Кадр `leaf_sniff/sniff_a`.
    LeafSniffSniffA,
    /// Кадр `leaf_sniff/sniff_b`.
    LeafSniffSniffB,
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
    /// Кадр `pet_stroke/enjoy`.
    PetStrokeEnjoy,
    /// Кадр `pet_stroke/lean`.
    PetStrokeLean,
    /// Кадр `pet_stroke/notice`.
    PetStrokeNotice,
    /// Кадр `pet_stroke/release`.
    PetStrokeRelease,
    /// Кадр `plane_fx/glide`.
    PlaneFxGlide,
    /// Кадр `plane_watch/finish`.
    PlaneWatchFinish,
    /// Кадр `plane_watch/notice`.
    PlaneWatchNotice,
    /// Кадр `plane_watch/ready`.
    PlaneWatchReady,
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
    /// Кадр `support_surprise/startle`.
    SupportSurpriseStartle,
    /// Кадр `support_surprise/tuck`.
    SupportSurpriseTuck,
    /// Кадр `water_drop_fx/fall`.
    WaterDropFxFall,
    /// Кадр `water_drop_fx/release`.
    WaterDropFxRelease,
    /// Кадр `water_drop_fx/splash`.
    WaterDropFxSplash,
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

/// Привязка клипа `bowl_fx` в исходном холсте тела.
pub(super) const BOWL_FX_ATTACHMENT: Point = Point::new(100, 156);

/// Привязка клипа `branch_fx` в исходном холсте тела.
pub(super) const BRANCH_FX_ATTACHMENT: Point = Point::new(89, 116);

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

/// Кадры клипа `drink` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const DRINK: &[Cel] = &[
    cel(Pose::DrinkBrace, 228, 0),
    cel(Pose::DrinkLower, 280, 0),
    cel(Pose::DrinkSip, 234, 0),
    cel(Pose::DrinkSipPause, 182, 0),
    cel(Pose::DrinkLift, 241, 0),
    cel(Pose::DrinkRecover, 208, 0),
];

/// Кадры клипа `feed` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const FEED: &[Cel] = &[
    cel(Pose::FeedNotice, 234, 0),
    cel(Pose::FeedReachFirst, 221, 0),
    cel(Pose::FeedBiteFirst, 163, 0),
    cel(Pose::FeedChewFirst, 101, 0),
    cel(Pose::FeedBiteFirst, 62, 0),
    cel(Pose::FeedChewFirst, 77, 0),
    cel(Pose::FeedReachSecond, 228, 0),
    cel(Pose::FeedBiteSecond, 163, 0),
    cel(Pose::FeedChewSecond, 104, 0),
    cel(Pose::FeedBiteSecond, 65, 0),
    cel(Pose::FeedChewSecond, 78, 0),
    cel(Pose::FeedSwallow, 221, 0),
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

/// Кадры клипа `leaf_found` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const LEAF_FOUND: &[Cel] = &[
    cel(Pose::LeafFoundNotice, 182, 0),
    cel(Pose::LeafFoundReach, 163, 0),
    cel(Pose::LeafFoundBite, 156, 0),
    cel(Pose::LeafFoundChew, 221, 0),
    cel(Pose::LeafFoundSwallow, 195, 0),
];

/// Кадры клипа `leaf_sniff` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const LEAF_SNIFF: &[Cel] = &[
    cel(Pose::LeafSniffLower, 182, 0),
    cel(Pose::LeafSniffSniffA, 137, 0),
    cel(Pose::LeafSniffSniffB, 137, 0),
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

/// Кадры клипа `pet_stroke` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const PET_STROKE: &[Cel] = &[
    cel(Pose::PetStrokeNotice, 143, 0),
    cel(Pose::PetStrokeLean, 215, 0),
    cel(Pose::PetStrokeEnjoy, 273, 0),
    cel(Pose::PetStrokeRelease, 150, 0),
];

/// Кадры клипа `plane_finish` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const PLANE_FINISH: &[Cel] = &[
    cel(Pose::PlaneWatchFinish, 208, 0),
];

/// Кадры клипа `plane_watch` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const PLANE_WATCH: &[Cel] = &[
    cel(Pose::PlaneWatchNotice, 163, 0),
    cel(Pose::PlaneWatchReady, 150, 0),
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
pub(super) const SLEEP_FX_ATTACHMENT: Point = Point::new(109, 39);

/// Кадры клипа `sleep_wake` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const SLEEP_WAKE: &[Cel] = &[
    cel(Pose::SleepWakeBlink, 169, 0),
    cel(Pose::SleepWakeRise, 221, 0),
    cel(Pose::SleepWakeStand, 189, 0),
];

/// Кадры клипа `support_surprise` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const SUPPORT_SURPRISE: &[Cel] = &[
    cel(Pose::SupportSurpriseStartle, 124, 0),
    cel(Pose::SupportSurpriseTuck, 150, 0),
];

/// Кадры клипа `water_drop_fx` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const WATER_DROP_FX: &[Cel] = &[
    cel(Pose::WaterDropFxRelease, 130, 0),
    cel(Pose::WaterDropFxFall, 143, 0),
    cel(Pose::WaterDropFxSplash, 130, 0),
];

/// Кадры клипа `window_ride` в порядке воспроизведения.
#[rustfmt::skip]
pub(super) const WINDOW_RIDE: &[Cel] = &[
    cel(Pose::WindowRideLean, 130, 0),
    cel(Pose::WindowRideBalance, 156, 0),
    cel(Pose::WindowRideRecover, 156, 0),
];

/// Именованная точка исходного изображения.
#[derive(Clone, Copy)]
pub(super) enum LandmarkName {
    /// Точка `chin`.
    Chin,
    /// Точка `contact`.
    Contact,
    /// Точка `head_top`.
    HeadTop,
    /// Точка `leaf_tip_far`.
    LeafTipFar,
    /// Точка `leaf_tip_near`.
    LeafTipNear,
    /// Точка `mouth`.
    Mouth,
    /// Точка `water_surface`.
    WaterSurface,
}

#[rustfmt::skip]
const LANDMARKS: &[(Pose, LandmarkName, Landmark)] = &[
    (Pose::BowlFxRipple, LandmarkName::WaterSurface, Landmark::new(Point::new(32, 12), Point::new(32, 28), 64)),
    (Pose::BowlFxStill, LandmarkName::WaterSurface, Landmark::new(Point::new(32, 12), Point::new(32, 28), 64)),
    (Pose::BranchFxOneLeaf, LandmarkName::LeafTipFar, Landmark::new(Point::new(35, 12), Point::new(8, 24), 64)),
    (Pose::BranchFxTwoLeaves, LandmarkName::LeafTipFar, Landmark::new(Point::new(35, 12), Point::new(8, 24), 64)),
    (Pose::BranchFxTwoLeaves, LandmarkName::LeafTipNear, Landmark::new(Point::new(15, 18), Point::new(8, 24), 64)),
    (Pose::DrinkLift, LandmarkName::Chin, Landmark::new(Point::new(98, 112), Point::new(68, 156), 144)),
    (Pose::DrinkSip, LandmarkName::Mouth, Landmark::new(Point::new(100, 140), Point::new(68, 156), 144)),
    (Pose::DrinkSipPause, LandmarkName::Mouth, Landmark::new(Point::new(100, 135), Point::new(68, 156), 144)),
    (Pose::FeedBiteFirst, LandmarkName::Mouth, Landmark::new(Point::new(96, 110), Point::new(68, 156), 144)),
    (Pose::FeedBiteSecond, LandmarkName::Mouth, Landmark::new(Point::new(116, 104), Point::new(68, 156), 144)),
    (Pose::FeedReachFirst, LandmarkName::Mouth, Landmark::new(Point::new(94, 111), Point::new(68, 156), 144)),
    (Pose::FeedReachSecond, LandmarkName::Mouth, Landmark::new(Point::new(113, 106), Point::new(68, 156), 144)),
    (Pose::HeartReactionRelax, LandmarkName::HeadTop, Landmark::new(Point::new(71, 41), Point::new(68, 156), 144)),
    (Pose::HeartReactionSmile, LandmarkName::HeadTop, Landmark::new(Point::new(71, 41), Point::new(68, 156), 144)),
    (Pose::LeafFoundBite, LandmarkName::Mouth, Landmark::new(Point::new(104, 138), Point::new(68, 156), 144)),
    (Pose::LeafFoundReach, LandmarkName::Mouth, Landmark::new(Point::new(101, 134), Point::new(68, 156), 144)),
    (Pose::LeafFxLeaf, LandmarkName::Contact, Landmark::new(Point::new(16, 16), Point::new(16, 16), 32)),
];

impl Pose {
    /// Возвращает обязательную точку в холсте после нормализации PNG.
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
