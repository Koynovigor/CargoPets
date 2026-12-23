use std::{
    cell::{Cell, RefCell},
    io,
    ptr::{null, null_mut},
};

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::Gdi::{
            BeginPaint, DeleteObject, EndPaint, HFONT, InvalidateRect, PAINTSTRUCT,
            RDW_ALLCHILDREN, RDW_INVALIDATE, RDW_UPDATENOW, RedrawWindow, ScreenToClient,
        },
        System::SystemServices::SS_RIGHT,
        UI::{
            Accessibility::NotifyWinEvent,
            Controls::{BST_CHECKED, SetScrollInfo},
            Input::KeyboardAndMouse::{EnableWindow, GetFocus},
            Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
            WindowsAndMessaging::{
                BM_SETCHECK, BS_AUTOCHECKBOX, BS_MULTILINE, BeginDeferWindowPos, CB_ADDSTRING,
                CB_ERR, CB_SETCURSEL, CB_SETITEMDATA, CBS_DROPDOWNLIST, CBS_HASSTRINGS,
                CBS_OWNERDRAWFIXED, CHILDID_SELF, DeferWindowPos, EVENT_OBJECT_NAMECHANGE,
                EndDeferWindowPos, GWLP_USERDATA, GetClientRect, GetDlgItem, GetScrollInfo,
                GetWindowRect, IsChild, MINMAXINFO, OBJID_CLIENT, SB_BOTTOM, SB_CTL, SB_LINEDOWN,
                SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBPOSITION, SB_THUMBTRACK, SB_TOP,
                SBS_VERT, SCROLLINFO, SIF_ALL, SIF_DISABLENOSCROLL, SWP_NOACTIVATE, SWP_NOREDRAW,
                SWP_NOZORDER, SendMessageW, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
                WM_DPICHANGED, WM_GETMINMAXINFO, WM_MOUSEWHEEL, WM_NCDESTROY, WM_PAINT,
                WM_PRINTCLIENT, WM_SETFONT, WM_SIZE, WM_VSCROLL, WS_DISABLED, WS_TABSTOP,
                WS_VSCROLL,
            },
        },
    },
    w,
};

use crate::{
    pet::{InactivityTimeout, ReactionInterval, ReminderSettings, Size, Speech},
    text::{Locale, resource, wide},
    windows::{brand::IconVariant, diagnostics, plush::Character, update::Status as UpdateStatus},
};

use super::{
    AUTOSTART, ICON_BUTTON, Layout, Slider, UPDATE_BUTTON, VISIBILITY,
    contents::{autostart_text, create_slider, visibility_text},
    design, icon_button_text, last_error, main_extent, update_button_enabled, update_button_text,
};

/// Предпочтительный размер клиентской области в логических пикселях.
pub(super) const INITIAL_SIZE: [i32; 2] = [816, 712];
const MIN_SIZE: [i32; 2] = [360, 280];
const INSET: i32 = 20;
const GAP: i32 = 24;
const ROW: i32 = 36;
const SLIDER_HEIGHT: i32 = 38;
const COMBO_HEIGHT: i32 = 240;
const CONTROL_BOUNDS: [i32; 4] = [0, 0, 1, 1];

/// Заголовок в цветном блоке приложения.
pub(super) const TITLE: i32 = 50;
/// Описание в цветном блоке приложения.
pub(super) const DESCRIPTION: i32 = 51;
const PET_SECTION: i32 = 52;
const REMINDERS_SECTION: i32 = 53;
const APP_SECTION: i32 = 54;
const SIZE_LABEL: i32 = 55;
const REACTION_LABEL: i32 = 56;
const STRETCH_HEADING: i32 = 57;
const EYES_HEADING: i32 = 58;
const LANGUAGE_LABEL: i32 = 59;
/// Выпадающий список выбора языка.
pub(super) const LANGUAGE: i32 = 60;
/// Кнопка открытия условий лицензии.
pub(super) const LICENSE: i32 = 61;
/// Флажок напоминания о разминке.
pub(super) const STRETCH_TOGGLE: i32 = 62;
/// Флажок напоминания о зарядке для глаз.
pub(super) const EYES_TOGGLE: i32 = 63;
/// Ползунок и значение интервала разминки.
pub(super) const STRETCH_IDS: (i32, i32) = (64, 65);
/// Ползунок и значение интервала зарядки для глаз.
pub(super) const EYES_IDS: (i32, i32) = (66, 67);
const INACTIVITY_LABEL: i32 = 68;
/// Ползунок и значение времени до паузы.
pub(super) const INACTIVITY_IDS: (i32, i32) = (69, 70);
/// Флажок уведомлений Windows.
pub(super) const NOTIFICATIONS: i32 = 71;
/// Вертикальная полоса основного окна, общая для всех языков.
pub(super) const SCROLLBAR: i32 = 72;
/// Флажок паузы напоминаний при отсутствии ввода.
pub(super) const INACTIVITY_TOGGLE: i32 = 73;
/// Флажок новогодних действий, видимый только в сезон.
pub(super) const NEW_YEAR: i32 = 74;
const PET_FIRST: i32 = 80;
const TILE_HEIGHT: i32 = 60;
const TILE_GAP: i32 = 6;

/// Находит вариант по идентификатору кнопки миниатюры.
pub(super) fn character(id: i32) -> Option<Character> {
    Character::ALL
        .get(id.checked_sub(PET_FIRST)? as usize)
        .copied()
}

/// Синхронизирует выделение без переноса фокуса.
pub(super) fn select_character(parent: HWND, selected: Character) {
    for (index, kind) in Character::ALL.into_iter().enumerate() {
        // SAFETY: В пользовательском поле кнопки храним только числовой флаг выбора.
        unsafe {
            let button = GetDlgItem(parent, PET_FIRST + index as i32);
            if !button.is_null() {
                let value = isize::from(selected == kind);
                if SetWindowLongPtrW(button, GWLP_USERDATA, value) != value {
                    let caption = if kind == selected {
                        resource!(format PET_SELECTED, number = index + 1)
                    } else {
                        resource!(format PET_CHOICE, number = index + 1)
                    };
                    if SetWindowTextW(button, wide(&caption).as_ptr()) == 0 {
                        diagnostics::failure(
                            "settings.pet-label",
                            &last_error(resource!(ERROR_PANEL_UPDATE)),
                        );
                    } else {
                        NotifyWinEvent(
                            EVENT_OBJECT_NAMECHANGE,
                            button,
                            OBJID_CLIENT,
                            CHILDID_SELF as i32,
                        );
                    }
                    InvalidateRect(button, null(), 0);
                }
            }
        }
    }
}

/// Перерисовывает миниатюры при изменении праздничного оформления.
pub(super) fn refresh_characters(parent: HWND) {
    for index in 0..Character::ALL.len() {
        // SAFETY: Дочерние кнопки созданы в потоке этой панели.
        unsafe {
            let button = GetDlgItem(parent, PET_FIRST + index as i32);
            if !button.is_null() {
                InvalidateRect(button, null(), 0);
            }
        }
    }
}

const SCROLLBAR_WIDTH: i32 = 18;

/// Параметры, отображаемые в основном окне.
pub(in crate::windows) struct Settings {
    /// Оформление активного питомца.
    pub(in crate::windows) character: Character,
    /// Значение общего флажка в сезон или отсутствие вне сезона.
    pub(in crate::windows) new_year: Option<bool>,
    /// Текущий масштаб питомца.
    pub(in crate::windows) size: Size,
    /// Период анимаций питомца.
    pub(in crate::windows) reaction_interval: ReactionInterval,
    /// Настройки разминки и зарядки для глаз в порядке `Speech::ALL`.
    pub(in crate::windows) reminders: [ReminderSettings; 2],
    /// Время отсутствия ввода до приостановки отсчёта.
    pub(in crate::windows) inactivity_timeout: InactivityTimeout,
    /// Используется ли пауза напоминаний при отсутствии ввода.
    pub(in crate::windows) inactivity_pause: bool,
    /// Отправка системного уведомления вместе с облачком питомца.
    pub(in crate::windows) notifications: bool,
    /// Выбранный язык или использование языка Windows.
    pub(in crate::windows) language: Option<Locale>,
    /// Состояние автозапуска, если он доступен.
    pub(in crate::windows) autostart: Option<bool>,
    /// Видимость питомца на рабочем столе.
    pub(in crate::windows) visible: bool,
    /// Состояние проверки или установки обновления.
    pub(in crate::windows) update: UpdateStatus,
}

/// Создаёт элементы основного окна в порядке клавиатурной навигации.
///
/// # Errors
///
/// Возвращает ошибку создания или настройки элемента основного окна.
pub(super) fn install(
    layout: &Layout,
    settings: Settings,
    variant: IconVariant,
) -> io::Result<HWND> {
    let label = |text: &str, id| layout.label(text, id, 0, CONTROL_BOUNDS);
    label(resource!(APP_NAME), TITLE)?;
    label(resource!(MAIN_DESCRIPTION), DESCRIPTION)?;
    label(resource!(SECTION_PET), PET_SECTION)?;
    label(resource!(PET_SIZE), SIZE_LABEL)?;
    let focus = labeled_slider(layout, Slider::Size, settings.size.percent(), true)?;
    label(resource!(REACTION_INTERVAL), REACTION_LABEL)?;
    labeled_slider(
        layout,
        Slider::ReactionInterval,
        settings.reaction_interval.minutes(),
        true,
    )?;
    layout.button(icon_button_text(variant), ICON_BUTTON, 0, CONTROL_BOUNDS)?;
    layout.button(
        visibility_text(settings.visible),
        VISIBILITY,
        0,
        CONTROL_BOUNDS,
    )?;
    for index in 0..Character::ALL.len() {
        layout.button(
            &resource!(format PET_CHOICE, number = index + 1),
            PET_FIRST + index as i32,
            0,
            CONTROL_BOUNDS,
        )?;
    }
    select_character(layout.parent, settings.character);
    if let Some(enabled) = settings.new_year {
        checkbox(layout, resource!(NEW_YEAR_ENABLED), NEW_YEAR, enabled)?;
    }
    label(resource!(SECTION_REMINDERS), REMINDERS_SECTION)?;
    for (kind, reminder) in Speech::ALL.into_iter().zip(settings.reminders) {
        let (heading, toggle, title, caption) = match kind {
            Speech::Stretch => (
                STRETCH_HEADING,
                STRETCH_TOGGLE,
                resource!(REMINDER_STRETCH_TITLE),
                resource!(REMINDER_STRETCH_ENABLED),
            ),
            Speech::RestEyes => (
                EYES_HEADING,
                EYES_TOGGLE,
                resource!(REMINDER_EYES_TITLE),
                resource!(REMINDER_EYES_ENABLED),
            ),
        };
        checkbox(layout, caption, toggle, reminder.enabled)?;
        label(title, heading)?;
        labeled_slider(
            layout,
            Slider::Reminder(kind),
            reminder.minutes(),
            reminder.enabled,
        )?;
    }
    checkbox(
        layout,
        resource!(INACTIVITY_PAUSE),
        INACTIVITY_TOGGLE,
        settings.inactivity_pause,
    )?;
    label(resource!(INACTIVITY_TIMEOUT), INACTIVITY_LABEL)?;
    labeled_slider(
        layout,
        Slider::Inactivity,
        settings.inactivity_timeout.minutes(),
        settings.inactivity_pause,
    )?;
    checkbox(
        layout,
        resource!(SYSTEM_NOTIFICATIONS),
        NOTIFICATIONS,
        settings.notifications,
    )?;
    label(resource!(SECTION_APP), APP_SECTION)?;
    label(resource!(LANGUAGE), LANGUAGE_LABEL)?;
    language_picker(layout, settings.language)?;
    for (text, id, enabled) in [
        (
            autostart_text(settings.autostart),
            AUTOSTART,
            settings.autostart.is_some(),
        ),
        (
            update_button_text(settings.update),
            UPDATE_BUTTON,
            update_button_enabled(settings.update),
        ),
        (resource!(LICENSE_LINK), LICENSE, true),
    ] {
        layout.button(
            text,
            id,
            if enabled { 0 } else { WS_DISABLED },
            CONTROL_BOUNDS,
        )?;
    }
    // SAFETY: Родитель принадлежит текущему потоку, поиск проводится по идентификатору.
    if unsafe { GetDlgItem(layout.parent, SCROLLBAR) }.is_null() {
        let bar = layout.child(
            w!("SCROLLBAR"),
            "",
            SCROLLBAR,
            SBS_VERT as u32,
            CONTROL_BOUNDS,
        )?;
        super::scroll_skin::attach(bar)?;
    }
    Ok(focus)
}

fn checkbox(layout: &Layout, caption: &str, id: i32, enabled: bool) -> io::Result<()> {
    let check = layout.child(
        w!("BUTTON"),
        caption,
        id,
        WS_TABSTOP | BS_AUTOCHECKBOX as u32 | BS_MULTILINE as u32,
        CONTROL_BOUNDS,
    )?;
    super::check_skin::attach(check)?;
    // SAFETY: Флажок принадлежит текущему потоку и получает числовое значение.
    unsafe {
        SendMessageW(
            check,
            BM_SETCHECK,
            usize::from(enabled) * BST_CHECKED as usize,
            0,
        );
    }
    Ok(())
}

fn labeled_slider(layout: &Layout, slider: Slider, value: u32, enabled: bool) -> io::Result<HWND> {
    let control = create_slider(layout, slider, value, CONTROL_BOUNDS)?;
    layout.label(
        &slider.value_text(value),
        slider.ids().1,
        SS_RIGHT,
        CONTROL_BOUNDS,
    )?;
    if !enabled {
        // SAFETY: Ползунок создан в текущем потоке и связан со своим флажком.
        unsafe { EnableWindow(control, 0) };
    }
    Ok(control)
}

fn language_picker(layout: &Layout, selected: Option<Locale>) -> io::Result<()> {
    let combo = layout.child(
        w!("COMBOBOX"),
        "",
        LANGUAGE,
        WS_TABSTOP | WS_VSCROLL | (CBS_DROPDOWNLIST | CBS_HASSTRINGS | CBS_OWNERDRAWFIXED) as u32,
        CONTROL_BOUNDS,
    )?;
    super::combo_skin::attach(combo)?;
    for lang in std::iter::once(None).chain(Locale::ALL.into_iter().map(Some)) {
        let name = wide(lang.map_or(resource!(LANGUAGE_SYSTEM), Locale::native_name));
        // SAFETY: Строка копируется выпадающим списком во время синхронного сообщения.
        unsafe {
            let index = SendMessageW(combo, CB_ADDSTRING, 0, name.as_ptr() as LPARAM);
            if index < 0
                || SendMessageW(
                    combo,
                    CB_SETITEMDATA,
                    index as WPARAM,
                    lang.map_or(0, Locale::code) as LPARAM,
                ) == CB_ERR as isize
            {
                return Err(io::Error::other(resource!(OP_PANEL_CHILD_CREATE)));
            }
            if selected == lang {
                SendMessageW(combo, CB_SETCURSEL, index as WPARAM, 0);
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct LayoutBounds {
    client_width: i32,
    edge: i32,
    width: i32,
    hero_height: i32,
    description_height: i32,
    pet: [i32; 3],
    reaction_height: i32,
    new_year_height: i32,
    reminders: [i32; 3],
    reminder_rows: [[i32; 2]; 2],
    inactivity_toggle_height: i32,
    inactivity_height: i32,
    notification_height: i32,
    app_y: i32,
    columns: bool,
}

impl LayoutBounds {
    fn new(
        client_width: i32,
        dpi: u32,
        measure: &design::Measure,
        font: HFONT,
        seasonal: bool,
    ) -> Self {
        let logical_width = client_width * 96 / dpi as i32;
        let width = (logical_width - 2 * INSET).clamp(280, 1024);
        let edge = (logical_width - width) / 2;
        let columns = width >= 688;
        let left = if columns { (width - GAP) / 2 } else { width };
        let right = if columns { width - left - GAP } else { width };
        let wrapped = |text, width: i32, minimum| {
            let pixels = measure.wrapped_height(font, text, design::scale(width, dpi));
            ((pixels.max(0) as u32 * 96).div_ceil(dpi) as i32 + 3).max(minimum)
        };

        let description_height = wrapped(resource!(MAIN_DESCRIPTION), width - 108, 38);
        let hero_height = 104.max(66 + description_height);
        let body = hero_height + 36;
        let reaction_height = wrapped(resource!(REACTION_INTERVAL), left - 72, 26);
        let new_year_height = if seasonal {
            wrapped(resource!(NEW_YEAR_ENABLED), left - 26, 29)
        } else {
            0
        };
        let pet_bottom =
            body + 242 + reaction_height + 2 * (TILE_HEIGHT + TILE_GAP) + new_year_height;
        let reminder_y = if columns { body } else { pet_bottom + GAP };
        let reminder_x = if columns { edge + left + GAP } else { edge };
        let reminder_rows = [
            (
                resource!(REMINDER_STRETCH_TITLE),
                resource!(REMINDER_STRETCH_ENABLED),
            ),
            (
                resource!(REMINDER_EYES_TITLE),
                resource!(REMINDER_EYES_ENABLED),
            ),
        ]
        .map(|(title, toggle)| {
            [
                wrapped(title, right - 130, 23),
                wrapped(toggle, right - 26, 29),
            ]
        });
        let inactivity_toggle_height = wrapped(resource!(INACTIVITY_PAUSE), right - 26, 29);
        let inactivity_height = wrapped(resource!(INACTIVITY_TIMEOUT), right - 72, 26);
        let notification_height = wrapped(resource!(SYSTEM_NOTIFICATIONS), right - 26, 29);
        let reminders_height = 38
            + reminder_rows
                .into_iter()
                .map(|[title, toggle]| title + toggle + SLIDER_HEIGHT + 17)
                .sum::<i32>()
            + inactivity_toggle_height
            + inactivity_height
            + SLIDER_HEIGHT
            + notification_height
            + 14;
        Self {
            client_width,
            edge,
            width,
            hero_height,
            description_height,
            pet: [edge, body, left],
            reaction_height,
            new_year_height,
            reminders: [reminder_x, reminder_y, right],
            reminder_rows,
            inactivity_toggle_height,
            inactivity_height,
            notification_height,
            app_y: pet_bottom.max(reminder_y + reminders_height) + GAP,
            columns,
        }
    }

    fn height(self) -> i32 {
        self.app_y + if self.columns { 152 } else { 228 }
    }

    fn controls(self) -> impl Iterator<Item = (i32, [i32; 4])> + Clone {
        let [x, y, pet_width] = self.pet;
        let [rx, ry, rw] = self.reminders;
        let (sx, sv) = Slider::Size.ids();
        let (ix, iv) = Slider::ReactionInterval.ids();
        let (st, stv) = STRETCH_IDS;
        let (et, etv) = EYES_IDS;
        let (inactivity, inactivity_value) = INACTIVITY_IDS;
        let app_width = if self.columns { pet_width } else { self.width };
        let other_x = if self.columns { rx } else { x };
        let other_y = self.app_y + if self.columns { 34 } else { 134 };
        let reaction_track = y + 113 + self.reaction_height;
        let [stretch_title, stretch_toggle] = self.reminder_rows[0];
        let [eyes_title, eyes_toggle] = self.reminder_rows[1];
        let stretch_y = ry + 38;
        let stretch_track = stretch_y + stretch_title + stretch_toggle + 2;
        let eyes_y = stretch_track + SLIDER_HEIGHT + 15;
        let eyes_track = eyes_y + eyes_title + eyes_toggle + 2;
        let inactivity_toggle_y = eyes_track + SLIDER_HEIGHT + 15;
        let inactivity_y = inactivity_toggle_y + self.inactivity_toggle_height;
        let inactivity_track = inactivity_y + self.inactivity_height + 2;
        [
            (TITLE, [self.edge + 90, 30, self.width - 108, 40]),
            (
                DESCRIPTION,
                [
                    self.edge + 90,
                    72,
                    self.width - 108,
                    self.description_height,
                ],
            ),
            (PET_SECTION, [x, y, pet_width, 28]),
            (SIZE_LABEL, [x, y + 39, pet_width - 64, 26]),
            (sv, [x + pet_width - 60, y + 39, 60, 26]),
            (sx, [x, y + 64, pet_width, SLIDER_HEIGHT]),
            (
                REACTION_LABEL,
                [x, y + 111, pet_width - 72, self.reaction_height],
            ),
            (iv, [x + pet_width - 70, y + 111, 70, 26]),
            (ix, [x, reaction_track, pet_width, SLIDER_HEIGHT]),
            (ICON_BUTTON, [x, reaction_track + 49, pet_width, ROW]),
            (VISIBILITY, [x, reaction_track + 91, pet_width, ROW]),
            (REMINDERS_SECTION, [rx, ry, rw, 28]),
            (STRETCH_HEADING, [rx, stretch_y, rw - 130, stretch_title]),
            (stv, [rx + rw - 128, stretch_y, 128, 23]),
            (
                STRETCH_TOGGLE,
                [rx, stretch_y + stretch_title, rw, stretch_toggle],
            ),
            (st, [rx, stretch_track, rw, SLIDER_HEIGHT]),
            (EYES_HEADING, [rx, eyes_y, rw - 130, eyes_title]),
            (etv, [rx + rw - 128, eyes_y, 128, 23]),
            (EYES_TOGGLE, [rx, eyes_y + eyes_title, rw, eyes_toggle]),
            (et, [rx, eyes_track, rw, SLIDER_HEIGHT]),
            (
                INACTIVITY_TOGGLE,
                [rx, inactivity_toggle_y, rw, self.inactivity_toggle_height],
            ),
            (
                INACTIVITY_LABEL,
                [rx, inactivity_y, rw - 72, self.inactivity_height],
            ),
            (inactivity_value, [rx + rw - 70, inactivity_y, 70, 26]),
            (inactivity, [rx, inactivity_track, rw, SLIDER_HEIGHT]),
            (
                NOTIFICATIONS,
                [
                    rx,
                    inactivity_track + SLIDER_HEIGHT + 8,
                    rw,
                    self.notification_height,
                ],
            ),
            (APP_SECTION, [x, self.app_y, self.width, 28]),
            (LANGUAGE_LABEL, [x, self.app_y + 36, app_width, 25]),
            (LANGUAGE, [x, self.app_y + 60, app_width, COMBO_HEIGHT]),
            (AUTOSTART, [x, self.app_y + 91, app_width, ROW]),
            (UPDATE_BUTTON, [other_x, other_y, app_width, ROW]),
            (LICENSE, [other_x, other_y + 42, app_width, ROW]),
        ]
        .into_iter()
        .chain((self.new_year_height > 0).then_some((
            NEW_YEAR,
            [
                x,
                reaction_track + 129 + 2 * (TILE_HEIGHT + TILE_GAP),
                pet_width,
                self.new_year_height,
            ],
        )))
        .chain((0..Character::ALL.len() as i32).map(move |index| {
            let column = index % 4;
            let edge = |i: i32| x + (pet_width + TILE_GAP) * i / 4;
            let top = reaction_track + 127 + TILE_GAP + index / 4 * (TILE_HEIGHT + TILE_GAP);
            (
                PET_FIRST + index,
                [
                    edge(column),
                    top,
                    edge(column + 1) - edge(column) - TILE_GAP,
                    TILE_HEIGHT,
                ],
            )
        }))
    }
}

struct Fonts([HFONT; 3]);

impl Fonts {
    fn new(dpi: u32) -> io::Result<Self> {
        let fonts = Self([
            design::font(30, dpi, 650),
            design::font(19, dpi, 650),
            design::font(15, dpi, 400),
        ]);
        if fonts.0.iter().any(|font| font.is_null()) {
            return Err(last_error(resource!(OP_PANEL_FONT)));
        }
        Ok(fonts)
    }

    fn apply(&self, window: HWND, bounds: LayoutBounds) {
        for (id, _) in bounds.controls() {
            let font = match id {
                TITLE => self.0[0],
                PET_SECTION | REMINDERS_SECTION | APP_SECTION => self.0[1],
                _ => self.0[2],
            };
            // SAFETY: Шрифты принадлежат панели и живут до замены или закрытия контролов.
            unsafe { SendMessageW(GetDlgItem(window, id), WM_SETFONT, font as WPARAM, 0) };
        }
    }
}

impl Drop for Fonts {
    fn drop(&mut self) {
        for font in self.0.into_iter().filter(|font| !font.is_null()) {
            // SAFETY: Шрифт создан этим объектом и уже не назначен контролам.
            unsafe { DeleteObject(font) };
        }
    }
}

/// Хранит шрифты и область прокрутки самостоятельного окна.
pub(super) struct Dashboard {
    dpi: Cell<u32>,
    fonts: RefCell<Fonts>,
    wheel: Cell<i32>,
    measure: design::Measure,
    bounds: Cell<Option<LayoutBounds>>,
}

impl Dashboard {
    /// Подключает переразметку к сообщениям Win32 на срок жизни панели.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания шрифтов или подключения обработчика окна.
    pub(super) fn attach(window: HWND, dpi: u32) -> io::Result<Box<Self>> {
        let this = Box::new(Self {
            dpi: Cell::new(dpi),
            fonts: RefCell::new(Fonts::new(dpi)?),
            wheel: Cell::new(0),
            measure: design::Measure::new()?,
            bounds: Cell::new(None),
        });
        // SAFETY: Panel уничтожает окно раньше Box, оба принадлежат одному GUI-потоку.
        if unsafe { SetWindowSubclass(window, Some(window_proc), 1, (&raw const *this) as usize) }
            == 0
        {
            return Err(last_error(resource!(OP_PANEL_DPI_LAYOUT)));
        }
        this.refresh(window);
        Ok(this)
    }

    /// Применяет шрифты и расположение к только что созданным дочерним контролам.
    pub(super) fn refresh(&self, window: HWND) {
        self.bounds.set(None);
        let bounds = self.bounds(window);
        self.fonts.borrow().apply(window, bounds);
        self.reflow(window, self.scroll(window).nPos);
    }

    /// Прокручивает страницу к контролу, получившему фокус клавиатуры.
    pub(super) fn reveal_focus(&self, window: HWND) {
        let Some((top, bottom)) = focus_span(window) else {
            return;
        };
        let height = client(window).bottom;
        let margin = design::scale(8, self.dpi.get());
        let delta = if top < margin {
            top - margin
        } else {
            (bottom + margin - height).max(0)
        };
        if delta != 0 {
            let scroll = self.scroll(window);
            self.scroll_to(window, scroll, scroll.nPos + delta);
        }
    }

    fn bounds(&self, window: HWND) -> LayoutBounds {
        let width = client(window).right - design::scale(SCROLLBAR_WIDTH, self.dpi.get());
        if let Some(bounds) = self
            .bounds
            .get()
            .filter(|bounds| bounds.client_width == width)
        {
            return bounds;
        }
        let bounds = LayoutBounds::new(
            width,
            self.dpi.get(),
            &self.measure,
            self.fonts.borrow().0[2],
            // SAFETY: Проверяем наличие собственного контрола на потоке окна.
            unsafe { !GetDlgItem(window, NEW_YEAR).is_null() },
        );
        self.bounds.set(Some(bounds));
        bounds
    }

    fn scroll(&self, window: HWND) -> SCROLLINFO {
        let mut info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_ALL,
            ..Default::default()
        };
        // SAFETY: SCROLLINFO доступна для записи и получает состояние нативной полосы.
        unsafe { GetScrollInfo(GetDlgItem(window, SCROLLBAR), SB_CTL, &mut info) };
        info
    }

    fn scroll_to(&self, window: HWND, scroll: SCROLLINFO, position: i32) {
        let last = (scroll.nMax - (scroll.nPage as i32 - 1).max(0)).max(scroll.nMin);
        let position = position.clamp(scroll.nMin, last);
        if position != scroll.nPos {
            self.reflow(window, position);
        }
    }

    fn reflow(&self, window: HWND, scroll: i32) {
        let client = client(window);
        if client.right == 0 || client.bottom == 0 {
            return;
        }
        let dpi = self.dpi.get();
        let bounds = self.bounds(window);
        let height = design::scale(bounds.height(), dpi);
        let scroll = scroll.clamp(0, (height - client.bottom).max(0));
        let info = SCROLLINFO {
            cbSize: size_of::<SCROLLINFO>() as u32,
            fMask: SIF_ALL | SIF_DISABLENOSCROLL,
            nMin: 0,
            nMax: height - 1,
            nPage: client.bottom as u32,
            nPos: scroll,
            ..Default::default()
        };
        // SAFETY: Все дочерние HWND принадлежат окну, SCROLLINFO действительна на время вызова.
        unsafe {
            let bar = GetDlgItem(window, SCROLLBAR);
            let bar_width = design::scale(SCROLLBAR_WIDTH, dpi);
            let controls = bounds.controls().map(|(id, rect)| {
                let [x, y, w, h] = rect.map(|n| design::scale(n, dpi));
                (GetDlgItem(window, id), [x, y - scroll, w, h])
            });
            let bar_bounds = [client.right - bar_width, 0, bar_width, client.bottom];
            position_controls(
                std::iter::once((bar, bar_bounds))
                    .chain(controls)
                    .filter(|(control, _)| !control.is_null()),
            );
            SetScrollInfo(bar, SB_CTL, &info, 0);
            RedrawWindow(
                window,
                null(),
                null_mut(),
                RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW,
            );
        }
    }

    fn paint(&self, window: HWND, dc: windows_sys::Win32::Graphics::Gdi::HDC) {
        let bounds = self.bounds(window);
        design::paint_dashboard(
            window,
            dc,
            bounds.edge,
            bounds.width,
            bounds.hero_height,
            self.scroll(window).nPos,
        );
    }

    fn change_dpi(&self, window: HWND, dpi: u32, rect: RECT) -> io::Result<()> {
        let fonts = Fonts::new(dpi)?;
        let previous = self.scroll(window);
        let keep_focus_visible = focus_in_view(window, previous.nPage);
        let scroll = previous.nPos * dpi as i32 / self.dpi.get() as i32;
        self.dpi.set(dpi);
        let previous_fonts = self.fonts.replace(fonts);
        self.bounds.set(None);
        // SAFETY: Сохраняем масштаб окна и применяем рекомендованные Windows координаты.
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, dpi as isize);
            SetWindowPos(
                window,
                null_mut(),
                rect.left,
                rect.top,
                rect.right - rect.left,
                rect.bottom - rect.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
        let bounds = self.bounds(window);
        self.fonts.borrow().apply(window, bounds);
        drop(previous_fonts);
        self.reflow(window, scroll);
        if keep_focus_visible {
            self.reveal_focus(window);
        }
        Ok(())
    }
}

fn position_controls(controls: impl Iterator<Item = (HWND, [i32; 4])> + Clone) {
    let flags = SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOREDRAW;
    // SAFETY: Все HWND принадлежат одному родителю и текущему потоку.
    unsafe {
        let mut batch = BeginDeferWindowPos(controls.clone().count() as i32);
        for (control, [x, y, width, height]) in controls.clone() {
            if batch.is_null() {
                break;
            }
            batch = DeferWindowPos(batch, control, null_mut(), x, y, width, height, flags);
        }
        if !batch.is_null() && EndDeferWindowPos(batch) != 0 {
            return;
        }
        for (control, [x, y, width, height]) in controls {
            SetWindowPos(control, null_mut(), x, y, width, height, flags);
        }
    }
}

fn focus_in_view(window: HWND, viewport_height: u32) -> bool {
    focus_span(window).is_some_and(|(top, bottom)| bottom > 0 && top < viewport_height as i32)
}

fn focus_span(window: HWND) -> Option<(i32, i32)> {
    let mut rect = RECT::default();
    // SAFETY: GetFocus читает состояние текущего потока, IsChild проверяет принадлежность окну.
    unsafe {
        let control = GetFocus();
        if control.is_null()
            || control == GetDlgItem(window, SCROLLBAR)
            || IsChild(window, control) == 0
            || GetWindowRect(control, &mut rect) == 0
        {
            return None;
        }
        let mut top = POINT {
            x: rect.left,
            y: rect.top,
        };
        (ScreenToClient(window, &mut top) != 0).then_some((top.y, top.y + rect.bottom - rect.top))
    }
}

fn client(window: HWND) -> RECT {
    let mut bounds = RECT::default();
    // SAFETY: RECT доступен для записи на потоке окна.
    unsafe { GetClientRect(window, &mut bounds) };
    bounds
}

unsafe extern "system" fn window_proc(
    window: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    state: usize,
) -> LRESULT {
    // SAFETY: Dashboard остаётся в Box до окончания DestroyWindow на этом потоке.
    let this = unsafe { &*(state as *const Dashboard) };
    match msg {
        WM_GETMINMAXINFO => {
            // SAFETY: Windows передаёт MINMAXINFO для текущего вызова.
            let result = unsafe { DefSubclassProc(window, msg, wparam, lparam) };
            let dpi = this.dpi.get();
            if let Some([width, height]) = main_extent(MIN_SIZE.map(|n| design::scale(n, dpi)), dpi)
            {
                let info = unsafe { &mut *(lparam as *mut MINMAXINFO) };
                info.ptMinTrackSize.x = info.ptMinTrackSize.x.max(width);
                info.ptMinTrackSize.y = info.ptMinTrackSize.y.max(height);
            }
            result
        }
        WM_SIZE => {
            let previous = this.scroll(window);
            let keep_focus_visible = focus_in_view(window, previous.nPage);
            this.reflow(window, previous.nPos);
            if keep_focus_visible {
                this.reveal_focus(window);
            }
            // SAFETY: Параметры сообщения не менялись.
            unsafe { DefSubclassProc(window, msg, wparam, lparam) }
        }
        WM_DPICHANGED => {
            // SAFETY: Windows передаёт RECT нового положения на срок текущего вызова.
            let rect = unsafe { *(lparam as *const RECT) };
            if let Err(error) = this.change_dpi(window, (wparam & 0xFFFF) as u32, rect) {
                diagnostics::failure("settings.dpi", &error);
            }
            0
        }
        // SAFETY: lparam идентифицирует дочерний контрол, который отправил запрос.
        WM_VSCROLL if unsafe { GetDlgItem(window, SCROLLBAR) } == lparam as HWND => {
            let scroll = this.scroll(window);
            let line = design::scale(36, this.dpi.get());
            let next = match (wparam & 0xFFFF) as i32 {
                SB_LINEUP => scroll.nPos - line,
                SB_LINEDOWN => scroll.nPos + line,
                SB_PAGEUP => scroll.nPos - scroll.nPage as i32,
                SB_PAGEDOWN => scroll.nPos + scroll.nPage as i32,
                SB_THUMBPOSITION | SB_THUMBTRACK => scroll.nTrackPos,
                SB_TOP => 0,
                SB_BOTTOM => scroll.nMax,
                _ => scroll.nPos,
            };
            this.scroll_to(window, scroll, next);
            0
        }
        WM_MOUSEWHEEL => {
            let delta = this.wheel.get() + (wparam >> 16) as i16 as i32;
            this.wheel.set(delta % 120);
            if delta.abs() >= 120 {
                let scroll = this.scroll(window);
                this.scroll_to(
                    window,
                    scroll,
                    scroll.nPos - delta / 120 * design::scale(48, this.dpi.get()),
                );
            }
            0
        }
        WM_PAINT => {
            let mut paint = PAINTSTRUCT::default();
            // SAFETY: Контекст BeginPaint используется только между парными вызовами.
            unsafe {
                let dc = BeginPaint(window, &mut paint);
                this.paint(window, dc);
                EndPaint(window, &paint);
            }
            0
        }
        WM_PRINTCLIENT => {
            this.paint(window, wparam as _);
            0
        }
        WM_NCDESTROY => {
            // SAFETY: Подкласс принадлежит текущему окну и снимается до освобождения Dashboard.
            unsafe {
                RemoveWindowSubclass(window, Some(window_proc), 1);
                DefSubclassProc(window, msg, wparam, lparam)
            }
        }
        // SAFETY: Передаём исходные параметры дальше по цепочке Win32.
        _ => unsafe { DefSubclassProc(window, msg, wparam, lparam) },
    }
}
