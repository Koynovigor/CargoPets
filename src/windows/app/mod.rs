mod license;
mod window;

use std::{
    collections::hash_map::RandomState,
    hash::BuildHasher,
    io,
    time::{Duration, Instant},
};

use windows_sys::Win32::{
    Foundation::HWND,
    Globalization::GetUserDefaultUILanguage,
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        WindowsAndMessaging::{
            DispatchMessageW, GetSystemMetrics, MSG, SM_CXDRAG, SM_CYDRAG, SW_HIDE,
            SW_SHOWNOACTIVATE, ShowWindow, TranslateMessage, WM_INPUT, WM_POINTERDOWN,
            WM_POINTERLEAVE, WM_POINTERUP, WM_POINTERUPDATE, WM_QUIT,
        },
    },
};

use crate::{
    pet::{
        Action, Desktop, Frame, Pet, PetCommand, Point, ReactionInterval, ReminderSettings, Size,
        Speech,
    },
    text::{self, Locale, resource},
};

use super::{
    CANCEL_PRESS,
    art::Surface,
    autostart,
    brand::IconVariant,
    desktop,
    diagnostics::{self, watchdog},
    frame_clock::FrameClock,
    last_error,
    menu::{ActivityCommand, Content, Event, Panel, Settings},
    pointer,
    preferences::{self, BreakPreferences},
    props, show_error, speech,
    tray::{self, ReminderDelivery, Tray},
    update,
    usage::{self, UsageInput},
};
use license::LicenseWindow;
use window::{OPEN_MAIN, Window, open_running_app, starting_position, update_frame};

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
    let mut language = preferences::load_language();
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
    let mut saved_size = preferences::load_size();
    let origin = starting_position(saved_size)?;
    let mut surface = Surface::new()?;
    let mut character = preferences::load_character();
    surface.set_character(character);
    let window = Window::new(origin, saved_size)?;
    let hwnd = window.0;
    let epoch = Instant::now();
    let mut usage_input = UsageInput::new(hwnd)?;
    let mut prop_layers = props::Layers::new()?;
    let _watch = desktop::Watch::new(hwnd)?;

    // SAFETY: GetSystemMetrics принимает идентификаторы метрик Win32 без указателей.
    let threshold = unsafe {
        Point::new(
            GetSystemMetrics(SM_CXDRAG).max(1),
            GetSystemMetrics(SM_CYDRAG).max(1),
        )
    };

    let seed = RandomState::new().hash_one(0u8);
    let mut pet = Pet::with_seed(origin, threshold, saved_size, desktop::snapshot()?, seed);
    let mut reaction_interval = preferences::load_reaction_interval();
    let mut breaks = BreakPreferences::load();
    for (kind, settings) in Speech::ALL.into_iter().zip(breaks.reminders) {
        pet.update(Action::SetReminder(kind, settings), Duration::ZERO);
    }
    pet.update(
        Action::SetInactivityPause(breaks.inactivity_limit()),
        Duration::ZERO,
    );
    pet.update(
        Action::SetReactionInterval(reaction_interval),
        Duration::ZERO,
    );
    if let Some(action) = usage_input.ensure_session(Duration::ZERO) {
        pet.update(action, Duration::ZERO);
    }
    let initial = pet.view(Duration::ZERO);
    let mut shown = initial.frame;
    surface.show(hwnd, shown)?;
    // SAFETY: Окно принадлежит текущему потоку и содержит первый готовый кадр.
    unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
    let mut icon_variant = preferences::load_icon();
    let mut tray = Tray::new(hwnd, icon_variant)?;
    let mut frame_clock = FrameClock::new()?;
    frame_clock.set_needed(initial.needs_timer)?;
    let mut visible = true;
    let mut panel: Option<Panel> = None;
    let mut bubble = None;
    let mut reminder_delivery = ReminderDelivery::default();
    let mut menu_open = false;
    let mut updater = update::Updater::default();
    let mut startup_check = updater
        .activate(hwnd)
        .inspect_err(|error| diagnostics::failure("update.startup-worker", error))
        .is_ok();
    let mut announce_update = false;
    let mut app = if open_settings {
        Some(Panel::open_main(
            hwnd,
            shown,
            Content::Settings(settings(
                shown.size,
                reaction_interval,
                breaks,
                language,
                character,
                visible,
                updater.status(),
            )),
            icon_variant,
        )?)
    } else {
        None
    };
    let mut license: Option<LicenseWindow> = None;

    loop {
        watchdog::working("application.event");
        if announce_update && visible && panel.is_none() {
            announce_update = false;
            panel = Panel::open_update_notice(hwnd, shown, icon_variant)
                .inspect_err(|error| diagnostics::failure("update.notice", error))
                .ok();
        }
        let has_usage_changes = usage_input.has_pending();
        if menu_open != panel.is_some() {
            menu_open = panel.is_some();
            let now = apply_pending_usage(&mut pet, &mut usage_input, epoch);
            pet.update(Action::MenuOpen(menu_open), now);
        }
        let deadline = pet.wake_at().and_then(|at| epoch.checked_add(at));
        let message = if has_usage_changes {
            None
        } else {
            frame_clock.next(deadline)?
        };
        let action = if let Some(message) = message {
            if message.message == WM_QUIT {
                persist_size(shown.size, &mut saved_size);
                return Ok(Exit::Close);
            }
            if license
                .as_ref()
                .is_some_and(|window| window.dismiss_on_escape(&message))
            {
                continue;
            }
            if panel
                .as_mut()
                .is_some_and(|active| active.advance_transition(&message, Instant::now()))
            {
                continue;
            }

            let app_event = app
                .as_mut()
                .and_then(|window| window.event(&message).map(|event| (window, event)));
            let from_app = app_event.is_some();
            let event = app_event.or_else(|| {
                panel
                    .as_mut()
                    .and_then(|window| window.event(&message).map(|event| (window, event)))
            });
            let action = if let Some((active, event)) = event {
                match event {
                    Event::Resize(size) => Action::Resize(size),
                    Event::CommitSize(size) => {
                        persist_size(size, &mut saved_size);
                        Action::Resize(size)
                    }
                    Event::SetReactionInterval(next) => {
                        if next == reaction_interval {
                            continue;
                        }
                        reaction_interval = next;
                        if let Err(error) = preferences::save_reaction_interval(next) {
                            show_error("settings.reaction-interval", &error);
                        }
                        Action::SetReactionInterval(next)
                    }
                    Event::SetReminderInterval(kind, _) | Event::SetReminderEnabled(kind, _) => {
                        let index = match kind {
                            Speech::Stretch => 0,
                            Speech::RestEyes => 1,
                        };
                        let previous = breaks.reminders[index];
                        let next = match event {
                            Event::SetReminderInterval(_, minutes) => {
                                ReminderSettings::new(previous.enabled, minutes)
                            }
                            Event::SetReminderEnabled(_, enabled) => {
                                ReminderSettings::new(enabled, previous.minutes())
                            }
                            _ => unreachable!(),
                        };
                        if next == previous {
                            continue;
                        }
                        if let Err(error) = preferences::save_reminder(kind, next) {
                            active.set_reminder_enabled(kind, previous.enabled);
                            active.set_reminder_interval(kind, previous.minutes());
                            show_error("settings.reminder", &error);
                            continue;
                        }
                        breaks.reminders[index] = next;
                        if previous.enabled != next.enabled {
                            active.set_reminder_enabled(kind, next.enabled);
                        }
                        Action::SetReminder(kind, next)
                    }
                    Event::SetInactivityTimeout(timeout) => {
                        if timeout == breaks.inactivity {
                            continue;
                        }
                        if let Err(error) = preferences::save_inactivity(timeout) {
                            active.set_inactivity(breaks.inactivity);
                            show_error("settings.inactivity", &error);
                            continue;
                        }
                        breaks.inactivity = timeout;
                        Action::SetInactivityPause(breaks.inactivity_limit())
                    }
                    Event::SetInactivityPause(enabled) => {
                        if enabled == breaks.inactivity_pause {
                            continue;
                        }
                        if let Err(error) = preferences::save_inactivity_pause(enabled) {
                            active.set_inactivity_pause(breaks.inactivity_pause);
                            show_error("settings.inactivity-pause", &error);
                            continue;
                        }
                        breaks.inactivity_pause = enabled;
                        active.set_inactivity_pause(enabled);
                        Action::SetInactivityPause(breaks.inactivity_limit())
                    }
                    Event::SetNotifications(enabled) => {
                        if enabled == breaks.notifications {
                            continue;
                        }
                        if let Err(error) = preferences::save_notifications(enabled) {
                            active.set_notifications(breaks.notifications);
                            show_error("settings.notifications", &error);
                            continue;
                        }
                        breaks.notifications = enabled;
                        continue;
                    }
                    Event::SetCharacter(choice) => {
                        if choice == character {
                            continue;
                        }
                        if let Err(error) = preferences::save_character(choice) {
                            show_error("settings.appearance", &error);
                            continue;
                        }
                        character = choice;
                        active.set_character(choice);
                        surface.set_character(choice);
                        if visible {
                            surface.show(hwnd, shown)?;
                        }
                        bubble = None;
                        Action::Tick
                    }
                    Event::SetLanguage(choice) => {
                        if choice == language {
                            continue;
                        }
                        if let Err(error) = preferences::save_language(choice) {
                            active.set_language(language);
                            show_error("settings.language", &error);
                            continue;
                        }
                        language = choice;
                        apply_language(language);
                        let updated = active.relocalize_main(
                            settings(
                                shown.size,
                                reaction_interval,
                                breaks,
                                language,
                                character,
                                visible,
                                updater.status(),
                            ),
                            icon_variant,
                        );
                        panel = None;
                        if let Err(error) = updated {
                            license = None;
                            app = None;
                            show_error("settings.language-layout", &error);
                        }
                        Action::Tick
                    }
                    Event::OpenLicense => {
                        if let Some(window) = &license {
                            window.show();
                        } else {
                            match LicenseWindow::open(message.hwnd) {
                                Ok(window) => license = Some(window),
                                Err(error) => show_error("settings.license", &error),
                            }
                        }
                        continue;
                    }
                    Event::ToggleIcon => {
                        let next = icon_variant.other();
                        if let Err(error) = tray.set_icon(next) {
                            show_error("tray.icon", &error);
                            continue;
                        }
                        icon_variant = next;
                        let updated = active.set_icon(next);
                        if let Err(error) = preferences::save_icon(next).and(updated) {
                            show_error("settings.icon", &error);
                        }
                        continue;
                    }
                    Event::Update => {
                        announce_update = false;
                        let changed = updater.activate(hwnd);
                        if let Err(error) = changed.and_then(|()| {
                            sync_update_status(app.as_ref(), panel.as_ref(), updater.status())
                        }) {
                            show_error("update.command", &error);
                        }
                        continue;
                    }
                    Event::ToggleVisibility => {
                        if !from_app {
                            panel = None;
                        }
                        persist_size(shown.size, &mut saved_size);
                        if visible && !tray.is_ready() {
                            tray.register();
                            if !tray.is_ready() {
                                show_error(
                                    "tray.registration",
                                    &io::Error::other(resource!(ERROR_TRAY_UNAVAILABLE)),
                                );
                                continue;
                            }
                        }
                        Action::SetVisible(!visible)
                    }
                    Event::Dismiss => {
                        if from_app {
                            license = None;
                            app = None;
                        } else {
                            panel = None;
                        }
                        persist_size(shown.size, &mut saved_size);
                        continue;
                    }
                    Event::ToggleAutostart => {
                        match autostart::is_enabled().and_then(|enabled| {
                            autostart::set_enabled(!enabled)?;
                            Ok(!enabled)
                        }) {
                            Ok(enabled) => active.set_autostart(enabled),
                            Err(error) => show_error("settings.autostart", &error),
                        }
                        continue;
                    }
                    Event::Reveal | Event::OpenApp => {
                        panel = None;
                        persist_size(shown.size, &mut saved_size);
                        let reveal = matches!(event, Event::Reveal);
                        show_main(
                            &mut app,
                            hwnd,
                            shown,
                            Content::Settings(settings(
                                shown.size,
                                reaction_interval,
                                breaks,
                                language,
                                character,
                                visible,
                                updater.status(),
                            )),
                            icon_variant,
                        );
                        if reveal {
                            Action::SetVisible(true)
                        } else {
                            Action::Cancel
                        }
                    }
                    Event::OpenSettings => {
                        let content = Content::QuickSettings { size: shown.size };
                        if let Err(error) = active.replace(content, icon_variant) {
                            panel = None;
                            show_error("menu.quick-settings", &error);
                        }
                        Action::Cancel
                    }
                    Event::OpenActivities => {
                        if let Err(error) = active.replace(Content::Activities, icon_variant) {
                            panel = None;
                            show_error("menu.activities", &error);
                        }
                        Action::Cancel
                    }
                    Event::Activity(ActivityCommand::Sleep) => {
                        panel = None;
                        Action::Command(PetCommand::Sleep)
                    }
                    Event::Activity(ActivityCommand::Feed) => {
                        panel = None;
                        Action::Command(PetCommand::Feed)
                    }
                    Event::Activity(ActivityCommand::WindowJump) => {
                        panel = None;
                        Action::Command(PetCommand::WindowJump)
                    }
                    Event::Activity(ActivityCommand::FoodHunt) => {
                        if !pet.can_hunt_food(epoch.elapsed()) {
                            if let Err(error) =
                                active.set_activity_status(resource!(FOOD_UNAVAILABLE))
                            {
                                show_error("menu.activity-status", &error);
                            }
                            Action::Cancel
                        } else {
                            panel = None;
                            Action::Command(PetCommand::FoodHunt)
                        }
                    }
                    Event::Restart | Event::Close => {
                        persist_size(shown.size, &mut saved_size);
                        return Ok(if matches!(event, Event::Restart) {
                            Exit::Restart
                        } else {
                            Exit::Close
                        });
                    }
                }
            } else if let Some(event) = tray.event(&message) {
                match event {
                    tray::Event::Reveal => {
                        if panel.take().is_some() {
                            persist_size(shown.size, &mut saved_size);
                        }
                        Action::SetVisible(true)
                    }
                    tray::Event::CommandMenu(cursor) => {
                        if panel.is_some() {
                            persist_size(shown.size, &mut saved_size);
                        }
                        open_panel(
                            &mut panel,
                            hwnd,
                            cursor,
                            Content::Tray { visible },
                            icon_variant,
                        );
                        Action::Cancel
                    }
                }
            } else if message.hwnd != hwnd && !prop_layers.contains(message.hwnd) {
                if ![panel.as_ref(), app.as_ref()]
                    .into_iter()
                    .flatten()
                    .any(|window| window.handle_navigation(&message))
                {
                    dispatch(&message);
                }
                continue;
            } else {
                match message.message {
                    CANCEL_PRESS => Action::Cancel,
                    OPEN_MAIN => {
                        if panel.take().is_some() {
                            persist_size(shown.size, &mut saved_size);
                        }
                        show_main(
                            &mut app,
                            hwnd,
                            shown,
                            Content::Settings(settings(
                                shown.size,
                                reaction_interval,
                                breaks,
                                language,
                                character,
                                visible,
                                updater.status(),
                            )),
                            icon_variant,
                        );
                        Action::SetVisible(true)
                    }
                    update::FINISHED => {
                        let automatic = std::mem::take(&mut startup_check);
                        let checking = updater.status() == update::Status::Checking;
                        match updater.complete() {
                            Ok(true) => {
                                persist_size(shown.size, &mut saved_size);
                                return Ok(Exit::Close);
                            }
                            Ok(false)
                                if checking && updater.status() == update::Status::Available =>
                            {
                                announce_update = !automatic || open_settings;
                            }
                            Err(error) if !automatic => show_error("update.result", &error),
                            _ => {}
                        }
                        if let Err(error) =
                            sync_update_status(app.as_ref(), panel.as_ref(), updater.status())
                        {
                            show_error("update.button", &error);
                        }
                        continue;
                    }
                    WM_INPUT => {
                        // Передаём сообщение оконной процедуре для освобождения данных Win32.
                        dispatch(&message);
                        let now = apply_pending_usage(&mut pet, &mut usage_input, epoch);
                        if let Some(action) = usage_input.ensure_session(now) {
                            pet.update(action, now);
                        }
                        let now = apply_pending_usage(&mut pet, &mut usage_input, epoch);
                        pet.update(Action::UserInput, now);
                        continue;
                    }
                    usage::CHANGED => Action::Tick,
                    desktop::CHANGED => {
                        desktop::acknowledge();
                        if !visible {
                            continue;
                        }
                        let Some(desktop) = refresh_desktop() else {
                            continue;
                        };
                        Action::SetDesktop(desktop)
                    }
                    tray::RECREATE => {
                        tray.register();
                        desktop::invalidate();
                        if !visible && !tray.is_ready() {
                            Action::SetVisible(true)
                        } else {
                            continue;
                        }
                    }
                    WM_POINTERDOWN | WM_POINTERLEAVE | WM_POINTERUPDATE | WM_POINTERUP => {
                        match pointer::action(&message) {
                            Some(pointer::Input::Pet(action)) => {
                                if panel.is_some() && matches!(action, Action::Hover(_)) {
                                    continue;
                                }
                                if matches!(action, Action::Press(_)) && panel.take().is_some() {
                                    persist_size(shown.size, &mut saved_size);
                                }
                                action
                            }
                            Some(pointer::Input::Menu) => {
                                if panel.is_some() {
                                    persist_size(shown.size, &mut saved_size);
                                }
                                open_pet_menu(&mut panel, hwnd, shown, icon_variant);
                                Action::Cancel
                            }
                            None => continue,
                        }
                    }
                    _ => {
                        dispatch(&message);
                        continue;
                    }
                }
            };
            if let Action::Resize(size) = &action {
                let other = if from_app { &panel } else { &app };
                if let Some(other) = other {
                    other.set_size(*size);
                }
            }
            action
        } else {
            Action::Tick
        };

        let now = apply_pending_usage(&mut pet, &mut usage_input, epoch);
        let now = if pet.wake_at().is_some_and(|due| now >= due) {
            update_due_usage(&mut pet, &mut usage_input, epoch)
        } else {
            now
        };
        if menu_open != panel.is_some() {
            menu_open = panel.is_some();
            pet.update(Action::MenuOpen(menu_open), now);
        }
        if !visible
            && matches!(action, Action::SetVisible(true))
            && let Some(desktop) = refresh_desktop()
        {
            pet.update(Action::SetDesktop(desktop), now);
        }
        let desktop_changed = matches!(action, Action::SetDesktop(_));
        pet.update(action, now);
        let view = pet.view(now);
        watchdog::working("desktop.render");
        if view.visible && visible {
            update_frame(hwnd, &mut surface, shown, view.frame)?;
        } else if view.visible {
            surface.show(hwnd, view.frame)?;
            // SAFETY: hwnd принадлежит текущему потоку и содержит готовый кадр.
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        } else if visible {
            // SAFETY: Скрытие сохраняет окно, которому принадлежит значок в трее.
            unsafe { ShowWindow(hwnd, SW_HIDE) };
        }
        prop_layers.show(hwnd, &mut surface, view.props)?;
        if view.visible != visible
            && let Some(app) = &app
        {
            app.set_visibility(view.visible);
        }
        if let Some(active) = &mut panel
            && !active.follow(view.frame, desktop_changed)?
        {
            panel = None;
            persist_size(view.frame.size, &mut saved_size);
        }
        speech::Bubble::sync(
            &mut bubble,
            hwnd,
            &mut surface,
            view.frame,
            view.speech.map(|(kind, _)| kind.text()),
            panel.as_ref().map(Panel::placement),
            desktop_changed,
        )?;
        if let Some(kind) = reminder_delivery.next(view.speech, breaks.notifications)
            && let Err(error) = tray.notify_reminder(kind)
        {
            diagnostics::failure("tray.reminder", &error);
        }
        visible = view.visible;
        shown = view.frame;
        frame_clock.set_needed(view.needs_timer)?;
    }
}

fn show_main(
    app: &mut Option<Panel>,
    pet: HWND,
    frame: Frame,
    content: Content,
    variant: IconVariant,
) {
    if let Some(window) = app {
        window.activate();
    } else {
        match Panel::open_main(pet, frame, content, variant) {
            Ok(window) => *app = Some(window),
            Err(error) => show_error("settings.window", &error),
        }
    }
}

fn sync_update_status(
    app: Option<&Panel>,
    panel: Option<&Panel>,
    status: update::Status,
) -> io::Result<()> {
    for window in [app, panel].into_iter().flatten() {
        window.set_update_status(status)?;
    }
    Ok(())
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

fn dispatch(message: &MSG) {
    // SAFETY: MSG получено из очереди Win32 и живёт до конца обоих вызовов.
    unsafe {
        TranslateMessage(message);
        DispatchMessageW(message);
    }
}

fn settings(
    size: Size,
    reaction_interval: ReactionInterval,
    breaks: BreakPreferences,
    language: Option<Locale>,
    character: crate::windows::plush::Character,
    visible: bool,
    update: update::Status,
) -> Settings {
    Settings {
        character,
        size,
        reaction_interval,
        reminders: breaks.reminders,
        inactivity_timeout: breaks.inactivity,
        inactivity_pause: breaks.inactivity_pause,
        notifications: breaks.notifications,
        language,
        autostart: autostart::is_enabled()
            .inspect_err(|error| diagnostics::failure("settings.read-autostart", error))
            .ok(),
        visible,
        update,
    }
}

fn apply_language(language: Option<Locale>) {
    text::set_locale(language.or(text::BUILD_LOCALE).unwrap_or_else(|| {
        // SAFETY: Windows возвращает числовой LANGID без дополнительных аргументов.
        Locale::from_windows_language_id(unsafe { GetUserDefaultUILanguage() })
    }));
}

fn open_pet_menu(panel: &mut Option<Panel>, owner: HWND, frame: Frame, variant: IconVariant) {
    *panel = None;
    match Panel::open_for_pet(owner, frame, variant) {
        Ok(opened) => *panel = Some(opened),
        Err(error) => show_error("menu.pet", &error),
    }
}

fn open_panel(
    panel: &mut Option<Panel>,
    hwnd: HWND,
    cursor: Point,
    content: Content,
    variant: IconVariant,
) {
    *panel = None;
    match Panel::open(hwnd, cursor, content, variant) {
        Ok(opened) => *panel = Some(opened),
        Err(error) => show_error("menu.tray", &error),
    }
}

fn persist_size(size: Size, saved: &mut Size) {
    if size != *saved {
        match preferences::save_size(size) {
            Ok(()) => *saved = size,
            Err(error) => show_error("settings.size", &error),
        }
    }
}

#[cfg(test)]
mod tests;
