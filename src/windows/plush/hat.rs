//! Колпак в системе координат макушки с мягким отставанием помпона.
use super::{Canvas, Rig, WHITE, curve, oval};
use crate::pet::HAT;

const EDGE: u32 = 0x642233;

/// Привязывает опушку к корпусу, смягчает наклон и подбирает верх при вытягивании.
pub(super) fn draw(base: &mut Canvas<'_>, rig: Rig) {
    let tilt = rig.tilt * 0.55 + rig.step * 1.6;
    let mut hat = base.at(
        HAT.x as f32 + rig.glance * 2.,
        HAT.y as f32 + rig.nod * 0.16,
        tilt,
        1.,
        1. + rig.squash.min(0.) * 0.65,
    );
    let swing = (rig.ears * 0.15 + rig.step * 2.3).clamp(-6., 6.);
    let cap = curve(
        [30., 0.],
        &[
            [24., -19., 12., -40., -6., -40.],
            [-20., -41., -35., -31., -41., -14. + swing],
            [-37., -10. + swing, -34., -10. + swing, -30., -15. + swing],
            [-28., -17. + swing, -24., -20., -20., -20.],
            [-24., -16., -29., -6., -30., 2.],
            [-7., -5., 14., -4., 30., 0.],
        ],
    );
    hat.plush(&cap, 0xff4951, 0xa30834, EDGE);
    // Два ряда петель повторяют дугу отворота.
    if hat.pixels.width() >= 100 {
        let mut stitches = tiny_skia::PathBuilder::new();
        for i in -4..=4 {
            let x = i as f32 * 4.7;
            let y = -14. + x * x * 0.009;
            stitches.move_to(x - 1.25, y - 1.6);
            stitches.quad_to(x, y - 1., x, y + 0.7);
            stitches.quad_to(x, y - 1., x + 1.25, y - 1.6);
        }
        if let Some(path) = stitches.finish() {
            hat.line_with_alpha(&path, 0xffc1aa, 0.95, 145);
        }
    }
    hat.tint(
        &curve(
            [-20., -20.],
            &[
                [-14., -24., -12., -28., -8., -28.],
                [-14., -19., -9., -17., -23., -7.],
                [-24., -10., -21., -18., -20., -20.],
            ],
        ),
        0x8b1233,
        155,
    );
    hat.line_with_alpha(
        &curve([-15., -35.], &[[-5., -40., 6., -33., 10., -28.]]),
        0xffbaa1,
        2.5,
        180,
    );
    hat.line_with_alpha(
        &curve([20., -9.], &[[18., -17., 12., -20., 10., -21.]]),
        0xff9781,
        1.6,
        155,
    );
    let cuff = curve(
        [-31., 9.],
        &[
            [-38., 8., -38., -3., -31., -6.],
            [-21., -12., -5., -12., 3., -11.],
            [15., -11., 28., -9., 33., -5.],
            [39., -1., 37., 10., 30., 9.],
            [22., 9., 12., 5., 2., 5.],
            [-11., 4., -25., 10., -31., 9.],
        ],
    );
    hat.at(0., 2., 0., 1., 1.).tint(&cuff, 0x582032, 63);
    hat.plush(&cuff, WHITE, 0xffdbb8, EDGE);
    hat.line_with_alpha(
        &curve([-28., -2.], &[[-16., -8., 5., -9., 19., -5.]]),
        WHITE,
        3.,
        224,
    );
    for i in 0..7 {
        let x = -24. + i as f32 * 8.;
        hat.tint(&oval(x, 1. + x * x * 0.005, 4.8, 3.2), WHITE, 120);
    }
    let x = -38. + swing * 0.42;
    let y = -13. + swing;
    let mut pom = tiny_skia::PathBuilder::new();
    pom.move_to(x + 9.5, y);
    for i in 0..11 {
        let step = std::f32::consts::TAU / 11.;
        let a = (i as f32 + 0.5) * step;
        let b = (i + 1) as f32 * step;
        pom.quad_to(
            x + a.cos() * 12.6,
            y + a.sin() * 12.6,
            x + b.cos() * 9.5,
            y + b.sin() * 9.5,
        );
    }
    pom.close();
    if let Some(path) = pom.finish() {
        hat.plush(&path, WHITE, 0xffd5b4, EDGE);
    }
    hat.tint(&oval(x + 3., y + 3., 4.2, 3.6), WHITE, 141);
    hat.fill(&oval(x - 3., y - 3., 4.5, 3.5), WHITE);
    // Веточка падуба на отвороте.
    for (dx, dy, angle) in [(27., -5., -42.), (15., -4., 31.)] {
        hat.at(dx, dy, angle, 1., 1.)
            .plush(&oval(0., 0., 6., 2.9), 0x79cf82, 0x126356, 0x26413b);
    }
    hat.plush(&oval(21., -1., 3.9, 4.), 0xffcc56, 0xee492a, EDGE);
    hat.fill(&oval(20., -2.3, 1., 1.), WHITE);
}
