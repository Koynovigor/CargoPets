use std::{
    collections::hash_map::RandomState,
    env, fs,
    hash::BuildHasher,
    io,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{self, Command, Stdio},
    sync::mpsc::{self, Receiver},
    thread,
};

use windows_sys::Win32::{
    Foundation::HWND,
    System::Threading::CREATE_NO_WINDOW,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

use crate::text::resource;

const SETUP_FILE: &str = "CargoPets-Setup-x64.exe";
const MAX_SETUP_BYTES: u64 = 64 * 1024 * 1024;
const WORKER: &str = include_str!("update.ps1");

/// Сообщение окна о готовом результате фоновой операции.
pub(super) const FINISHED: u32 = WM_APP + 7;

/// Состояние кнопки обновления в настройках.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Status {
    /// Можно запросить последнюю версию.
    #[default]
    Check,
    /// Выполняется запрос сведений о релизе.
    Checking,
    /// Установленная версия актуальна, повторный запрос доступен.
    Current,
    /// Есть более новый релиз с установщиком.
    Available,
    /// Выполняется скачивание и проверка установщика.
    Downloading,
}

/// Хранит результат проверки между открытиями меню и выполняет одну операцию за раз.
#[derive(Default)]
pub(super) struct Updater {
    status: Status,
    release: Option<Release>,
    pending: Option<Receiver<io::Result<Finished>>>,
}

impl Updater {
    /// Возвращает состояние кнопки для открытой или новой панели.
    pub(super) fn status(&self) -> Status {
        self.status
    }

    /// Запускает проверку или скачивание по нажатию кнопки.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если не удалось создать фоновый поток.
    pub(super) fn activate(&mut self, window: HWND) -> io::Result<()> {
        if self.pending.is_some() {
            return Ok(());
        }
        let release = self.release.clone();
        let status = if release.is_some() {
            Status::Downloading
        } else {
            Status::Checking
        };
        let (sender, receiver) = mpsc::channel();
        let window = window as usize;
        thread::Builder::new().spawn(move || {
            let result = match release {
                Some(release) => Downloaded::fetch(&release).map(Finished::Downloaded),
                None => check().map(Finished::Checked),
            };
            if sender.send(result).is_ok() {
                // SAFETY: Сообщение не передаёт указателей на данные и адресовано окну приложения.
                unsafe { PostMessageW(window as HWND, FINISHED, 0, 0) };
            }
        })?;
        self.pending = Some(receiver);
        self.status = status;
        Ok(())
    }

    /// Применяет результат операции и запрашивает выход, если процесс установки готов ждать закрытия.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку проверки релиза, скачивания или запуска процесса установки.
    pub(super) fn complete(&mut self) -> io::Result<bool> {
        let Some(result) = self
            .pending
            .as_ref()
            .and_then(|pending| pending.try_recv().ok())
        else {
            return Ok(false);
        };
        self.pending = None;
        let operation = if self.status == Status::Checking {
            self.status = Status::Check;
            resource!(ERROR_UPDATE_CHECK)
        } else {
            self.status = Status::Available;
            resource!(ERROR_UPDATE_INSTALL)
        };
        match result.map_err(|error| context(operation, error))? {
            Finished::Checked(release) => {
                self.status = if release.is_some() {
                    Status::Available
                } else {
                    Status::Current
                };
                self.release = release;
                Ok(false)
            }
            Finished::Downloaded(download) => {
                download
                    .install()
                    .map_err(|error| context(operation, error))?;
                Ok(true)
            }
        }
    }
}

enum Finished {
    Checked(Option<Release>),
    Downloaded(Downloaded),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Release {
    tag: String,
    digest: String,
    size: u64,
}

fn check() -> io::Result<Option<Release>> {
    let output = run_worker(&mut worker("check", WORKER)?)?;
    newer_release(&output, env!("CARGOPETS_APP_VERSION"))
}

fn newer_release(output: &str, current: &str) -> io::Result<Option<Release>> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, resource!(ERROR_UPDATE_METADATA));
    let mut lines = output.trim().lines();
    let Some(tag) = lines.next() else {
        return Ok(None);
    };
    let latest = tag
        .strip_prefix('v')
        .and_then(version)
        .ok_or_else(&invalid)?;
    if latest <= version(current).ok_or_else(&invalid)? {
        return Ok(None);
    }
    let digest = lines
        .next()
        .and_then(|line| line.strip_prefix("sha256:"))
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or_else(&invalid)?;
    let size = lines
        .next()
        .and_then(|line| line.parse::<u64>().ok())
        .filter(|size| (1..=MAX_SETUP_BYTES).contains(size))
        .ok_or_else(&invalid)?;
    if lines.next().is_some() {
        return Err(invalid());
    }
    Ok(Some(Release {
        tag: tag.to_owned(),
        digest: digest.to_owned(),
        size,
    }))
}

fn version(text: &str) -> Option<[u16; 3]> {
    let mut result = [0; 3];
    let mut fields = text.splitn(3, '.');
    for number in &mut result {
        let field = fields.next()?;
        if !field.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        *number = field.parse().ok()?;
    }
    Some(result)
}

struct Downloaded {
    folder: PathBuf,
    application: PathBuf,
    release: Release,
    handed_off: bool,
}

impl Downloaded {
    fn fetch(release: &Release) -> io::Result<Self> {
        let application = env::current_exe()?;
        if !application
            .file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("CargoPets.exe"))
        {
            return Err(io::Error::other(resource!(ERROR_UPDATE_LOCATION)));
        }
        let folder = env::temp_dir().join(format!(
            "CargoPets-update-{}-{:016x}",
            process::id(),
            RandomState::new().hash_one(())
        ));
        fs::create_dir(&folder)?;
        let download = Self {
            folder,
            application,
            release: release.clone(),
            handed_off: false,
        };
        run_worker(&mut download.command("download")?)?;
        Ok(download)
    }

    fn command(&self, operation: &str) -> io::Result<Command> {
        let mut command = worker(operation, WORKER)?;
        command
            .env("CARGOPETS_UPDATE_FILE", self.folder.join(SETUP_FILE))
            .env("CARGOPETS_UPDATE_APP", &self.application)
            .env("CARGOPETS_UPDATE_TAG", &self.release.tag)
            .env("CARGOPETS_UPDATE_HASH", &self.release.digest)
            .env("CARGOPETS_UPDATE_SIZE", self.release.size.to_string())
            .env("CARGOPETS_UPDATE_PID", process::id().to_string());
        Ok(command)
    }

    fn install(mut self) -> io::Result<()> {
        self.command("install")?
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        self.handed_off = true;
        Ok(())
    }
}

impl Drop for Downloaded {
    fn drop(&mut self) {
        if !self.handed_off {
            let _ = fs::remove_file(self.folder.join(SETUP_FILE));
            let _ = fs::remove_dir(&self.folder);
        }
    }
}

fn worker(operation: &str, script: &str) -> io::Result<Command> {
    let system_root =
        env::var_os("SystemRoot").ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let mut command = Command::new(
        PathBuf::from(system_root).join("System32/WindowsPowerShell/v1.0/powershell.exe"),
    );
    command
        .creation_flags(CREATE_NO_WINDOW)
        .env_remove("PSModulePath")
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            script,
        ])
        .stdin(Stdio::null())
        .env("CARGOPETS_UPDATE_OPERATION", operation)
        .env("CARGOPETS_UPDATE_TITLE", resource!(APP_NAME))
        .env(
            "CARGOPETS_UPDATE_INTEGRITY_ERROR",
            resource!(ERROR_UPDATE_INTEGRITY),
        )
        .env(
            "CARGOPETS_UPDATE_INSTALL_ERROR",
            resource!(ERROR_UPDATE_INSTALL),
        )
        .env("CARGOPETS_UPDATE_WAIT_ERROR", resource!(ERROR_UPDATE_WAIT));
    Ok(command)
}

fn run_worker(command: &mut Command) -> io::Result<String> {
    let output = command.output()?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        return Err(io::Error::other(if detail.trim().is_empty() {
            output.status.to_string()
        } else {
            detail.trim().to_owned()
        }));
    }
    String::from_utf8(output.stdout).map_err(io::Error::other)
}

fn context(operation: &str, error: io::Error) -> io::Error {
    io::Error::other(format!(
        resource!(ERROR_OPERATION),
        operation = operation,
        error = error
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIGEST: &str = "345142cbfdc58dd009efc87fe199c404926551260acaafd2e4d12617bdbbcc63";

    #[test]
    fn github_response_offers_the_installer_for_the_latest_release() {
        let fixture = r#"
function Invoke-RestMethod {
    [pscustomobject]@{
        tag_name = 'v1.2.3'
        assets = @(
            [pscustomobject]@{ name = 'CargoPets-windows-x64.zip'; size = 42; digest = 'sha256:ignored' },
            [pscustomobject]@{ name = 'CargoPets-Setup-x64.exe'; size = 8642; digest = 'sha256:345142cbfdc58dd009efc87fe199c404926551260acaafd2e4d12617bdbbcc63' }
        )
    }
}
"#;
        let script = format!("{fixture}\n{WORKER}");
        let output = run_worker(&mut worker("check", &script).unwrap()).unwrap();
        let update = newer_release(&output, "1.2.2").unwrap().unwrap();
        assert_eq!(update.tag, "v1.2.3");
        assert_eq!(update.size, 8642);
        assert_eq!(update.digest, DIGEST);
    }

    #[test]
    fn download_accepts_only_the_expected_checksum() {
        let source = env::current_exe().unwrap();
        let certutil =
            PathBuf::from(env::var_os("SystemRoot").unwrap()).join("System32/certutil.exe");
        let hashed = Command::new(certutil)
            .creation_flags(CREATE_NO_WINDOW)
            .arg("-hashfile")
            .arg(&source)
            .arg("SHA256")
            .output()
            .unwrap();
        assert!(hashed.status.success());
        let hash = String::from_utf8_lossy(&hashed.stdout);
        let digest = hash
            .lines()
            .map(str::trim)
            .find(|line| line.len() == 64 && line.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .unwrap();
        let folder = env::temp_dir().join(format!(
            "CargoPets-test-{:016x}",
            RandomState::new().hash_one(())
        ));
        fs::create_dir(&folder).unwrap();
        let fixture = r#"
function Invoke-WebRequest {
    param([switch]$UseBasicParsing, $TimeoutSec, $UserAgent, $Uri, $OutFile)
    Copy-Item -LiteralPath $env:CARGOPETS_TEST_SOURCE -Destination $OutFile
}
"#;
        let script = format!("{fixture}\n{WORKER}");
        let mut command = worker("download", &script).unwrap();
        command
            .env("CARGOPETS_TEST_SOURCE", &source)
            .env("CARGOPETS_UPDATE_FILE", folder.join(SETUP_FILE))
            .env(
                "CARGOPETS_UPDATE_TAG",
                concat!("v", env!("CARGOPETS_APP_VERSION")),
            )
            .env(
                "CARGOPETS_UPDATE_SIZE",
                fs::metadata(source).unwrap().len().to_string(),
            )
            .env("CARGOPETS_UPDATE_PID", process::id().to_string())
            .env("CARGOPETS_UPDATE_HASH", digest)
            .env(
                "CARGOPETS_UPDATE_INTEGRITY_ERROR",
                "fixture checksum mismatch",
            );
        run_worker(&mut command).unwrap();
        assert!(folder.join(SETUP_FILE).is_file());
        fs::remove_file(folder.join(SETUP_FILE)).unwrap();

        command.env("CARGOPETS_UPDATE_HASH", "0".repeat(64));
        let result = run_worker(&mut command);
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("fixture checksum mismatch")
        );
        assert!(!folder.exists());
    }

    #[test]
    fn latest_release_compares_numeric_version_components() {
        let response = format!("v1.10.0\r\nsha256:{DIGEST}\r\n1000\r\n");
        assert_eq!(
            newer_release(&response, "1.9.3").unwrap(),
            Some(Release {
                tag: "v1.10.0".into(),
                digest: DIGEST.into(),
                size: 1000,
            })
        );
        assert_eq!(newer_release(&response, "1.10.0").unwrap(), None);
        assert_eq!(newer_release(&response, "2.0.0").unwrap(), None);
        assert_eq!(newer_release("", "1.0.0").unwrap(), None);
    }

    #[test]
    fn newer_release_requires_a_stable_tag_and_installer_checksum() {
        for response in [
            "v2.0.0-beta".to_owned(),
            "v2.0.0\nsha256:123\n1000".to_owned(),
            format!("v2.0.0\nsha256:{DIGEST}\n70000000"),
            format!("v65536.0.0\nsha256:{DIGEST}\n1000"),
        ] {
            assert_eq!(
                newer_release(&response, "1.0.0").unwrap_err().kind(),
                io::ErrorKind::InvalidData
            );
        }
    }
}
