use std::time::Duration;

use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

use crate::{pet::Season, text::resource};

/// Местная дата, ближайшая граница суток и сохранённый выбор пользователя.
pub(super) struct Calendar {
    /// Срок следующей проверки даты по монотонным часам.
    pub(super) next_day: Duration,
    /// Разрешение сезонных действий, сохраняемое и вне сезона.
    pub(super) enabled: bool,
    available: Option<Season>,
}

impl Calendar {
    /// Снимает показания местных часов при запуске, смене времени и наступлении полуночи.
    pub(super) fn read(enabled: bool, now: Duration) -> Self {
        let mut local = SYSTEMTIME::default();
        // SAFETY: GetLocalTime заполняет доступную для записи структуру текущего потока.
        unsafe { GetLocalTime(&mut local) };
        Self::from_local(enabled, now, local)
    }

    fn from_local(enabled: bool, now: Duration, local: SYSTEMTIME) -> Self {
        let seconds = u64::from(local.wHour) * 3600
            + u64::from(local.wMinute) * 60
            + u64::from(local.wSecond);
        let elapsed =
            Duration::from_secs(seconds) + Duration::from_millis(u64::from(local.wMilliseconds));
        let next_day = now.saturating_add(
            Duration::from_secs(86400)
                .saturating_sub(elapsed)
                .max(Duration::from_millis(1)),
        );
        Self {
            enabled,
            next_day,
            available: Season::local(local.wYear, local.wMonth, local.wDay, next_day),
        }
    }

    /// Возвращает состояние флажка, если он доступен в эту дату.
    pub(super) fn checkbox(&self) -> Option<bool> {
        self.available.map(|_| self.enabled)
    }

    /// Возвращает действующий сезон для модели.
    pub(super) fn active(&self) -> Option<Season> {
        self.available.filter(|_| self.enabled)
    }

    /// Год команды в меню, если праздничные события разрешены.
    pub(super) fn year(&self) -> Option<u16> {
        self.active().map(|s| s.year)
    }
}

/// Формирует короткую реплику, опуская полные дни и часы, когда их уже не осталось.
pub(super) fn countdown(left: Duration) -> String {
    let total = left.as_secs() / 60;
    let minutes = total % 60;
    let hours = total / 60 % 24;
    match total {
        0 => resource!(COUNTDOWN_SOON).to_owned(),
        1..60 => resource!(format COUNTDOWN_MINUTES, minutes = minutes),
        60..1440 => resource!(format COUNTDOWN_HOURS, hours = hours, minutes = minutes),
        _ => resource!(format COUNTDOWN, days = total / 1440, hours = hours, minutes = minutes),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_winter_checkbox_is_checked_in_a_new_profile_and_remembers_the_next_season() {
        use crate::pet::{Frame, Point, Pose, Size};
        use crate::windows::{
            app::{Panel, Profile, Window, preferences, update},
            menu::Content,
        };
        use windows_sys::{
            Win32::UI::{
                Controls::BST_CHECKED,
                Input::KeyboardAndMouse::GetActiveWindow,
                WindowsAndMessaging::{BM_GETCHECK, FindWindowExW, SendMessageW},
            },
            w,
        };
        let origin = Point::new(50, 300);
        let owner = Window::new(origin, Size::NORMAL).unwrap();
        let frame = Frame {
            origin,
            pose: Pose::Idle,
            blend: None,
            size: Size::NORMAL,
            mirrored: false,
        };
        let open = |year, month, day| {
            let date = SYSTEMTIME {
                wYear: year,
                wMonth: month,
                wDay: day,
                ..Default::default()
            };
            let calendar = Calendar::from_local(preferences::load_new_year(), Duration::ZERO, date);
            let profile = Profile::load(preferences::load_language());
            let content = Content::Settings(profile.settings(
                frame.size,
                calendar.checkbox(),
                true,
                update::Status::Check,
            ));
            let _panel = Panel::open_main(owner.0, frame, content, profile.icon).unwrap();
            // SAFETY: Проверяем дочернее окно только в открытой панели текущего потока.
            unsafe {
                let main = GetActiveWindow();
                assert!(!main.is_null());
                let button = FindWindowExW(
                    main,
                    std::ptr::null_mut(),
                    w!("BUTTON"),
                    resource!(wide NEW_YEAR_ENABLED),
                );
                (!button.is_null())
                    .then(|| SendMessageW(button, BM_GETCHECK, 0, 0) == BST_CHECKED as isize)
            }
        };
        assert_eq!(open(2026, 12, 15), Some(true));
        preferences::save_new_year(false).unwrap();
        assert_eq!(open(2027, 1, 15), Some(false));
        assert_eq!(open(2027, 1, 16), None);
        assert_eq!(open(2027, 12, 15), Some(false));
        preferences::save_new_year(true).unwrap();
        assert_eq!(open(2028, 1, 1), Some(true));
    }

    #[test]
    fn a_countdown_bubble_omits_empty_leading_units_in_the_last_day() {
        for (seconds, expected) in [
            (7 * 86400 + 2 * 3600 + 13 * 60, vec![7, 2, 13]),
            (86400, vec![1, 0, 0]),
            (86399, vec![23, 59]),
            (3600, vec![1, 0]),
            (3599, vec![59]),
            (60, vec![1]),
        ] {
            let message = countdown(Duration::from_secs(seconds));
            let units: Vec<u32> = message
                .split(|c: char| !c.is_ascii_digit())
                .filter_map(|s| s.parse().ok())
                .collect();
            assert_eq!(units, expected, "{message}");
        }
        assert_eq!(
            countdown(Duration::from_secs(59)),
            resource!(COUNTDOWN_SOON)
        );
    }

    #[test]
    fn the_last_millisecond_of_a_local_day_schedules_the_boundary_and_respects_opt_out() {
        let mut local = SYSTEMTIME {
            wYear: 2035,
            wMonth: 12,
            wDay: 14,
            wHour: 23,
            wMinute: 59,
            wSecond: 59,
            wMilliseconds: 999,
            ..Default::default()
        };
        let now = Duration::from_secs(100);
        let before = Calendar::from_local(true, now, local);
        assert_eq!(before.next_day, Duration::from_millis(100001));
        assert_eq!(before.checkbox(), None);
        local.wDay = 15;
        let muted = Calendar::from_local(false, now, local);
        assert_eq!(muted.checkbox(), Some(false));
        assert_eq!(muted.year(), None);
        assert_eq!(Calendar::from_local(true, now, local).year(), Some(2036));
    }
}
