use std::{
    io::{self, Cursor},
    ptr::{NonNull, null_mut},
};

use windows_sys::Win32::{
    Foundation::{HWND, POINT, SIZE},
    Graphics::Gdi::{
        AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
        CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, HBITMAP, HDC,
        HGDIOBJ, SelectObject,
    },
    UI::WindowsAndMessaging::{ULW_ALPHA, UpdateLayeredWindow},
};

use crate::pet::{Frame, Pose, Size};

use super::last_error;

const WIDTH: i32 = Size::NORMAL.width();
const HEIGHT: i32 = Size::NORMAL.height();
const BYTES: usize = (WIDTH * HEIGHT * 4) as usize;
const MAX_WIDTH: i32 = WIDTH * Size::MAX_PERCENT as i32 / 100;
const MAX_HEIGHT: i32 = HEIGHT * Size::MAX_PERCENT as i32 / 100;

/// Один буфер GDI для вывода слоёного окна и ленивый кэш готовых кадров.
pub(super) struct Surface {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: NonNull<u8>,
    cache: [Option<Box<[u8]>>; 7],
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
            return Err(last_error("CreateCompatibleDC"));
        }

        let mut bits = null_mut();
        // SAFETY: BITMAPINFO задаёт буфер максимального размера, bits доступен для записи.
        let bitmap =
            unsafe { CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0) };
        let Some(bits) = NonNull::new(bits.cast()).filter(|_| !bitmap.is_null()) else {
            let error = last_error("CreateDIBSection");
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
            let error = last_error("SelectObject");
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
            cache: Default::default(),
        })
    }

    /// Показывает заданный кадр в окне адаптера с учётом позиции и прозрачности.
    pub(super) fn show(&mut self, hwnd: HWND, frame: Frame) -> io::Result<()> {
        let (index, source): (usize, &[u8]) = match frame.pose {
            Pose::Idle => (0, include_bytes!("../../assets/cat/idle.png")),
            Pose::Crouch => (1, include_bytes!("../../assets/cat/crouch.png")),
            Pose::Takeoff => (2, include_bytes!("../../assets/cat/takeoff.png")),
            Pose::Airborne => (3, include_bytes!("../../assets/cat/airborne.png")),
            Pose::Descent => (4, include_bytes!("../../assets/cat/descent.png")),
            Pose::Landing => (5, include_bytes!("../../assets/cat/landing.png")),
            Pose::Recovery => (6, include_bytes!("../../assets/cat/recovery.png")),
        };
        let pixels = match &mut self.cache[index] {
            Some(pixels) => pixels,
            vacant => vacant.insert(decode(source).map_err(|error| {
                io::Error::other(format!(
                    "Не удалось загрузить кадр {:?}: {error}",
                    frame.pose
                ))
            })?),
        };

        let origin = POINT {
            x: frame.origin.x,
            y: frame.origin.y,
        };
        let size = SIZE {
            cx: frame.size.width(),
            cy: frame.size.height(),
        };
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
            scale_into(pixels, target, size);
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
                return Err(last_error("UpdateLayeredWindow"));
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

fn scale_into(pixels: &[u8], target: &mut [u8], size: SIZE) {
    let rows = target
        .as_chunks_mut::<{ MAX_WIDTH as usize * 4 }>()
        .0
        .iter_mut();
    for (y, target_row) in rows.take(size.cy as usize).enumerate() {
        let src_y = y * HEIGHT as usize / size.cy as usize;
        let offset = src_y * WIDTH as usize * 4;
        let source_row = &pixels[offset..offset + WIDTH as usize * 4];
        if size.cx == WIDTH {
            target_row[..source_row.len()].copy_from_slice(source_row);
        } else {
            for (x, pixel) in target_row
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .take(size.cx as usize)
                .enumerate()
            {
                let src_x = x * WIDTH as usize / size.cx as usize;
                let start = src_x * 4;
                pixel.copy_from_slice(&source_row[start..start + 4]);
            }
        }
    }
}

fn decode(source: &[u8]) -> io::Result<Box<[u8]>> {
    let mut reader = png::Decoder::new(Cursor::new(source))
        .read_info()
        .map_err(io::Error::other)?;
    let mut pixels = vec![0; BYTES].into_boxed_slice();
    let info = reader.next_frame(&mut pixels).map_err(io::Error::other)?;
    if info.width != WIDTH as u32
        || info.height != HEIGHT as u32
        || info.color_type != png::ColorType::Rgba
        || info.bit_depth != png::BitDepth::Eight
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Ожидается кадр 144 × 160 с 8-битным RGBA",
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
