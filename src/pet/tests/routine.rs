use super::*;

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
            let outcome = reaction.frame.pose;
            assert_ne!(outcome, rest.pose);
            assert!(reaction.speech.is_none());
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
fn an_eye_reminder_expires_without_a_frame_timer() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    for minute in 0..20 {
        pet.update(Action::UserInput, at(minute * 60_000));
    }
    let deadline = at(1_200_000);
    assert_eq!(pet.wake_at(), Some(deadline));
    pet.update(Action::Tick, deadline);
    let speaking = pet.view(deadline);
    let expires = at(1_212_000);
    assert_eq!(speaking.speech, Some((Speech::RestEyes, expires)));
    assert!(
        speaking
            .speech
            .is_some_and(|(speech, _)| !speech.text().is_empty())
    );
    assert!(!speaking.needs_timer);
    assert_eq!(pet.wake_at(), Some(expires));
    assert!(pet.view(expires - at(1)).speech.is_some());
    pet.update(Action::Tick, expires);
    assert!(pet.view(expires).speech.is_none());
}

#[test]
fn stretch_reminder_accumulates_only_session_use_across_a_lock() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(
        Action::SetReminder(Speech::RestEyes, ReminderSettings::new(false, 20)),
        at(0),
    );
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
    assert_eq!(first.speech.map(|(kind, _)| kind), Some(Speech::Stretch));
    assert!(!first.needs_timer);
}

#[test]
fn changing_and_disabling_one_reminder_preserves_the_other_countdown() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    pet.update(
        Action::SetReminder(Speech::Stretch, ReminderSettings::new(true, 2)),
        at(0),
    );
    pet.update(
        Action::SetReminder(Speech::RestEyes, ReminderSettings::new(true, 3)),
        at(0),
    );
    pet.update(
        Action::SetReminder(Speech::Stretch, ReminderSettings::new(false, 2)),
        at(60_000),
    );
    assert_eq!(pet.wake_at(), Some(at(180_000)));
    pet.update(Action::Tick, at(120_000));
    assert!(pet.view(at(120_000)).speech.is_none());
    pet.update(Action::Tick, at(180_000));
    assert_eq!(
        pet.view(at(180_000)).speech.map(|(kind, _)| kind),
        Some(Speech::RestEyes)
    );

    pet.update(
        Action::SetReminder(Speech::Stretch, ReminderSettings::new(true, 1)),
        at(180_000),
    );
    pet.update(Action::UserInput, at(181_000));
    pet.update(Action::Tick, at(239_999));
    assert!(pet.view(at(239_999)).speech.is_none());
    pet.update(Action::Tick, at(240_000));
    assert_eq!(
        pet.view(at(240_000)).speech.map(|(kind, _)| kind),
        Some(Speech::Stretch)
    );
}

#[test]
fn simultaneous_reminders_each_get_their_full_display_time() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    for reminder in [Speech::Stretch, Speech::RestEyes] {
        pet.update(
            Action::SetReminder(reminder, ReminderSettings::new(true, 1)),
            at(0),
        );
    }
    pet.update(Action::Tick, at(60_000));
    let first = Some((Speech::Stretch, at(72_000)));
    assert_eq!(pet.view(at(60_000)).speech, first);
    pet.update(Action::Tick, at(71_999));
    assert_eq!(pet.view(at(71_999)).speech, first);
    assert_eq!(pet.wake_at(), Some(at(72_000)));
    pet.update(Action::Tick, at(72_000));
    assert_eq!(
        pet.view(at(72_000)).speech,
        Some((Speech::RestEyes, at(84_000)))
    );
    assert_eq!(pet.wake_at(), Some(at(84_000)));
}

#[test]
fn a_late_tick_still_shows_the_break_earned_at_the_end_of_an_active_interval() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(
        Action::SetReminder(Speech::RestEyes, ReminderSettings::new(false, 20)),
        at(0),
    );
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    for minute in 0..=45 {
        pet.update(Action::UserInput, at(minute * 60_000));
    }
    assert_eq!(pet.wake_at(), Some(at(3_600_000)));
    pet.update(Action::Tick, at(3_600_001));
    assert_eq!(
        pet.view(at(3_600_001)).speech.map(|(kind, _)| kind),
        Some(Speech::Stretch)
    );
}

#[test]
fn both_reminder_clocks_pause_after_fifteen_minutes_by_default() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    for (kind, minutes) in [(Speech::Stretch, 16), (Speech::RestEyes, 17)] {
        pet.update(
            Action::SetReminder(kind, ReminderSettings::new(true, minutes)),
            at(0),
        );
    }

    pet.update(Action::Tick, at(1_800_000));
    assert!(pet.view(at(1_800_000)).speech.is_none());
    assert_eq!(pet.wake_at(), None);

    pet.update(Action::UserInput, at(1_800_000));
    assert_eq!(pet.wake_at(), Some(at(1_860_000)));
    pet.update(Action::Tick, at(1_860_000));
    assert_eq!(
        pet.view(at(1_860_000)).speech.map(|(kind, _)| kind),
        Some(Speech::Stretch)
    );
    pet.update(Action::Tick, at(1_872_000));
    assert_eq!(pet.wake_at(), Some(at(1_920_000)));
    pet.update(Action::Tick, at(1_920_000));
    assert_eq!(
        pet.view(at(1_920_000)).speech.map(|(kind, _)| kind),
        Some(Speech::RestEyes)
    );
}

#[test]
fn inactivity_timeout_clamps_out_of_range_values() {
    assert_eq!(InactivityTimeout::from_minutes(0).minutes(), 1);
    assert_eq!(InactivityTimeout::from_minutes(61).minutes(), 60);
}

#[test]
fn a_longer_timeout_resumes_a_recent_window_without_counting_past_idle_time() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    pet.update(
        Action::SetReminder(Speech::Stretch, ReminderSettings::new(true, 3)),
        at(0),
    );
    pet.update(
        Action::SetInactivityPause(Some(InactivityTimeout::from_minutes(1))),
        at(0),
    );
    pet.update(Action::Tick, at(90_000));
    assert_eq!(pet.wake_at(), None);

    pet.update(
        Action::SetInactivityPause(Some(InactivityTimeout::from_minutes(5))),
        at(120_000),
    );
    // Уже учтена одна минута, две оставшиеся отсчитываются с изменения настройки.
    assert_eq!(pet.wake_at(), Some(at(240_000)));
    pet.update(Action::Tick, at(239_999));
    assert!(pet.view(at(239_999)).speech.is_none());
    pet.update(Action::Tick, at(240_000));
    assert!(pet.view(at(240_000)).speech.is_some());
}

#[test]
fn shortening_the_timeout_keeps_already_counted_time() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    pet.update(
        Action::SetReminder(Speech::Stretch, ReminderSettings::new(true, 2)),
        at(0),
    );
    pet.update(
        Action::SetInactivityPause(Some(InactivityTimeout::from_minutes(1))),
        at(90_000),
    );
    assert_eq!(pet.wake_at(), None);

    pet.update(Action::UserInput, at(300_000));
    assert_eq!(pet.wake_at(), Some(at(330_000)));
}

#[test]
fn a_timeout_change_after_unlock_waits_for_new_input() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    pet.update(
        Action::SetReminder(Speech::Stretch, ReminderSettings::new(true, 2)),
        at(0),
    );
    pet.update(Action::UsagePaused(true), at(60_000));
    pet.update(Action::UsagePaused(false), at(120_000));
    pet.update(
        Action::SetInactivityPause(Some(InactivityTimeout::from_minutes(30))),
        at(120_000),
    );
    assert_eq!(pet.wake_at(), None);

    pet.update(Action::UserInput, at(300_000));
    assert_eq!(pet.wake_at(), Some(at(360_000)));
}

#[test]
fn disabling_the_inactivity_pause_resumes_the_remaining_time_at_the_change() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    pet.update(
        Action::SetReminder(Speech::Stretch, ReminderSettings::new(true, 3)),
        at(0),
    );
    let pause = Some(InactivityTimeout::from_minutes(1));
    pet.update(Action::SetInactivityPause(pause), at(0));
    pet.update(Action::Tick, at(180_000));
    assert_eq!(pet.wake_at(), None);

    pet.update(Action::SetInactivityPause(None), at(180_000));
    assert_eq!(pet.wake_at(), Some(at(300_000)));
    pet.update(Action::SetInactivityPause(pause), at(210_000));
    assert_eq!(pet.wake_at(), None);
    pet.update(Action::Tick, at(480_000));
    assert!(pet.view(at(480_000)).speech.is_none());

    pet.update(Action::SetInactivityPause(None), at(480_000));
    assert_eq!(pet.wake_at(), Some(at(570_000)));
    pet.update(Action::Tick, at(570_000));
    assert_eq!(
        pet.view(at(570_000)).speech.map(|(kind, _)| kind),
        Some(Speech::Stretch)
    );
}

#[test]
fn reminders_without_an_inactivity_pause_still_pause_while_the_session_is_locked() {
    let mut pet = seated(Point::new(100, 500));
    pet.update(Action::Command(PetCommand::Sleep), at(0));
    pet.update(
        Action::SetReminder(Speech::RestEyes, ReminderSettings::new(true, 3)),
        at(0),
    );
    pet.update(Action::UsagePaused(true), at(0));
    pet.update(Action::SetInactivityPause(None), at(0));
    pet.update(Action::UsagePaused(false), at(0));
    assert_eq!(pet.wake_at(), Some(at(180_000)));

    pet.update(Action::UsagePaused(true), at(60_000));
    pet.update(Action::Tick, at(360_000));
    assert_eq!(pet.wake_at(), None);
    assert!(pet.view(at(360_000)).speech.is_none());

    pet.update(Action::UsagePaused(false), at(600_000));
    assert_eq!(pet.wake_at(), Some(at(720_000)));
    pet.update(Action::Tick, at(719_999));
    assert!(pet.view(at(719_999)).speech.is_none());
    pet.update(Action::Tick, at(720_000));
    assert_eq!(
        pet.view(at(720_000)).speech.map(|(kind, _)| kind),
        Some(Speech::RestEyes)
    );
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
