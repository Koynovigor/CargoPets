use windows_sys::Win32::{
    Foundation::RECT,
    UI::{
        HiDpi::AdjustWindowRectExForDpi,
        WindowsAndMessaging::{
            WS_CAPTION, WS_CLIPCHILDREN, WS_EX_APPWINDOW, WS_EX_CONTROLPARENT, WS_MAXIMIZEBOX,
            WS_MINIMIZEBOX, WS_SYSMENU, WS_THICKFRAME,
        },
    },
};

use crate::{
    pet::{Frame, Point, Size},
    windows::popup::{Placement, Preference, TAIL, frame_bounds, frame_center, work_area},
};

use super::design;

/// Стиль самостоятельного окна с системным заголовком.
pub(super) const MAIN_STYLE: u32 =
    WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME | WS_CLIPCHILDREN;
/// Помещает самостоятельное окно в панель задач Windows.
pub(super) const MAIN_EXTENDED_STYLE: u32 = WS_EX_APPWINDOW | WS_EX_CONTROLPARENT;

/// Начальная позиция и правила размещения поверхности.
#[derive(Clone, Copy)]
pub(super) enum Anchor {
    /// Всплывающее меню рядом с указателем.
    Cursor(Point),
    /// Всплывающее меню рядом с питомцем.
    Pet(Frame),
    /// Самостоятельное окно по центру рабочей области.
    Main(Point),
}

impl Anchor {
    /// Возвращает рабочую область монитора для точки привязки.
    pub(super) fn work_area(self) -> Option<RECT> {
        work_area(match self {
            Self::Cursor(point) | Self::Main(point) => point,
            Self::Pet(frame) => frame_center(frame),
        })
    }

    /// Вычисляет положение и полный размер окна.
    pub(super) fn placement(self, dimensions: [i32; 2], dpi: u32) -> Option<Placement> {
        let extent = dimensions.map(|pixels| design::scale(pixels, dpi));
        let [width, height] = extent;
        let area = self.work_area();
        match self {
            Self::Cursor(point) => Some(Placement::plain(
                position(point, width, height, area),
                extent,
            )),
            Self::Pet(frame) => {
                let inset = design::scale(TAIL, dpi).max(1);
                Placement::adjacent(
                    frame_bounds(frame),
                    area?,
                    extent.map(|value| value + 2 * inset),
                    inset,
                    Preference::Beside,
                    None,
                )
            }
            Self::Main(point) => {
                let [mut width, mut height] = main_extent(extent, dpi)?;
                let origin = area.map_or(point, |area| {
                    width = width.min(area.right - area.left);
                    height = height.min(area.bottom - area.top);
                    Point::new(
                        area.left + (area.right - area.left - width).max(0) / 2,
                        area.top + (area.bottom - area.top - height).max(0) / 2,
                    )
                });
                Some(Placement::plain(origin, [width, height]))
            }
        }
    }

    /// Ограничивает масштаб доступным местом для разметки.
    pub(super) fn fit_dpi(self, dpi: u32, [width, height]: [i32; 2], area: Option<RECT>) -> u32 {
        let Some(work) = area else {
            return dpi;
        };
        let fit = |available: i32, extent: i32| {
            (i64::from(available.max(0)) * 96 / i64::from(extent)) as u32
        };
        let work_width = work.right - work.left;
        let work_height = work.bottom - work.top;
        match self {
            Self::Cursor(_) | Self::Main(_) => dpi
                .min(fit(work_width, width))
                .min(fit(work_height, height))
                .max(1),
            Self::Pet(frame) => {
                // Запас покрывает независимое округление размеров панели и полей.
                let width = width + 2 * TAIL + 2;
                let height = height + 2 * TAIL + 2;
                // Оставляем место даже при переходе ползунка от текущего размера к максимальному.
                let largest = Size::from_percent(Size::MAX_PERCENT);
                let mut side_width = (work_width - largest.width()) / 2;
                let mut side_height = (work_height - largest.height()) / 2;
                if side_width <= 0 && side_height <= 0 {
                    let body = frame_bounds(frame);
                    side_width = (body.left - work.left)
                        .max(work.right - body.right)
                        .min(work_width);
                    side_height = (body.top - work.top)
                        .max(work.bottom - body.bottom)
                        .min(work_height);
                }
                let beside = fit(side_width, width).min(fit(work_height, height));
                let vertical = fit(work_width, width).min(fit(side_height, height));
                dpi.min(beside.max(vertical)).max(1)
            }
        }
    }
}

/// Дополняет размеры содержимого размерами системной рамки.
pub(super) fn main_extent([width, height]: [i32; 2], dpi: u32) -> Option<[i32; 2]> {
    let mut bounds = RECT {
        right: width,
        bottom: height,
        ..RECT::default()
    };
    // SAFETY: RECT доступен для записи, остальные аргументы задают стили нового окна.
    let adjusted =
        unsafe { AdjustWindowRectExForDpi(&mut bounds, MAIN_STYLE, 0, MAIN_EXTENDED_STYLE, dpi) };
    (adjusted != 0).then(|| [bounds.right - bounds.left, bounds.bottom - bounds.top])
}

fn position(cursor: Point, width: i32, height: i32, area: Option<RECT>) -> Point {
    let Some(area) = area else {
        return cursor;
    };
    Point::new(
        (cursor.x + 8).min(area.right - width).max(area.left),
        (cursor.y + 8).min(area.bottom - height).max(area.top),
    )
}
