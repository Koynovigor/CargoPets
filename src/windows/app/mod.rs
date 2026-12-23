//! Время жизни экземпляра, ожидание событий и передача снимков модели адаптеру.
mod calendar;
mod chimes;
mod commands;
mod license;
mod messages;
mod presentation;
mod profile;
mod window;

use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    io,
    time::{Duration, Instant},
};

use windows_sys::Win32::UI::{
    HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
    WindowsAndMessaging::{GetSystemMetrics, SM_CXDRAG, SM_CYDRAG},
};

use crate::{
    pet::{Action, Desktop, Pet, Point},
    text::resource,
};

use super::{
    autostart, desktop,
    diagnostics::{self, watchdog},
    frame_clock::FrameClock,
    last_error,
    menu::Panel,
    pointer, preferences,
    tray::{ReminderDelivery, Tray},
    update,
    usage::UsageInput,
};
use calendar::Calendar;
use license::LicenseWindow;
use presentation::Presentation;
use profile::{Profile, apply_language};
use window::{Window, open_running_app, starting_position};

/// Действие точки входа после закрытия ресурсов текущего экземпляра.
pub(crate) enum Exit {
    /// Обычное завершение.
    Close,
    /// Запуск новой копии после освобождения мьютекса сеанса.
    Restart,
}

/// Показывает питомца и при ручном запуске открывает настройки в текущем сеансе.
/// Повторный ручной запуск передаёт запрос работающему экземпляру.
///
/// # Errors
///
/// Возвращает ошибку, если Win32 или подготовка кадра препятствует работе окна.
pub(crate) fn run() -> io::Result<Exit> {
    let language = preferences::load_language();
    apply_language(language);
    let open_settings = autostart::opens_settings(std::env::args_os().nth(1).as_deref());
    let Some(_instance) = autostart::Instance::acquire()? else {
        if open_settings {
            open_running_app();
        }
        return Ok(Exit::Close);
    };
    if let Err(error) = autostart::migrate() {
        diagnostics::failure("settings.migrate-autostart", &error);
    }
    let _watchdog = watchdog::Watchdog::start()
        .inspect_err(|error| diagnostics::failure("watchdog.start", error))
        .ok();
    watchdog::working("application.start");
    // SAFETY: Контекст DPI устанавливается для текущего потока до создания окна.
    if unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) }.is_null()
    {
        return Err(last_error(resource!(OP_DPI_CONTEXT)));
    }
    pointer::enable()?;
    let profile = Profile::load(language);
    let origin = starting_position(profile.saved_size)?;
    let owner = Window::new(origin, profile.saved_size)?;
    let _watch = desktop::Watch::new(owner.0)?;
    Application::new(&owner, origin, profile, open_settings)?.run_loop()
}

// Дочерние окна закрываются до освобождения владельца и мьютекса сеанса в run.
#[derive(Default)]
struct Panels {
    license: Option<LicenseWindow>,
    main: Option<Panel>,
    popup: Option<Panel>,
}

struct Updates {
    worker: update::Updater,
    startup_check: bool,
    manual_launch: bool,
    announce: bool,
}

struct Application<'a> {
    owner: &'a Window,
    epoch: Instant,
    pet: Pet,
    profile: Profile,
    calendar: Calendar,
    panels: Panels,
    display: Presentation,
    tray: Tray,
    delivery: ReminderDelivery,
    updates: Updates,
    usage: UsageInput,
    clock: FrameClock,
    menu_open: bool,
}

enum Step {
    Wait,
    Apply(Action),
    RefreshCalendar,
    Exit(Exit),
}

impl<'a> Application<'a> {
    fn new(
        owner: &'a Window,
        origin: Point,
        profile: Profile,
        open_settings: bool,
    ) -> io::Result<Self> {
        let hwnd = owner.0;
        let epoch = Instant::now();
        let calendar = Calendar::read(preferences::load_new_year(), epoch.elapsed());
        let mut usage = UsageInput::new(hwnd)?;
        // SAFETY: GetSystemMetrics принимает идентификаторы метрик Win32 без указателей.
        let threshold = unsafe {
            Point::new(
                GetSystemMetrics(SM_CXDRAG).max(1),
                GetSystemMetrics(SM_CYDRAG).max(1),
            )
        };
        let seed = RandomState::new().hash_one(0u8);
        let mut pet = Pet::with_seed(
            origin,
            threshold,
            profile.saved_size,
            desktop::snapshot()?,
            seed,
        );
        profile.configure(&mut pet);
        if let Some(action) = usage.ensure_session(Duration::ZERO) {
            pet.update(action, Duration::ZERO);
        }
        pet.update(Action::SetSeason(calendar.active()), Duration::ZERO);
        let initial = pet.view(Duration::ZERO);
        let display = Presentation::new(hwnd, &initial, profile.character)?;
        let tray = Tray::new(hwnd, profile.icon)?;
        let mut clock = FrameClock::new()?;
        clock.set_needed(initial.needs_timer)?;

        let mut worker = update::Updater::default();
        let startup_check = worker
            .activate(hwnd)
            .inspect_err(|error| diagnostics::failure("update.startup-worker", error))
            .is_ok();
        let mut app = Self {
            owner,
            epoch,
            pet,
            profile,
            calendar,
            display,
            tray,
            clock,
            usage,
            panels: Panels::default(),
            delivery: ReminderDelivery::default(),
            updates: Updates {
                worker,
                startup_check,
                manual_launch: open_settings,
                announce: false,
            },
            menu_open: false,
        };
        if open_settings {
            app.panels.main = Some(app.open_main()?);
        }
        Ok(app)
    }

    fn run_loop(&mut self) -> io::Result<Exit> {
        loop {
            watchdog::working("application.event");
            match self.next_step()? {
                Step::Wait => continue,
                Step::Exit(exit) => {
                    self.profile.persist_size(self.display.frame.size);
                    return Ok(exit);
                }
                Step::RefreshCalendar => self.advance(Action::Tick, true)?,
                Step::Apply(action) => self.advance(action, false)?,
            }
        }
    }

    fn next_step(&mut self) -> io::Result<Step> {
        if self.updates.announce && self.display.solo_visible() && self.panels.popup.is_none() {
            self.updates.announce = false;
            self.panels.popup =
                Panel::open_update_notice(self.owner.0, self.display.frame, self.profile.icon)
                    .inspect_err(|error| diagnostics::failure("update.notice", error))
                    .ok();
        }
        let pending = self.usage.has_pending();
        if self.menu_open != self.panels.popup.is_some() {
            let now = apply_pending_usage(&mut self.pet, &mut self.usage, self.epoch);
            self.sync_menu(now);
        }
        if pending {
            return Ok(Step::RefreshCalendar);
        }
        let midnight = self.calendar.next_day;
        let deadline = self.pet.wake_at().map_or(midnight, |at| at.min(midnight));
        Ok(match self.clock.next(self.epoch.checked_add(deadline))? {
            Some(message) => self.route(&message),
            None => Step::Apply(Action::Tick),
        })
    }

    fn sync_menu(&mut self, now: Duration) {
        let open = self.panels.popup.is_some();
        if self.menu_open != open {
            self.menu_open = open;
            self.pet.update(Action::MenuOpen(open), now);
        }
    }

    fn advance(&mut self, action: Action, calendar_changed: bool) -> io::Result<()> {
        let mut now = apply_pending_usage(&mut self.pet, &mut self.usage, self.epoch);
        if self.pet.wake_at().is_some_and(|due| now >= due) {
            now = update_due_usage(&mut self.pet, &mut self.usage, self.epoch);
        }
        self.sync_menu(now);
        if !self.display.visible
            && matches!(action, Action::SetVisible(true))
            && let Some(desktop) = refresh_desktop()
        {
            self.pet.update(Action::SetDesktop(desktop), now);
        }
        if calendar_changed || now >= self.calendar.next_day {
            self.refresh_calendar(now)?;
        }
        let desktop_changed = matches!(action, Action::SetDesktop(_));
        self.pet.update(action, now);
        self.render(now, desktop_changed)
    }

    fn refresh_calendar(&mut self, now: Duration) -> io::Result<()> {
        let next = Calendar::read(self.calendar.enabled, now);
        let changed =
            next.checkbox() != self.calendar.checkbox() || next.year() != self.calendar.year();
        self.calendar = next;
        self.pet
            .update(Action::SetSeason(self.calendar.active()), now);
        if changed {
            self.close_popup();
            if let Some(main) = &self.panels.main {
                main.relocalize_main(self.settings(), self.profile.icon)?;
            }
        }
        Ok(())
    }

    fn render(&mut self, now: Duration, desktop_changed: bool) -> io::Result<()> {
        watchdog::working("desktop.render");
        let mut view = self.pet.view(now);
        let character = self.profile.character;
        if let Err(error) = self.display.decorate(&view, character) {
            diagnostics::failure("new-year.render", &error);
            self.pet.update(Action::EndScene, now);
            view = self.pet.view(now);
        }
        let visibility_changed = self.display.visible != view.visible;
        self.display.present(self.owner.0, &view, character)?;
        if visibility_changed && let Some(main) = &self.panels.main {
            main.set_visibility(view.visible);
        }
        if let Some(active) = &mut self.panels.popup
            && !active.follow(view.frame, desktop_changed)?
        {
            self.close_popup();
        }
        self.display.sync_bubble(
            self.owner.0,
            &view,
            self.panels.popup.as_ref().map(Panel::placement),
            desktop_changed,
        )?;
        if let Some(kind) = self
            .delivery
            .next(view.speech, self.profile.breaks.notifications)
            && let Err(error) = self.tray.notify_reminder(kind)
        {
            diagnostics::failure("tray.reminder", &error);
        }
        if view.scene.is_some() && view.needs_timer {
            self.clock
                .scene_frame(self.epoch.elapsed().saturating_sub(now))
        } else {
            self.clock.set_needed(view.needs_timer)
        }
    }
}

fn refresh_desktop() -> Option<Desktop> {
    watchdog::working("desktop.snapshot");
    desktop::snapshot()
        .inspect_err(|error| diagnostics::failure("desktop.snapshot", error))
        .ok()
}

fn apply_pending_usage(pet: &mut Pet, usage: &mut UsageInput, epoch: Instant) -> Duration {
    usage.apply_pending(epoch, |action, at| pet.update(action, at));
    epoch.elapsed()
}

fn update_due_usage(pet: &mut Pet, usage: &mut UsageInput, epoch: Instant) -> Duration {
    let input = usage.pending_input();
    let now = apply_pending_usage(pet, usage, epoch);
    if input {
        pet.update(Action::UserInput, now);
    }
    now
}

#[cfg(test)]
mod tests;
