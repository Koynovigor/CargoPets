//! Сборка сцены встречи и плавный переход от входа к общему тосту.
use super::*;
use crate::pet::{Frame, Pose};

struct Portrait {
    pose: Pose,
    blend: Option<(Pose, u8)>,
    pixels: Pixmap,
}

#[derive(Default)]
struct Guest(Vec<Portrait>);

impl Guest {
    fn draw<'a>(
        &'a mut self,
        scratch: &'a mut Pixmap,
        kind: Character,
        frame: Frame,
    ) -> &'a Pixmap {
        // Каждый гость занимает одну сторону сцены. Повторяются только три фазы тоста.
        // Восемь шагов между соседними ключами ограничивают число сохранённых кадров.
        let repeat = matches!(
            frame.pose,
            Pose::ToastLeft | Pose::ToastRight | Pose::ToastCheer
        );
        let mut pose = frame.pose;
        let mut blend = frame.blend;
        if repeat {
            if let Some((other, weight)) = blend {
                blend = match (u16::from(weight) * 8 + 127) / 255 {
                    0 => None,
                    8 => {
                        pose = other;
                        None
                    }
                    step => Some((other, (step * 32) as u8)),
                };
            }
            if let Some(i) = self
                .0
                .iter()
                .position(|v| v.pose == pose && v.blend == blend)
            {
                return &self.0[i].pixels;
            }
        }
        super::super::draw(
            scratch,
            kind,
            pose,
            blend,
            [Size::NORMAL.width(), Size::NORMAL.height(), 68, 156],
            true,
        );
        if frame.mirrored {
            let width = scratch.width() as usize;
            for row in scratch.pixels_mut().chunks_exact_mut(width) {
                row.reverse();
            }
        }
        if repeat {
            self.0.push(Portrait {
                pose,
                blend,
                pixels: scratch.clone(),
            });
        }
        scratch
    }
}

fn glass(c: &mut Canvas<'_>, time: f32, tilt: f32) {
    let goblet = curve(
        [-10., -29.],
        &[
            [-10., -14., -7., -7., 0., -6.],
            [7., -7., 10., -14., 10., -29.],
        ],
    );
    c.tint(&goblet, 0xd9f7fa, 218);
    c.line(&segment([0., -6.], [0., 17.]), 0x526284, 5.);
    c.line(&segment([0., -6.], [0., 17.]), WHITE, 2.9);
    c.plush(&oval(0., 17., 8.4, 2.6), WHITE, 0x98cddc, 0x4c5371);
    c.line(&goblet, 0x544667, 2.6);
    // Мениск остаётся близок к горизонту при наклоне чаши.
    let surface = (time * 4.1).sin() * 2.3 - tilt;
    let slope = surface.to_radians().tan() * 8.;
    c.fill(
        &curve(
            [-8., -22. - slope],
            &[
                [-7., -13., -4., -8., 0., -8.],
                [4., -8., 7., -13., 8., -22. + slope],
            ],
        ),
        0xf99426,
    );
    c.at(0., -22., surface, 1., 1.)
        .fill(&oval(0., 0., 7.8, 2.), LEMON);
    c.line_with_alpha(&segment([-6., -25.], [-5., -17.]), WHITE, 1.6, 190);
    c.halo([-3., -23., 10., 13.], LEMON, 132);
    c.line_with_alpha(&oval(0., -29., 10., 2.1), 0x51456e, 3.1, 189);
    c.line(&oval(0., -29., 10., 2.1), WHITE, 1.8);
    c.line(
        &curve([6., -26.], &[[6., -21., 5., -16., 3., -14.]]),
        WHITE,
        1.6,
    );
    for i in 0..3 {
        let t = (time * 0.64 + i as f32 / 3.).fract();
        c.tint(
            &oval(-3. + (t * 7.).sin() * 1.7, -11. - t * 29., 1.5, 1.5),
            WHITE,
            ((1. - t) * 255.) as u8,
        );
    }
}

/// Неизменяемая декорация и растры повторяющихся поз одной площадки.
pub(in crate::windows) struct PartyArt {
    stage: Screen,
    tree: tree::Fir,
    scratch: Pixmap,
    guests: [Guest; 8],
}

impl PartyArt {
    /// Готовит ёлку и временный холст гостя в физических пикселях.
    pub(in crate::windows) fn new(p: &Celebration) -> Option<Self> {
        let stage = p.stage;
        let size = p.guests[0].0.size;
        Some(Self {
            stage,
            tree: tree::Fir::new(size)?,
            scratch: Pixmap::new(size.width() as u32, size.height() as u32)?,
            guests: Default::default(),
        })
    }

    /// Проверяет совместимость декораций с текущей конфигурацией мониторов.
    pub(in crate::windows) fn fits(&self, stage: Screen) -> bool {
        self.stage == stage
    }

    /// Собирает кадр на прозрачном слое, удаляя следы предыдущего кадра.
    pub(in crate::windows) fn draw(&mut self, pixels: &mut Pixmap, p: &Celebration) {
        pixels.fill(tiny_skia::Color::TRANSPARENT);
        let mut c = Canvas {
            pixels,
            transform: Transform::identity(),
        };
        let origin = p.stage.origin;
        let floor = (p.stage.floor - origin.y) as f32;
        let x = (p.stage.left + (p.stage.right - p.stage.left) / 2 - origin.x) as f32;
        let scale = p.guests[0].0.size.percent() as f32 / 100.;
        snowfall(&mut c, p.seconds, 827, 0.74);
        if let Some(t) = p.finale {
            fireworks(&mut c, t, scale);
        }
        self.tree.show(&mut c, x, floor, scale, p.seconds);
        for (index, ((frame, hand), kind)) in p.guests.iter().zip(Character::ALL).enumerate() {
            let pos = frame.draw_origin();
            let x = pos.x - origin.x;
            let y = pos.y - origin.y;
            if x + frame.size.width() < 0 || x >= c.pixels.width() as i32 {
                continue;
            }
            let guest = self.guests[index].draw(&mut self.scratch, kind, *frame);
            let paw = (frame.origin.x + frame.size.scale(68) - origin.x) as f32;
            let height = (floor - y as f32 - frame.size.scale(156) as f32).max(0.) / scale;
            let flight = (height / 25.).min(1.);
            // При отрыве тень становится мягче, короче и светлее.
            c.halo(
                [
                    paw,
                    floor - 1.,
                    (94. - 14. * flight) * scale,
                    (12. + 5. * flight) * scale,
                ],
                0x241735,
                (128. - 52. * flight) as u8,
            );
            c.pixels.draw_pixmap(
                x,
                y,
                guest.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
            let side = if frame.mirrored { -1. } else { 1. };
            let mut arm = c.at(
                (hand.x - origin.x) as f32,
                (hand.y - origin.y) as f32,
                0.,
                side * scale,
                scale,
            );
            let lift = p.finale.map_or(0., |t| smooth(t / 0.38));
            let tilt = 7. * lift + (p.seconds * 4. + index as f32).sin() * 2.;
            let mut grip = arm.at(0., 0., tilt, 1., 1.);
            grip.plush(
                &oval(4., 1., 6., 7.),
                kind.palette().light,
                kind.palette().shade,
                kind.palette().edge,
            );
            glass(&mut grip, p.seconds + index as f32 * 0.41, tilt);
            holding_paw(&mut arm, kind, lift);
            if lift > 0.4 {
                glint(&mut arm, 10., -27., 5., p.seconds * 6. + index as f32);
            }
        }
        if let Some(t) = p.finale {
            fireworks::reflections(&mut c, t, scale, floor);
        }
        let center_y = (floor - 378. * scale) * 0.51;
        clock(&mut c.at(x, center_y, 0., scale, scale), p);
        if let Some(t) = p.finale
            && t > 0.52
        {
            let grow = smooth((t - 0.52) / 0.62);
            let z = scale * grow * (1.22 + 0.23 * (PI * grow).sin());
            if z > 0.001 {
                let mut year = c.at(x, center_y, 0., z, z);
                number(&mut year, p.year, p.seconds);
                for side in [-1., 1.] {
                    glint(&mut year, side * 192., -6., 19., p.seconds * 5.);
                    glint(&mut year, side * 169., -42., 8., p.seconds * 3.);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::{Action, Desktop, Monitor, Pet, PetCommand, Point, Scene, Season};
    use std::time::Duration;

    #[test]
    fn the_desktop_remains_transparent_between_the_tree_guests_chimes_and_fireworks() {
        let monitor = Monitor::new(Point::new(0, 0), Point::new(800, 500), 460);
        let mut pet = Pet::new(
            Point::new(50, 304),
            Point::new(4, 4),
            Size::NORMAL,
            Desktop::new(monitor, vec![], vec![]),
        );
        pet.update(
            Action::SetSeason(Season::local(2027, 1, 6, Duration::from_secs(600))),
            Duration::ZERO,
        );
        pet.update(Action::Command(PetCommand::Celebrate), Duration::ZERO);
        let mut pixels = Pixmap::new(800, 500).unwrap();
        pixels.fill(tiny_skia::Color::WHITE);
        let mut art = None;
        for ms in [3400, 8550, 11_950, 12_940] {
            let time = Duration::from_millis(ms);
            pet.update(Action::Tick, time);
            let Some(Scene::Party(p)) = pet.view(time).scene else {
                panic!("party missing")
            };
            art.get_or_insert_with(|| PartyArt::new(&p).unwrap())
                .draw(&mut pixels, &p);
            let clear = pixels
                .pixels()
                .iter()
                .filter(|pixel| pixel.alpha() == 0)
                .count();
            assert!(clear > 800 * 500 / 2, "{ms} ms, {clear} clear pixels");
            let opaque = |left, right, top, bottom| {
                (top..bottom)
                    .flat_map(|y| (left..right).map(move |x| (x, y)))
                    .filter(|&(x, y)| pixels.pixel(x, y).unwrap().alpha() > 180)
                    .count()
            };
            assert!(opaque(375, 425, 340, 450) > 1500, "tree at {ms}");
            assert!(opaque(340, 460, 40, 180) > 500, "dial or year at {ms}");
            for (guest, _) in p.guests {
                let pos = guest.draw_origin();
                let x = (pos.x + guest.size.width() / 2) as u32;
                let y = (pos.y + guest.size.scale(107)) as u32;
                assert!(pixels.pixel(x, y).unwrap().alpha() > 200);
            }
            if ms == 8550 {
                assert!(opaque(50, 255, 45, 220) > 25, "fireworks missing");
            }
        }
    }
}
