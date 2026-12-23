use super::*;
/// Ширина декорации с ёлкой в исходном масштабе.
pub(in crate::windows) const GIFT_WIDTH: i32 = 292;
/// Высота праздничного слоя с полями.
pub(in crate::windows) const GIFT_HEIGHT: i32 = 272;
/// Высота слоя над началом холста питомца.
pub(in crate::windows) const GIFT_TOP: i32 = 100;
const ROWS: [(f32, f32); 4] = [(118., -39.), (100., -96.), (80., -150.), (56., -203.)];

fn lamps(garland: &mut Canvas<'_>, i: usize, w: f32, time: f32) {
    for j in 0..=9 {
        let t = j as f32 / 9.;
        let x = -66. + 139. * t;
        let y = -18. + (84. - 64. * t) * t;
        let brightness = 0.5 + 0.5 * (time * 4.2 + i as f32 * 2.8 + j as f32 * 0.9).sin();
        let rgb = LIGHTS[(i + j) % 5];
        let mut lamp = garland.at(x, y, 0., 100. / w, 1.);
        let halo = 12. + 9. * brightness;
        lamp.halo([0., 0., halo, halo], rgb, (brightness * 170.) as u8);
        lamp.fill(&oval(0., 0., 3.7, 3.7), rgb);
        lamp.tint(
            &oval(-0.4, -0.8, 2.3, 2.3),
            WHITE,
            (brightness * 235.) as u8,
        );
    }
}

fn crown(i: usize, time: f32) -> (f32, f32, f32) {
    let sway = (time * 1.8 + i as f32 * 0.6).sin() * 0.95;
    (
        sway,
        if i == 3 { 0.84 } else { 1. },
        if i.is_multiple_of(2) { 1. } else { -1. },
    )
}

// Ветви с нависающими снежными кромками. Начало координат у основания ствола.
fn tree(c: &mut Canvas<'_>, motion: Option<f32>) {
    let time = motion.unwrap_or_default();
    c.tint(&oval(0., -4., 105., 9.), 0x18344a, 75);
    let trunk = curve(
        [-22., -51.],
        &[
            [-22., -51., -19., -6., -19., -6.],
            [-9., 0., 10., 0., 20., -6.],
            [20., -6., 24., -51., 24., -51.],
        ],
    );
    c.plush(&trunk, 0xb96238, 0x632b2c, WINE);
    for (i, (w, y)) in ROWS.into_iter().enumerate() {
        let (sway, height, slope) = crown(i, time);
        let mut layer = c.at(0., y, sway, w / 100., height);
        let bough = curve(
            [0., -107.],
            &[
                [-28., -95., -44., -46., -98., -9.],
                [-111., 2., -95., 12., -63., 8.],
                [-62., 20., -40., 24., -17., 13.],
                [-13., 27., 14., 26., 26., 13.],
                [52., 24., 66., 18., 68., 8.],
                [104., 14., 110., 2., 98., -10.],
                [50., -42., 31., -92., 0., -107.],
            ],
        );
        layer.plush(&bough, 0x2aac83, 0x064a43, PINE);
        // Длинные веточки выступают из-под каждой юбки, короткие ловят свет сверху.
        for side in [-1., 1.] {
            let mut half = layer.at(0., 0., 0., side, 1.);
            let mut needles = PathBuilder::new();
            for j in 0..19 {
                let t = j as f32 / 19.;
                let x = 6. + 70. * t;
                let y = -80. + 62. * t + noise(j + 86) * 5.;
                needles.move_to(x, y);
                needles.quad_to(x + 5., y + 10., x + 17., y + 14.);
                needles.quad_to(x + 9., y + 14., x + 4., y + 10.);
                needles.line_to(x + 9., y + 17.);
                needles.quad_to(x - 4., y + 13., x, y);
            }
            if let Some(path) = needles.finish() {
                half.tint(&path, 0x6ee5aa, 85);
                half.line_with_alpha(&path, 0x064640, 0.85, 110);
            }
        }
        let snow = curve(
            [-100., -7.],
            &[
                [-90., -7., -80., -11., -69., -18.],
                [-74., -7., -72., -3., -59., -3.],
                [-42., -3., -32., -7., -20., -11.],
                [-13., 5., 4., 9., 25., -7.],
                [42., -2., 63., 0., 68., -11.],
                [82., -5., 93., -5., 102., -4.],
                [107., 8., 90., 11., 68., 7.],
                [64., 17., 50., 23., 26., 12.],
                [12., 26., -12., 26., -17., 12.],
                [-36., 22., -58., 21., -63., 7.],
                [-89., 11., -107., 7., -100., -7.],
            ],
        );
        layer.gradient(
            &snow,
            vec![
                GradientStop::new(0., color(WHITE, 255)),
                GradientStop::new(1., color(0xa4dfe8, 255)),
            ],
        );
        layer.line(&snow, 0x347783, 1.5);
        layer.line_with_alpha(
            &curve([-54., 2.], &[[-42., 1., -29., -2., -22., -5.]]),
            WHITE,
            2.7,
            211,
        );
        let mut garland = layer.at(0., -24., 0., slope, 1.);
        garland.line(
            &curve([-66., -18.], &[[-44., 5., 3., 23., 73., 2.]]),
            PINE,
            5.,
        );
        garland.line(
            &curve([-66., -18.], &[[-44., 5., 3., 23., 73., 2.]]),
            GOLD,
            2.4,
        );
        if let Some(time) = motion {
            lamps(&mut garland, i, w, time);
        }
        for (j, (x, y)) in [(-51., -14.), (2., -36.), (53., -21.)]
            .into_iter()
            .enumerate()
        {
            let a = (time * 1.97 + (i * 3 + j) as f32).sin() * 6.;
            let mut pivot = layer.at(x, y - 13., a, 100. / w, 1.);
            let mut ball = pivot.at(0., 13., 0., 1., 1.);
            let idx = (i + j * 2) % 5;
            ball.tint(&oval(2., 2.5, 9.5, 9.5), 0x00293a, 88);
            ball.line(&segment([0., -13.], [0., -4.]), GOLD, 3.);
            ball.plush(
                &oval(0., 0., 8.4, 9.),
                LIGHTS[idx],
                [0xe26922, 0xa51243, 0x3576bb, 0xe13845, 0x8b417e][idx],
                PINE,
            );
            ball.fill(&oval(-2.7, -3.5, 2.4, 2.1), WHITE);
            ball.line_with_alpha(
                &curve([1., 6.], &[[5., 6., 6., 3., 6., 1.]]),
                LEMON,
                1.4,
                195,
            );
        }
    }
    let mut top = c.at(0., -295., (time * 1.7).sin() * 4., 1., 1.);
    top.halo([0., 0., 75., 75.], GOLD, 170);
    top.plush(&star(30., 5, 0.52), WHITE, GOLD, 0xb85b1e);
    top.fill(&star(19., 5, 0.47), LEMON);
    if motion.is_some() {
        glint(&mut top, -6., -5., 10., time * 4.);
    }
}

fn box_base(c: &mut Canvas<'_>) {
    let shape = curve(
        [-21., 0.],
        &[
            [-21., 0., -20., 22., -20., 22.],
            [-19., 29., 18., 29., 20., 22.],
            [20., 22., 21., 0., 21., 0.],
        ],
    );
    c.plush(&shape, 0xff6168, 0xbd0e40, WINE);
    c.line(&segment([0., 2.], [0., 24.]), GOLD, 8.);
    c.line(&segment([-2., 2.], [-2., 24.]), LEMON, 1.7);
    for x in [-13., 13.] {
        c.at(x, 15., 0., 1., 1.).fill(&star(3.4, 4, 0.4), LEMON);
    }
}

fn lid(c: &mut Canvas<'_>) {
    let rim = curve(
        [-23., -3.],
        &[
            [-18., -6., 18., -6., 23., -3.],
            [25., -2., 25., 6., 22., 7.],
            [16., 10., -16., 10., -22., 7.],
            [-25., 6., -25., -2., -23., -3.],
        ],
    );
    c.plush(&rim, 0xff8c7a, 0xe72c43, WINE);
    for side in [-1., 1.] {
        let mut ribbon = c.at(0., -4., 0., side, 1.);
        let looped = curve(
            [0., 0.],
            &[[3., -13., 15., -16., 15., -6.], [15., -1., 6., 1., 0., 0.]],
        );
        ribbon.plush(&looped, LEMON, 0xf49625, 0x9e4428);
        ribbon.line(
            &curve([3., -2.], &[[5., -4., 9., -7., 12., -6.]]),
            0xcc6222,
            1.5,
        );
    }
    c.line(&segment([0., -4.], [0., 8.]), GOLD, 8.);
    c.plush(&oval(0., -4., 5., 4.5), LEMON, GOLD, 0xab4c28);
}

/// Рисует ёлку, тянущуюся лапку и летящую крышку поверх активного питомца.
pub(in crate::windows) fn gift(pixels: &mut Pixmap, g: Gift, mirrored: bool, kind: Character) {
    let sx = pixels.width() as f32 / GIFT_WIDTH as f32;
    let sy = pixels.height() as f32 / GIFT_HEIGHT as f32;
    let transform = Transform::from_scale(sx, sy)
        .pre_translate(
            if mirrored { GIFT_WIDTH as f32 } else { 0. },
            GIFT_TOP as f32,
        )
        .pre_scale(if mirrored { -1. } else { 1. }, 1.);
    let mut c = Canvas { pixels, transform };
    if g.tree > 0.001 {
        let growth = 0.67 * g.tree * (1. + 0.18 * (PI * g.tree).sin());
        tree(&mut c.at(188., 155., 0., growth, growth), Some(g.seconds));
    }
    let show = smooth((g.tree - 0.4) / 0.6) * (1. - smooth(g.reveal * 1.6));
    if show > 0.001 {
        let x = g.ribbon.x as f32;
        let y = g.ribbon.y as f32;
        let mut parcel = c.at(x, y + (1. - show) * 25., 0., show, show);
        box_base(&mut parcel);
        let t = g.open;
        parcel.halo([0., -9., 44., 41.], GOLD, (t * 203.) as u8);
        lid(&mut parcel.at(
            52. * t,
            -56. * 4. * t * (1. - t) + 12. * t,
            136. * t,
            1. - t * 0.3,
            1. - t * 0.3,
        ));
        if g.reach > 0.01 && t < 0.98 {
            let hand = g.reach * (1. - t);
            let k = smooth(hand * 4.);
            if k > 0.02 {
                let x = 111. + (x - 111.) * hand;
                let y = 138. - 14. * hand;
                holding_paw(&mut c.at(x, y, 0., k, k), kind, hand);
            }
        }
    }
    if g.open > 0. {
        for i in 0..10 {
            let u = (g.reveal + g.open - 0.6) / 1.4;
            if (0.0..1.0).contains(&u) {
                let a = i as f32 * TAU / 10.;
                glint(
                    &mut c,
                    110. + a.sin() * u * 52.,
                    111. - u * (45. + 28. * a.cos()),
                    5. * (1. - u) + 0.3,
                    g.seconds * 7. + a,
                );
            }
        }
    }
}

/// Растр ветвей и коробок на время одной встречи.
pub(super) struct Fir {
    pixels: Pixmap,
    foot: i32,
}

impl Fir {
    /// Строит неподвижные ярусы в масштабе гостей.
    pub(super) fn new(size: Size) -> Option<Self> {
        let scale = size.percent() as f32 / 100.;
        let foot = size.scale(433);
        let width = size.scale(146);
        let mut pixels = Pixmap::new((2 * width) as u32, (foot + size.scale(10)) as u32)?;
        let mut c = Canvas {
            pixels: &mut pixels,
            transform: Transform::from_translate(width as f32, foot as f32).pre_scale(scale, scale),
        };
        tree(&mut c.at(0., 0., 0., 1., 1.14), None);
        for side in [-1., 1.] {
            let mut present = c.at(side * 63., -29., 0., 1., 1.);
            box_base(&mut present);
            lid(&mut present);
        }
        Some(Self { pixels, foot })
    }

    /// Выращивает ёлку, меняет яркость ламп и блика на звезде.
    pub(super) fn show(&self, c: &mut Canvas<'_>, x: f32, floor: f32, scale: f32, time: f32) {
        let f = smooth(time / 1.1);
        if f <= 0.001 {
            return;
        }
        let growth = f * (1. + 0.13 * (PI * f).sin());
        let transform = Transform::from_translate(x, floor)
            .pre_scale(growth, growth)
            .pre_translate(-0.5 * self.pixels.width() as f32, -(self.foot as f32));
        let paint = PixmapPaint {
            quality: tiny_skia::FilterQuality::Bilinear,
            ..Default::default()
        };
        c.pixels
            .draw_pixmap(0, 0, self.pixels.as_ref(), &paint, transform, None);
        let s = scale * growth;
        let mut fir = c.at(x, floor, 0., s, 1.14 * s);
        for (i, (w, y)) in ROWS.into_iter().enumerate() {
            let (sway, height, slope) = crown(i, 0.);
            let mut layer = fir.at(0., y, sway, w / 100., height);
            lamps(&mut layer.at(0., -24., 0., slope, 1.), i, w, time);
        }
        glint(&mut fir, -6., -300., 11., time * 4.);
    }
}
