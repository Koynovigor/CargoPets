use std::{
    fmt,
    fs::OpenOptions,
    io::{self, Read, Seek, SeekFrom, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    sync::{Mutex, TryLockError},
    time::{Duration, Instant, SystemTime},
};

use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

const REPEAT_DELAY: Duration = Duration::from_secs(30);
const MAX_RECENT: usize = 16;
const FILE: &str = "CargoPets.log";
const PREVIOUS: &str = "CargoPets.log.1";

/// Журнал с ограничением размера файлов и повторов одного события.
pub(super) struct Journal {
    directory: PathBuf,
    limit: u64,
    recent: Mutex<Vec<(String, Instant)>>,
}

impl Journal {
    /// Настраивает каталог и предел одного файла, откладывая открытие до первого события.
    pub(super) fn new(directory: &Path, limit: u64) -> Self {
        Self {
            directory: directory.to_owned(),
            limit,
            recent: Mutex::new(Vec::new()),
        }
    }

    /// Записывает одну строку и сохраняет предыдущий файл при заполнении.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если файл недоступен или строка превышает лимит журнала.
    pub(super) fn record(
        &self,
        event: fmt::Arguments<'_>,
        now: Instant,
        timestamp: SystemTime,
    ) -> io::Result<()> {
        // Аварийному обработчику нельзя ждать поток, в котором уже идёт запись.
        let mut recent = match self.recent.try_lock() {
            Ok(recent) => recent,
            Err(TryLockError::Poisoned(error)) => error.into_inner(),
            Err(TryLockError::WouldBlock) => return Ok(()),
        };
        let event = event.to_string();
        recent.retain(|(_, last)| now.saturating_duration_since(*last) < REPEAT_DELAY);
        if recent.iter().any(|(previous, _)| *previous == event) {
            return Ok(());
        }
        let millis = timestamp
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let line = format!("{millis} v{} {event}\n", env!("CARGOPETS_APP_VERSION"));
        let length = line.len() as u64;
        if length > self.limit {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }

        // Windows исключает второго писателя на время проверки размера, ротации и записи.
        let mut current = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .share_mode(FILE_SHARE_READ)
            .open(self.directory.join(FILE))?;
        let used = current.metadata()?.len();
        if used.saturating_add(length) > self.limit {
            let mut previous = OpenOptions::new()
                .create(true)
                .truncate(true)
                .write(true)
                .share_mode(FILE_SHARE_READ)
                .open(self.directory.join(PREVIOUS))?;
            current.seek(SeekFrom::Start(used.saturating_sub(self.limit)))?;
            io::copy(&mut (&mut current).take(self.limit), &mut previous)?;
            current.set_len(0)?;
        }
        current.seek(SeekFrom::End(0))?;
        current.write_all(line.as_bytes())?;

        if recent.len() == MAX_RECENT {
            recent.remove(0);
        }
        recent.push((event, now));
        Ok(())
    }
}

#[cfg(test)]
mod tests;
