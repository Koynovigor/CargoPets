use std::{
    cell::OnceCell,
    collections::VecDeque,
    io::{self, Cursor},
    ptr::{NonNull, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT, SIZE},
    Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
        HGDIOBJ, SelectObject,
    },
    UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
};

use crate::text::resource;

use crate::pet::{Frame, Point, Pose, Prop, Size};

use super::last_error;

const WIDTH: i32 = Size::NORMAL.width();
const HEIGHT: i32 = Size::NORMAL.height();
const MAX_WIDTH: i32 = WIDTH * Size::MAX_PERCENT as i32 / 100;
const MAX_HEIGHT: i32 = HEIGHT * Size::MAX_PERCENT as i32 / 100;
const CACHE_CAPACITY: usize = 12;

include!("animation_catalog.rs");

struct Sprite {
    pixels: Box<[u8]>,
    bounds: OnceCell<[usize; 4]>,
}

impl Sprite {
    fn visible_bounds(&self, width: usize, height: usize) -> [usize; 4] {
        *self.bounds.get_or_init(|| {
            let [mut left, mut top, mut right, mut bottom] = [width, height, 0, 0];
            for (y, row) in self.pixels.chunks_exact(width * 4).enumerate() {
                for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                    if pixel[3] != 0 {
                        left = left.min(x);
                        top = top.min(y);
                        right = right.max(x + 1);
                        bottom = bottom.max(y + 1);
                    }
                }
            }
            if left < right && top < bottom {
                [left, top, right, bottom]
            } else {
                [0, 0, width, height]
            }
        })
    }
}

#[derive(Default)]
struct SpriteCache {
    entries: VecDeque<(Pose, Sprite)>,
}

impl SpriteCache {
    fn get(&mut self, pose: Pose) -> io::Result<&Sprite> {
        if let Some(position) = self.entries.iter().position(|(key, _)| *key == pose) {
            return Ok(&self.entries[position].1);
        }

        let index = pose.asset_index();
        let canvas = ASSET_CANVASES[index];
        let mut pixels = decode(ASSET_SOURCES[index], canvas).map_err(|error| {
            io::Error::other(format!(
                resource!(ERROR_FRAME_DECODE),
                pose = pose,
                error = error
            ))
        })?;
        if MIRROR_SOURCE.contains(&pose) {
            orient_source(&mut pixels, canvas);
        }
        if self.entries.len() == CACHE_CAPACITY {
            self.entries.pop_front();
        }
        let sprite = Sprite {
            pixels,
            bounds: OnceCell::new(),
        };
        Ok(&self.entries.push_back_mut((pose, sprite)).1)
    }
}

/// Один буфер GDI для вывода слоёного окна и ленивый кэш готовых кадров.
pub(super) struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: NonNull<u8>,
    cache: SpriteCache,
}

impl Surface {
    /// Создаёт буфер вывода и оставляет декодирование кадров до их первого показа.
    pub(super) fn new() -> io::Result<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: MAX_WIDTH,
                biHeight: -MAX_HEIGHT,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..BITMAPINFOHEADER::default()
            },
            ..BITMAPINFO::default()
        };
        // SAFETY: Нулевой HDC выбирает совместимый с экраном контекст.
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return Err(last_error(resource!(OP_DRAW_CONTEXT)));
        }

        let mut bits = null_mut();
        // SAFETY: BITMAPINFO задаёт буфер максимального размера, bits доступен для записи.
        let bitmap =
            unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        let Some(bits) = NonNull::new(bits.cast()).filter(|_| !bitmap.is_null()) else {
            let error = last_error(resource!(OP_DRAW_BITMAP));
            // SAFETY: Контекст и возможный битмап созданы текущим вызовом и ещё не связаны.
            unsafe {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(dc);
            }
            return Err(error);
        };
        // SAFETY: Оба дескриптора действительны, битмап ещё не выбран в другом DC.
        let previous = unsafe { SelectObject(dc, bitmap) };
        if previous.is_null() {
            let error = last_error(resource!(OP_DRAW_SELECT));
            // SAFETY: После неудачного SelectObject можно освободить оба дескриптора.
            unsafe {
                DeleteObject(bitmap);
                DeleteDC(dc);
            }
            return Err(error);
        }
        Ok(Self {
            dc,
            bitmap,
            previous,
            bits,
            cache: SpriteCache::default(),
        })
    }

    /// Показывает заданный кадр в окне адаптера с учётом позиции и прозрачности.
    pub(super) fn show(&mut self, hwnd: HWND, frame: Frame) -> io::Result<()> {
        self.paint(
            hwnd,
            frame.pose,
            frame.draw_origin(),
            frame.size,
            frame.mirrored,
        )
    }

    /// Возвращает экранные границы видимых пикселей тела с учётом масштаба и отражения.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку, если кадр невозможно декодировать.
    pub(super) fn visible_bounds(&mut self, frame: Frame) -> io::Result<RECT> {
        let [width, height, _, _] = ASSET_CANVASES[frame.pose.asset_index()];
        let (width, height) = (width as usize, height as usize);
        let [mut left, top, mut right, bottom] =
            self.cache.get(frame.pose)?.visible_bounds(width, height);
        if frame.mirrored {
            (left, right) = (width - right, width - left);
        }
        let origin = frame.draw_origin();
        // Первая целевая координата, которая выбирает соответствующий исходный пиксель.
        let scale_edge =
            |edge: usize, target: i32, source| (edge * target as usize).div_ceil(source) as i32;
        Ok(RECT {
            left: origin.x + scale_edge(left, frame.size.width(), width),
            top: origin.y + scale_edge(top, frame.size.height(), height),
            right: origin.x + scale_edge(right, frame.size.width(), width),
            bottom: origin.y + scale_edge(bottom, frame.size.height(), height),
        })
    }

    /// Показывает отдельный реквизит с его собственной растровой привязкой.
    pub(super) fn show_prop(&mut self, hwnd: HWND, prop: Prop) -> io::Result<()> {
        let [width, _, mut x, y] = ASSET_CANVASES[prop.pose.asset_index()];
        if prop.mirrored {
            x = width - 1 - x;
        }
        let origin = Point::new(
            prop.anchor.x - prop.size.scale(x),
            prop.anchor.y - prop.size.scale(y),
        );
        self.paint(hwnd, prop.pose, origin, prop.size, prop.mirrored)
    }

    fn paint(
        &mut self,
        hwnd: HWND,
        pose: Pose,
        position: Point,
        scale: Size,
        mirrored: bool,
    ) -> io::Result<()> {
        let pixels = &self.cache.get(pose)?.pixels;
        let [width, height, _, _] = ASSET_CANVASES[pose.asset_index()];
        let origin = POINT {
            x: position.x,
            y: position.y,
        };
        let size = SIZE {
            cx: scale.scale(width).max(1),
            cy: scale.scale(height).max(1),
        };
        if size.cx > MAX_WIDTH || size.cy > MAX_HEIGHT {
            return Err(io::Error::other(resource!(ERROR_FRAME_SIZE)));
        }
        let source_origin = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: u8::MAX,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: DIB принадлежит self и содержит MAX_WIDTH × MAX_HEIGHT пикселей BGRA.
        // Срез больше не используется, когда UpdateLayeredWindow синхронно читает битмап.
        unsafe {
            let target = std::slice::from_raw_parts_mut(
                self.bits.as_ptr(),
                (MAX_WIDTH * MAX_HEIGHT * 4) as usize,
            );
            scale_into(
                pixels,
                [width as usize, height as usize],
                target,
                size,
                mirrored,
            );
            if UpdateLayeredWindow(
                hwnd,
                null_mut(),
                &origin,
                &size,
                self.dc,
                &source_origin,
                0,
                &blend,
                ULW_ALPHA,
            ) == 0
            {
                return Err(last_error(resource!(OP_DRAW_LAYER)));
            }
        }
        Ok(())
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: Восстанавливаем прежний объект DC перед освобождением собственного битмапа.
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn scale_into(
    pixels: &[u8],
    [width, height]: [usize; 2],
    target: &mut [u8],
    size: SIZE,
    mirrored: bool,
) {
    let rows = target
        .as_chunks_mut::<{ MAX_WIDTH as usize * 4 }>()
        .0
        .iter_mut();
    for (y, target_row) in rows.take(size.cy as usize).enumerate() {
        let src_y = y * height / size.cy as usize;
        let offset = src_y * width * 4;
        let source_row = &pixels[offset..offset + width * 4];
        if size.cx as usize == width && !mirrored {
            target_row[..source_row.len()].copy_from_slice(source_row);
        } else {
            for (x, pixel) in target_row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .take(size.cx as usize)
                .enumerate()
            {
                let src_x = x * width / size.cx as usize;
                let src_x = if mirrored { width - 1 - src_x } else { src_x };
                let start = src_x * 4;
                pixel.copy_from_slice(&source_row[start..start + 4]);
            }
        }
    }
}

fn decode(source: &[u8], [width, height, _, _]: [i32; 4]) -> io::Result<Box<[u8]>> {
    let mut reader = png::Decoder::new(Cursor::new(source))
        .read_info()
        .map_err(io::Error::other)?;
    let mut pixels = vec![0; (width * height * 4) as usize].into_boxed_slice();
    let info = reader.next_frame(&mut pixels).map_err(io::Error::other)?;
    if info.width != width as u32
        || info.height != height as u32
        || info.color_type != png::ColorType::Rgba
        || info.bit_depth != png::BitDepth::Eight
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!(
                resource!(ERROR_FRAME_FORMAT),
                width = width,
                height = height
            ),
        ));
    }

    // Для UpdateLayeredWindow нужен BGRA с домножением цвета на альфа-канал.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
        pixel.swap(0, 2);
    }
    Ok(pixels)
}

fn orient_source(pixels: &mut [u8], [width, _, anchor_x, _]: [i32; 4]) {
    let axis = 2 * anchor_x;
    let first = (axis - width + 1).max(0) as usize;
    let last = axis.min(width - 1) as usize;
    for row in pixels.chunks_exact_mut(width as usize * 4) {
        // Каталог проверяет, что за пределами отражаемого диапазона есть только прозрачное поле.
        row.as_chunks_mut::<4>().0[first..=last].reverse();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_pose_moves_the_muzzle_to_the_resolved_side_without_moving_the_anchor() {
        let pose = Pose::DragRunNearContact;
        let index = pose.asset_index();
        let source = decode(ASSET_SOURCES[index], ASSET_CANVASES[index]).unwrap();
        let mut cache = SpriteCache::default();
        let right = &cache.get(pose).unwrap().pixels;
        let pixel = |x: usize, y: usize| (y * 144 + x) * 4;
        let left_muzzle = pixel(49, 110);
        let right_muzzle = pixel(87, 110);
        let anchor_column = pixel(68, 110);
        assert_ne!(
            &source[left_muzzle..left_muzzle + 4],
            &source[right_muzzle..right_muzzle + 4]
        );
        assert_eq!(
            &right[right_muzzle..right_muzzle + 4],
            &source[left_muzzle..left_muzzle + 4]
        );
        assert_eq!(
            &right[anchor_column..anchor_column + 4],
            &source[anchor_column..anchor_column + 4]
        );
    }

    #[test]
    fn scaling_a_mirrored_sprite_samples_from_the_opposite_edge() {
        let source = [10, 0, 0, 255, 20, 0, 0, 255, 30, 0, 0, 255];
        let mut target = [255; MAX_WIDTH as usize * 4];
        let size = SIZE { cx: 2, cy: 1 };
        scale_into(&source, [3, 1], &mut target, size, true);
        assert_eq!(&target[..8], &[30, 0, 0, 255, 20, 0, 0, 255]);
        scale_into(&source, [3, 1], &mut target, size, false);
        assert_eq!(&target[..8], &[10, 0, 0, 255, 20, 0, 0, 255]);
    }
}
