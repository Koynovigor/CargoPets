mod journal;
/// Отслеживает длительные операции GUI-потока с паузой на время штатного ожидания.
pub(super) mod watchdog;

use std::{
    fmt, io, panic,
    path::Path,
    sync::OnceLock,
    time::{Instant, SystemTime},
};

use windows_sys::Win32::System::Diagnostics::Debug::{
    EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS, SetUnhandledExceptionFilter,
};

use crate::text::resource;

use journal::Journal;

const FILE_LIMIT: u64 = 128 * 1024;
static JOURNAL: OnceLock<Journal> = OnceLock::new();

/// Готовит локальную диагностику и устанавливает обработчики аварий процесса.
pub(crate) fn init() {
    if let Ok(executable) = std::env::current_exe()
        && let Some(directory) = executable.parent()
    {
        let _ = JOURNAL.set(Journal::new(directory, FILE_LIMIT));
    }

    let default_hook = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        if let Some(location) = info.location() {
            let file = Path::new(location.file())
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("unknown");
            record(format_args!("PANIC {file}:{}", location.line()));
        } else {
            record(format_args!("PANIC location=unknown"));
        }
        default_hook(info);
    }));
    // SAFETY: Обработчик статический, соблюдает ABI Windows и продолжает системную обработку.
    unsafe { SetUnhandledExceptionFilter(Some(native_exception)) };
}

unsafe extern "system" fn native_exception(exception: *const EXCEPTION_POINTERS) -> i32 {
    // SAFETY: Указатели принадлежат Windows и действительны на время вызова обработчика.
    if let Some(exception) = unsafe { exception.as_ref() }
        && let Some(details) = unsafe { exception.ExceptionRecord.as_ref() }
    {
        record(format_args!(
            "CRASH windows.exception code=0x{:08X}",
            details.ExceptionCode as u32
        ));
    }
    EXCEPTION_CONTINUE_SEARCH
}

/// Записывает вид ошибки, код ОС и известную операцию без произвольного текста ошибки.
pub(super) fn failure(context: &'static str, error: &io::Error) {
    if let Some(failure) = error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<Win32Failure>())
    {
        record(format_args!(
            "ERROR {context} operation={:?} kind={:?} code={:?}",
            failure.operation,
            failure.error.kind(),
            failure.error.raw_os_error(),
        ));
    } else {
        record(format_args!(
            "ERROR {context} kind={:?} code={:?}",
            error.kind(),
            error.raw_os_error(),
        ));
    }
}

fn record(event: fmt::Arguments<'_>) {
    if let Some(journal) = JOURNAL.get() {
        let _ = journal.record(event, Instant::now(), SystemTime::now());
    }
}

/// Сохраняет системный код и операцию Win32 для диалога и журнала.
#[derive(Debug)]
pub(super) struct Win32Failure {
    operation: &'static str,
    error: io::Error,
}

impl Win32Failure {
    /// Считывает последнюю системную ошибку текущего потока.
    pub(super) fn last(operation: &'static str) -> io::Error {
        Self::with_error(operation, io::Error::last_os_error())
    }

    /// Привязывает системную операцию к уже полученной ошибке, сохраняя её код.
    pub(super) fn with_error(operation: &'static str, error: io::Error) -> io::Error {
        io::Error::other(Self { operation, error })
    }
}

impl fmt::Display for Win32Failure {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        output.write_str(&resource!(
            format ERROR_OPERATION,
            operation = self.operation,
            error = self.error
        ))
    }
}

impl std::error::Error for Win32Failure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}
