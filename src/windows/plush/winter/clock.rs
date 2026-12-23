use super::*;
// Цифры с общей высотой и округлыми концами в рамке 54 × 80.
fn digit(n: u16) -> Path {
    let mut p = PathBuilder::new();
    match n {
        0 => return oval(27., 40., 25., 39.),
        1 => {
            p.move_to(8., 19.);
            p.line_to(29., 1.);
            p.line_to(29., 79.);
            p.move_to(8., 79.);
            p.line_to(49., 79.);
        }
        2 => {
            p.move_to(3., 20.);
            p.cubic_to(11., -13., 65., -1., 49., 31.);
            p.cubic_to(40., 47., 14., 57., 3., 79.);
            p.line_to(52., 79.);
        }
        3 => {
            p.move_to(3., 13.);
            p.cubic_to(36., -17., 74., 16., 31., 38.);
            p.cubic_to(71., 44., 49., 99., 3., 71.);
        }
        4 => {
            p.move_to(41., 79.);
            p.line_to(41., 1.);
            p.line_to(1., 53.);
            p.line_to(54., 53.);
        }
        5 => {
            p.move_to(48., 2.);
            p.line_to(9., 2.);
            p.line_to(5., 36.);
            p.cubic_to(78., 9., 56., 104., 3., 72.);
        }
        6 => {
            p.move_to(41., 1.);
            p.cubic_to(19., 8., 1., 27., 3., 56.);
            p.push_oval(Rect::from_xywh(3., 32., 48., 47.).expect("положительный размер цифры"));
        }
        7 => {
            p.move_to(2., 2.);
            p.line_to(52., 2.);
            p.quad_to(23., 40., 18., 79.);
        }
        8 => {
            for y in [1., 39.] {
                p.push_oval(Rect::from_xywh(3., y, 48., 40.).expect("положительный размер цифры"));
            }
        }
        _ => {
            p.move_to(12., 79.);
            p.cubic_to(36., 71., 53., 54., 51., 24.);
            p.push_oval(Rect::from_xywh(3., 1., 48., 47.).expect("положительный размер цифры"));
        }
    }
    p.finish().expect("в каждой цифре есть сегмент")
}

/// Рисует по центру число с золотой каймой и подвижными бликами.
pub(super) fn number(c: &mut Canvas<'_>, value: u16, time: f32) {
    let count = value.checked_ilog10().unwrap_or(0) + 1;
    for j in 0..count {
        let d = (value / 10u16.pow(count - 1 - j)) % 10;
        let path = digit(d);
        let x = (j as f32 - (count - 1) as f32 * 0.5) * 83. - 27.;
        let mut glyph = c.at(x, -40., 0., 1., 1.);
        glyph.at(0., 5., 0., 1., 1.).line(&path, 0x461939, 28.);
        glyph.line(&path, 0x8a392c, 25.);
        glyph.line(&path, 0xffb639, 19.);
        glyph.at(0., -2., 0., 1., 1.).line(&path, LEMON, 12.);
        glyph
            .at(0., -4., 0., 1., 1.)
            .line_with_alpha(&path, WHITE, 4., 200);
        glint(&mut glyph, 7., 8., 11., time * 4. + j as f32 * 1.9);
    }
}

/// Выводит циферблат и показывает удары с восьмого по двенадцатый.
pub(super) fn clock(c: &mut Canvas<'_>, party: &Celebration) {
    let (n, phase) = party.strike.unwrap_or((7, 1.));
    let pulse = (PI * phase).sin() * (1. - phase);
    let enter = smooth((party.seconds - 0.6) / 1.2);
    let exit = party.finale.map_or(1., |t| 1. - smooth((t - 0.46) / 0.45));
    let scale = enter * exit * (1. + 0.18 * pulse);
    if scale < 0.01 {
        return;
    }
    let mut dial = c.at(0., 0., 0., scale, scale);
    dial.halo([0., 0., 224., 224.], GOLD, 105);
    dial.plush(&oval(0., 0., 111., 111.), LEMON, 0xe68c2c, 0x592236);
    dial.plush(&oval(0., 0., 101., 101.), 0x413967, 0x141e45, 0x672a36);
    for i in 0..60 {
        let big = i % 5 == 0;
        let mut tick = dial.at(0., 0., i as f32 * 6., 1., 1.);
        let lit = i <= i32::from(n) * 5;
        tick.line(
            &segment([0., -93.], [0., if big { -83. } else { -90. }]),
            if lit { LEMON } else { 0x957e8a },
            if big { 4. } else { 1.6 },
        );
    }
    let angle = if party.strike.is_some() {
        30. * (n as f32 - 1. + smooth(phase * 4.))
    } else {
        210.
    };
    let mut pointer = dial.at(0., 0., angle, 1., 1.);
    glint(&mut pointer, 0., -94., 13., party.seconds * 7.);
    if party.strike.is_some() {
        number(
            &mut dial.at(0., 0., 0., 0.88, 0.88),
            n.into(),
            party.seconds,
        );
    } else {
        let mut hand = dial.at(0., 0., party.seconds * 120., 1., 1.);
        hand.line(&segment([0., 10.], [0., -67.]), LEMON, 5.);
        dial.line(&segment([0., 0.], [-31., 26.]), GOLD, 8.);
        dial.plush(&oval(0., 0., 8., 8.), WHITE, GOLD, WINE);
    }
}
