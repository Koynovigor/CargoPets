use std::{
    cell::OnceCell,
    io,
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

use super::{
    last_error,
    plush::{self, Character},
};
use tiny_skia::Pixmap;

const WIDTH: i32 = Size::NORMAL.width();
const HEIGHT: i32 = Size::NORMAL.height();
const MAX_WIDTH: i32 = WIDTH * Size::MAX_PERCENT as i32 / 100;
const MAX_HEIGHT: i32 = HEIGHT * Size::MAX_PERCENT as i32 / 100;

include!("animation_catalog.rs");

/// Рисует миниатюру в общей позе покоя и в том же масштабе относительно холста, что и тело.
pub(super) fn thumbnail(pixels: &mut Pixmap, character: Character, festive: bool) {
    plush::draw(
        pixels,
        character,
        Pose::Idle,
        None,
        ASSET_CANVASES[Pose::Idle.asset_index()],
        festive,
    );
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum Artwork {
    Body(Character, bool),
    Prop(Option<Character>),
}

#[derive(Clone, Copy, Eq, PartialEq)]
struct Key {
    pose: Pose,
    blend: Option<(Pose, u8)>,
    size: Size,
    art: Artwork,
}

struct Layer {
    key: Key,
    pixels: Pixmap,
    bounds: OnceCell<[usize; 4]>,
}

impl Layer {
    fn render(slot: &mut Option<Self>, key: Key) -> io::Result<&Self> {
        let canvas = ASSET_CANVASES[key.pose.asset_index()];
        let width = key.size.scale(canvas[0]).max(1);
        let height = key.size.scale(canvas[1]).max(1);
        let invalid = || io::Error::other(resource!(ERROR_FRAME_SIZE));
        if width > MAX_WIDTH || height > MAX_HEIGHT {
            return Err(invalid());
        }
        if slot.as_ref().is_none_or(|layer| {
            layer.pixels.width() != width as u32 || layer.pixels.height() != height as u32
        }) {
            *slot = None;
        }
        let layer = if let Some(layer) = slot {
            if layer.key == key {
                return Ok(layer);
            }
            layer.key = key;
            layer.bounds.take();
            layer
        } else {
            slot.insert(Self {
                key,
                pixels: Pixmap::new(width as u32, height as u32).ok_or_else(invalid)?,
                bounds: OnceCell::new(),
            })
        };
        plush::draw(
            &mut layer.pixels,
            match key.art {
                Artwork::Body(kind, _) | Artwork::Prop(Some(kind)) => kind,
                Artwork::Prop(None) => Character::default(),
            },
            key.pose,
            key.blend,
            canvas,
            matches!(key.art, Artwork::Body(_, true)),
        );
        Ok(layer)
    }

    fn visible_bounds(&self) -> [usize; 4] {
        let width = self.pixels.width() as usize;
        let height = self.pixels.height() as usize;
        *self.bounds.get_or_init(|| {
            let [mut left, mut top, mut right, mut bottom] = [width, height, 0, 0];
            for (y, row) in self.pixels.data().chunks_exact(width * 4).enumerate() {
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

/// Буфер GDI и отдельные слои для тела и реквизита.
pub(super) struct Surface {
    output: Bitmap,
    character: Character,
    festive: bool,
    body: Option<Layer>,
    prop: Option<Layer>,
}

impl Surface {
    /// Создаёт буфер вывода и откладывает растеризацию до первого показа.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания контекста GDI или битмапа вывода.
    pub(super) fn new() -> io::Result<Self> {
        Ok(Self {
            output: Bitmap::new(MAX_WIDTH, MAX_HEIGHT)?,
            character: Character::default(),
            festive: false,
            body: None,
            prop: None,
        })
    }

    /// Меняет оформление следующего кадра без изменения положения или фазы.
    pub(super) fn set_character(&mut self, character: Character) {
        self.character = character;
    }

    /// Обновляет ключ отрисовки шапки без изменения позы и размеров холста.
    pub(super) fn set_festive(&mut self, festive: bool) {
        self.festive = festive;
    }

    fn body(&self, frame: Frame) -> Key {
        Key {
            pose: frame.pose,
            blend: frame.blend,
            size: frame.size,
            art: Artwork::Body(self.character, self.festive),
        }
    }

    /// Показывает заданный кадр в окне с учётом позиции и прозрачности.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку растеризации или передачи кадра многослойному окну.
    pub(super) fn show(&mut self, hwnd: HWND, frame: Frame) -> io::Result<()> {
        self.paint(hwnd, self.body(frame), frame.draw_origin(), frame.mirrored)
    }

    /// Возвращает экранные границы видимых пикселей тела с учётом масштаба и отражения.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку подготовки пикселей тела при недопустимом размере холста.
    pub(super) fn visible_bounds(&mut self, frame: Frame) -> io::Result<RECT> {
        let key = self.body(frame);
        let layer = Layer::render(&mut self.body, key)?;
        let [mut left, top, mut right, bottom] = layer.visible_bounds();
        if frame.mirrored {
            let width = layer.pixels.width() as usize;
            (left, right) = (width - right, width - left);
        }
        let origin = frame.draw_origin();
        Ok(RECT {
            left: origin.x + left as i32,
            top: origin.y + top as i32,
            right: origin.x + right as i32,
            bottom: origin.y + bottom as i32,
        })
    }

    /// Возвращает оформление для предметов, меняющихся при выборе питомца.
    pub(super) fn prop_character(&self, pose: Pose) -> Option<Character> {
        matches!(
            pose,
            Pose::FoodFxTreat | Pose::MealFxWhole | Pose::MealFxBitten
        )
        .then_some(self.character)
    }

    /// Показывает отдельный реквизит с собственной точкой привязки.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку растеризации или вывода слоя реквизита.
    pub(super) fn show_prop(&mut self, hwnd: HWND, prop: Prop) -> io::Result<()> {
        let [width, _, mut x, y] = ASSET_CANVASES[prop.pose.asset_index()];
        if prop.mirrored {
            x = width - 1 - x;
        }
        let origin = Point::new(
            prop.anchor.x - prop.size.scale(x),
            prop.anchor.y - prop.size.scale(y),
        );
        let key = Key {
            pose: prop.pose,
            blend: None,
            size: prop.size,
            art: Artwork::Prop(self.prop_character(prop.pose)),
        };
        self.paint(hwnd, key, origin, prop.mirrored)
    }

    fn paint(&mut self, hwnd: HWND, key: Key, position: Point, mirrored: bool) -> io::Result<()> {
        let slot = match key.art {
            Artwork::Body(..) => &mut self.body,
            Artwork::Prop(_) => &mut self.prop,
        };
        let pixels = &Layer::render(slot, key)?.pixels;
        self.output.show(hwnd, pixels, position, mirrored, 255)
    }
}

/// Повторно используемый DIB и его контекст вывода для многослойного окна.
pub(super) struct Bitmap {
    dc: HDC,
    bitmap: HBITMAP,
    previous: HGDIOBJ,
    bits: NonNull<u8>,
    width: usize,
    height: usize,
}

impl Bitmap {
    /// Создаёт буфер с верхней строкой в начале памяти.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку размера, создания или выбора битмапа.
    pub(super) fn new(width: i32, height: i32) -> io::Result<Self> {
        if width <= 0
            || height <= 0
            || i64::from(width) * i64::from(height) > i64::from(i32::MAX) / 4
        {
            return Err(io::Error::other(resource!(ERROR_FRAME_SIZE)));
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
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
        // SAFETY: BITMAPINFO задаёт буфер размера width × height, bits доступен для записи.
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
            width: width as usize,
            height: height as usize,
        })
    }

    /// Переводит каналы в BGRA и передаёт кадр с общей прозрачностью в Win32.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку при выходе за границы DIB или отказе вывода слоя.
    pub(super) fn show(
        &mut self,
        hwnd: HWND,
        pixels: &Pixmap,
        position: Point,
        mirrored: bool,
        opacity: u8,
    ) -> io::Result<()> {
        if pixels.width() as usize > self.width || pixels.height() as usize > self.height {
            return Err(io::Error::other(resource!(ERROR_FRAME_SIZE)));
        }
        let origin = POINT {
            x: position.x,
            y: position.y,
        };
        let size = SIZE {
            cx: pixels.width() as i32,
            cy: pixels.height() as i32,
        };
        let source_origin = POINT::default();
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: opacity,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // SAFETY: DIB принадлежит self и содержит width × height пикселей BGRA.
        // Срез больше не используется, когда UpdateLayeredWindow синхронно читает битмап.
        unsafe {
            let target =
                std::slice::from_raw_parts_mut(self.bits.as_ptr(), self.width * self.height * 4);
            copy_bgra(pixels, target, self.width, mirrored);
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

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: Восстанавливаем прежний объект DC перед освобождением собственного битмапа.
        unsafe {
            SelectObject(self.dc, self.previous);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

fn copy_bgra(pixels: &Pixmap, target: &mut [u8], stride: usize, mirrored: bool) {
    let width = pixels.width() as usize;
    for (row, out) in pixels
        .data()
        .chunks_exact(width * 4)
        .zip(target.chunks_exact_mut(stride * 4))
    {
        let pixels = row.as_chunks::<4>().0;
        let output = out.as_chunks_mut::<4>().0;
        if mirrored {
            for (&[r, g, b, a], dest) in pixels.iter().rev().zip(output) {
                *dest = [b, g, r, a];
            }
        } else {
            for (&[r, g, b, a], dest) in pixels.iter().zip(output) {
                *dest = [b, g, r, a];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tail_trails_the_pet_on_both_legs_of_a_walk() {
        let mut surface = Surface::new().unwrap();
        for kind in [Character::Giraffe, Character::RedPanda, Character::Calico] {
            surface.set_character(kind);
            for mirrored in [false, true] {
                for pose in [
                    Pose::LedgeWalkNearPlace,
                    Pose::LedgeWalkFarPlace,
                    Pose::DragRunNearPass,
                ] {
                    let frame = Frame {
                        origin: Point::new(-68, -156),
                        size: Size::NORMAL,
                        pose,
                        blend: None,
                        mirrored,
                    };
                    let bounds = surface.visible_bounds(frame).unwrap();
                    let (left, right) = (-bounds.left, bounds.right);
                    assert!(
                        if mirrored { right > left } else { left > right },
                        "{kind:?} {pose:?} mirrored={mirrored}: {left} / {right}"
                    );
                }
            }
        }
    }

    #[test]
    fn sleeping_keeps_a_rounded_silhouette_on_the_same_support() {
        let mut surface = Surface::new().unwrap();
        for kind in Character::ALL {
            surface.set_character(kind);
            for percent in [20, 100, 200] {
                let mut frame = Frame {
                    origin: Point::new(0, 0),
                    size: Size::from_percent(percent),
                    pose: Pose::Idle,
                    blend: None,
                    mirrored: false,
                };
                let awake = surface.visible_bounds(frame).unwrap();
                frame.pose = Pose::SleepEnterCurl;
                let asleep = surface.visible_bounds(frame).unwrap();
                assert!(
                    asleep.bottom.abs_diff(awake.bottom) <= 1,
                    "{kind:?} {percent}%"
                );
                let height = asleep.bottom - asleep.top;
                let standing = awake.bottom - awake.top;
                assert!(
                    height * 100 >= standing * 85 && height < standing,
                    "{kind:?} {percent}%: {standing} -> {height}"
                );
            }
        }
    }

    #[test]
    fn sloth_ears_follow_the_sides_below_a_continuous_crown() {
        let mut pixels = Pixmap::new(WIDTH as u32, HEIGHT as u32).unwrap();
        thumbnail(&mut pixels, Character::Sloth, false);
        // Верх головы плавно расширяется до ушей, которые выступают только по бокам.
        let (rows, _) = pixels.pixels().as_chunks::<{ WIDTH as usize }>();
        let mut widths = Vec::new();
        for row in &rows[..rows.len() * 2 / 3] {
            let mut spans = row
                .split(|p| p.alpha() < 128)
                .filter(|span| !span.is_empty());
            if let Some(head) = spans.next() {
                assert!(spans.next().is_none(), "ears stick up above the crown");
                widths.push(head.len());
            }
        }
        assert!(
            widths.windows(2).any(|pair| pair[1] < pair[0]),
            "no ear contour above cheeks"
        );
    }

    #[test]
    fn each_treat_has_a_distinct_silhouette_and_a_grabbable_bite_point() {
        for percent in [20, 100, 200] {
            let size = Size::from_percent(percent);
            let pose = Pose::FoodFxTreat;
            let canvas = ASSET_CANVASES[pose.asset_index()];
            let mut silhouettes = std::collections::HashSet::new();
            for character in Character::ALL {
                let mut pixels = Pixmap::new(size.scale(32) as u32, size.scale(32) as u32).unwrap();
                plush::draw(&mut pixels, character, pose, None, canvas, false);
                let center = size.scale(16) as u32;
                assert!(pixels.pixel(center, center).unwrap().alpha() > 0);
                assert_eq!(pixels.pixel(0, 0).unwrap().alpha(), 0);
                if percent >= 100 {
                    let shape: Vec<_> = pixels.pixels().iter().map(|p| p.alpha() > 127).collect();
                    assert!(silhouettes.insert(shape), "{character:?} at {percent}%");
                }
            }
        }
    }

    #[test]
    fn crouching_lowers_the_visible_head_while_the_feet_stay_planted() {
        let mut surface = Surface::new().unwrap();
        for percent in [20, 100, 200] {
            let mut frame = Frame {
                origin: Point::new(-500, 143),
                pose: Pose::Crouch,
                blend: Some((Pose::Idle, 255)),
                size: Size::from_percent(percent),
                mirrored: false,
            };
            let tall = surface.visible_bounds(frame).unwrap();
            frame.blend = Some((Pose::Idle, 128));
            let middle = surface.visible_bounds(frame).unwrap();
            frame.blend = None;
            let low = surface.visible_bounds(frame).unwrap();
            assert!(tall.top < middle.top && middle.top < low.top, "{percent}%");
            for bounds in [tall, middle, low] {
                assert!((bounds.bottom - frame.origin.y - frame.size.scale(156)).abs() <= 1);
            }
        }
    }

    #[test]
    fn changing_appearance_preserves_ground_and_clear_margins_in_either_direction() {
        let mut surface = Surface::new().unwrap();
        for percent in [20, 100, 200] {
            let size = Size::from_percent(percent);
            for character in Character::ALL {
                surface.set_character(character);
                let mut frame = Frame {
                    origin: Point::new(-400, 275),
                    pose: Pose::Idle,
                    blend: None,
                    size,
                    mirrored: false,
                };
                let bounds = surface.visible_bounds(frame).unwrap();
                let origin = frame.draw_origin();
                assert!(
                    bounds.left > origin.x && bounds.right < origin.x + size.width(),
                    "{character:?} {percent}% {} {} {}",
                    bounds.left - origin.x,
                    bounds.right - origin.x,
                    size.width()
                );
                assert!(bounds.top > origin.y && bounds.top < origin.y + size.height() / 2);
                assert!((bounds.bottom - origin.y - size.scale(156)).abs() <= 1);
                frame.mirrored = true;
                let reflected = surface.visible_bounds(frame).unwrap();
                let right = frame.draw_origin().x + size.width();
                assert_eq!(right - reflected.right, bounds.left - origin.x);
                assert_eq!(right - reflected.left, bounds.right - origin.x);
                assert_eq!(reflected.bottom, bounds.bottom);
            }
        }
    }

    #[test]
    fn every_body_key_keeps_a_visible_hat_above_the_face_without_clipping_at_display_scales() {
        for percent in [20, 100, 200] {
            let size = Size::from_percent(percent);
            let mut image = Pixmap::new(size.width() as u32, size.height() as u32).unwrap();
            for &pose in BODY_POSES {
                for kind in Character::ALL {
                    plush::draw(
                        &mut image,
                        kind,
                        pose,
                        None,
                        ASSET_CANVASES[pose.asset_index()],
                        true,
                    );
                    let w = image.width() as usize;
                    let rows = image.data().chunks_exact(w * 4);
                    assert!(
                        rows.clone().next().unwrap().iter().all(|&v| v == 0),
                        "{kind:?} {pose:?} {percent}%"
                    );
                    let mut area = 0;
                    for row in rows.take(size.scale(87) as usize) {
                        for (x, &[r, g, b, a]) in row.as_chunks::<4>().0.iter().enumerate() {
                            assert!(r <= a && g <= a && b <= a);
                            if a > 100
                                && r > g.saturating_add(85)
                                && r > b.saturating_add(68)
                                && b >= g
                            {
                                assert!(x > 0 && x < w - 1);
                                area += 1;
                            }
                        }
                    }
                    assert!(
                        area > size.scale(16).pow(2),
                        "{kind:?} {pose:?} {percent}% area {area}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_first_bite_removes_only_the_near_part_of_each_serving() {
        // Окно порции и тело масштабируются раздельно. Сравниваем экранные точки.
        for percent in [20, 100, 200] {
            let size = Size::from_percent(percent);
            for kind in Character::ALL {
                for pose in [Pose::MealFxWhole, Pose::MealFxBitten] {
                    let canvas = ASSET_CANVASES[pose.asset_index()];
                    let [w, h, x, y] = canvas.map(|v| size.scale(v));
                    let mut pixels = Pixmap::new(w as u32, h as u32).unwrap();
                    plush::draw(&mut pixels, kind, pose, None, canvas, false);
                    let covered = |mouth_x, mouth_y| {
                        let px = x + size.scale(mouth_x) - size.scale(104);
                        let py = y + size.scale(mouth_y) - size.scale(130);
                        pixels.pixel(px as u32, py as u32).unwrap().alpha() > 0
                    };
                    assert_eq!(
                        covered(96, 132),
                        pose == Pose::MealFxWhole,
                        "{kind:?} {pose:?} {percent}% near"
                    );
                    assert!(covered(112, 128), "{kind:?} {pose:?} {percent}% far");
                    assert_eq!(pixels.pixel(0, 0).unwrap().alpha(), 0);
                }
            }
        }
    }

    #[test]
    fn chewing_keeps_the_head_steady_after_each_bite() {
        use crate::pet::{Action, Desktop, Monitor, Pet, PetCommand};
        use std::time::Duration;
        let desktop = Desktop::new(
            Monitor::new(Point::new(0, 0), Point::new(1200, 940), 900),
            vec![],
            vec![],
        );
        let mut pet = Pet::new(
            Point::new(700, 744),
            Point::new(4, 4),
            Size::NORMAL,
            desktop,
        );
        pet.update(Action::Command(PetCommand::Feed), Duration::ZERO);
        let mut surface = Surface::new().unwrap();
        for chew in [719, 1353] {
            let view = |ms| pet.view(Duration::from_millis(ms));
            let before = surface.visible_bounds(view(chew - 1).frame).unwrap();
            let after = surface.visible_bounds(view(chew).frame).unwrap();
            assert!(
                before.top.abs_diff(after.top) <= 1,
                "{chew} ms: {} → {}",
                before.top,
                after.top
            );
        }
    }

    #[test]
    fn props_cover_their_interaction_targets_and_leave_the_corners_clear() {
        for (pose, x, y) in [
            (Pose::FoodFxTreat, 16, 16),
            (Pose::HeartFxRise, 16, 16),
            (Pose::SleepFxZ, 17, 16),
        ] {
            let canvas = ASSET_CANVASES[pose.asset_index()];
            for scale in [20, 100, 200] {
                let size = Size::from_percent(scale);
                let mut pixels =
                    Pixmap::new(size.scale(canvas[0]) as u32, size.scale(canvas[1]) as u32)
                        .unwrap();
                plush::draw(&mut pixels, Character::default(), pose, None, canvas, false);
                let alpha = |x, y| {
                    pixels
                        .pixel(size.scale(x) as u32, size.scale(y) as u32)
                        .unwrap()
                        .alpha()
                };
                assert!(alpha(x, y) > 0, "{pose:?} {scale}%");
                assert_eq!(alpha(0, 0), 0, "{pose:?} {scale}%");
            }
        }
    }

    #[test]
    fn facing_left_reflects_the_layer_preserving_premultiplied_opacity() {
        let mut pixels = Pixmap::new(2, 1).unwrap();
        pixels
            .data_mut()
            .copy_from_slice(&[123, 64, 0, 128, 0, 30, 204, 255]);
        let mut target = [0; MAX_WIDTH as usize * 4];
        copy_bgra(&pixels, &mut target, MAX_WIDTH as usize, true);
        assert_eq!(target[..8], [204, 30, 0, 255, 0, 64, 123, 128]);
        copy_bgra(&pixels, &mut target, MAX_WIDTH as usize, false);
        assert_eq!(target[..8], [0, 64, 123, 128, 204, 30, 0, 255]);
    }
}
