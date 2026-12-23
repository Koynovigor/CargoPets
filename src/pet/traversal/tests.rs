use super::*;
use std::time::Duration;

use crate::pet::{Desktop, Ledge, Monitor, Point, Pose, Size, WindowId};

fn window(id: u64, left: i32, right: i32, y: i32) -> Ledge {
    Ledge::for_window(left, right, Point::new(left, y), right, WindowId::new(id))
}

fn layout(ledges: Vec<Ledge>) -> Desktop {
    Desktop::new(
        Monitor::new(Point::new(-600, 0), Point::new(1900, 1050), 1000),
        Vec::new(),
        ledges,
    )
}

fn site(desktop: &Desktop, x: i32, y: i32) -> FoodSite {
    let position = Point::new(x, y);
    FoodSite {
        position,
        support: desktop.support_at(position),
    }
}

#[test]
fn a_food_route_crosses_an_intermediate_window_and_walks_the_last_span() {
    let desktop = layout(vec![
        window(1, 100, 240, 500),
        window(2, 620, 750, 500),
        window(3, 1130, 1260, 500),
    ]);
    let from = site(&desktop, 200, 500);
    let goal = site(&desktop, 1190, 500);
    let Some(FoodStep::Jump(target)) = plan_food_route(&desktop, from, goal, Size::NORMAL) else {
        panic!("the route should jump via the intermediate window");
    };
    let mut first = Jump::for_food(from.position, target, Size::NORMAL, Duration::ZERO).unwrap();
    let contact = first.advance(&desktop, Duration::from_secs(8)).unwrap().0;
    assert_eq!(contact, Point::new(652, 500));

    let middle = site(&desktop, contact.x, contact.y);
    let start = Duration::from_secs(8);
    let Some(FoodStep::Jump(target)) = plan_food_route(&desktop, middle, goal, Size::NORMAL) else {
        panic!("the route should continue to the goal window");
    };
    let mut second = Jump::for_food(middle.position, target, Size::NORMAL, start).unwrap();
    let contact = second.advance(&desktop, Duration::from_secs(16)).unwrap().0;
    assert_eq!(contact, Point::new(1162, 500));
    let adjacent = site(&desktop, contact.x, contact.y);
    let Some(FoodStep::Walk(foot)) = plan_food_route(&desktop, adjacent, goal, Size::NORMAL) else {
        panic!("the food lies on the same contiguous span");
    };
    assert_eq!(foot, Point::new(1190, 500));
}

#[test]
fn a_missing_intermediate_window_disconnects_the_food_route() {
    let desktop = layout(vec![window(1, 100, 240, 500), window(3, 1130, 1260, 500)]);
    let from = site(&desktop, 200, 500);
    let goal = site(&desktop, 1190, 500);
    assert!(plan_food_route(&desktop, from, goal, Size::NORMAL).is_none());
}

#[test]
fn a_recomputed_food_route_uses_a_different_intermediate_window() {
    let desktop = layout(vec![
        window(1, 100, 240, 500),
        window(4, 550, 690, 430),
        window(3, 1130, 1260, 500),
    ]);
    let from = site(&desktop, 200, 500);
    let goal = site(&desktop, 1190, 500);
    let Some(FoodStep::Jump(target)) = plan_food_route(&desktop, from, goal, Size::NORMAL) else {
        panic!("the route should use the visible replacement connection");
    };
    let mut first = Jump::for_food(from.position, target, Size::NORMAL, Duration::ZERO).unwrap();
    assert_eq!(
        first.advance(&desktop, Duration::from_secs(8)).unwrap().0,
        Point::new(582, 430)
    );
}

#[test]
fn a_replaced_window_does_not_inherit_the_food_at_its_screen_coordinates() {
    let previous = layout(vec![window(1, 100, 240, 500), window(2, 300, 450, 480)]);
    let goal = site(&previous, 350, 480);
    let current = layout(vec![window(1, 100, 240, 500), window(3, 300, 450, 480)]);
    let from = site(&current, 200, 500);
    assert!(plan_food_route(&current, from, goal, Size::NORMAL).is_none());
}

#[test]
fn a_seed_can_select_the_end_of_a_window_chain_or_a_spot_on_current_support() {
    let desktop = layout(vec![
        window(1, 100, 240, 500),
        window(2, 620, 750, 500),
        window(3, 1130, 1260, 500),
    ]);
    let from = site(&desktop, 200, 500);
    let seeded = random_food_site(&desktop, from, Size::NORMAL, 1).unwrap();
    assert_eq!(seeded.support.unwrap().id, WindowId::new(3));
    assert_eq!(seeded.position.y, 500);
    assert!((1162..1228).contains(&seeded.position.x));

    let isolated = layout(vec![window(1, 100, 240, 500)]);
    let fallback = random_food_site(&isolated, from, Size::NORMAL, 0).unwrap();
    assert_eq!(fallback.support.unwrap().id, WindowId::new(1));
    assert_eq!(fallback.position, Point::new(132, 500));
}

#[test]
fn a_single_reachable_window_gets_different_seeded_food_columns() {
    let desktop = layout(vec![window(1, 100, 240, 500), window(2, 620, 760, 500)]);
    let from = site(&desktop, 200, 500);
    let choose = |entropy| random_food_site(&desktop, from, Size::NORMAL, entropy).unwrap();
    let a = choose(1 << 32);
    let b = choose(7 << 32);
    for selected in [a, b] {
        assert_eq!(selected.support.unwrap().id, WindowId::new(2));
        assert!((652..728).contains(&selected.position.x));
    }
    assert_ne!(a.position.x, b.position.x);
}

#[test]
fn food_retargeting_uses_a_clear_visible_column_and_falls_back_to_the_floor() {
    let desktop = layout(vec![window(1, 100, 200, 300)]);
    let ledge = nearest_food_site(&desktop, Point::new(105, 310), Size::NORMAL).unwrap();
    assert_eq!(ledge.position, Point::new(132, 300));
    assert_eq!(ledge.support.unwrap().id, WindowId::new(1));
    let floor = nearest_food_site(&desktop, Point::new(1000, 1000), Size::NORMAL).unwrap();
    assert_eq!(floor.position, Point::new(1000, 1000));
    assert!(floor.support.is_none());
}

#[test]
fn a_food_retargeted_near_the_floor_prefers_it_to_a_distant_window_above() {
    let desktop = layout(vec![window(1, 100, 240, 800)]);
    let floor = nearest_food_site(&desktop, Point::new(160, 995), Size::NORMAL).unwrap();
    assert_eq!(floor.position, Point::new(160, 1000));
    assert!(floor.support.is_none());
}

#[test]
fn a_food_route_walks_to_a_physical_corner_before_stepping_off() {
    let desktop = layout(vec![window(1, 100, 300, 450)]);
    let from = site(&desktop, 170, 450);
    let goal = site(&desktop, 330, 1000);
    let Some(FoodStep::Walk(edge)) = plan_food_route(&desktop, from, goal, Size::NORMAL) else {
        panic!("the route should walk to an exposed physical corner");
    };
    assert_eq!(edge, Point::new(100, 450));
    let Some(FoodStep::Drop(off)) =
        plan_food_route(&desktop, site(&desktop, edge.x, edge.y), goal, Size::NORMAL)
    else {
        panic!("the route should step off the corner into gravity");
    };
    assert_eq!(off, Point::new(99, 450));
    assert_eq!(desktop.ground(off), (off, 1000));
}

#[test]
fn a_food_route_steps_off_the_corner_it_has_already_reached() {
    let desktop = layout(vec![window(1, 100, 300, 450)]);
    let from = site(&desktop, 299, 450);
    let goal = site(&desktop, 330, 1000);
    let Some(FoodStep::Drop(off)) = plan_food_route(&desktop, from, goal, Size::NORMAL) else {
        panic!("the adjacent physical edge is already reachable");
    };
    assert_eq!(off, Point::new(300, 450));
}

#[test]
fn a_food_route_can_walk_the_floor_to_make_a_distant_window_jump_reachable() {
    let desktop = layout(vec![window(1, 1100, 1300, 700)]);
    let from = site(&desktop, 100, 1000);
    let goal = site(&desktop, 1160, 700);
    let Some(FoodStep::Walk(to)) = plan_food_route(&desktop, from, goal, Size::NORMAL) else {
        panic!("the route should walk before jumping from the floor");
    };
    assert_eq!(to, Point::new(1132, 1000));
    let Some(FoodStep::Jump(target)) =
        plan_food_route(&desktop, site(&desktop, to.x, to.y), goal, Size::NORMAL)
    else {
        panic!("the jump is doable from underneath the window");
    };
    let mut jump = Jump::for_food(to, target, Size::NORMAL, Duration::ZERO).unwrap();
    assert_eq!(
        jump.advance(&desktop, Duration::from_secs(3)).unwrap().0,
        Point::new(1132, 700)
    );
}

#[test]
fn a_wide_ledge_is_walked_before_a_jump_within_the_edge_gap() {
    let start = Point::new(-200, 500);
    for (left, landing_x) in [(310, 342), (780, 812)] {
        let desktop = layout(vec![window(1, -500, 300, 500), window(2, left, 1000, 500)]);
        let support = desktop.support_at(start).unwrap();
        let mut jump = Jump::new(
            &desktop,
            support.position,
            Some(support),
            Size::NORMAL,
            Duration::ZERO,
        )
        .expect("the exposed edges are within 480 pixels");
        assert_eq!(jump.feet(Duration::ZERO), start);
        let middle = jump.feet(Duration::from_secs(1));
        assert!((-199..267).contains(&middle.x));
        assert_eq!(middle.y, 500);
        assert!(!jump.airborne(Duration::from_secs(1)));
        assert_eq!(
            jump.advance(&desktop, Duration::from_secs(8)).unwrap().0,
            Point::new(landing_x, 500)
        );
    }
}

#[test]
fn a_diagonal_gap_is_measured_between_edges() {
    let start = Point::new(205, 500);
    for (height, expected) in [(288, true), (289, false)] {
        let desktop = layout(vec![
            window(1, 100, 240, 500),
            window(2, 624, 800, 500 - height),
        ]);
        let support = desktop.support_at(start).unwrap();
        assert_eq!(
            Jump::new(
                &desktop,
                support.position,
                Some(support),
                Size::NORMAL,
                Duration::ZERO
            )
            .is_some(),
            expected
        );
    }
}

#[test]
fn a_jump_reaches_an_exposed_destination_across_a_wide_horizontal_gap() {
    let desktop = layout(vec![window(1, 100, 240, 550), window(2, 628, 800, 550)]);
    let feet = Point::new(200, 550);
    let support = desktop.support_at(feet).unwrap();
    let mut jump = Jump::new(
        &desktop,
        support.position,
        Some(support),
        Size::NORMAL,
        Duration::ZERO,
    )
    .expect("an open destination 460 pixels away");
    let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
    assert_eq!(contact, Point::new(660, 550));
}

#[test]
fn a_jump_reaches_upper_and_lower_windows_at_the_vertical_limit() {
    let feet = Point::new(200, 550);
    for (start, target_y) in [(feet, 70), (Point::new(200, 350), 830)] {
        let desktop = layout(vec![
            window(1, 100, 240, start.y),
            window(2, 180, 520, target_y),
        ]);
        let support = desktop.support_at(start).unwrap();
        let mut jump = Jump::new(
            &desktop,
            support.position,
            Some(support),
            Size::NORMAL,
            Duration::ZERO,
        )
        .expect("a reachable upper or lower window");
        let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
        assert_eq!(contact.y, target_y);
        assert!((212..488).contains(&contact.x));
    }
}

#[test]
fn a_window_outside_the_scaled_limits_is_unavailable() {
    let feet = Point::new(200, 550);
    for (x, y) in [(721, 550), (180, 69), (180, 1000)] {
        let desktop = layout(vec![window(1, 100, 240, 550), window(2, x, x + 120, y)]);
        let support = desktop.support_at(feet).unwrap();
        assert!(
            Jump::new(
                &desktop,
                support.position,
                Some(support),
                Size::NORMAL,
                Duration::ZERO
            )
            .is_none()
        );
    }
}

#[test]
fn a_jump_moves_its_goal_past_the_projected_source_edge() {
    let desktop = layout(vec![window(1, 0, 250, 300), window(2, 250, 600, 400)]);
    let support = desktop.support_at(Point::new(100, 300)).unwrap();
    let mut jump = Jump::new(
        &desktop,
        support.position,
        Some(support),
        Size::NORMAL,
        Duration::ZERO,
    )
    .unwrap();
    // На высоте исходной опоры пройдено около 81,5% пути. Для x=283
    // лапы ещё на x=249, а для x=284 они выходят на x=250.
    let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
    assert_eq!(contact, Point::new(284, 400));
}

#[test]
fn an_adjoining_monitor_is_reachable_but_a_physical_gap_blocks_the_jump() {
    for gap in [0, 60] {
        let desktop = Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(500, 900), 850),
            vec![Monitor::new(
                Point::new(500 + gap, 0),
                Point::new(1200, 900),
                850,
            )],
            vec![
                window(1, 370, 480, 500),
                window(2, 540 + gap, 740 + gap, 530),
            ],
        );
        let support = desktop.support_at(Point::new(450, 500)).unwrap();
        let jump = Jump::new(
            &desktop,
            support.position,
            Some(support),
            Size::NORMAL,
            Duration::ZERO,
        );
        if gap == 0 {
            let contact = jump
                .unwrap()
                .advance(&desktop, Duration::from_secs(2))
                .unwrap()
                .0;
            assert_eq!(contact, Point::new(572, 530));
        } else {
            assert!(jump.is_none());
        }
    }
}

#[test]
fn a_jump_can_descend_to_an_adjoining_lower_monitor() {
    let desktop = Desktop::new(
        Monitor::new(Point::new(0, 0), Point::new(1000, 500), 500),
        vec![Monitor::new(
            Point::new(0, 500),
            Point::new(1000, 1050),
            1000,
        )],
        vec![window(1, 100, 220, 360), window(2, 260, 440, 680)],
    );
    let support = desktop.support_at(Point::new(190, 360)).unwrap();
    let mut jump = Jump::new(
        &desktop,
        support.position,
        Some(support),
        Size::NORMAL,
        Duration::ZERO,
    )
    .unwrap();
    let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
    assert_eq!(contact, Point::new(292, 680));
}

#[test]
fn a_long_rising_jump_bounds_screen_steps_and_holds_its_airborne_pose() {
    let desktop = layout(vec![window(1, 100, 240, 550), window(2, 628, 800, 395)]);
    let support = desktop.support_at(Point::new(200, 550)).unwrap();
    let mut jump = Jump::new(
        &desktop,
        support.position,
        Some(support),
        Size::NORMAL,
        Duration::ZERO,
    )
    .unwrap();
    let mut previous = 200;
    for milliseconds in (116..=580).step_by(16) {
        let point = jump.feet(Duration::from_millis(milliseconds));
        assert!((0..=14).contains(&(point.x - previous)));
        previous = point.x;
    }
    assert_eq!(
        jump.pose(Duration::from_millis(430)).pose,
        Pose::LedgeJumpTuck
    );
    let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
    assert_eq!(contact, Point::new(660, 395));
}

#[test]
fn the_same_horizontal_limit_scales_across_negative_screen_coordinates() {
    let desktop = layout(vec![window(1, -480, -250, 550), window(2, 556, 790, 550)]);
    let support = desktop.support_at(Point::new(-300, 550)).unwrap();
    let mut jump = Jump::new(
        &desktop,
        support.position,
        Some(support),
        Size::from_percent(200),
        Duration::ZERO,
    )
    .unwrap();
    let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
    assert_eq!(contact, Point::new(620, 550));
}

#[test]
fn random_window_choice_accepts_floor_takeoff_and_counts_split_spans_once() {
    let split =
        |left, right| Ledge::for_window(left, right, Point::new(70, 900), 360, WindowId::new(2));
    let desktop = layout(vec![
        split(70, 195),
        split(235, 360),
        window(4, 420, 560, 900),
    ]);
    let from = site(&desktop, 200, 1000);
    let choose = |entropy| random_food_site(&desktop, from, Size::NORMAL, entropy).unwrap();
    assert_eq!(choose(0).support.unwrap().id, WindowId::new(2));
    assert_eq!(choose(1).support.unwrap().id, WindowId::new(4));
    assert_eq!(choose(2).support.unwrap().id, WindowId::new(2));
    let Some(FoodStep::Jump(target)) = plan_food_route(&desktop, from, choose(1), Size::NORMAL)
    else {
        panic!("chosen window is reachable from the floor");
    };
    let mut jump = Jump::for_food(from.position, target, Size::NORMAL, Duration::ZERO).unwrap();
    let contact = jump.advance(&desktop, Duration::from_secs(2)).unwrap().0;
    assert_eq!(contact, Point::new(452, 900));
}

#[test]
fn a_selected_window_is_replanned_without_switching_to_a_closer_window() {
    let desktop = layout(vec![
        window(1, 100, 240, 550),
        window(2, 300, 440, 550),
        window(3, 500, 650, 550),
    ]);
    let from = site(&desktop, 200, 550);
    let goal = site(&desktop, 550, 550);
    let Some(FoodStep::Jump(target)) = plan_food_route(&desktop, from, goal, Size::NORMAL) else {
        panic!("chosen window is reachable from the current ledge");
    };
    let mut jump = Jump::for_food(from.position, target, Size::NORMAL, Duration::ZERO).unwrap();
    let moved = layout(vec![
        window(1, 100, 240, 550),
        window(2, 300, 440, 550),
        window(3, 550, 690, 530),
    ]);
    jump = jump
        .replan(&moved, from.support.unwrap(), Size::NORMAL, Duration::ZERO)
        .unwrap();
    let contact = jump.advance(&moved, Duration::from_secs(2)).unwrap().0;
    assert_eq!(moved.support_at(contact).unwrap().id, WindowId::new(3));
    assert_eq!(contact, Point::new(582, 530));
    let removed = layout(vec![window(1, 100, 240, 550), window(2, 300, 440, 550)]);
    assert!(
        jump.replan(
            &removed,
            from.support.unwrap(),
            Size::NORMAL,
            Duration::ZERO
        )
        .is_none()
    );
}
