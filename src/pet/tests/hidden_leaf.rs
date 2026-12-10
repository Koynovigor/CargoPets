use super::*;

#[test]
fn a_branch_stays_attached_and_loses_one_leaf_at_each_bite() {
    let mut pet = seated(Point::new(700, 500));
    pet.update(Action::Command(PetCommand::Feed), at(100));
    let before = pet.view(at(540)).props[0].expect("branch before the first bite");
    pet.update(Action::Tick, at(585));
    let first = pet.view(at(585)).props[0].expect("branch after the first bite");
    pet.update(Action::Tick, at(1250));
    let second = pet.view(at(1250)).props[0].expect("bare branch after the second bite");
    assert_ne!(before.pose, first.pose);
    assert_ne!(first.pose, second.pose);
    assert_ne!(before.pose, second.pose);
    assert_eq!(before.anchor, Point::new(789, 616));
    assert_eq!(first.anchor, before.anchor);
    assert_eq!(second.anchor, before.anchor);
    assert!(!before.interactive);
    pet.update(Action::Tick, at(1900));
    assert!(
        pet.view(at(1900))
            .props
            .into_iter()
            .all(|prop| prop.is_none())
    );
    assert!(!pet.view(at(1900)).needs_timer);
}

#[test]
fn a_reachable_leaf_is_carried_to_by_the_pet_and_clears_after_the_bite() {
    let mut pet = Pet::new(
        Point::new(332, 744),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![top(1, 200, 540, 840)]),
    );
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let leaf = pet.view(at(0)).props[0].expect("visible leaf on a ledge");
    assert_eq!(leaf.pose, Pose::LeafFxLeaf);
    assert!(leaf.interactive);
    assert_eq!(leaf.anchor.y, 822);
    let mut bit_at = None;
    for millis in (20..4000).step_by(20) {
        pet.update(Action::Tick, at(millis));
        let view = pet.view(at(millis));
        if view.frame.pose == Pose::LeafFoundBite {
            let bite_mouth = Point::new(view.frame.origin.x + 104, view.frame.origin.y + 138);
            assert_eq!(bite_mouth, leaf.anchor);
            assert!(view.props[0].is_none());
            bit_at = Some(millis);
        }
    }
    assert!(bit_at.is_some());
    assert_eq!(pet.view(at(4000)).frame.pose, Pose::Idle);
    assert!(!pet.view(at(4000)).needs_timer);
}

fn leaf_corridor(bridge: Option<Ledge>) -> Desktop {
    let windows = [top(1, 100, 240, 500), top(3, 1130, 1260, 500)];
    Desktop::new(
        Monitor::new(Point::new(-600, 0), Point::new(1900, 1050), 1000),
        Vec::new(),
        windows.into_iter().chain(bridge).collect(),
    )
}

fn place_corridor_leaf(pet: &mut Pet) -> Point {
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let original = pet.view(at(0)).props[0].unwrap().anchor;
    let target = Point::new(1226, 482);
    pet.update(Action::Press(original), at(5));
    pet.update(Action::Move(target), at(10));
    let held = pet.view(at(10)).props[0].expect("leaf under capture");
    assert_eq!(held.anchor, target);
    assert!(held.interactive);
    pet.update(Action::Release(target), at(20));
    assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, target);
    target
}

#[test]
fn removing_and_restoring_the_bridge_restarts_the_same_leaf_route() {
    let bridge = top(2, 620, 750, 500);
    let mut pet = Pet::new(
        Point::new(132, 344),
        Point::new(4, 4),
        Size::NORMAL,
        leaf_corridor(Some(bridge)),
    );
    let target = place_corridor_leaf(&mut pet);
    pet.update(Action::SetDesktop(leaf_corridor(None)), at(30));
    for millis in [30, 80, 2000] {
        pet.update(Action::Tick, at(millis));
        let blocked = pet.view(at(millis));
        assert_eq!(blocked.frame.pose, Pose::LeafBlockedSad);
        assert_eq!(blocked.props[0].unwrap().anchor, target);
        assert!(!blocked.needs_timer);
    }

    pet.update(Action::SetDesktop(leaf_corridor(Some(bridge))), at(2050));
    assert!(pet.view(at(2050)).needs_timer);
    let mut crossed_bridge = false;
    let mut reached_target = false;
    for millis in (2070..8000).step_by(20) {
        pet.update(Action::Tick, at(millis));
        let view = pet.view(at(millis));
        let feet = Point::new(view.frame.origin.x + 68, view.frame.origin.y + 156);
        crossed_bridge |= feet.y == 500 && (620..750).contains(&feet.x);
        if view.frame.pose == Pose::LeafFoundBite {
            assert!(crossed_bridge);
            assert_eq!(feet, Point::new(1190, 500));
            assert!(view.props[0].is_none());
            reached_target = true;
        }
    }
    assert!(reached_target);
    assert!(!pet.view(at(8000)).needs_timer);
}

#[test]
fn dragging_the_pet_past_a_gap_retries_the_leaf_route_after_landing() {
    let mut pet = Pet::new(
        Point::new(132, 344),
        Point::new(4, 4),
        Size::NORMAL,
        leaf_corridor(None),
    );
    let target = place_corridor_leaf(&mut pet);
    assert_eq!(pet.view(at(20)).frame.pose, Pose::LeafBlockedSad);
    let grab = Point::new(182, 414);
    let release = Point::new(1172, 334);
    pet.update(Action::Press(grab), at(100));
    pet.update(Action::Move(release), at(150));
    assert_eq!(pet.view(at(150)).props[0].unwrap().anchor, target);
    pet.update(Action::Release(release), at(180));
    let mut bit = false;
    for millis in (200..3500).step_by(20) {
        pet.update(Action::Tick, at(millis));
        let view = pet.view(at(millis));
        if view.frame.pose == Pose::LeafFoundBite {
            assert_eq!(view.frame.origin, Point::new(1122, 344));
            bit = true;
        }
    }
    assert!(bit);
    assert!(!pet.view(at(3500)).needs_timer);
}

#[test]
fn capture_loss_restores_the_original_leaf_and_the_pet_resumes() {
    let mut pet = Pet::new(
        Point::new(332, 744),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![top(1, 200, 540, 840)]),
    );
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let original = pet.view(at(0)).props[0].unwrap();
    let cursor = Point::new(original.anchor.x + 80, original.anchor.y + 40);
    pet.update(Action::Press(original.anchor), at(10));
    pet.update(Action::Move(cursor), at(20));
    assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, cursor);
    pet.update(Action::Cancel, at(30));
    let resumed = pet.view(at(30));
    assert_eq!(resumed.props[0], Some(original));
    assert!(resumed.needs_timer);
}

#[test]
fn the_leaf_follows_its_window_and_can_relink_to_a_nearby_replacement() {
    let mut pet = Pet::new(
        Point::new(332, 744),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![top(1, 200, 540, 840)]),
    );
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let initial = pet.view(at(0)).props[0].unwrap().anchor;
    pet.update(
        Action::SetDesktop(desktop(vec![top(1, 225, 565, 850)])),
        at(20),
    );
    let shifted = pet.view(at(20)).props[0].unwrap().anchor;
    assert_eq!(shifted, Point::new(initial.x + 25, initial.y + 10));
    pet.update(
        Action::SetDesktop(desktop(vec![top(2, 225, 565, 860)])),
        at(40),
    );
    assert_eq!(
        pet.view(at(40)).props[0].unwrap().anchor,
        Point::new(shifted.x, shifted.y + 10)
    );
}

#[test]
fn a_held_leaf_is_not_consumed_while_the_player_still_has_capture() {
    let mut pet = Pet::new(
        Point::new(332, 744),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![]),
    );
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let original = pet.view(at(0)).props[0].unwrap().anchor;
    let at_mouth = Point::new(436, 882);
    pet.update(Action::Press(original), at(5));
    pet.update(Action::Release(at_mouth), at(20));
    pet.update(Action::Tick, at(90));
    assert_eq!(pet.view(at(90)).frame.pose, Pose::LeafSniffLower);
    pet.update(Action::Press(at_mouth), at(500));
    pet.update(Action::Tick, at(1700));
    let held = pet.view(at(1700)).props[0].expect("capture keeps the leaf until release");
    assert_eq!(held.anchor, at_mouth);
    assert!(held.interactive);
}

#[test]
fn unchanged_desktop_updates_preserve_the_leaf_walk_gait() {
    let start = || {
        let mut pet = Pet::new(
            Point::new(332, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop(vec![]),
        );
        pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
        let original = pet.view(at(0)).props[0].unwrap().anchor;
        pet.update(Action::Press(original), at(5));
        pet.update(Action::Release(Point::new(736, 882)), at(20));
        pet
    };
    let (mut stable, mut notified) = (start(), start());
    for millis in [250, 400, 600] {
        stable.update(Action::Tick, at(millis));
        notified.update(Action::SetDesktop(desktop(vec![])), at(millis));
        assert_eq!(
            notified.view(at(millis)).frame,
            stable.view(at(millis)).frame
        );
    }
}

#[test]
fn holding_the_leaf_during_a_jump_still_lets_the_pet_land() {
    let mut pet = Pet::new(
        Point::new(332, 744),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![top(1, 200, 540, 840)]),
    );
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let airborne = (20..800)
        .step_by(20)
        .find(|&millis| {
            pet.update(Action::Tick, at(millis));
            pet.view(at(millis)).frame.origin.y + 156 < 880
        })
        .expect("pet jumping to the window");
    let initial = pet.view(at(airborne)).props[0].unwrap();
    pet.update(Action::Press(initial.anchor), at(airborne + 5));
    pet.update(Action::Tick, at(1800));
    let landed = pet.view(at(1800));
    assert_eq!(landed.frame.origin.y + 156, 840);
    assert_eq!(landed.props[0], Some(initial));
    assert!(!landed.needs_timer);
}

#[test]
fn a_leaf_dragged_to_the_floor_makes_the_pet_step_off_and_land() {
    let mut pet = Pet::new(
        Point::new(132, 344),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![top(1, 100, 240, 500)]),
    );
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let initial = pet.view(at(0)).props[0].unwrap().anchor;
    let at_floor = Point::new(336, 882);
    pet.update(Action::Press(initial), at(5));
    pet.update(Action::Release(at_floor), at(20));
    assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, at_floor);
    let mut saw_drop = false;
    let mut saw_bite = false;
    for millis in (40..4800).step_by(20) {
        pet.update(Action::Tick, at(millis));
        let view = pet.view(at(millis));
        let feet = Point::new(view.frame.origin.x + 68, view.frame.origin.y + 156);
        saw_drop |= matches!(feet.x, 99 | 240) && (501..900).contains(&feet.y);
        if view.frame.pose == Pose::LeafFoundBite {
            assert_eq!(feet, Point::new(300, 900));
            saw_bite = true;
        }
    }
    assert!(saw_drop && saw_bite);
    assert!(!pet.view(at(4800)).needs_timer);
}

#[test]
fn a_released_leaf_falls_through_intermediate_positions_to_the_first_ledge() {
    let mut pet = Pet::new(
        Point::new(332, 744),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![top(1, 200, 540, 650), top(2, 200, 540, 780)]),
    );
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let original = pet.view(at(0)).props[0].unwrap().anchor;
    let release = Point::new(336, 300);
    pet.update(Action::Press(original), at(5));
    pet.update(Action::Release(release), at(20));
    assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, release);
    assert!(pet.view(at(20)).needs_timer);

    let mut previous = release.y;
    for millis in [120, 220, 320] {
        pet.update(Action::Tick, at(millis));
        let leaf = pet.view(at(millis)).props[0].unwrap();
        assert_eq!(leaf.anchor.x, release.x);
        assert!((previous + 1..632).contains(&leaf.anchor.y));
        previous = leaf.anchor.y;
    }

    pet.update(Action::Tick, at(1000));
    let landed = pet.view(at(1000)).props[0].unwrap();
    assert_eq!(landed.anchor, Point::new(336, 632));
    assert!(landed.interactive);
}

#[test]
fn a_leaf_released_at_the_left_work_area_edge_glides_to_a_reachable_floor_column() {
    let screen = Monitor::new(Point::new(0, 0), Point::new(1000, 950), 900)
        .with_work_bounds(Point::new(64, 0), Point::new(1000, 900));
    let mut pet = Pet::new(
        Point::new(632, 744),
        Point::new(4, 4),
        Size::NORMAL,
        Desktop::new(screen, vec![], vec![]),
    );
    pet.update(Action::Command(PetCommand::HiddenLeaf), at(0));
    let original = pet.view(at(0)).props[0].unwrap().anchor;
    let release = Point::new(0, 300);
    pet.update(Action::Press(original), at(5));
    pet.update(Action::Release(release), at(20));
    assert_eq!(pet.view(at(20)).props[0].unwrap().anchor, release);
    pet.update(Action::Tick, at(600));
    let flying = pet.view(at(600)).props[0].unwrap().anchor;
    assert!((1..100).contains(&flying.x));
    assert!((301..882).contains(&flying.y));
    pet.update(Action::Tick, at(1400));
    assert_eq!(
        pet.view(at(1400)).props[0].unwrap().anchor,
        Point::new(100, 882)
    );

    assert!((1420..6900).step_by(20).any(|millis| {
        pet.update(Action::Tick, at(millis));
        pet.view(at(millis)).frame.pose == Pose::LeafFoundBite
    }));
}
