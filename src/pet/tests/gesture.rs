use super::*;
use crate::pet::Frame;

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
fn a_click_progresses_between_key_poses_even_when_ticks_are_skipped() {
    let mut pet = seated(Point::new(700, 500));
    let grab = Point::new(750, 600);
    pet.update(Action::Press(grab), at(0));
    pet.update(Action::Release(grab), at(10));
    let first = pet.view(at(24)).frame;
    let later = pet.view(at(90)).frame;
    assert_ne!(first, later);
    assert_eq!(first.origin, later.origin);
    assert!(pet.view(at(130)).frame.origin.y > pet.view(at(160)).frame.origin.y);
    let settled = pet.view(at(650));
    assert_eq!(settled.frame.origin, Point::new(700, 500));
    assert!(!settled.needs_timer);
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
        let frame = pet.view(at(now)).frame;
        assert_eq!(frame.origin, Point::new(700, y));
        assert_eq!(frame.pose, pose);
        assert_eq!(frame.size, Size::NORMAL);
        assert!(!frame.mirrored);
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
            blend: None,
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
fn a_horizontal_reversal_faces_the_new_direction_through_turn_and_braking() {
    for sign in [-1, 1] {
        let mut pet = seated(Point::new(600, 500));
        let mut x = 665;
        pet.update(Action::Press(Point::new(x, 570)), at(0));
        x -= sign * 48;
        pet.update(Action::Move(Point::new(x, 570)), at(40));
        assert_eq!(pet.view(at(40)).frame.mirrored, sign > 0);
        for ms in [70, 120, 170, 220, 270] {
            x += sign * 24;
            pet.update(Action::Move(Point::new(x, 570)), at(ms));
            assert_eq!(pet.view(at(ms)).frame.mirrored, sign < 0, "{ms}");
        }
        for ms in [390, 800] {
            assert_eq!(pet.view(at(ms)).frame.mirrored, sign < 0);
        }
        assert!(!pet.view(at(800)).needs_timer);
    }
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
            blend: None,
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
