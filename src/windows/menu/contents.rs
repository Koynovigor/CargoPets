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
    pet::{ReactionInterval, Size},
    text::resource,
    windows::{brand::IconVariant, update::Status as UpdateStatus},
};

use super::{
    ACTIVITIES_BUTTON, ACTIVITY_STATUS, APP_SETTINGS_BUTTON, AUTOSTART, ActivityCommand,
    CLOSE_BUTTON, DISMISS_UPDATE_BUTTON, ICON_BUTTON, Layout, OPEN_BUTTON, PRIMARY_UPDATE_BUTTON,
    RESTART_BUTTON, SETTINGS_BUTTON, Slider, UPDATE_BUTTON, VISIBILITY, design, icon_button_text,
    last_error, slider, update_button_enabled, update_button_text,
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
const SETTINGS_SLIDERS: [Slider; 2] = [Slider::Size, Slider::ReactionInterval];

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
    settings: PageSize,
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
                    slider_values: [[0; 2]; 2],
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
            let values =
                SETTINGS_SLIDERS.map(|slider| slider.range().map(|value| slider.value_text(value)));
            let value_widths = values.each_ref().map(|examples| {
                examples
                    .iter()
                    .map(|value| measure.width(labels, value))
                    .max()
                    .unwrap_or(0)
                    + 8
            });
            let settings_width = SETTINGS_SLIDERS
                .into_iter()
                .zip(value_widths)
                .map(|(slider, value_width)| {
                    measure.width(labels, slider.label()) + 2 * EDGE + value_width + GAP
                })
                .max()
                .unwrap_or(0);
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
                None,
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
                settings_width.max(360),
            );
            let mut quick_settings = page(
                resource!(SETTINGS),
                Some(resource!(NAV_ACTIVITIES)),
                &[resource!(HIDE), resource!(RESTART)],
                measure.width(labels, Slider::Size.label()) + 2 * EDGE + value_widths[0] + GAP,
            );
            let measure_sliders = |page: &mut PageSize, sliders: &[Slider]| {
                let available = page.status_width();
                for (index, slider) in sliders.iter().enumerate() {
                    let value_width = value_widths[index].min((available - GAP) / 2).max(1);
                    let label_height = measure.wrapped_height(
                        labels,
                        slider.label(),
                        available - value_width - GAP,
                    );
                    let height = values[index]
                        .iter()
                        .map(|value| measure.wrapped_height(labels, value, value_width))
                        .fold(label_height.max(23), i32::max);
                    page.slider_values[index] = [value_width, height];
                    page.rows_top += height + SLIDER_PADDING;
                    page.dimensions[1] += height + SLIDER_PADDING;
                }
            };
            measure_sliders(&mut settings, &SETTINGS_SLIDERS);
            measure_sliders(&mut quick_settings, &[Slider::Size]);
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
            Content::Settings { .. } => self.settings,
            Content::QuickSettings { .. } => self.quick_settings,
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
    Settings {
        /// Текущий размер.
        size: Size,
        /// Период случайных действий.
        reaction_interval: ReactionInterval,
        /// Состояние автозапуска при доступной настройке.
        autostart: Option<bool>,
        /// Видимость питомца на рабочем столе.
        visible: bool,
        /// Состояние проверки или скачивания обновления.
        update: UpdateStatus,
    },
    /// Быстрые настройки рядом с питомцем.
    QuickSettings {
        /// Текущий размер.
        size: Size,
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
            Self::Settings { .. } => resource!(wide APP_NAME),
            Self::QuickSettings { .. } => resource!(wide TITLE_SETTINGS),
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
                reaction_interval,
                autostart,
                visible,
                update,
            } => settings(
                layout,
                page,
                [size.percent(), reaction_interval.minutes()],
                autostart,
                visible,
                update,
                variant,
            ),
            Self::QuickSettings { size } => quick_settings(layout, page, size),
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
    values: [u32; 2],
    autostart: Option<bool>,
    visible: bool,
    update: UpdateStatus,
    variant: IconVariant,
) -> io::Result<HWND> {
    header(layout, page, resource!(SETTINGS), None)?;
    let [size_slider, interval_slider] = SETTINGS_SLIDERS;
    let [size_value, interval_value] = values;
    let [size_metrics, interval_metrics] = page.slider_values;
    let y = page.header_height + 2;
    let available = page.status_width();
    let focus = install_slider(layout, size_slider, size_value, size_metrics, y, available)?;
    install_slider(
        layout,
        interval_slider,
        interval_value,
        interval_metrics,
        y + size_metrics[1] + SLIDER_PADDING,
        available,
    )?;
    for (index, (label, id, style)) in [
        (icon_button_text(variant), ICON_BUTTON, 0),
        (
            autostart_text(autostart),
            AUTOSTART,
            if autostart.is_some() { 0 } else { WS_DISABLED },
        ),
        (visibility_text(visible), VISIBILITY, 0),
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
    Ok(focus)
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
    let (control_id, value_id) = slider.ids();
    layout.label(
        slider.label(),
        0,
        0,
        [EDGE, y, width - value_width - GAP, height],
    )?;
    layout.label(
        "",
        value_id,
        SS_RIGHT,
        [EDGE + width - value_width, y, value_width, height],
    )?;
    let control = layout.child(
        TRACKBAR_CLASSW,
        slider.label(),
        control_id,
        WS_TABSTOP | TBS_NOTICKS,
        [EDGE, y + height + GAP, width, TRACK_HEIGHT],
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
    slider.set_value(layout.parent, value);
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
