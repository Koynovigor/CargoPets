//! Угощения для поиска и кормления. Начало координат совпадает с центром порции.
use super::{Canvas, Character, INK, MILK, color, curve, oval};
use tiny_skia::{BlendMode, FillRule, Paint, Stroke};

/// Рисует угощение выбранного питомца вокруг точки захвата.
pub(super) fn draw(layer: &mut Canvas<'_>, character: Character) {
    match character {
        Character::Giraffe => fruit(layer, true),
        Character::Pig => fruit(layer, false),
        Character::Axolotl => shrimp(layer),
        Character::RedPanda => bamboo(layer),
        Character::Puppy => biscuit(&mut layer.at(0., 0., 0., 0.92, 0.92)),
        Character::Sloth => flower(layer),
        Character::Bear => honey(layer),
        Character::Calico => fish(layer),
    }
}

/// Кладёт еду вдоль линии между двумя точками укуса на холсте кормления.
pub(super) fn serving(layer: &mut Canvas<'_>, character: Character, bitten: bool) {
    let mut plate = layer.at(0., 0., -14., 0.8, 0.8);
    match character {
        Character::Giraffe => fruit(&mut plate.at(0., -6., 0., 1.48, 1.34), true),
        Character::Pig => fruit(&mut plate.at(0., -3., 0., 1.36, 1.36), false),
        Character::Axolotl => shrimp(&mut plate.at(0., 5., 0., -1.48, 1.4)),
        Character::RedPanda => bamboo(&mut plate.at(0., 0., 66., 1.35, 1.35)),
        Character::Puppy => biscuit(&mut plate.at(0., 0., 30., 1.35, 1.35)),
        Character::Sloth => flower(&mut plate.at(0., 0., 0., 1.24, 1.24)),
        Character::Bear => honeycomb(&mut plate),
        Character::Calico => fish(&mut plate.at(0., 0., 0., 1.32, 1.32)),
    }
    if bitten {
        take_bite(&mut plate);
    }
}

fn take_bite(layer: &mut Canvas<'_>) {
    let bite = curve(
        [-30., -30.],
        &[
            [-15., -30., -2., -30., -2., -15.],
            [1., -14., 2., -10., 0., -7.],
            [5., -6., 6., -1., 2., 2.],
            [5., 6., 3., 10., -1., 11.],
            [1., 18., -9., 30., -30., 30.],
        ],
    );
    // Светлый срез остаётся внутри исходного силуэта, включая узкие края лепестков.
    let mut paint = Paint {
        blend_mode: BlendMode::SourceAtop,
        ..Paint::default()
    };
    paint.set_color(color(MILK, 222));
    layer.pixels.stroke_path(
        &bite,
        &paint,
        &Stroke {
            width: 3.,
            ..Stroke::default()
        },
        layer.transform,
        None,
    );
    paint.blend_mode = BlendMode::Clear;
    layer
        .pixels
        .fill_path(&bite, &paint, FillRule::Winding, layer.transform, None);
}

fn honeycomb(layer: &mut Canvas<'_>) {
    let cell = curve(
        [0., -7.],
        &[
            [0., -7., 6., -3.5, 6., -3.5],
            [6., -3.5, 6., 3.5, 6., 3.5],
            [6., 3.5, 0., 7., 0., 7.],
            [0., 7., -6., 3.5, -6., 3.5],
            [-6., 3.5, -6., -3.5, -6., -3.5],
            [-6., -3.5, 0., -7., 0., -7.],
        ],
    );
    for (x, y) in [
        (-6., -9.),
        (6., -9.),
        (-12., 1.5),
        (0., 1.5),
        (12., 1.5),
        (6., 12.),
    ] {
        let mut hex = layer.at(x, y, 0., 1., 1.);
        hex.plush(&cell, 0xffec80, 0xfbaf26, 0x9d5414);
        hex.at(0., 0., 0., 0.63, 0.63).fill(&cell, 0xe58410);
        hex.tint(&oval(-1., -2., 1.8, 0.84), MILK, 195);
    }
}

fn fruit(layer: &mut Canvas<'_>, pear: bool) {
    layer.line(
        &curve([0., -4.], &[[0., -8., 0., -11., 3., -13.]]),
        0x6d4322,
        2.,
    );
    layer.plush(
        &curve(
            [0., -9.],
            &[
                [-3., -14., -6., -13., -9., -13.],
                [-7., -9., -4., -8., 0., -9.],
            ],
        ),
        0xafdc53,
        0x549537,
        0x3e692b,
    );
    if pear {
        let pear = curve(
            [0., -9.],
            &[
                [6., -9., 4., -4., 9., 2.],
                [14., 10., 5., 13., 0., 13.],
                [-5., 13., -14., 10., -9., 2.],
                [-4., -4., -6., -9., 0., -9.],
            ],
        );
        layer.plush(&pear, 0xffef76, 0xadc638, 0x6e6a1e);
    } else {
        let apple = curve(
            [0., -6.],
            &[
                [9., -11., 15., -3., 10., 7.],
                [7., 14., 4., 13., 0., 12.],
                [-4., 13., -7., 14., -10., 7.],
                [-15., -3., -9., -11., 0., -6.],
            ],
        );
        layer.plush(&apple, 0xff8260, 0xc72538, 0x811e24);
    }
    layer.tint(&oval(-5., 1., 1.5, 2.8), MILK, 190);
}

fn shrimp(layer: &mut Canvas<'_>) {
    let tail = curve(
        [1., 9.],
        &[
            [4., 5., 10., 3., 12., 6.],
            [13., 8., 10., 9., 8., 9.],
            [12., 14., 4., 14., 1., 9.],
        ],
    );
    layer.plush(&tail, 0xff916a, 0xe45039, 0x923623);
    let shell = curve(
        [12., -4.],
        &[
            [5., -17., -12., -12., -12., 0.],
            [-12., 8., -6., 13., 3., 10.],
            [5., 8., -5., 7., -3., 3.],
            [-1., 0., 8., 5., 12., -4.],
        ],
    );
    layer.plush(&shell, 0xffd8a8, 0xff7951, 0x98382d);
    layer.line(
        &curve([-1., -10.], &[[-4., -8., -4., -3., -2., 0.]]),
        MILK,
        1.4,
    );
    layer.line(
        &curve([-11., 0.], &[[-9., -1., -6., 0., -4., 2.]]),
        MILK,
        1.4,
    );
    layer.fill(&oval(5., -5., 1.5, 1.5), INK);
}

fn bamboo(layer: &mut Canvas<'_>) {
    let mut shoot = layer.at(0., 0., 24., 1., 1.);
    for y in [-12., 0.] {
        shoot.plush(
            &curve(
                [-5., y],
                &[
                    [-3., y - 2., 3., y - 2., 5., y],
                    [4., y + 4., 4., y + 8., 5., y + 12.],
                    [3., y + 14., -3., y + 14., -5., y + 12.],
                    [-4., y + 8., -4., y + 4., -5., y],
                ],
            ),
            0xd4ed79,
            0x71ac39,
            0x396627,
        );
    }
    shoot.plush(&oval(0., -12., 5., 1.7), MILK, 0xdbdb72, 0x396627);
    shoot.plush(
        &curve(
            [3., 2.],
            &[[6., -5., 11., -6., 12., -7.], [12., -2., 9., 2., 3., 2.]],
        ),
        0x9fcb4b,
        0x4b962b,
        0x32691d,
    );
}

fn biscuit(layer: &mut Canvas<'_>) {
    let mut bone = layer.at(0., 0., -30., 1., 1.);
    let shape = curve(
        [-7., -4.],
        &[
            [-8., -11., -18., -7., -12., 0.],
            [-18., 7., -8., 11., -7., 4.],
            [-1., 3., 1., 3., 7., 4.],
            [8., 11., 18., 7., 12., 0.],
            [18., -7., 8., -11., 7., -4.],
            [1., -3., -1., -3., -7., -4.],
        ],
    );
    bone.plush(&shape, 0xffe5a2, 0xcd823d, 0x764119);
    for x in [-4., 0., 4.] {
        bone.fill(&oval(x, 0., 0.9, 0.9), 0xa35d2d);
    }
}

fn flower(layer: &mut Canvas<'_>) {
    for i in 0..5 {
        let mut petal = layer.at(0., 0., 72. * i as f32, 1., 1.);
        petal.plush(&oval(0., -7., 5.7, 6.5), 0xffa5a0, 0xe45063, 0xa82e46);
    }
    layer.plush(&oval(0., 0., 5., 5.), 0xffed7a, 0xffb121, 0xb04d1f);
}

fn honey(layer: &mut Canvas<'_>) {
    let pot = curve(
        [-8., -7.],
        &[
            [-16., 2., -11., 12., -5., 12.],
            [-1., 13., 1., 13., 5., 12.],
            [11., 12., 16., 2., 8., -7.],
            [4., -9., -4., -9., -8., -7.],
        ],
    );
    layer.plush(&pot, 0xc6783f, 0x8d4626, 0x5e301d);
    let syrup = curve(
        [-9., -8.],
        &[
            [-14., 1., -8., 5., -7., -1.],
            [-6., -8., -2., 9., 2., 6.],
            [6., 4., 1., -3., 7., -1.],
            [12., 1., 11., -6., 9., -8.],
        ],
    );
    layer.plush(&syrup, 0xffdf49, 0xff950b, 0x8f4211);
    layer.plush(&oval(0., -9., 10., 3.5), 0xffed7e, 0xffb018, 0x763315);
    layer.tint(&oval(0., -9., 7., 1.6), 0xba540a, 170);
}

fn fish(layer: &mut Canvas<'_>) {
    let tail = curve(
        [-5., 0.],
        &[
            [-14., -10., -15., -7., -12., 0.],
            [-15., 7., -14., 10., -5., 0.],
        ],
    );
    layer.plush(&tail, 0xa6dbe9, 0x4895ae, 0x2f566c);
    layer.plush(&oval(2., 0., 11., 7.5), 0xc0edec, 0x549ebf, 0x2f566c);
    layer.line(
        &curve([4., -6.], &[[1., -4., 1., 4., 4., 6.]]),
        0x4385a1,
        1.3,
    );
    layer.fill(&oval(8., -1., 1.7, 1.7), INK);
    layer.fill(&oval(7.6, -1.5, 0.6, 0.6), MILK);
}
