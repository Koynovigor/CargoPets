use super::*;
use crate::pet::{Scene, Season};

fn winter(seed: u64) -> Pet {
    let mut pet = Pet::with_seed(
        Point::new(-300, 144),
        Point::new(4, 4),
        Size::NORMAL,
        Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(1920, 1080), 1032),
            vec![Monitor::new(
                Point::new(-1280, -100),
                Point::new(0, 800),
                750,
            )],
            vec![top(7, -500, -100, 300)],
        ),
        seed,
    );
    pet.update(
        Action::SetSeason(Season::local(2026, 12, 23, at(3_600_000))),
        at(0),
    );
    pet
}

#[test]
fn season_uses_both_inclusive_local_boundaries_and_the_same_year_across_midnight() {
    for (year, month, day, expected) in [
        (2026, 12, 14, None),
        (2026, 12, 15, Some(2027)),
        (2026, 12, 31, Some(2027)),
        (2027, 1, 1, Some(2027)),
        (2027, 1, 15, Some(2027)),
        (2027, 1, 16, None),
        (2028, 2, 29, None),
        (2031, 12, 25, Some(2032)),
    ] {
        assert_eq!(
            Season::local(year, month, day, at(1)).map(|s| s.year),
            expected
        );
    }
}

#[test]
fn snow_waits_ten_minutes_after_input_then_crosses_all_screens_only_once() {
    let mut pet = winter(17);
    pet.update(Action::SetInactivityPause(None), at(0));
    pet.update(
        Action::SetReactionInterval(ReactionInterval::from_minutes(60)),
        at(0),
    );
    pet.update(Action::UserInput, at(599_999));
    assert_eq!(pet.wake_at(), Some(at(1_199_999)));
    pet.update(Action::Tick, at(1_199_998));
    assert!(pet.view(at(1_199_998)).scene.is_none());
    pet.update(Action::Tick, at(1_199_999));
    let view = pet.view(at(1_201_999));
    assert!(view.needs_timer);
    let Some(Scene::Snow(snow)) = view.scene else {
        panic!("snow missing")
    };
    assert_eq!(snow.screens.len(), 2);
    assert_eq!(snow.stage.origin, Point::new(-1280, -100));
    assert!(snow.screens.iter().any(|m| m.end == Point::new(1920, 1080)));
    assert_eq!(view.frame.origin.y + 156, 750);
    assert!(view.frame.origin.x < -300);
    pet.update(Action::Tick, at(1_220_000));
    let view = pet.view(at(1_220_000));
    assert_eq!(view.frame.origin, Point::new(-300, 144));
    assert!(!view.needs_timer && view.scene.is_none());
    pet.update(Action::Tick, at(2_000_000));
    assert!(pet.view(at(2_000_000)).scene.is_none());
    pet.update(Action::UserInput, at(2_000_001));
    pet.update(Action::Tick, at(2_600_001));
    assert!(matches!(
        pet.view(at(2_600_001)).scene,
        Some(Scene::Snow(_))
    ));
}

#[test]
fn manual_snow_starts_on_selection_and_restarts_the_idle_interval() {
    let mut pet = winter(17);
    pet.update(
        Action::SetReactionInterval(ReactionInterval::from_minutes(60)),
        at(0),
    );
    let home = pet.view(at(0)).frame.origin;
    pet.update(Action::MenuOpen(true), at(579_000));
    pet.update(Action::MenuOpen(false), at(580_000));
    pet.update(Action::Command(PetCommand::Snowfall), at(580_000));
    let first = pet.view(at(580_000));
    assert!(first.needs_timer && first.activity_active);
    let Some(Scene::Snow(snow)) = first.scene else {
        panic!("expected the chase on selection")
    };
    assert_eq!(snow.screens.len(), 2);
    assert_eq!(snow.stage.origin, Point::new(-1280, -100));
    assert_eq!(snow.seconds, 0.);
    pet.update(Action::Tick, at(583_933));
    let catch = pet.view(at(583_933));
    assert_eq!(catch.frame.pose, Pose::SnowLeapCatch);
    assert!(matches!(catch.scene, Some(Scene::Snow(_))));
    pet.update(Action::Tick, at(600_000));
    let returned = pet.view(at(600_000));
    assert!(returned.scene.is_none() && !returned.needs_timer);
    assert_eq!(returned.frame.origin, home);
    assert_eq!(pet.wake_at(), Some(at(1_180_000)));
    pet.update(Action::Tick, at(1_179_999));
    assert!(pet.view(at(1_179_999)).scene.is_none());
    pet.update(Action::Tick, at(1_180_000));
    assert!(matches!(
        pet.view(at(1_180_000)).scene,
        Some(Scene::Snow(_))
    ));
}

#[test]
fn manual_snow_is_repeatable_but_requires_a_visible_pet_and_active_season() {
    let mut pet = winter(4);
    for ms in [0, 21_000] {
        pet.update(Action::Command(PetCommand::Snowfall), at(ms));
        assert!(matches!(pet.view(at(ms)).scene, Some(Scene::Snow(_))));
        pet.update(Action::Tick, at(ms + 20_000));
        assert!(!pet.view(at(ms + 20_000)).needs_timer);
    }
    for action in [
        Action::SetSeason(None),
        Action::UsagePaused(true),
        Action::SetVisible(false),
    ] {
        let mut pet = winter(4);
        pet.update(action, at(0));
        pet.update(Action::Command(PetCommand::Snowfall), at(1));
        let view = pet.view(at(1));
        assert!(view.scene.is_none() && !view.needs_timer);
    }
}

#[test]
fn snowfall_waits_for_a_reaction_at_the_deadline_without_repeated_wakes() {
    for resumed in [false, true] {
        let mut pet = winter(17);
        pet.update(
            Action::SetSeason(Season::local(2027, 1, 2, at(86_400_000))),
            at(0),
        );
        pet.update(Action::Tick, at(599_950));
        assert!(pet.view(at(599_950)).needs_timer);
        pet.update(Action::Tick, at(600_000));
        let view = pet.view(at(600_000));
        assert!(view.scene.is_none() && view.needs_timer);
        assert!(pet.wake_at().is_none_or(|d| d > at(600_000)));
        if resumed {
            pet.update(Action::UserInput, at(600_010));
        }
        pet.update(Action::Tick, at(603_000));
        let view = pet.view(at(603_000));
        assert_eq!(matches!(view.scene, Some(Scene::Snow(_))), !resumed);
        if resumed {
            assert!(!view.needs_timer);
        }
    }
}

#[test]
fn a_snowflake_reaches_the_mouth_on_each_leap_in_both_directions() {
    for percent in [20, 100, 200] {
        let mut pet = winter(3);
        pet.update(Action::Resize(Size::from_percent(percent)), at(0));
        pet.update(Action::Tick, at(600_000));
        let mut directions = [false; 2];
        for leap in 0..5 {
            let t = at(600_000 + 1250 + leap * 3200 + 2683);
            pet.update(Action::Tick, t);
            let view = pet.view(t);
            let Some(Scene::Snow(snow)) = view.scene else {
                panic!("snow missing")
            };
            let (position, age) = snow.flake.unwrap();
            let frame = view.frame;
            assert_eq!(frame.pose, Pose::SnowLeapCatch);
            assert!(age.abs() < 0.001);
            directions[usize::from(frame.mirrored)] = true;
            let x = if frame.mirrored { 59 } else { 84 };
            let mouth = Point::new(
                frame.draw_origin().x + frame.size.scale(x),
                frame.draw_origin().y + frame.size.scale(121),
            );
            assert!(mouth.x.abs_diff(position.x) <= 1 && mouth.y.abs_diff(position.y) <= 1);
            assert!((-1280..0).contains(&position.x));
        }
        assert_eq!(directions, [true, true]);
    }
}

#[test]
fn gift_opens_before_the_meal_and_skipping_frames_does_not_restore_food() {
    let mut pet = winter(1);
    pet.update(Action::Command(PetCommand::Gift), at(0));
    let view = pet.view(at(1450));
    let Some(Scene::Gift(gift)) = view.scene else {
        panic!("missing tree")
    };
    assert_eq!(gift.tree, 1.);
    assert_eq!(gift.open, 0.);
    assert!(view.props.iter().all(Option::is_none));
    assert!(view.frame.mirrored);
    for (ms, pose) in [
        (3300, Some(Pose::MealFxWhole)),
        (4054, Some(Pose::MealFxWhole)),
        (4055, Some(Pose::MealFxBitten)),
        (4686, None),
    ] {
        pet.update(Action::Tick, at(ms));
        let view = pet.view(at(ms));
        let Some(Scene::Gift(gift)) = view.scene else {
            panic!("missing gift")
        };
        assert_eq!(gift.open, 1.);
        assert_eq!(view.props[0].map(|p| p.pose), pose);
        assert!(view.props[0].is_none_or(|p| !p.interactive && p.mirrored));
    }
    pet.update(Action::Tick, at(5400));
    let view = pet.view(at(5400));
    assert!(!view.needs_timer && view.scene.is_none());
    assert_eq!(view.frame.pose, Pose::Idle);
}

#[test]
fn guests_arrive_on_the_taskbar_and_the_twelfth_chime_starts_the_finale() {
    let mut pet = winter(99);
    pet.update(Action::Command(PetCommand::Celebrate), at(0));
    for (ms, count) in [
        (2999, None),
        (3000, Some(8)),
        (4100, Some(9)),
        (5200, Some(10)),
        (6300, Some(11)),
        (7399, Some(11)),
        (7400, Some(12)),
    ] {
        pet.update(Action::Tick, at(ms));
        let Some(Scene::Party(party)) = pet.view(at(ms)).scene else {
            panic!("missing party")
        };
        assert_eq!(party.year, 2027);
        assert_eq!(party.strike.map(|s| s.0), count);
        assert_eq!(party.finale.is_some(), ms == 7400);
        assert_eq!(party.guests.len(), 8);
        let mut positions = Vec::new();
        for (frame, glass) in party.guests {
            let x = frame.origin.x + frame.size.scale(68);
            assert!((-1280..0).contains(&x));
            assert_eq!(frame.origin.y + frame.size.scale(156), 750);
            assert!(glass.y < 750 && (glass.x + 640).abs() < (x + 640).abs());
            assert!(!positions.contains(&x));
            positions.push(x);
        }
    }
    pet.update(Action::Tick, at(14800));
    assert!(!pet.view(at(14800)).needs_timer);
    assert!(pet.view(at(14800)).scene.is_none());
}

#[test]
fn escape_opt_out_and_session_pause_clear_effects_and_do_not_replay_them() {
    for action in [
        Action::EndScene,
        Action::UsagePaused(true),
        Action::SetVisible(false),
        Action::SetSeason(None),
    ] {
        let mut pet = winter(2);
        pet.update(Action::Command(PetCommand::Celebrate), at(0));
        assert!(pet.view(at(0)).scene.is_some());
        pet.update(action, at(500));
        let view = pet.view(at(500));
        assert!(view.scene.is_none() && !view.needs_timer);
        pet.update(Action::UsagePaused(false), at(500));
        pet.update(Action::SetVisible(true), at(500));
        assert!(pet.view(at(501)).scene.is_none());
    }
    let mut pet = winter(2);
    pet.update(Action::SetSeason(None), at(500));
    assert!(!pet.view(at(500)).festive);
    for command in [PetCommand::Gift, PetCommand::Celebrate] {
        pet.update(Action::Command(command), at(1000));
        assert!(pet.view(at(1000)).scene.is_none());
    }
    pet.update(Action::Tick, at(601_000));
    assert!(pet.view(at(601_000)).scene.is_none());
}

#[test]
fn grabbing_a_running_pet_starts_at_the_visible_taskbar_position() {
    let mut pet = winter(17);
    pet.update(Action::Tick, at(600_000));
    let at_floor = at(602_100);
    pet.update(Action::Tick, at_floor);
    let running = pet.view(at_floor).frame;
    assert_eq!(running.origin.y + 156, 750);
    let cursor = Point::new(running.origin.x + 68, running.origin.y + 116);
    pet.update(Action::Press(cursor), at_floor);
    let held = pet.view(at_floor);
    assert!(held.scene.is_none());
    assert_eq!(held.frame.origin, running.origin);
    pet.update(
        Action::Move(Point::new(cursor.x + 37, cursor.y - 19)),
        at(602_120),
    );
    let dragged = pet.view(at(602_120)).frame.origin;
    assert_eq!(
        dragged,
        Point::new(running.origin.x + 37, running.origin.y - 19)
    );
}

#[test]
fn lock_and_sleep_do_not_trigger_a_late_snowfall() {
    let mut pet = winter(42);
    pet.update(Action::UsagePaused(true), at(599_999));
    assert_eq!(pet.wake_at(), None);
    pet.update(Action::Tick, at(900_000));
    assert!(pet.view(at(900_000)).scene.is_none());
    pet.update(Action::UsagePaused(false), at(1_000_000));
    pet.update(Action::Tick, at(1_599_999));
    assert!(pet.view(at(1_599_999)).scene.is_none());
    pet.update(Action::Command(PetCommand::Sleep), at(1_600_000));
    pet.update(Action::Tick, at(2_201_000));
    let sleeping = pet.view(at(2_201_000));
    assert!(sleeping.festive && sleeping.scene.is_none() && !sleeping.needs_timer);
    assert_eq!(pet.wake_at(), None);
}

#[test]
fn the_sleep_sign_and_rising_heart_leave_clearance_for_the_cap() {
    let mut pet = winter(24);
    for t in [100, 3100, 6100] {
        pet.update(Action::Command(PetCommand::Feed), at(t));
        pet.update(Action::Tick, at(t + 1717));
    }
    let view = pet.view(at(7817));
    let heart = view.props[4].unwrap();
    assert!(heart.anchor.y + 16 < view.frame.origin.y + 28);
    pet.update(Action::Command(PetCommand::Sleep), at(9000));
    let sleeping = pet.view(at(11000));
    let sign = sleeping.props[0].unwrap();
    assert_eq!(sign.pose, Pose::SleepFxZ);
    assert!(sign.anchor.x - 17 > sleeping.frame.origin.x + 105);
}

#[test]
fn a_break_due_during_the_party_appears_after_the_last_frame() {
    let mut pet = winter(11);
    pet.update(
        Action::SetReminder(Speech::RestEyes, ReminderSettings::new(true, 1)),
        at(0),
    );
    pet.update(Action::UserInput, at(0));
    pet.update(Action::Command(PetCommand::Celebrate), at(56_000));
    pet.update(Action::Tick, at(60_000));
    assert!(pet.view(at(60_000)).speech.is_none());
    pet.update(Action::Tick, at(70_800));
    let view = pet.view(at(70_800));
    assert!(view.scene.is_none() && view.countdown.is_none());
    assert_eq!(view.speech.map(|s| s.0), Some(Speech::RestEyes));
}

#[test]
fn a_december_party_can_cross_new_year_but_never_the_end_of_the_season() {
    let mut pet = winter(21);
    pet.update(
        Action::SetSeason(Season::local(2034, 12, 31, at(7_400))),
        at(0),
    );
    pet.update(Action::Command(PetCommand::Celebrate), at(0));
    pet.update(
        Action::SetSeason(Season::local(2035, 1, 1, at(86_407_400))),
        at(7_400),
    );
    let Some(Scene::Party(p)) = pet.view(at(7_400)).scene else {
        panic!("midnight interrupted the party")
    };
    assert_eq!(p.year, 2035);
    assert_eq!(p.strike, Some((12, 0.)));
    pet.update(Action::SetSeason(None), at(9_900));
    let view = pet.view(at(9_900));
    assert!(view.scene.is_none() && !view.festive && !view.needs_timer);
}

#[test]
fn random_december_countdown_is_a_timed_bubble_only_and_stops_at_midnight() {
    let mut seen = 0;
    for seed in 0..30 {
        let mut pet = winter(seed);
        pet.update(
            Action::SetSeason(Season::local(2026, 12, 31, at(185_000))),
            at(0),
        );
        pet.update(Action::Tick, at(180_000));
        let view = pet.view(at(180_000));
        if let Some(remaining) = view.countdown {
            assert_eq!(remaining, at(5000));
            assert!(view.speech.is_none() && !view.needs_timer);
            assert_eq!(pet.wake_at(), Some(at(185_000)));
            seen += 1;
        }
        pet.update(
            Action::SetSeason(Season::local(2027, 1, 1, at(86_585_000))),
            at(185_000),
        );
        assert!(pet.view(at(185_000)).countdown.is_none());
        assert!(pet.view(at(185_000)).festive);
        pet.update(Action::Tick, at(360_000));
        assert!(pet.view(at(360_000)).countdown.is_none());
    }
    assert!(seen > 0 && seen < 30);
}
