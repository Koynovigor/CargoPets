#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod pet;
#[cfg(windows)]
mod windows;

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    return match windows::run().and_then(|exit| match exit {
        windows::Exit::Close => Ok(()),
        windows::Exit::Restart => {
            std::process::Command::new(std::env::current_exe()?).spawn()?;
            Ok(())
        }
    }) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            windows::show_error(&error);
            std::process::ExitCode::FAILURE
        }
    };

    #[cfg(not(windows))]
    {
        eprintln!("CargoPets запускается только в Windows.");
        std::process::ExitCode::FAILURE
    }
}
