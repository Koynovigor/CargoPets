mod activities;
mod food_hunt;
mod gesture;
mod movement;
mod new_year;
mod routine;

use std::time::Duration;

use super::{
    Action, Desktop, InactivityTimeout, Ledge, Monitor, Pet, PetCommand, Point, Pose,
    ReactionInterval, ReminderSettings, Size, Speech, WindowId,
};

fn at(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

fn desktop(ledges: Vec<Ledge>) -> Desktop {
    Desktop::new(
        Monitor::new(Point::new(-500, 0), Point::new(1200, 940), 900),
        Vec::new(),
        ledges,
    )
}

fn seated(origin: Point) -> Pet {
    let feet = Point::new(origin.x + 68, origin.y + 156);
    Pet::new(
        origin,
        Point::new(4, 4),
        Size::NORMAL,
        desktop(vec![Ledge::new(feet.x - 20, feet.x + 20, feet.y)]),
    )
}

fn top(id: u64, left: i32, right: i32, y: i32) -> Ledge {
    Ledge::for_window(left, right, Point::new(left, y), right, WindowId::new(id))
}
