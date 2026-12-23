use super::*;

#[test]
fn release_beyond_the_threshold_moves_even_without_a_motion_event() {
    let mut pet = seated(Point::new(100, 200));
    pet.update(Action::Press(Point::new(130, 224)), at(100));
    pet.update(Action::Release(Point::new(130, 241)), at(120));

    assert_eq!(pet.view(at(120)).frame.origin, Point::new(100, 217));
    assert!(pet.view(at(120)).needs_timer);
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
fn following_a_continuously_moving_window_progresses_through_the_balance_reaction() {
    let window = |x| desktop(vec![top(1, x, x + 250, 400)]);
    let mut pet = Pet::new(
        Point::new(332, 244),
        Point::new(4, 4),
        Size::NORMAL,
        window(300),
    );
    pet.update(Action::SetDesktop(window(295)), at(20));
    let initial = pet.view(at(20)).frame;
    assert!(initial.mirrored);
    let mut progressed = false;
    for i in 2..=14 {
        let now = at(20 * i);
        pet.update(Action::SetDesktop(window(300 - 5 * i as i32)), now);
        let frame = pet.view(now).frame;
        assert_eq!(frame.origin.x, 332 - 5 * i as i32);
        assert!(frame.mirrored);
        progressed |= frame.pose != initial.pose;
    }
    assert!(progressed, "balance reaction kept restarting");
    pet.update(Action::SetDesktop(window(245)), at(300));
    assert!(!pet.view(at(300)).frame.mirrored);
    pet.update(Action::Tick, at(1000));
    assert!(!pet.view(at(1000)).needs_timer);
}

#[test]
fn a_leftward_jump_faces_the_destination_until_the_paws_have_landed() {
    let mut pet = Pet::new(
        Point::new(252, 244),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![top(1, 285, 445, 400), top(2, 135, 260, 400)]),
    );
    pet.update(Action::Command(PetCommand::WindowJump), at(0));
    let mut cleared_gap = false;
    for t in (10..1800).step_by(10) {
        pet.update(Action::Tick, at(t));
        let frame = pet.view(at(t)).frame;
        let feet = Point::new(frame.origin.x + 68, frame.origin.y + 156);
        if feet.y < 400 {
            assert!(frame.mirrored, "flight at {t}");
            cleared_gap |= (260..285).contains(&feet.x);
        } else if cleared_gap {
            assert!((135..260).contains(&feet.x));
            assert!(frame.mirrored, "landing at {t}");
            return;
        }
    }
    panic!("the jump did not land on the left ledge");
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
fn a_narrow_target_or_a_gap_between_displays_makes_the_pet_jump_in_place() {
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
    pet.update(Action::Command(PetCommand::WindowJump), at(0));
    let lifted = (20..400).step_by(20).any(|time| {
        pet.update(Action::Tick, at(time));
        let frame = pet.view(at(time)).frame;
        assert_eq!(frame.origin.x, origin.x);
        frame.origin.y < origin.y
    });
    assert!(lifted);
    pet.update(Action::Tick, at(2000));
    let resting = pet.view(at(2000));
    assert_eq!(resting.frame.origin, origin);
    assert!(!resting.needs_timer);
}

#[test]
fn a_taskbar_at_the_work_area_boundary_is_both_a_takeoff_and_landing_surface() {
    for (starting_feet, landing_height) in
        [(Point::new(520, 800), 530), (Point::new(520, 530), 800)]
    {
        let desktop = Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(1200, 850), 800),
            Vec::new(),
            vec![top(1, 0, 1200, 800), top(2, 400, 620, 530)],
        );
        let mut pet = Pet::new(
            Point::new(starting_feet.x - 68, starting_feet.y - 156),
            Point::new(4, 4),
            Size::NORMAL,
            desktop,
        );
        pet.update(Action::Command(PetCommand::WindowJump), at(0));
        for time in (20..=2500).step_by(20) {
            pet.update(Action::Tick, at(time));
        }
        assert_eq!(
            pet.view(at(2500)).frame.origin.y + 156,
            landing_height,
            "jump starting at {starting_feet:?}"
        );
    }
}

#[test]
fn a_command_issued_during_a_fall_jumps_after_landing() {
    let taskbar = top(1, -500, 1200, 900);
    let mut pet = Pet::new(
        Point::new(200, 544),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![taskbar]),
    );
    pet.update(Action::Command(PetCommand::WindowJump), at(0));
    let mut landed = false;
    let jumped = (20..2500).step_by(20).any(|time| {
        pet.update(Action::Tick, at(time));
        let y = pet.view(at(time)).frame.origin.y + 156;
        if y == 900 {
            landed = true;
        }
        landed && y < 900
    });
    assert!(jumped);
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
    for (destination_y, landing_y) in [(155, 330), (156, 156)] {
        let mut pet = Pet::new(
            Point::new(105, 174),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![top(1, 100, 250, 330), top(2, 300, 480, destination_y)]),
        );
        pet.update(Action::Command(PetCommand::WindowJump), at(0));
        pet.update(Action::Tick, at(2000));
        assert_eq!(pet.view(at(2000)).frame.origin.y + 156, landing_y);
    }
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
