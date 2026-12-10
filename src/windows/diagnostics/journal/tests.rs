use std::{
    fs,
    process::Command,
    ptr::null,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, UNIX_EPOCH},
};

use super::*;
use crate::windows::diagnostics::{JOURNAL, failure, init};

use windows_sys::Win32::System::Diagnostics::Debug::{
    RaiseException, SEM_NOGPFAULTERRORBOX, SetErrorMode,
};

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        loop {
            let path = std::env::temp_dir().join(format!(
                "cargopets-journal-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => panic!("could not create isolated journal directory: {error}"),
            }
        }
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        for file in ["CargoPets.log", "CargoPets.log.1"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[test]
fn an_error_is_written_once_and_can_be_read_after_reopening_the_journal() {
    let dir = TestDirectory::new();
    let log = Journal::new(&dir.0, 1024);
    assert!(!dir.0.join("CargoPets.log").exists());
    let instant = Instant::now();
    let timestamp = UNIX_EPOCH + Duration::from_secs(12);
    let event = || format_args!("ERROR desktop.snapshot code=5");
    log.record(event(), instant, timestamp).unwrap();
    log.record(event(), instant + Duration::from_secs(1), timestamp)
        .unwrap();
    drop(log);
    let content = fs::read_to_string(dir.0.join("CargoPets.log")).unwrap();
    let lines: Vec<_> = content.lines().collect();
    assert_eq!(lines.len(), 1);
    assert!(lines[0].starts_with("12000 "));
    assert!(lines[0].ends_with("ERROR desktop.snapshot code=5"));
}

#[test]
fn rotation_keeps_the_latest_records_in_two_bounded_files() {
    let dir = TestDirectory::new();
    let log = Journal::new(&dir.0, 128);
    let instant = Instant::now();
    for event in 0..10 {
        log.record(
            format_args!("ERROR rendering event={event:02} {}", "x".repeat(55)),
            instant,
            UNIX_EPOCH,
        )
        .unwrap();
    }
    let current = fs::read_to_string(dir.0.join("CargoPets.log")).unwrap();
    let previous = fs::read_to_string(dir.0.join("CargoPets.log.1")).unwrap();
    assert!(current.len() <= 128 && previous.len() <= 128);
    assert!(current.contains("event=09"));
    assert!(previous.contains("event=08"));
    assert!(!previous.contains("event=00"));
    assert_eq!(fs::read_dir(&dir.0).unwrap().count(), 2);
}

#[test]
fn a_faulting_process_leaves_diagnostics_without_its_panic_payload() {
    const CHILD: &str = "CARGOPETS_TEST_CRASH_KIND";
    const DIRECTORY: &str = "CARGOPETS_TEST_CRASH_DIRECTORY";
    const PRIVATE: &str = "synthetic-fault-payload";
    if let Some(kind) = std::env::var_os(CHILD) {
        let directory = PathBuf::from(std::env::var_os(DIRECTORY).unwrap());
        JOURNAL.set(Journal::new(&directory, 4096)).ok().unwrap();
        init();
        failure(
            "test.error",
            &io::Error::new(io::ErrorKind::PermissionDenied, PRIVATE),
        );
        if kind == "panic" {
            panic!("{PRIVATE}");
        }
        // SAFETY: Дочерний тест завершится контролируемым системным исключением без отчёта WER.
        unsafe {
            SetErrorMode(SEM_NOGPFAULTERRORBOX);
            RaiseException(0xE2454347, 1, 0, null());
        }
        return;
    }

    for (kind, expected) in [
        ("panic", "PANIC tests.rs:"),
        ("native", "CRASH windows.exception code=0xE2454347"),
    ] {
        let dir = TestDirectory::new();
        let result = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "windows::diagnostics::journal::tests::a_faulting_process_leaves_diagnostics_without_its_panic_payload",
            ])
            .env(CHILD, kind)
            .env(DIRECTORY, &dir.0)
            .output()
            .unwrap();
        assert!(!result.status.success());
        let log = fs::read_to_string(dir.0.join("CargoPets.log")).unwrap();
        assert!(log.contains("ERROR test.error kind=PermissionDenied"));
        assert!(log.contains(expected), "{log}");
        assert!(!log.contains(PRIVATE), "{log}");
    }
}
