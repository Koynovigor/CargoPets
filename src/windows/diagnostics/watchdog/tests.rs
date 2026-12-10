use std::sync::mpsc;

use super::*;

#[test]
fn a_stall_is_reported_once_and_the_next_active_operation_is_monitored() {
    let (send, receive) = mpsc::channel();
    let watchdog = Watchdog::spawn(Duration::ZERO, move |operation| {
        send.send(operation).unwrap();
    })
    .unwrap();

    working("desktop.snapshot");
    assert_eq!(
        receive.recv_timeout(Duration::from_secs(2)).unwrap(),
        "desktop.snapshot"
    );
    while_waiting(|| assert!(receive.try_recv().is_err()));
    working("render");
    assert_eq!(
        receive.recv_timeout(Duration::from_secs(2)).unwrap(),
        "render"
    );
    drop(watchdog);
}
