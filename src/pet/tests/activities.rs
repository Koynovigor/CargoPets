use super::*;

#[test]
fn hiding_during_the_food_hunt_clears_its_target_and_timer() {
    let mut pet = Pet::new(
        Point::new(700, 744),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![top(1, 500, 880, 840)]),
    );
    pet.update(Action::Command(PetCommand::FoodHunt), at(100));
    assert!(pet.view(at(500)).props[0].is_some());
    assert!(pet.view(at(500)).needs_timer);
    pet.update(Action::SetVisible(false), at(600));
    let hidden = pet.view(at(700));
    assert!(hidden.props.into_iter().all(|prop| prop.is_none()));
    assert!(!hidden.needs_timer);
    pet.update(Action::SetVisible(true), at(800));
    assert!(
        pet.view(at(1000))
            .props
            .into_iter()
            .all(|prop| prop.is_none())
    );
}

#[test]
fn the_third_completed_treat_can_raise_a_click_through_heart() {
    let mut pet = seated(Point::new(700, 500));
    for start in [100, 3100] {
        pet.update(Action::Command(PetCommand::Feed), at(start));
        pet.update(Action::Tick, at(start + 1400));
        assert!(pet.view(at(start + 1400)).props[4].is_none());
        assert!(!pet.view(at(start + 2000)).needs_timer);
    }
    pet.update(Action::Command(PetCommand::Feed), at(6100));
    pet.update(Action::Tick, at(7817));
    let first = pet.view(at(7817)).props[4].expect("heart after the third treat");
    let risen = pet.view(at(8050)).props[4].expect("heart rising above the head");
    assert_eq!(first.anchor.x, 771);
    assert!(risen.anchor.y < first.anchor.y);
    assert!(!risen.interactive);
    pet.update(Action::Tick, at(8600));
    assert!(pet.view(at(8600)).props[4].is_none());
    assert!(!pet.view(at(8600)).needs_timer);
}

#[test]
fn a_walk_to_the_physical_corner_retreats_to_the_same_top() {
    let mut pet = Pet::new(
        Point::new(302, 224),
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![Ledge::for_window(
            100,
            440,
            Point::new(100, 400),
            440,
            WindowId::new(1),
        )]),
    );

    pet.update(Action::Tick, at(1250));
    let at_corner = pet.view(at(1250));
    assert!(at_corner.needs_timer);
    assert!(at_corner.frame.origin.x + 68 > 395);
    assert_eq!(at_corner.frame.origin.y + 156, 400);

    pet.update(Action::Tick, at(2200));
    let retreated = pet.view(at(2200));
    assert!(retreated.frame.origin.x + 16 < at_corner.frame.origin.x);
    assert_eq!(retreated.frame.origin.y + 156, 400);
    assert!(!retreated.needs_timer);
}

#[test]
fn removing_the_monitor_under_a_waiting_game_clears_its_offscreen_targets() {
    let primary = Monitor::new(Point::new(0, 0), Point::new(1100, 950), 900);
    let secondary = Monitor::new(Point::new(-1000, 0), Point::new(0, 950), 900);
    let mut pet = Pet::new(
        Point::new(-630, 744),
        Point::new(4, 4),
        Size::NORMAL,
        Desktop::new(primary, vec![secondary], vec![]),
    );
    pet.update(Action::Command(PetCommand::FoodHunt), at(0));
    assert!(pet.view(at(0)).activity_active);
    pet.update(
        Action::SetDesktop(Desktop::new(primary, vec![], vec![])),
        at(100),
    );
    let view = pet.view(at(100));
    assert!(!view.activity_active);
    assert!(view.props.into_iter().all(|prop| prop.is_none()));
    assert!(view.frame.origin.x + 68 >= 0);
}
