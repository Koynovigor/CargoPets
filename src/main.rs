#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(any(windows, test))]
mod pet;
mod text;
#[cfg(windows)]
mod windows;

fn main() -> std::process::ExitCode {
    #[cfg(windows)]
    {
        windows::init_diagnostics();
        let result = match windows::run() {
            Ok(windows::Exit::Close) => Ok(()),
            Ok(windows::Exit::Restart) => std::env::current_exe()
                .and_then(|exe| std::process::Command::new(exe).spawn())
                .map(|_| ())
                .map_err(|error| ("application.restart", error)),
            Err(error) => Err(("application.run", error)),
        };
        match result {
            Ok(()) => std::process::ExitCode::SUCCESS,
            Err((context, error)) => {
                windows::show_error(context, &error);
                std::process::ExitCode::FAILURE
            }
        }
    }

    #[cfg(not(windows))]
    {
        eprintln!("{}", text::resource!(UNSUPPORTED_PLATFORM));
        std::process::ExitCode::FAILURE
    }
}
