// Сгенерировано командой tools/pet_assets.py emit-rust.
// Форматирование массивов сохраняет порядок и одну запись на элемент.

#[rustfmt::skip]
const ASSET_SOURCES: &[&[u8]] = &[
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/cat/airborne.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/cat/crouch.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/cat/descent.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/cat/idle.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/cat/landing.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/cat/recovery.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/cat/takeoff.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/bowl_fx/ripple.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/bowl_fx/still.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/branch_fx/bare.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/branch_fx/one_leaf.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/branch_fx/two_leaves.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_brake/gather.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_brake/held.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_brake/plant.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_down/lean.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_down/recover.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_down/tuck.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_run/far_contact.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_run/far_flight.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_run/far_load.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_run/far_pass.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_run/near_contact.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_run/near_flight.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_run/near_load.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_run/near_pass.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_turn/center.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_turn/ready.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_up/extend.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_up/gather.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drag_up/reach.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drink/brace.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drink/lift.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drink/lower.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drink/recover.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drink/sip.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/drink/sip_pause.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/feed/bite_first.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/feed/bite_second.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/feed/chew_first.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/feed/chew_second.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/feed/notice.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/feed/reach_first.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/feed/reach_second.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/feed/swallow.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/heart_fx/fade.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/heart_fx/grow.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/heart_fx/rise.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/heart_reaction/relax.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/heart_reaction/smile.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/land_hard/contact.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/land_hard/recover.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/land_hard/shake_a.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/land_hard/shake_b.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/land_hard/squash.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/land_soft/contact.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/land_soft/spring_back.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_blocked/sad.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_found/bite.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_found/chew.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_found/notice.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_found/reach.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_found/swallow.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/leaf_fx/leaf.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_sniff/lower.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_sniff/sniff_a.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/leaf_sniff/sniff_b.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_jump/anticipate.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_jump/launch.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_jump/reach.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_jump/tuck.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_stop/plant.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_stop/settle.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_walk/far_load.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_walk/far_pass.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_walk/far_place.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_walk/far_reach.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_walk/near_load.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_walk/near_pass.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_walk/near_place.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/ledge_walk/near_reach.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/look_down/back_step.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/look_down/lean.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/look_down/look.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/look_down/safe.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/look_down/withdraw.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/pet_stroke/enjoy.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/pet_stroke/lean.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/pet_stroke/notice.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/pet_stroke/release.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/plane_fx/glide.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/plane_watch/finish.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/plane_watch/notice.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/plane_watch/ready.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/restore_stretch/brace.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/restore_stretch/relax.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/restore_stretch/stretch.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/restore_stretch/survey_left.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/restore_stretch/survey_right.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/sleep_enter/curl.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/sleep_enter/fold.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/sleep_enter/yawn.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/sleep_fx/z.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/sleep_wake/blink.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/sleep_wake/rise.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/sleep_wake/stand.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/support_surprise/startle.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/support_surprise/tuck.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/water_drop_fx/fall.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/water_drop_fx/release.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/prop/water_drop_fx/splash.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/window_ride/balance.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/window_ride/lean.png"
    )),
    include_bytes!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/assets/characters/giraffe/body/window_ride/recover.png"
    )),
];

// Ширина, высота и координаты опоры в исходном PNG.
#[rustfmt::skip]
const ASSET_CANVASES: &[[i32; 4]] = &[
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [64, 32, 32, 28],
    [64, 32, 32, 28],
    [64, 48, 8, 24],
    [64, 48, 8, 24],
    [64, 48, 8, 24],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [32, 32, 16, 16],
    [32, 32, 16, 16],
    [32, 32, 16, 16],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [32, 32, 16, 16],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [56, 40, 28, 20],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [34, 32, 17, 16],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [32, 32, 16, 16],
    [32, 32, 16, 16],
    [32, 32, 16, 16],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
    [144, 160, 68, 156],
];

// Исходные кадры для разворота вокруг опоры перед показом.
const MIRROR_SOURCE: &[Pose] = &[
    Pose::DragBrakeGather,
    Pose::DragBrakeHeld,
    Pose::DragBrakePlant,
    Pose::DragRunFarContact,
    Pose::DragRunFarFlight,
    Pose::DragRunFarLoad,
    Pose::DragRunFarPass,
    Pose::DragRunNearContact,
    Pose::DragRunNearFlight,
    Pose::DragRunNearLoad,
    Pose::DragRunNearPass,
    Pose::LedgeStopPlant,
    Pose::LedgeStopSettle,
    Pose::LedgeWalkFarLoad,
    Pose::LedgeWalkFarPass,
    Pose::LedgeWalkFarPlace,
    Pose::LedgeWalkFarReach,
    Pose::LedgeWalkNearLoad,
    Pose::LedgeWalkNearPass,
    Pose::LedgeWalkNearPlace,
    Pose::LedgeWalkNearReach,
    Pose::LookDownBackStep,
    Pose::LookDownLean,
    Pose::LookDownLook,
    Pose::LookDownSafe,
    Pose::LookDownWithdraw,
];
