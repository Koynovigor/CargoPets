//! Векторные слои в логических координатах каталога.
mod features;
mod food;
mod hat;
mod props;
mod rig;
mod sketch;
/// Праздничные декорации и групповая сцена.
pub(super) mod winter;

use crate::pet::Pose;
use rig::Rig;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path,
    PathBuilder, Pixmap, Point, RadialGradient, Rect, SpreadMode, Stroke, Transform,
};

/// Стабильные идентификаторы оформления для настроек текущего пользователя.
#[derive(Default, Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub(super) enum Character {
    /// Золотистый пятнистый рисунок.
    #[default]
    Giraffe = 0,
    /// Розовые жабры.
    Axolotl = 1,
    /// Пятачок и складчатые уши.
    Pig = 2,
    /// Рыжая шерсть и белая маска.
    RedPanda = 3,
    /// Свисающие уши и пятно вокруг глаза.
    Puppy = 4,
    /// Тёмные полоски на светлой маске.
    Sloth = 5,
    /// Круглые уши и угольная шерсть.
    Bear = 6,
    /// Трёхцветная шерсть.
    Calico = 7,
}

impl Character {
    /// Порядок миниатюр в настройках.
    pub(super) const ALL: [Self; 8] = [
        Self::Giraffe,
        Self::Axolotl,
        Self::Pig,
        Self::RedPanda,
        Self::Puppy,
        Self::Sloth,
        Self::Bear,
        Self::Calico,
    ];

    /// Находит оформление по коду из реестра или поля выбора.
    pub(super) fn from_code(code: u32) -> Option<Self> {
        Self::ALL.into_iter().find(|&kind| kind as u32 == code)
    }

    // Расстояние от начала локального контура мордочки до линии сомкнутых губ.
    fn snout_drop(self) -> f32 {
        match self {
            Self::Giraffe => 15.,
            Self::Pig => 10.,
            _ => 0.,
        }
    }

    fn palette(self) -> Palette {
        use Character::*;
        let (light, shade, accent, edge) = match self {
            Giraffe => (0xfff9e9, 0xffc289, 0xed6413, 0x7b2f0d),
            Axolotl => (0xfffbf1, 0xffd3db, 0xf499ad, 0x8a585e),
            Pig => (0xffeee3, 0xffa5ab, 0xd88081, 0x864546),
            RedPanda => (0xffac62, 0xcc5122, 0x53291c, 0x461e11),
            Puppy => (0xffedc1, 0xe69c58, 0x6a3925, 0x502714),
            Sloth => (0xe0b693, 0x9c6547, 0x6c402e, 0x412012),
            Bear => (0x67555a, 0x352636, 0xc48f5b, 0x100e11),
            Calico => (0xfffcf7, 0xf2c998, 0xd78b47, 0x664634),
        };
        Palette {
            light,
            shade,
            accent,
            edge,
        }
    }
}

#[derive(Clone, Copy)]
struct Palette {
    light: u32,
    shade: u32,
    accent: u32,
    edge: u32,
}

const MILK: u32 = 0xfff1d6;
const INK: u32 = 0x3b1a11;
const PINK: u32 = 0xff8c9d;
const WHITE: u32 = 0xfffdf4;

fn color(rgb: u32, alpha: u8) -> Color {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color::from_rgba8(r, g, b, alpha)
}

fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Path {
    // Все радиусы задаются положительными размерами деталей.
    PathBuilder::from_oval(Rect::from_xywh(x - rx, y - ry, 2. * rx, 2. * ry).expect("размер овала"))
        .expect("контур овала")
}

// Каждая кривая содержит две управляющие точки и конец сегмента.
fn curve(start: [f32; 2], segments: &[[f32; 6]]) -> Path {
    let mut path = PathBuilder::new();
    path.move_to(start[0], start[1]);
    for &[a, b, c, d, x, y] in segments {
        path.cubic_to(a, b, c, d, x, y);
    }
    path.finish().expect("кривая содержит сегмент")
}

struct Canvas<'a> {
    pixels: &'a mut Pixmap,
    transform: Transform,
}

impl Canvas<'_> {
    fn at(&mut self, x: f32, y: f32, degrees: f32, sx: f32, sy: f32) -> Canvas<'_> {
        Canvas {
            pixels: self.pixels,
            transform: self
                .transform
                .pre_translate(x, y)
                .pre_rotate(degrees)
                .pre_scale(sx, sy),
        }
    }

    fn fill(&mut self, path: &Path, rgb: u32) {
        self.tint(path, rgb, 255);
    }

    fn tint(&mut self, path: &Path, rgb: u32, alpha: u8) {
        let mut paint = Paint::default();
        paint.set_color(color(rgb, alpha));
        self.pixels
            .fill_path(path, &paint, FillRule::Winding, self.transform, None);
    }

    fn line(&mut self, path: &Path, rgb: u32, width: f32) {
        self.line_with_alpha(path, rgb, width, 255);
    }

    fn line_with_alpha(&mut self, path: &Path, rgb: u32, width: f32, alpha: u8) {
        let mut paint = Paint::default();
        paint.set_color(color(rgb, alpha));
        let stroke = Stroke {
            width,
            line_join: LineJoin::Round,
            line_cap: LineCap::Round,
            ..Stroke::default()
        };
        self.pixels
            .stroke_path(path, &paint, &stroke, self.transform, None);
    }

    fn gradient(&mut self, path: &Path, stops: Vec<GradientStop>) {
        let b = path.bounds();
        let transform =
            Transform::from_translate(b.left() + b.width() * 0.41, b.top() + b.height() * 0.31)
                .pre_scale(b.width() * 0.62, b.height() * 0.70);
        let center = Point::from_xy(0., 0.);
        if let Some(shader) =
            RadialGradient::new(center, 0., center, 1., stops, SpreadMode::Pad, transform)
        {
            let paint = Paint {
                shader,
                ..Paint::default()
            };
            self.pixels
                .fill_path(path, &paint, FillRule::Winding, self.transform, None);
        }
    }

    fn shade(&mut self, path: &Path, light: u32, shadow: u32, highlight_radius: f32) {
        self.gradient(
            path,
            vec![
                GradientStop::new(highlight_radius, color(light, 255)),
                GradientStop::new(1., color(shadow, 255)),
            ],
        );
    }

    fn plush(&mut self, path: &Path, light: u32, shadow: u32, edge: u32) {
        self.shade(path, light, shadow, 0.12);
        self.line(path, edge, 1.45);
    }

    fn coat(&mut self, kind: Character, colors: Palette) {
        let mut stops = vec![GradientStop::new(0., color(colors.light, 255))];
        if kind == Character::Giraffe {
            stops.push(GradientStop::new(0.6, color(0xffedc1, 255)));
        }
        stops.push(GradientStop::new(1., color(colors.shade, 255)));
        if let Some(shader) = LinearGradient::new(
            Point::from_xy(74., 65.),
            Point::from_xy(74., 153.),
            stops,
            SpreadMode::Pad,
            Transform::identity(),
        ) {
            let paint = Paint {
                shader,
                ..Paint::default()
            };
            self.pixels.fill_path(
                &sketch::BODY,
                &paint,
                FillRule::Winding,
                self.transform,
                None,
            );
        }
    }

    fn pattern(&mut self, kind: Character, colors: Palette) {
        let Some(mut mask) = Mask::new(self.pixels.width(), self.pixels.height()) else {
            return;
        };
        mask.fill_path(&sketch::BODY, FillRule::Winding, true, self.transform);
        let mut piece = |path: &Path, rgb, opacity| {
            let mut paint = Paint::default();
            paint.set_color(color(rgb, opacity));
            self.pixels
                .fill_path(path, &paint, FillRule::Winding, self.transform, Some(&mask));
        };
        if kind == Character::Giraffe {
            piece(&sketch::SPOTS, colors.accent, 255);
            piece(&sketch::DARK_SPOTS, 0xc34508, 255);
        }
        piece(&sketch::SHADE, colors.edge, 19);
        // Общий свет поверх окраски сохраняет объём и на светлых, и на тёмных пятнах.
        self.gradient(
            &sketch::BODY,
            vec![
                GradientStop::new(0., color(MILK, 48)),
                GradientStop::new(0.48, color(MILK, 0)),
                GradientStop::new(0.58, color(colors.edge, 0)),
                GradientStop::new(0.85, color(colors.edge, 35)),
                GradientStop::new(1., color(colors.edge, 92)),
            ],
        );
        self.line_with_alpha(&sketch::BODY, colors.edge, 1.65, 225);
    }

    fn soft(&mut self, path: &Path, rgb: u32, alpha: u8) {
        self.gradient(
            path,
            vec![
                GradientStop::new(0., color(rgb, alpha)),
                GradientStop::new(0.4, color(rgb, alpha / 2)),
                GradientStop::new(0.67, color(rgb, 0)),
            ],
        );
    }
}

/// Рисует позу в очищенном буфере RGBA с предумноженной альфой.
pub(super) fn draw(
    pixels: &mut Pixmap,
    character: Character,
    pose: Pose,
    blend: Option<(Pose, u8)>,
    canvas: [i32; 4],
    festive: bool,
) {
    pixels.fill(Color::TRANSPARENT);
    let transform = Transform::from_scale(
        pixels.width() as f32 / canvas[0] as f32,
        pixels.height() as f32 / canvas[1] as f32,
    );
    let mut layer = Canvas { pixels, transform };
    if props::draw(&mut layer, pose, character) {
        // Едва заметная кайма сглаживания не должна перехватывать щелчки на рабочем столе.
        for pixel in pixels.data_mut().as_chunks_mut::<4>().0 {
            if pixel[3] < 16 {
                *pixel = [0; 4];
            }
        }
    } else {
        features::body(
            &mut layer,
            character,
            Rig::sample(pose, blend, character),
            festive,
        );
    }
}
