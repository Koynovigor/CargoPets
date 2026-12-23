use std::{borrow::Cow, io};

use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM},
        Graphics::Gdi::DeleteObject,
        System::SystemServices::SS_RIGHT,
        UI::{
            Controls::{
                TBM_SETLINESIZE, TBM_SETPAGESIZE, TBM_SETPOS, TBM_SETRANGE, TBS_NOTICKS,
                TRACKBAR_CLASSW,
            },
            WindowsAndMessaging::{SendMessageW, WS_DISABLED, WS_TABSTOP},
        },
    },
    core::PCWSTR,
};

use crate::{
    pet::{PetCommand, Size},
    text::resource,
    windows::{brand::IconVariant, update::Status as UpdateStatus},
};

use super::{
    ACTIVITIES_BUTTON, ACTIVITY_STATUS, APP_SETTINGS_BUTTON, CLOSE_BUTTON, DISMISS_UPDATE_BUTTON,
    Layout, OPEN_BUTTON, PRIMARY_UPDATE_BUTTON, RESTART_BUTTON, SETTINGS_BUTTON, Slider,
    VISIBILITY, design, last_error, slider, update_button_text,
};

const EDGE: i32 = 14;
const HEADER: i32 = 50;
const TITLE_X: i32 = 50;
const TITLE_Y: i32 = 20;
const NAV_Y: i32 = 14;
const ROW: i32 = 30;
const GAP: i32 = 4;
const TRACK_HEIGHT: i32 = 40;
const SLIDER_PADDING: i32 = 2 + GAP + TRACK_HEIGHT + GAP;

// Порядок строк не зависит от числовых идентификаторов ранее выпущенных кнопок.
const ACTIVITIES: [(i32, PetCommand); 7] = [
    (20, PetCommand::Feed),
    (21, PetCommand::Sleep),
    (22, PetCommand::WindowJump),
    (23, PetCommand::FoodHunt),
    (24, PetCommand::Gift),
    (26, PetCommand::Snowfall),
    (25, PetCommand::Celebrate),
];

/// Находит команду модели по идентификатору кнопки Win32.
pub(super) fn activity_command(id: i32) -> Option<PetCommand> {
    ACTIVITIES
        .iter()
        .find(|(control, _)| *control == id)
        .map(|&(_, command)| command)
}

fn activity_entries(year: Option<u16>) -> Vec<(i32, Cow<'static, str>)> {
    use PetCommand::*;
    ACTIVITIES
        .into_iter()
        .filter_map(|(id, command)| {
            let label = match (command, year) {
                (Feed, _) => Cow::Borrowed(resource!(FEED)),
                (Sleep, _) => Cow::Borrowed(resource!(SLEEP)),
                (WindowJump, _) => Cow::Borrowed(resource!(WINDOW_JUMP)),
                (FoodHunt, _) => Cow::Borrowed(resource!(FOOD_HUNT)),
                (Gift, Some(_)) => Cow::Borrowed(resource!(GIFT)),
                (Snowfall, Some(_)) => Cow::Borrowed(resource!(SNOWFALL)),
                (Celebrate, Some(year)) => {
                    Cow::Owned(resource!(format HAPPY_NEW_YEAR, year = year))
                }
                (_, None) => return None,
            };
            Some((id, label))
        })
        .collect()
}

/// Разметка страницы в логических пикселях при 96 DPI.
#[derive(Clone, Copy)]
pub(super) struct PageSize {
    /// Размер страницы без полей хвостика и сообщения о недоступном действии.
    pub(super) dimensions: [i32; 2],
    nav_width: i32,
    nav_height: i32,
    header_height: i32,
    rows_top: i32,
    row_heights: [i32; ACTIVITIES.len()],
    slider_values: [[i32; 2]; 2],
}

impl PageSize {
    /// Ширина области для пояснения под действиями.
    pub(super) fn status_width(self) -> i32 {
        self.dimensions[0] - 2 * EDGE
    }
}

/// Измеренные размеры всех страниц панели.
pub(super) struct PageSizes {
    activities: PageSize,
    quick_settings: PageSize,
    tray: PageSize,
    update_notice: PageSize,
    status_height: i32,
}

impl PageSizes {
    /// Измеряет переведённые заголовки и подписи до выбора масштаба панели.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не создаёт контекст или шрифт.
    pub(super) fn measure(year: Option<u16>) -> io::Result<Self> {
        let measure = design::Measure::new()?;
        let labels = design::font(16, 96, 600);
        let buttons = design::font(14, 96, 500);
        let result = if labels.is_null() || buttons.is_null() {
            Err(last_error(resource!(OP_PANEL_FONT)))
        } else {
            let page = |title, nav: Option<&str>, rows: &[&str], min_width| {
                let nav_width = nav.map_or(0, |label| measure.width(buttons, label) + 24);
                let title_width = TITLE_X + measure.width(labels, title) + nav_width + EDGE + 10;
                let row_width = rows
                    .iter()
                    .map(|row| measure.width(buttons, row))
                    .max()
                    .unwrap_or(0);
                let width = title_width
                    .max(row_width + 2 * EDGE + 24)
                    .max(min_width)
                    .clamp(172, 480);
                let nav_width = nav_width.min(width / 2);
                let nav_height = nav.map_or(0, |label| {
                    ROW.max(
                        measure.wrapped_height(
                            buttons,
                            label,
                            nav_width - 2 * design::BUTTON_TEXT_INSET,
                        ) + 10,
                    )
                });
                let title_height =
                    measure.wrapped_height(labels, title, width - EDGE - nav_width - TITLE_X - 6);
                let header_height = HEADER
                    .max(NAV_Y + nav_height + GAP)
                    .max(TITLE_Y + title_height + GAP);
                let text_width = width - 2 * (EDGE + design::BUTTON_TEXT_INSET);
                let mut row_heights = [0; ACTIVITIES.len()];
                for (height, label) in row_heights.iter_mut().zip(rows) {
                    *height = ROW.max(measure.wrapped_height(buttons, label, text_width) + 10);
                }
                let height = header_height
                    + row_heights.iter().sum::<i32>()
                    + (rows.len() as i32 - 1) * GAP
                    + EDGE;
                PageSize {
                    dimensions: [width, height],
                    nav_width,
                    nav_height,
                    header_height,
                    rows_top: header_height,
                    row_heights,
                    slider_values: [[0; 2]; 2],
                }
            };
            let entries = activity_entries(year);
            let activity_labels: Vec<_> = entries.iter().map(|(_, label)| label.as_ref()).collect();
            let slider = Slider::Size;
            let values = slider.range().map(|value| slider.value_text(value));
            let value_width = values
                .iter()
                .map(|value| measure.width(labels, value))
                .max()
                .unwrap_or(0)
                + 8;
            let update_label = [
                UpdateStatus::Check,
                UpdateStatus::Checking,
                UpdateStatus::Current,
                UpdateStatus::Available,
                UpdateStatus::Downloading,
            ]
            .into_iter()
            .map(update_button_text)
            .max_by_key(|label| measure.width(buttons, label))
            .unwrap_or("");
            let mut quick_settings = page(
                resource!(SETTINGS),
                Some(resource!(NAV_ACTIVITIES)),
                &[resource!(HIDE), resource!(RESTART)],
                measure.width(labels, Slider::Size.label()) + 2 * EDGE + value_width + GAP,
            );
            let available = quick_settings.status_width();
            let value_width = value_width.min((available - GAP) / 2).max(1);
            let label_height =
                measure.wrapped_height(labels, slider.label(), available - value_width - GAP);
            let height = values
                .iter()
                .map(|value| measure.wrapped_height(labels, value, value_width))
                .fold(label_height.max(23), i32::max);
            quick_settings.slider_values[0] = [value_width, height];
            quick_settings.rows_top += height + SLIDER_PADDING;
            quick_settings.dimensions[1] += height + SLIDER_PADDING;
            let activities = page(
                resource!(ACTIVITIES),
                Some(resource!(NAV_SETTINGS)),
                &activity_labels,
                0,
            );
            let status_height = measure.wrapped_height(
                labels,
                resource!(FOOD_UNAVAILABLE),
                activities.status_width(),
            ) + 2 * GAP;
            Ok(Self {
                activities,
                quick_settings,
                update_notice: page(
                    resource!(UPDATE_NOTICE),
                    None,
                    &[update_label, resource!(CLOSE)],
                    0,
                ),
                tray: page(
                    resource!(APP_NAME),
                    None,
                    &[
                        resource!(OPEN),
                        resource!(SETTINGS),
                        resource!(HIDE),
                        resource!(RESTART),
                        resource!(CLOSE),
                    ],
                    0,
                ),
                status_height,
            })
        };
        // SAFETY: Измеритель восстановил исходный шрифт контекста после каждого вызова.
        unsafe {
            DeleteObject(labels);
            DeleteObject(buttons);
        }
        result
    }

    /// Возвращает размеры выбранной страницы.
    pub(super) fn page(&self, content: &Content) -> PageSize {
        match content {
            Content::Settings(_) => PageSize {
                dimensions: super::dashboard::INITIAL_SIZE,
                ..self.quick_settings
            },
            Content::QuickSettings { .. } => self.quick_settings,
            Content::Activities(_) => self.activities,
            Content::UpdateNotice => self.update_notice,
            Content::Tray { .. } => self.tray,
        }
    }

    /// Возвращает наибольшие размеры, необходимые при переходах между страницами.
    pub(super) fn max_dimensions(&self) -> [i32; 2] {
        let [width, height] = self.activities.dimensions;
        let sizes = [
            [width, height + self.status_height],
            self.quick_settings.dimensions,
            self.tray.dimensions,
            self.update_notice.dimensions,
        ];
        [0, 1].map(|axis| sizes.into_iter().map(|size| size[axis]).max().unwrap_or(1))
    }
}

/// Содержимое окна приложения или всплывающей панели CargoPets.
pub(in crate::windows) enum Content {
    /// Полные настройки приложения с живым предпросмотром размера.
    Settings(super::dashboard::Settings),
    /// Быстрые настройки рядом с питомцем.
    QuickSettings {
        /// Текущий размер.
        size: Size,
    },
    /// Действия питомца и игры.
    Activities(Option<u16>),
    /// Реплика питомца о новой версии с кнопкой обновления.
    UpdateNotice,
    /// Действия над приложением из области уведомлений.
    Tray {
        /// Доступность действия «Скрыть».
        visible: bool,
    },
}

impl Content {
    /// Возвращает заголовок окна для средств доступности.
    pub(super) fn title(&self) -> PCWSTR {
        match self {
            Self::Settings(_) => resource!(wide APP_NAME),
            Self::QuickSettings { .. } => resource!(wide TITLE_SETTINGS),
            Self::Activities(_) => resource!(wide TITLE_ACTIVITIES),
            Self::UpdateNotice => resource!(wide UPDATE_NOTICE),
            Self::Tray { .. } => resource!(wide TITLE_TRAY),
        }
    }

    /// Создаёт элементы и возвращает контрол начального фокуса.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания или настройки элементов выбранной страницы.
    pub(super) fn install(
        self,
        layout: &Layout,
        page: PageSize,
        variant: IconVariant,
    ) -> io::Result<HWND> {
        match self {
            Self::Settings(settings) => super::dashboard::install(layout, settings, variant),
            Self::QuickSettings { size } => quick_settings(layout, page, size),
            Self::Activities(year) => activities(layout, page, year),
            Self::UpdateNotice => update_notice(layout, page),
            Self::Tray { visible } => tray_actions(layout, page, visible),
        }
    }
}

fn header(
    layout: &Layout,
    page: PageSize,
    title: &str,
    nav: Option<(&str, i32)>,
) -> io::Result<()> {
    let width = page.dimensions[0];
    let nav_x = width - EDGE - page.nav_width;
    layout.label(
        title,
        0,
        0,
        [
            TITLE_X,
            TITLE_Y,
            nav_x - TITLE_X - 6,
            page.header_height - TITLE_Y - GAP,
        ],
    )?;
    if let Some((label, id)) = nav {
        layout.button(
            label,
            id,
            0,
            [nav_x, NAV_Y, page.nav_width, page.nav_height],
        )?;
    }
    Ok(())
}

/// Подпись текущего состояния автозапуска.
pub(super) fn autostart_text(enabled: Option<bool>) -> &'static str {
    match enabled {
        Some(true) => resource!(AUTOSTART_ENABLED),
        Some(false) => resource!(AUTOSTART_DISABLED),
        None => resource!(AUTOSTART_UNAVAILABLE),
    }
}

/// Подпись действия, доступного при текущей видимости питомца.
pub(super) fn visibility_text(visible: bool) -> &'static str {
    if visible {
        resource!(HIDE)
    } else {
        resource!(SHOW)
    }
}

fn quick_settings(layout: &Layout, page: PageSize, size: Size) -> io::Result<HWND> {
    header(
        layout,
        page,
        resource!(SETTINGS),
        Some((resource!(NAV_ACTIVITIES), ACTIVITIES_BUTTON)),
    )?;
    let focus = install_slider(
        layout,
        Slider::Size,
        size.percent(),
        page.slider_values[0],
        page.header_height + 2,
        page.status_width(),
    )?;
    layout.button(resource!(HIDE), VISIBILITY, 0, row(page, 0))?;
    layout.button(resource!(RESTART), RESTART_BUTTON, 0, row(page, 1))?;
    Ok(focus)
}

fn install_slider(
    layout: &Layout,
    slider: Slider,
    value: u32,
    [value_width, height]: [i32; 2],
    y: i32,
    width: i32,
) -> io::Result<HWND> {
    let (_, value_id) = slider.ids();
    layout.label(
        slider.label(),
        0,
        0,
        [EDGE, y, width - value_width - GAP, height],
    )?;
    layout.label(
        &slider.value_text(value),
        value_id,
        SS_RIGHT,
        [EDGE + width - value_width, y, value_width, height],
    )?;
    create_slider(
        layout,
        slider,
        value,
        [EDGE, y + height + GAP, width, TRACK_HEIGHT],
    )
}

/// Создаёт трекбар с заданными диапазоном и начальным значением.
///
/// # Errors
///
/// Возвращает ошибку создания трекбара или подключения обработки ввода.
pub(super) fn create_slider(
    layout: &Layout,
    slider: Slider,
    value: u32,
    bounds: [i32; 4],
) -> io::Result<HWND> {
    let (control_id, _) = slider.ids();
    let control = layout.child(
        TRACKBAR_CLASSW,
        slider.label(),
        control_id,
        WS_TABSTOP | TBS_NOTICKS,
        bounds,
    )?;
    let [min, max] = slider.range();
    let range = (max << 16) | min;
    // SAFETY: Контрол — нативный trackbar, сообщения получают только числовые аргументы.
    unsafe {
        SendMessageW(control, TBM_SETRANGE, 0, range as LPARAM);
        SendMessageW(control, TBM_SETLINESIZE, 0, 1);
        SendMessageW(control, TBM_SETPAGESIZE, 0, 10);
        SendMessageW(control, TBM_SETPOS, 1, value as LPARAM);
    }
    slider::enable(control)?;
    Ok(control)
}

fn update_notice(layout: &Layout, page: PageSize) -> io::Result<HWND> {
    header(layout, page, resource!(UPDATE_NOTICE), None)?;
    let update = layout.button(
        resource!(UPDATE_AVAILABLE),
        PRIMARY_UPDATE_BUTTON,
        0,
        row(page, 0),
    )?;
    layout.button(resource!(CLOSE), DISMISS_UPDATE_BUTTON, 0, row(page, 1))?;
    Ok(update)
}

fn activities(layout: &Layout, page: PageSize, year: Option<u16>) -> io::Result<HWND> {
    header(
        layout,
        page,
        resource!(ACTIVITIES),
        Some((resource!(NAV_SETTINGS), SETTINGS_BUTTON)),
    )?;
    let entries = activity_entries(year);
    let (first, first_label) = &entries[0];
    let focus = layout.button(first_label, *first, 0, row(page, 0))?;
    for (index, (control, label)) in entries.iter().skip(1).enumerate() {
        layout.button(label, *control, 0, row(page, index + 1))?;
    }
    let [x, y, width, _] = row(page, entries.len());
    layout.label("", ACTIVITY_STATUS, 0, [x, y, width, 0])?;
    Ok(focus)
}

fn tray_actions(layout: &Layout, page: PageSize, visible: bool) -> io::Result<HWND> {
    header(layout, page, resource!(APP_NAME), None)?;
    let open = layout.button(resource!(OPEN), OPEN_BUTTON, 0, row(page, 0))?;
    for (index, (label, id, style)) in [
        (resource!(SETTINGS), APP_SETTINGS_BUTTON, 0),
        (
            resource!(HIDE),
            VISIBILITY,
            if visible { 0 } else { WS_DISABLED },
        ),
        (resource!(RESTART), RESTART_BUTTON, 0),
        (resource!(CLOSE), CLOSE_BUTTON, 0),
    ]
    .into_iter()
    .enumerate()
    {
        layout.button(label, id, style, row(page, index + 1))?;
    }
    Ok(open)
}

fn row(page: PageSize, index: usize) -> [i32; 4] {
    [
        EDGE,
        page.rows_top + page.row_heights[..index].iter().sum::<i32>() + index as i32 * GAP,
        page.dimensions[0] - 2 * EDGE,
        *page.row_heights.get(index).unwrap_or(&0),
    ]
}
