use std::{
    cell::RefCell,
    io,
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};

use super::record;

const STALL: Duration = Duration::from_secs(5);

thread_local! {
    static SIGNAL: RefCell<Option<Arc<Signal>>> = const { RefCell::new(None) };
}

#[derive(Clone, Copy)]
enum Phase {
    Idle,
    Working {
        operation: &'static str,
        deadline: Instant,
    },
    Reported,
    Stop,
}

struct WatchState {
    phase: Phase,
    parked: bool,
}

struct Signal {
    state: Mutex<WatchState>,
    changed: Condvar,
    threshold: Duration,
}

impl Signal {
    fn lock(&self) -> MutexGuard<'_, WatchState> {
        self.state.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn replace(&self, phase: Phase) -> Phase {
        let mut state = self.lock();
        let old = std::mem::replace(&mut state.phase, phase);
        if matches!(phase, Phase::Stop) || (state.parked && matches!(phase, Phase::Working { .. }))
        {
            self.changed.notify_one();
        }
        old
    }

    fn working(&self, operation: &'static str) {
        self.replace(Phase::Working {
            operation,
            deadline: Instant::now() + self.threshold,
        });
    }

    fn watch(&self, report: impl Fn(&'static str)) {
        let mut state = self.lock();
        loop {
            match state.phase {
                Phase::Working {
                    operation,
                    deadline,
                } => {
                    let remaining = deadline.saturating_duration_since(Instant::now());
                    if remaining.is_zero() {
                        state.phase = Phase::Reported;
                        drop(state);
                        report(operation);
                        state = self.lock();
                    } else {
                        state = self
                            .changed
                            .wait_timeout(state, remaining)
                            .unwrap_or_else(|error| error.into_inner())
                            .0;
                    }
                }
                Phase::Idle | Phase::Reported => {
                    state.parked = true;
                    state = self
                        .changed
                        .wait(state)
                        .unwrap_or_else(|error| error.into_inner());
                    state.parked = false;
                }
                Phase::Stop => return,
            }
        }
    }
}

/// Наблюдает за работой текущего GUI-потока, пока существует этот владелец.
pub(in crate::windows) struct Watchdog(Arc<Signal>);

impl Watchdog {
    /// Запускает поток наблюдения без периодического опроса в простое.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания потока.
    pub(in crate::windows) fn start() -> io::Result<Self> {
        Self::spawn(STALL, |operation| {
            record(format_args!("STALL {operation} threshold_ms=5000"));
        })
    }

    fn spawn(
        threshold: Duration,
        report: impl Fn(&'static str) + Send + 'static,
    ) -> io::Result<Self> {
        let signal = Arc::new(Signal {
            state: Mutex::new(WatchState {
                phase: Phase::Idle,
                parked: false,
            }),
            changed: Condvar::new(),
            threshold,
        });
        let worker = Arc::clone(&signal);
        thread::Builder::new()
            .name("CargoPets diagnostics".into())
            .spawn(move || worker.watch(report))?;
        SIGNAL.set(Some(Arc::clone(&signal)));
        Ok(Self(signal))
    }
}

impl Drop for Watchdog {
    fn drop(&mut self) {
        SIGNAL.set(None);
        self.0.replace(Phase::Stop);
    }
}

/// Начинает отсчёт времени для именованной операции на текущем потоке.
pub(in crate::windows) fn working(operation: &'static str) {
    SIGNAL.with_borrow(|signal| {
        if let Some(signal) = signal {
            signal.working(operation);
        }
    });
}

/// Приостанавливает отсчёт на время ожидания Windows или ответа пользователя.
pub(in crate::windows) fn while_waiting<T>(wait: impl FnOnce() -> T) -> T {
    struct Resume(Option<&'static str>);

    impl Drop for Resume {
        fn drop(&mut self) {
            if let Some(operation) = self.0 {
                working(operation);
            }
        }
    }

    let _resume = Resume(SIGNAL.with_borrow(
        |signal| match signal.as_ref()?.replace(Phase::Idle) {
            Phase::Working { operation, .. } => Some(operation),
            Phase::Idle | Phase::Reported | Phase::Stop => None,
        },
    ));
    wait()
}

#[cfg(test)]
mod tests;
