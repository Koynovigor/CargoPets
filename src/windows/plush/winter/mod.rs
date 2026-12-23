//! Общая ёлка, упаковка, снег и огни праздника в координатах площадки.
mod clock;
mod fireworks;
mod party;
mod snow;
mod tree;

use clock::{clock, number};
use fireworks::fireworks;
pub(in crate::windows) use party::PartyArt;
pub(in crate::windows) use snow::snow;
use snow::snowfall;
use std::f32::consts::{PI, TAU};
pub(in crate::windows) use tree::{GIFT_HEIGHT, GIFT_TOP, GIFT_WIDTH, gift};

use super::{Canvas, Character, WHITE, color, curve, oval};
use crate::pet::{Celebration, Gift, Screen, Size, Snow};
use tiny_skia::{GradientStop, Path, PathBuilder, Pixmap, PixmapPaint, Point, Rect, Transform};

const GOLD: u32 = 0xffbe42;
const LEMON: u32 = 0xffef8c;
const PINE: u32 = 0x103d43;
const WINE: u32 = 0x701e35;
const LIGHTS: [u32; 5] = [0xffdb59, 0xf74965, 0x70edff, 0xff9155, 0xf6b5ff];

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn noise(id: u32) -> f32 {
    let x = id.wrapping_mul(0x9e3779b9);
    let x = (x ^ (x >> 16)).wrapping_mul(0x85ebca6b);
    (x ^ (x >> 13)) as f32 / u32::MAX as f32
}

fn star(r: f32, points: i32, ratio: f32) -> Path {
    let mut p = PathBuilder::new();
    for i in 0..points * 2 {
        let a = PI * i as f32 / points as f32;
        let length = if i % 2 == 0 { r } else { r * ratio };
        let x = a.sin() * length;
        let y = -a.cos() * length;
        if i == 0 {
            p.move_to(x, y);
        } else {
            p.line_to(x, y);
        }
    }
    p.close();
    p.finish().expect("у звезды не меньше четырёх лучей")
}

fn segment(a: [f32; 2], b: [f32; 2]) -> Path {
    let mut p = PathBuilder::new();
    p.move_to(a[0], a[1]);
    p.line_to(b[0], b[1]);
    p.finish().expect("отрезок содержит две точки")
}

fn glint(c: &mut Canvas<'_>, x: f32, y: f32, r: f32, t: f32) {
    let mut light = c.at(x, y, 12. * t.sin(), 1., 1.18);
    let k = r * (0.72 + 0.28 * t.sin());
    light.halo([0., 0., r * 2.4, r * 2.4], LEMON, 150);
    light.fill(&star(k, 4, 0.24), WHITE);
}

impl Canvas<'_> {
    // Мягкое свечение не имеет контура. Ограничиваем работу эллипсом внутри растрового слоя.
    fn halo(&mut self, ellipse: [f32; 4], rgb: u32, alpha: u8) {
        self.light::<false>(ellipse, rgb, alpha);
    }

    // Для мелких искр с плотным ядром считаем сглаживание прямо по расстоянию до центра.
    fn light<const SPARK: bool>(&mut self, [x, y, w, h]: [f32; 4], rgb: u32, alpha: u8) {
        if alpha == 0 {
            return;
        }
        let tr = self.transform;
        let mut center = Point::from_xy(x, y);
        tr.map_point(&mut center);
        let rx = (w * tr.sx).hypot(h * tr.kx);
        let ry = (w * tr.ky).hypot(h * tr.sy);
        if rx < 0.1 || ry < 0.1 {
            return;
        }
        let width = self.pixels.width() as usize;
        let left = ((center.x - rx) as usize).min(width);
        let right = ((center.x + rx).ceil() as usize).min(width);
        let top = (center.y - ry) as usize;
        let end = ((center.y + ry).ceil() as usize).min(self.pixels.height() as usize);
        let [_, r, g, b] = rgb.to_be_bytes();
        let data = self.pixels.data_mut().as_chunks_mut::<4>().0;
        for y in top..end {
            let dy = (y as f32 + 0.5 - center.y) / ry;
            let h = 1. - dy * dy;
            let row = &mut data[y * width + left..y * width + right];
            for (i, p) in row.iter_mut().enumerate() {
                let dx = ((left + i) as f32 + 0.5 - center.x) / rx;
                let intensity = (h - dx * dx).max(0.);
                let weight = if SPARK {
                    (intensity * 1.45).min(1.)
                } else {
                    intensity.powi(4)
                };
                let a = (alpha as f32 * weight) as u16;
                if a > 0 {
                    for (dst, src) in p.iter_mut().zip([r, g, b, 255]) {
                        *dst =
                            ((u16::from(*dst) * (255 - a) + u16::from(src) * a + 127) / 255) as u8;
                    }
                }
            }
        }
    }
}

// Передняя лапа имеет ту же окраску, светлую кромку и разделение пальцев, что и опорные.
// Ножка бокала проходит за объёмной ладошкой и перед дальним пальцем.
fn holding_paw(c: &mut Canvas<'_>, kind: Character, lift: f32) {
    let mut palm = c.at(-8., 3. + lift * 3., -9. - lift * 21., -1.55, 1.35);
    palm.at(0., 1.8, 0., 1., 1.)
        .tint(&super::sketch::PAW, 0x31182f, 69);
    super::features::paw_detail(&mut palm, kind);
}
