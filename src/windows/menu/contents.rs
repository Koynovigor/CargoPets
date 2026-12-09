use std::io;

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
    pet::Size,
    text::resource,
    windows::{brand::IconVariant, update::Status as UpdateStatus},
};

use super::{
    ACTIVITIES_BUTTON, ACTIVITY_STATUS, AUTOSTART, ActivityCommand, CLOSE_BUTTON,
    DISMISS_UPDATE_BUTTON, ICON_BUTTON, Layout, OPEN_BUTTON, PRIMARY_UPDATE_BUTTON, RESTART_BUTTON,
    SETTINGS_BUTTON, SLIDER, UPDATE_BUTTON, VALUE, VISIBILITY, design, icon_button_text,
    last_error, set_value, update_button_enabled, update_button_text,
};

const EDGE: i32 = 14;
const HEADER: i32 = 50;
const TITLE_X: i32 = 50;
const TITLE_Y: i32 = 20;
const NAV_Y: i32 = 14;
const ROW: i32 = 30;
const GAP: i32 = 4;

const ACTIVITIES: [(ActivityCommand, &str); 5] = [
    (ActivityCommand::Feed, resource!(FEED)),
    (ActivityCommand::Sleep, resource!(SLEEP)),
    (ActivityCommand::WindowJump, resource!(WINDOW_JUMP)),
    (ActivityCommand::PaperPlane, resource!(PAPER_PLANE)),
    (ActivityCommand::HiddenLeaf, resource!(HIDDEN_LEAF)),
];

/// Разметка страницы в логических пикселях при 96 DPI.
#[derive(Clone, Copy)]
pub(super) struct PageSize {
    /// Размер страницы без полей хвостика и сообщения о недоступном действии.
    pub(super) dimensions: [i32; 2],
    nav_width: i32,
    nav_height: i32,
    header_height: i32,
    rows_top: i32,
    row_heights: [i32; 5],
    size_value: [i32; 2],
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
    settings: PageSize,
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
    pub(super) fn measure() -> io::Result<Self> {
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
                let mut row_heights = [0; 5];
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
                    size_value: [0; 2],
                }
            };
            let activity_labels = ACTIVITIES.map(|(_, label)| label);
            let longest = |labels: &[&'static str]| {
                labels
                    .iter()
                    .copied()
                    .max_by_key(|label| measure.width(buttons, label))
                    .unwrap_or("")
            };
            let size_values = [Size::MIN_PERCENT, Size::MAX_PERCENT]
                .map(|percent| format!(resource!(SIZE_VALUE), percent = percent));
            let value_width = size_values
                .iter()
                .map(|value| measure.width(labels, value))
                .max()
                .unwrap_or(0)
                + 8;
            let size_label = resource!(PET_SIZE);
            let update_label = longest(
                &[
                    UpdateStatus::Check,
                    UpdateStatus::Checking,
                    UpdateStatus::Current,
                    UpdateStatus::Available,
                    UpdateStatus::Downloading,
                ]
                .map(update_button_text),
            );
            let mut settings = page(
                resource!(SETTINGS),
                Some(resource!(NAV_ACTIVITIES)),
                &[
                    longest(&[
                        icon_button_text(IconVariant::Amber),
                        icon_button_text(IconVariant::Purple),
                    ]),
                    longest(&[
                        resource!(AUTOSTART_UNAVAILABLE),
                        resource!(AUTOSTART_ENABLED),
                        resource!(AUTOSTART_DISABLED),
                    ]),
                    longest(&[resource!(SHOW), resource!(HIDE)]),
                    update_label,
                ],
                measure.width(labels, size_label) + 2 * EDGE + value_width + GAP,
            );
            let available = settings.status_width();
            let value_width = value_width.min((available - GAP) / 2).max(1);
            let label_height =
                measure.wrapped_height(labels, size_label, available - value_width - GAP);
            let size_height = size_values
                .iter()
                .map(|value| measure.wrapped_height(labels, value, value_width))
                .fold(label_height.max(23), i32::max);
            settings.size_value = [value_width, size_height];
            settings.rows_top += size_height + 46;
            settings.dimensions[1] += size_height + 46;
            let activities = page(
                resource!(ACTIVITIES),
                Some(resource!(NAV_SETTINGS)),
                &activity_labels,
                0,
            );
            let status_height = [
                resource!(JUMP_UNAVAILABLE),
                resource!(PLANE_UNAVAILABLE),
                resource!(LEAF_UNAVAILABLE),
            ]
            .into_iter()
            .map(|text| measure.wrapped_height(labels, text, activities.status_width()))
            .max()
            .unwrap_or(0)
                + 2 * GAP;
            Ok(Self {
                activities,
                settings,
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
            Content::Settings { .. } => self.settings,
            Content::Activities => self.activities,
            Content::UpdateNotice => self.update_notice,
            Content::Tray { .. } => self.tray,
        }
    }

    /// Возвращает наибольшие размеры, необходимые при переходах между страницами.
    pub(super) fn max_dimensions(&self) -> [i32; 2] {
        let [width, height] = self.activities.dimensions;
        let sizes = [
            [width, height + self.status_height],
            self.settings.dimensions,
            self.tray.dimensions,
            self.update_notice.dimensions,
        ];
        [0, 1].map(|axis| sizes.into_iter().map(|size| size[axis]).max().unwrap_or(1))
    }
}

/// Содержимое всплывающей панели CargoPets.
pub(in crate::windows) enum Content {
    /// Настройки питомца с живым предпросмотром размера.
    Settings {
        /// Текущий размер.
        size: Size,
        /// Состояние автозапуска при доступной настройке.
        autostart: Option<bool>,
        /// Видимость питомца на рабочем столе.
        visible: bool,
        /// Состояние проверки или скачивания обновления.
        update: UpdateStatus,
    },
    /// Действия питомца и игры.
    Activities,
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
            Self::Settings { .. } => resource!(wide TITLE_SETTINGS),
            Self::Activities => resource!(wide TITLE_ACTIVITIES),
            Self::UpdateNotice => resource!(wide UPDATE_NOTICE),
            Self::Tray { .. } => resource!(wide TITLE_TRAY),
        }
    }

    /// Создаёт элементы и возвращает контрол начального фокуса.
    pub(super) fn install(
        self,
        layout: &Layout,
        page: PageSize,
        variant: IconVariant,
    ) -> io::Result<HWND> {
        match self {
            Self::Settings {
                size,
                autostart,
                visible,
                update,
            } => settings(layout, page, size, autostart, visible, update, variant),
            Self::Activities => activities(layout, page),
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

fn settings(
    layout: &Layout,
    page: PageSize,
    size: Size,
    autostart: Option<bool>,
    visible: bool,
    update: UpdateStatus,
    variant: IconVariant,
) -> io::Result<HWND> {
    let width = page.dimensions[0];
    header(
        layout,
        page,
        resource!(SETTINGS),
        Some((resource!(NAV_ACTIVITIES), ACTIVITIES_BUTTON)),
    )?;
    let [value_width, size_height] = page.size_value;
    let size_y = page.header_height + 2;
    let available = width - 2 * EDGE;
    layout.label(
        resource!(PET_SIZE),
        0,
        0,
        [EDGE, size_y, available - value_width - GAP, size_height],
    )?;
    layout.label(
        "",
        VALUE,
        SS_RIGHT,
        [width - EDGE - value_width, size_y, value_width, size_height],
    )?;
    let slider = layout.child(
        TRACKBAR_CLASSW,
        resource!(PET_SIZE),
        SLIDER,
        WS_TABSTOP | TBS_NOTICKS,
        [EDGE, size_y + size_height + GAP, available, 36],
    )?;
    let (autostart_label, style) = match autostart {
        Some(true) => (resource!(AUTOSTART_ENABLED), 0),
        Some(false) => (resource!(AUTOSTART_DISABLED), 0),
        None => (resource!(AUTOSTART_UNAVAILABLE), WS_DISABLED),
    };
    let visibility = if visible {
        resource!(HIDE)
    } else {
        resource!(SHOW)
    };
    for (index, (label, id, style)) in [
        (icon_button_text(variant), ICON_BUTTON, 0),
        (autostart_label, AUTOSTART, style),
        (visibility, VISIBILITY, 0),
        (
            update_button_text(update),
            UPDATE_BUTTON,
            if update_button_enabled(update) {
                0
            } else {
                WS_DISABLED
            },
        ),
    ]
    .into_iter()
    .enumerate()
    {
        layout.button(label, id, style, row(page, index))?;
    }
    let range = (Size::MAX_PERCENT << 16) | Size::MIN_PERCENT;
    // SAFETY: slider — нативный trackbar, сообщения получают только числовые аргументы.
    unsafe {
        SendMessageW(slider, TBM_SETRANGE, 0, range as LPARAM);
        SendMessageW(slider, TBM_SETLINESIZE, 0, 1);
        SendMessageW(slider, TBM_SETPAGESIZE, 0, 10);
        SendMessageW(slider, TBM_SETPOS, 1, size.percent() as LPARAM);
    }
    set_value(layout.parent, size.percent());
    Ok(slider)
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

fn activities(layout: &Layout, page: PageSize) -> io::Result<HWND> {
    header(
        layout,
        page,
        resource!(ACTIVITIES),
        Some((resource!(NAV_SETTINGS), SETTINGS_BUTTON)),
    )?;
    let [(first, first_label), rest @ ..] = ACTIVITIES;
    let focus = layout.button(first_label, first as i32, 0, row(page, 0))?;
    for (index, (command, label)) in rest.into_iter().enumerate() {
        layout.button(label, command as i32, 0, row(page, index + 1))?;
    }
    let [x, y, width, _] = row(page, ACTIVITIES.len());
    layout.label("", ACTIVITY_STATUS, 0, [x, y, width, 0])?;
    Ok(focus)
}

fn tray_actions(layout: &Layout, page: PageSize, visible: bool) -> io::Result<HWND> {
    header(layout, page, resource!(APP_NAME), None)?;
    let open = layout.button(resource!(OPEN), OPEN_BUTTON, 0, row(page, 0))?;
    for (index, (label, id, style)) in [
        (resource!(SETTINGS), SETTINGS_BUTTON, 0),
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
