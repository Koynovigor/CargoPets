use std::{io, mem::size_of};

use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::{
        CombineRgn, CreateFontW, CreatePolygonRgn, CreateRoundRectRgn, DEFAULT_CHARSET,
        DEFAULT_PITCH, DeleteObject, GetMonitorInfoW, HFONT, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromPoint, RGN_ERROR, RGN_OR, SetWindowRgn, WINDING,
    },
};
use windows_sys::w;

use crate::text::resource;

use crate::pet::{Frame, Point};

use super::last_error;

/// Отступ в логических пикселях для хвостика и скругления прикреплённого окна.
pub(super) const TAIL: i32 = 10;

/// Переводит размер из 96 DPI в пиксели окна.
pub(super) fn scale(value: i32, dpi: u32) -> i32 {
    (value * dpi as i32 + 48) / 96
}

/// Создаёт шрифт Segoe UI, который вызывающий код освобождает после закрытия окна.
pub(super) fn font(size: i32, dpi: u32, weight: i32) -> HFONT {
    // SAFETY: Имя семейства статическое и завершено нулём.
    unsafe {
        CreateFontW(
            -scale(size, dpi),
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            u32::from(DEFAULT_CHARSET),
            0,
            0,
            0,
            u32::from(DEFAULT_PITCH),
            w!("Segoe UI"),
        )
    }
}

/// Порядок размещения зависит от назначения окна.
#[derive(Clone, Copy)]
pub(super) enum Preference {
    /// Располагает интерактивную панель сбоку, если там достаточно места.
    Beside,
    /// Ставит реплику над питомцем, если там достаточно места.
    Above,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Right,
    Left,
    Above,
    Below,
}

/// Положение окна и локальная геометрия хвостика, который указывает на кадр питомца.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Placement {
    /// Верхний левый угол окна.
    pub(super) origin: Point,
    /// Ширина и высота окна вместе с полями хвостика.
    pub(super) extent: [i32; 2],
    tip: i32,
    inset: i32,
    side: Option<Side>,
}

impl Placement {
    /// Сохраняет обычный прямоугольник для меню трея.
    pub(super) fn plain(origin: Point, extent: [i32; 2]) -> Self {
        Self {
            origin,
            extent,
            tip: 0,
            inset: 0,
            side: None,
        }
    }

    /// Выбирает первый вариант внутри рабочей области без пересечения с кадром.
    pub(super) fn adjacent(
        body: RECT,
        work: RECT,
        extent: [i32; 2],
        inset: i32,
        preference: Preference,
        occupied: Option<Self>,
    ) -> Option<Self> {
        let [width, height] = extent;
        if width > work.right - work.left || height > work.bottom - work.top {
            return None;
        }
        let sides = match preference {
            Preference::Beside => [Side::Right, Side::Left, Side::Above, Side::Below],
            Preference::Above => [Side::Above, Side::Right, Side::Left, Side::Below],
        };
        let center = Point::new(
            body.left + (body.right - body.left) / 2,
            body.top + (body.bottom - body.top) / 3,
        );
        let x = (center.x - width / 2).clamp(work.left, work.right - width);
        let y = (center.y - height / 2).clamp(work.top, work.bottom - height);
        let candidates = sides.map(|side| {
            let (origin, tip, axis) = match side {
                Side::Right => (
                    Point::new(body.right.max(work.left), y),
                    center.y - y,
                    height,
                ),
                Side::Left => (
                    Point::new(body.left.min(work.right) - width, y),
                    center.y - y,
                    height,
                ),
                Side::Above => (
                    Point::new(x, body.top.min(work.bottom) - height),
                    center.x - x,
                    width,
                ),
                Side::Below => (
                    Point::new(x, body.bottom.max(work.top)),
                    center.x - x,
                    width,
                ),
            };
            let margin = (inset * 3).min(axis / 2);
            Self {
                origin,
                extent,
                tip: tip.clamp(margin, axis - margin),
                inset,
                side: Some(side),
            }
        });
        let fits = |placement: Self| {
            let origin = placement.origin;
            origin.x >= work.left
                && origin.y >= work.top
                && origin.x + width <= work.right
                && origin.y + height <= work.bottom
        };
        candidates
            .into_iter()
            .find(|&placement| {
                fits(placement) && occupied.is_none_or(|other| !placement.overlaps(other))
            })
            .or_else(|| {
                let other = occupied?;
                // Если панель занимает ближайшую точку, оставляем реплику на той же оси как можно ближе.
                candidates
                    .into_iter()
                    .filter(|&placement| placement.overlaps(other))
                    .filter_map(|placement| {
                        let mut origin = placement.origin;
                        match placement.side? {
                            Side::Right => origin.x = other.origin.x + other.extent[0],
                            Side::Left => origin.x = other.origin.x - width,
                            Side::Above => origin.y = other.origin.y - height,
                            Side::Below => origin.y = other.origin.y + other.extent[1],
                        }
                        let distance = origin.x.abs_diff(placement.origin.x)
                            + origin.y.abs_diff(placement.origin.y);
                        let moved = Self {
                            origin,
                            ..placement
                        };
                        fits(moved).then_some((moved, distance))
                    })
                    .min_by_key(|&(_, distance)| distance)
                    .map(|(placement, _)| placement)
            })
    }

    fn overlaps(self, other: Self) -> bool {
        self.origin.x < other.origin.x + other.extent[0]
            && other.origin.x < self.origin.x + self.extent[0]
            && self.origin.y < other.origin.y + other.extent[1]
            && other.origin.y < self.origin.y + self.extent[1]
    }

    /// Проверяет, требуется ли пересоздать регион при смене положения окна.
    pub(super) fn same_shape(self, other: Self) -> bool {
        self.extent == other.extent
            && self.tip == other.tip
            && self.inset == other.inset
            && self.side == other.side
    }

    /// Ограничивает отрисовку и область ввода скруглённой фигурой с хвостиком.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если Win32 не позволяет создать или применить регион.
    pub(super) fn apply_shape(self, hwnd: HWND) -> io::Result<()> {
        let Some(side) = self.side else { return Ok(()) };
        let [width, height] = self.extent;
        let inset = self.inset;
        let point = |x, y| POINT { x, y };
        let tip = self.tip;
        let triangle = match side {
            Side::Right => [
                point(0, tip),
                point(inset + 2, tip - inset),
                point(inset + 2, tip + inset),
            ],
            Side::Left => [
                point(width - 1, tip),
                point(width - inset - 2, tip - inset),
                point(width - inset - 2, tip + inset),
            ],
            Side::Above => [
                point(tip, height - 1),
                point(tip - inset, height - inset - 2),
                point(tip + inset, height - inset - 2),
            ],
            Side::Below => [
                point(tip, 0),
                point(tip - inset, inset + 2),
                point(tip + inset, inset + 2),
            ],
        };
        // SAFETY: Точки живут до конца вызова, регионы принадлежат потоку до передачи Windows.
        unsafe {
            let body = CreateRoundRectRgn(
                inset,
                inset,
                width - inset,
                height - inset,
                inset * 2,
                inset * 2,
            );
            if body.is_null() {
                return Err(last_error(resource!(OP_SHAPE_ROUND)));
            }
            let tail = CreatePolygonRgn(triangle.as_ptr(), triangle.len() as i32, WINDING);
            if tail.is_null() {
                let error = last_error(resource!(OP_SHAPE_TAIL));
                DeleteObject(body);
                return Err(error);
            }
            let combined = CombineRgn(body, body, tail, RGN_OR);
            DeleteObject(tail);
            if combined == RGN_ERROR || SetWindowRgn(hwnd, body, 1) == 0 {
                let error = last_error(resource!(OP_SHAPE_APPLY));
                DeleteObject(body);
                return Err(error);
            }
        }
        Ok(())
    }
}

/// Возвращает прямоугольник видимого холста с учётом зеркальной регистрации.
pub(super) fn frame_bounds(frame: Frame) -> RECT {
    let origin = frame.draw_origin();
    RECT {
        left: origin.x,
        top: origin.y,
        right: origin.x + frame.size.width(),
        bottom: origin.y + frame.size.height(),
    }
}

/// Возвращает точку выбора монитора для перемещающегося спрайта.
pub(super) fn frame_center(frame: Frame) -> Point {
    let bounds = frame_bounds(frame);
    Point::new(
        bounds.left + frame.size.width() / 2,
        bounds.top + frame.size.height() / 2,
    )
}

/// Читает рабочую область монитора, ближайшего к экранной точке.
pub(super) fn work_area(point: Point) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..MONITORINFO::default()
    };
    // SAFETY: Монитор выбирается по переданному POINT, info доступен для записи.
    let exists = unsafe {
        let monitor = MonitorFromPoint(
            POINT {
                x: point.x,
                y: point.y,
            },
            MONITOR_DEFAULTTONEAREST,
        );
        GetMonitorInfoW(monitor, &mut info) != 0
    };
    exists.then_some(info.rcWork)
}
