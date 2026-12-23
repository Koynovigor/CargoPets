use super::{Canvas, Character, INK, MILK, PINK, Palette, Rig, WHITE, curve, oval, sketch as art};
use Character::*;

/// Рисует дальние детали, туловище, мордочку и опорные лапы в порядке перекрытия.
pub(super) fn body(canvas: &mut Canvas<'_>, kind: Character, rig: Rig) {
    let colors = kind.palette();
    let height = 1. - rig.squash;
    let width = 1. + rig.squash * 0.32;
    let center = 68. + rig.lean * 0.5;
    let margin = (288. / canvas.pixels.width() as f32).clamp(2., 8.);
    let mut torso = canvas.at(center, 156., 0., width, height);
    let mut base = torso.at(-74., -156., 0., 1., 1.);
    let mut local = base.at(74., 108., 0., 1., 0.9);
    if kind == Giraffe {
        giraffe_back(&mut base, colors, rig, (center - margin) / width);
    } else {
        tail(
            &mut local.at(0., 0., 0., -((center - margin) / (width * 67.)).min(1.), 1.),
            kind,
            colors,
            rig.tail,
        );
        for side in [-1., 1.] {
            ear(
                &mut local.at(0., 0., 0., side, 1.),
                kind,
                colors,
                side,
                rig.ears,
            );
        }
    }
    base.coat(kind, colors);
    base.pattern(kind, colors);
    if kind == Giraffe {
        giraffe_top(&mut base, colors, rig);
    } else {
        let mut local = base.at(74., 108., 0., 1., 0.9);
        for side in [-1., 1.] {
            markings(
                &mut local.at(0., 0., 0., side, 1.),
                kind,
                colors,
                side,
                rig.ears,
            );
        }
        if kind == Axolotl {
            local.plush(
                &oval(0., -48., 6., 7.),
                colors.light,
                colors.shade,
                colors.edge,
            );
        }
    }
    // При повороте рот тянется к цели, дальний глаз остаётся над краем мордочки.
    let reach = ((rig.mouth_x - center - 4.) / 40.).clamp(0., 1.);
    let face_width = 1. - 0.38 * reach;
    let drop = kind.snout_drop();
    let face_height = if drop > 0. {
        // При наклоне к угощению мордочка сокращается в перспективе.
        height.min(((rig.mouth_y - 45.) / 86.).max(0.60))
    } else {
        height.min((155. - rig.mouth_y) / 23.)
    };
    let mut lips = canvas.at(rig.mouth_x, rig.mouth_y, rig.tilt, face_width, face_height);
    // При открывании рта отводим пятачок вверх, сохраняя точку укуса.
    let separation = if drop > 0. { drop + rig.open * 3. } else { 0. };
    let mut face = lips.at(0., -separation, 0., 1., 1.);
    // Глаза и широкая маска следуют за наклоном головы, а нос тянется к еде дальше.
    let (offset, lift) = match kind {
        Sloth | RedPanda => {
            let lowered = (rig.mouth_y - rig.face_y()).max(0.);
            (-reach * (9. + 23. * reach), -lowered * 0.95)
        }
        Giraffe => (-reach * reach * 39., reach * reach * 4.),
        _ => (-reach * reach * 27., -reach * 2.),
    };
    if kind != Giraffe {
        face_detail(&mut face.at(offset, lift, 0., 1., 1.), kind, colors);
    } else {
        face.tint(&oval(0., -2., 22.5, 16.), colors.edge, 43);
    }
    eyes(&mut face.at(offset, lift, 0., 1., 1.), rig, kind);
    muzzle(&mut face, kind, colors);
    expression(&mut lips, kind, rig);
    for side in [-1., 1.] {
        let stride = rig.step * side;
        let lift = (rig.swing * side).max(0.);
        let y = 148. - rig.tuck * 9. - lift * 8.;
        let x =
            68. + side * (22. + rig.squash * 10. - rig.tuck * 4. - rig.curl * 7.) + stride * 11.;
        let mut paw = canvas.at(
            x,
            y,
            side * (rig.tuck * 24. - rig.curl * 9.) - lift * 16.,
            -side * (1. + stride * 0.12),
            1.,
        );
        let foot = match kind {
            Giraffe | RedPanda | Puppy => colors.accent,
            _ => colors.shade,
        };
        paw.plush(&art::PAW, foot, colors.edge, colors.edge);
        paw.line_with_alpha(
            &art::PAW_LIGHT,
            if kind == Giraffe {
                colors.shade
            } else {
                colors.light
            },
            1.35,
            155,
        );
        paw.line(&art::TOES, colors.edge, 0.75);
    }
}

fn giraffe_back(base: &mut Canvas<'_>, c: Palette, rig: Rig, space: f32) {
    // При наклоне корпус приближается к краю, хвост слегка поджимается.
    let angle = rig.tail * 0.46;
    let room = space - 43.;
    let tuck = ((room - 34. * angle.to_radians().sin().max(0.)) / 25.).clamp(0.45, 1.);
    let mut rear = base.at(148., 0., 0., -1., 1.);
    let mut pivot = rear.at(117., 127., angle, tuck, 1.);
    let mut tail = pivot.at(-117., -127., 0., 1., 1.);
    tail.line(&art::TAIL, c.edge, 5.);
    tail.line(&art::TAIL, c.accent, 2.5);
    tail.fill(&art::BRUSH, 0xac4215);
    tail.line(&art::BRUSH, c.edge, 1.75);
    for side in [1., -1.] {
        let mut half = base.at(
            if side > 0. { 46. } else { 103. },
            83.,
            rig.ears * side + rig.tilt * 0.42,
            side,
            1.,
        );
        let mut ear = half.at(-46., -83., 0., 1., 1.);
        ear.fill(&art::EAR, c.accent);
        ear.line(&art::EAR, c.edge, 1.75);
        ear.fill(&art::LINING, c.shade);
        ear.line(&art::LINING, c.edge, 1.4);
        ear.line(&art::RIM, MILK, 1.6);
    }
}

fn giraffe_top(base: &mut Canvas<'_>, c: Palette, rig: Rig) {
    let mut pivot = base.at(72., 80., rig.tilt * 0.48, 1., 1.);
    let mut top = pivot.at(-72., -80., 0., 1., 1.);
    for (x, y, side) in [(0., 0., 1.), (147., -1., -1.)] {
        let mut horn = top.at(x, y, 0., side, 1.);
        horn.gradient(
            &art::HORN,
            vec![
                super::GradientStop::new(0., super::color(c.light, 255)),
                super::GradientStop::new(1., super::color(c.shade, 255)),
            ],
        );
        horn.line(&art::HORN, c.edge, 1.75);
    }
    top.fill(&art::MANE, 0xac4215);
    top.line(&art::MANE, c.edge, 1.75);
    top.line(&art::LOCKS, c.accent, 1.4);
}

fn tail(body: &mut Canvas<'_>, kind: Character, c: Palette, angle: f32) {
    let mut tip = body.at(
        40.,
        24.,
        angle * 0.36,
        if angle > 0. { 1. - angle * 0.003 } else { 1. },
        1.,
    );
    match kind {
        Calico | Puppy | RedPanda => {
            let path = curve([0., 4.], &[[17., 5., 22., -5., 18., -20.]]);
            let width = match kind {
                RedPanda => 15.,
                _ => 10.,
            };
            tip.line(&path, c.edge, width + 0.7);
            tip.line(&path, c.accent, width);
            if kind == RedPanda || kind == Calico {
                for y in [-15., -8.] {
                    tip.line(
                        &curve([14., y], &[[17., y - 2., 21., y - 2., 22., y]]),
                        if kind == Calico { MILK } else { c.light },
                        3.5,
                    );
                }
            }
        }
        Pig => {
            let spiral = curve(
                [0., 0.],
                &[
                    [19., -2., 12., -17., 8., -11.],
                    [5., -5., 21., -2., 20., -16.],
                ],
            );
            tip.line(&spiral, c.edge, 5.);
            tip.line(&spiral, c.light, 2.);
        }
        Giraffe | Axolotl | Bear | Sloth => {}
    }
}

fn ear(half: &mut Canvas<'_>, kind: Character, c: Palette, side: f32, angle: f32) {
    let mut ear = half.at(32., -28., -angle * 0.7, 1., 1.);
    match kind {
        Axolotl => {
            for (i, rot) in [-48., -5., 37.].into_iter().enumerate() {
                let mut gill = half.at(36., -7. + i as f32 * 10., rot - angle * 0.4, 0.97, 1.16);
                let frond = curve(
                    [0., 0.],
                    &[[7., -9., 24., -16., 24., -3.], [24., 8., 9., 7., 0., 0.]],
                );
                gill.plush(&frond, 0xffe4e1, 0xf5a0b2, c.edge);
            }
        }
        Calico | RedPanda => {
            let patch = if kind == Calico && side < 0. {
                0x443843
            } else {
                c.accent
            };
            let outer = curve(
                [-16., -4.],
                &[
                    [-11., -13., 9., -29., 13., -21.],
                    [18., -12., 17., 4., 10., 13.],
                    [-1., 8., -13., 3., -16., -4.],
                ],
            );
            ear.plush(
                &outer,
                if kind == RedPanda { MILK } else { patch },
                patch,
                c.edge,
            );
            ear.fill(
                &curve(
                    [-9., -5.],
                    &[
                        [-3., -9., 7., -18., 9., -15.],
                        [12., -9., 10., -1., 9., 6.],
                        [1., 0., -5., -2., -9., -5.],
                    ],
                ),
                if kind == RedPanda { WHITE } else { 0xffafac },
            );
        }
        Bear => {
            ear.plush(&oval(2., -5., 16., 16.), c.light, c.shade, c.edge);
            ear.plush(&oval(2., -5., 10., 10.), c.accent, 0x9c6e49, c.edge);
        }
        Sloth => {
            // Ухо прижато к виску. Шерсть перекрывает его основание и часть складки.
            let mut lobe = half.at(38. + side * 1.5, -16., -24. - angle * 0.35, 1., 1.);
            lobe.plush(&oval(0., 0., 7., 9.), c.light, c.shade, c.edge);
            let fold = curve(
                [-3., -4.],
                &[[3., -10., 7., 0., 2., 5.], [3., 0., 1., -3., -3., -4.]],
            );
            lobe.fill(&fold, c.accent);
        }
        Giraffe | Pig | Puppy => {}
    }
}

fn markings(half: &mut Canvas<'_>, kind: Character, c: Palette, side: f32, angle: f32) {
    match kind {
        Calico => {
            let patch = curve(
                [6., -46.],
                &[
                    [25., -45., 44., -29., 46., -8.],
                    [28., -9., 9., -19., 6., -46.],
                ],
            );
            half.fill(&patch, if side < 0. { 0x453946 } else { c.accent });
        }
        Puppy | Pig => {
            let mut ear = half.at(
                26.,
                -36.,
                -angle * 0.52,
                0.9,
                if kind == Pig { 0.7 } else { 1. },
            );
            let flap = curve(
                [-3., 0.],
                &[
                    [1., -14., 24., -5., 31., 8.],
                    [42., 30., 21., 40., 14., 28.],
                    [6., 19., 7., 7., -3., 0.],
                ],
            );
            let light = if kind == Pig { 0xffd3d6 } else { 0x995a40 };
            ear.plush(&flap, light, c.accent, c.edge);
            ear.soft(&oval(8., 7., 7., 12.), c.edge, 125);
        }
        RedPanda => {
            half.fill(&oval(19., -26., 8., 5.), MILK);
        }
        Giraffe | Bear | Axolotl | Sloth => {}
    }
}

fn face_detail(face: &mut Canvas<'_>, kind: Character, c: Palette) {
    if kind == Sloth {
        let mask = curve(
            [0., -30.],
            &[
                [24., -49., 44., -25., 43., -6.],
                [42., 15., 21., 24., 0., 24.],
                [-21., 24., -42., 15., -43., -6.],
                [-44., -25., -24., -49., 0., -30.],
            ],
        );
        face.plush(&mask, MILK, 0xe7c8a3, 0xa7775c);
    }
    for side in [-1., 1.] {
        let mut half = face.at(0., 0., 0., side, 1.);
        match kind {
            Puppy if side > 0. => {
                half.plush(&oval(21., -16., 15., 19.), 0x82412a, c.accent, c.edge)
            }
            Sloth => half.fill(
                &curve(
                    [9., -17.],
                    &[
                        [18., -37., 46., -10., 42., 0.],
                        [39., 12., 1., 0., 9., -17.],
                    ],
                ),
                c.accent,
            ),
            RedPanda => {
                half.fill(
                    &curve(
                        [0., -5.],
                        &[
                            [15., -7., 9., -32., 29., -19.],
                            [33., -13., 39., -6., 45., -6.],
                            [44., 14., 19., 18., 0., 9.],
                        ],
                    ),
                    MILK,
                );
                half.fill(
                    &curve(
                        [15., -6.],
                        &[[21., -7., 34., 3., 31., 13.], [26., 18., 25., 3., 15., 1.]],
                    ),
                    c.accent,
                );
            }
            _ => {}
        }
        half.soft(
            &oval(28., -3., 10., 5.5),
            0xe58069,
            if kind == Bear { 20 } else { 50 },
        );
    }
}

fn muzzle(face: &mut Canvas<'_>, kind: Character, c: Palette) {
    if !matches!(kind, Axolotl | Giraffe) {
        face.soft(&oval(2., 6., 21., 13.), c.edge, 144);
    }
    match kind {
        Giraffe => {
            face.gradient(
                &art::MUZZLE,
                vec![
                    super::GradientStop::new(0., super::color(c.light, 255)),
                    super::GradientStop::new(1., super::color(c.shade, 255)),
                ],
            );
            face.line_with_alpha(&art::MUZZLE, c.edge, 1.25, 196);
            face.line(&art::NOSTRILS, c.edge, 1.65);
        }
        Pig => {
            face.plush(&oval(0., -5., 14., 11.), 0xffd3c8, 0xf48992, c.edge);
            face.soft(&oval(-3., -12., 6., 2.), MILK, 169);
            for x in [-5., 5.] {
                let mut nostril = face.at(x, -6., -x * 2., 1., 1.);
                nostril.tint(&oval(0., 0.7, 1.8, 2.6), MILK, 100);
                nostril.fill(&oval(0., 0., 1.55, 2.4), c.edge);
            }
        }
        Axolotl => {
            for x in [-4., 4.] {
                face.tint(&oval(x, -9., 0.85, 0.65), c.edge, 140);
            }
        }
        _ => {
            face.soft(&oval(0., 0., 20., 13.), c.edge, 100);
            let (light, shade) = if kind == Bear {
                (0xffd599, 0xb67942)
            } else {
                (0xfff9eb, 0xe2bc98)
            };
            let patch = oval(0., -3., 14., 11.);
            face.gradient(
                &patch,
                vec![
                    super::GradientStop::new(0., super::color(light, 255)),
                    super::GradientStop::new(1., super::color(shade, 255)),
                ],
            );
            face.line_with_alpha(&patch, c.edge, 1.1, 117);
            if matches!(kind, Calico | Puppy | RedPanda) {
                for side in [-1., 1.] {
                    for (x, y) in [(7., -4.), (9.5, -2.), (7.5, -0.5)] {
                        face.tint(&oval(side * x, y, 0.63, 0.54), c.edge, 109);
                    }
                }
            }
        }
    }
}

fn eyes(face: &mut Canvas<'_>, rig: Rig, kind: Character) {
    for side in [-1., 1.] {
        let x = 1. + side * 18. + rig.glance * 1.8;
        let y = if kind == Giraffe { -26. } else { -17. };
        if rig.smile > 0. {
            face.tint(
                &oval(1. + side * 26., y + 8., 6., 3.4),
                0xf08161,
                (rig.smile * 100.) as u8,
            );
        }
        let mut eye = face.at(x, y, 0., 1., 1.);
        if rig.blink > 0.82 {
            let bend = (3. - 6. * rig.smile.max(0.)) * ((rig.blink - 0.82) / 0.18).min(1.);
            eye.line(
                &curve([-4., 0.], &[[-2., bend, 2., bend, 4., 0.]]),
                if kind == Bear { 0x120b0d } else { INK },
                1.7,
            );
        } else {
            let mut eye = eye.at(0., 0., 0., 1., 1. - rig.blink);
            if matches!(kind, Giraffe | Bear | Sloth | Puppy) {
                eye.tint(&oval(0., 0., 4.2, 5.1), 0xffc795, 130);
            }
            eye.fill(&oval(0., 0., 3.55, 4.45), 0x291816);
            eye.tint(&oval(0., 1.9, 2.45, 1.85), 0xa56c43, 127);
            eye.fill(&oval(0., -0.5, 2.6, 3.1), 0x211414);
            eye.tint(&oval(-1., -1.7, 1.12, 1.12), WHITE, 240);
            eye.tint(&oval(1.45, 1.1, 0.54, 0.54), WHITE, 155);
        }
    }
}

fn expression(face: &mut Canvas<'_>, kind: Character, rig: Rig) {
    let has_nose = !matches!(kind, Axolotl | Giraffe | Pig);
    if has_nose {
        let mut snout = face.at(0., -rig.open * 3., 0., 1., 1.);
        let nose = curve(
            [-4.5, -6.],
            &[
                [-5., -10., 5., -10., 4.5, -6.],
                [4., -4., 1., -3., 0., -3.],
                [-1., -3., -4., -4., -4.5, -6.],
            ],
        );
        snout.plush(
            &nose,
            if kind == Calico { 0xe68983 } else { 0x50312a },
            if kind == Calico { 0xa45448 } else { 0x1b0c09 },
            INK,
        );
        snout.tint(&oval(-1.2, -7.3, 1.7, 0.7), MILK, 110);
    }
    if rig.open > 0.12 {
        let radius = rig.open * 6.;
        face.fill(&oval(0., 0., 3. + 2. * rig.open, radius), INK);
        face.fill(&oval(0., radius * 0.48, 3., radius * 0.36), PINK);
    } else if rig.smile < -0.3 {
        face.line(&curve([-5., 2.], &[[-3., -2., 3., -2., 5., 2.]]), INK, 1.8);
    } else if rig.smile > 0. {
        let alpha = (rig.smile * 255.).round() as u8;
        if has_nose {
            face.line_with_alpha(
                &curve([0., -3.], &[[0., -2., 0., -1., 0., 0.]]),
                INK,
                1.15,
                alpha,
            );
        }
        let mut lips = face.at(0., 0., 0., 0.7 + rig.smile * 0.3, 0.5 + rig.smile * 0.5);
        smile(&mut lips, kind, alpha);
    }
}

fn smile(face: &mut Canvas<'_>, kind: Character, alpha: u8) {
    match kind {
        Giraffe | Pig => face.line_with_alpha(&art::SMILE, INK, 2., alpha),
        Calico | Puppy | RedPanda => face.line_with_alpha(
            &curve(
                [-7., -1.],
                &[[-6., 3., -2., 3., 0., 0.], [2., 3., 6., 3., 7., -1.]],
            ),
            INK,
            1.15,
            alpha,
        ),
        Axolotl | Sloth | Bear => {
            let (w, color) = if kind == Axolotl {
                (14., 0xb85f69)
            } else {
                (7.5, INK)
            };
            face.line_with_alpha(
                &curve([-w, -1.], &[[-w * 0.5, 3.5, w * 0.5, 3.5, w, -1.]]),
                color,
                1.25,
                alpha,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::Pose;
    use tiny_skia::{Pixmap, Transform};

    // Покрытие в области губ без непрозрачного фона мордочки и носа над ними.
    fn lip_coverage(kind: Character, pose: Pose, blend: Option<(Pose, u8)>) -> u32 {
        let mut pixels = Pixmap::new(40, 24).unwrap();
        let mut canvas = Canvas {
            pixels: &mut pixels,
            transform: Transform::from_translate(20., 12.),
        };
        expression(&mut canvas, kind, Rig::sample(pose, blend, kind));
        let lower = &pixels.pixels()[pixels.pixels().len() / 2..];
        lower.iter().map(|p| u32::from(p.alpha())).sum()
    }

    #[test]
    fn smile_fades_in_during_affection_and_disappears_at_rest() {
        use Pose::*;
        for kind in Character::ALL {
            for pose in [Idle, SleepEnterCurl, SleepWakeBlink] {
                assert_eq!(lip_coverage(kind, pose, None), 0, "{kind:?} {pose:?}");
            }
            let fading = lip_coverage(kind, HeartReactionSmile, Some((Idle, 128)));
            let full = lip_coverage(kind, HeartReactionSmile, None);
            assert!(0 < fading && fading < full, "{kind:?}: {fading} / {full}");
            for pose in [PetStrokeEnjoy, SleepEnterYawn, FoodBlockedSad] {
                assert!(lip_coverage(kind, pose, None) > 0, "{kind:?} {pose:?}");
            }
        }
    }
}
