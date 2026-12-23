//! Залпы с разной глубиной, скоростью горения и длиной следа.
use super::*;

fn trail(builder: &mut PathBuilder, from: [f32; 2], to: [f32; 2], half_width: f32) {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let d = dx.hypot(dy).max(0.02);
    let x = dy * half_width / d;
    let y = -dx * half_width / d;
    builder.move_to(from[0], from[1]);
    builder.line_to(to[0] + x, to[1] + y);
    builder.line_to(to[0] - x, to[1] - y);
    builder.close();
}

fn speck(path: &mut PathBuilder, x: f32, y: f32, r: f32) {
    path.move_to(x - r, y);
    path.line_to(x, y - r * 1.35);
    path.line_to(x + r, y);
    path.line_to(x, y + r * 1.35);
    path.close();
}

fn rocket(c: &mut Canvas<'_>, seed: u32, t: f32, radius: f32, rgb: u32) {
    let u = -t / 0.64;
    let wind = (noise(seed + 76) - 0.5) * radius * 0.62;
    let pos = |s: f32| [s * wind, radius * (1.5 * s + 1.7 * s * s)];
    let [x, y] = pos(u);
    let mut sparks = PathBuilder::new();
    for i in 0..32 {
        let f = noise(seed + i + 301);
        let p = pos(u + 0.42 * f);
        speck(
            &mut sparks,
            p[0] + f * 19. * (noise(i) - 0.5),
            p[1],
            1.7 * (1. - f) + 0.3,
        );
    }
    if let Some(path) = sparks.finish() {
        c.tint(&path, GOLD, 200);
    }
    let mut plume = PathBuilder::new();
    trail(&mut plume, pos(u + 0.34), [x, y], 2.3);
    if let Some(path) = plume.finish() {
        c.fill(&path, LEMON);
    }
    c.halo([x, y, 37., 37.], rgb, 179);
    glint(c, x, y, 10., t * 15.);
}

fn burst(c: &mut Canvas<'_>, seed: u32, t: f32, radius: f32, rgb: u32) {
    if !(-0.64..2.14).contains(&t) {
        return;
    }
    if t < 0. {
        rocket(c, seed, t, radius, rgb);
        return;
    }
    let flash = (1. - t / 0.48).max(0.);
    let age = t / 2.14;
    let opacity = 1. - smooth(age);
    let willow = seed.is_multiple_of(3);
    let wind = (noise(seed + 37) - 0.5) * 0.12;
    let hue = if willow { 0xffbc55 } else { rgb };
    // Насыщенный внешний след виден на светлом окне, а светлое ядро на тёмном.
    let edge = if willow {
        0xd05218
    } else {
        [0xd47b17, 0xbd1155, 0x126cd9, 0xcf3923, 0xa02dba][seed as usize % 5]
    };
    if t < 0.58 {
        c.halo(
            [0., 0., radius * 0.74, radius * 0.74],
            hue,
            (106. * (1. - t / 0.58)) as u8,
        );
    }
    if flash > 0. {
        let r = radius * (0.35 + 0.36 * flash);
        c.halo([0., 0., r, r], WHITE, (flash * 193.) as u8);
        glint(c, 0., 0., 39. * flash + 0.2, t * 14.);
    }
    let mut sparks = Vec::with_capacity(114);
    let mut tails = PathBuilder::new();
    let mut core = PathBuilder::new();
    // Проецируем лучи сферы на экран. Сопротивление воздуха гасит скорость раньше, чем исчезает свет.
    for j in 0..114 {
        let id = seed * 541 + j;
        let life = 1.18 + noise(id + 77) * 0.96;
        if t >= life {
            continue;
        }
        let latitude = 2. * noise(id + 176) - 1.;
        let longitude = j as f32 * 2.39996 + noise(id) * 0.26;
        let (s, k) = longitude.sin_cos();
        let depth = (1. - latitude * latitude).sqrt();
        let speed = radius * (0.68 + noise(id + 634) * 0.48) * depth;
        let accel = if willow { 0.25 } else { 0.16 };
        let drift = wind + (noise(id + 288) - 0.5) * 0.025;
        let pos = |z: f32| {
            let travel = speed * (1. - (-2.43 * z).exp());
            [
                k * travel + radius * drift * z * z,
                s * travel + z * z * radius * accel,
            ]
        };
        let a = pos(t);
        let fade =
            (1. - smooth((t / life - 0.64) / 0.36)) * (0.76 + 0.24 * (j as f32 + t * 15.).sin());
        let hot = 0.5 + noise(id + 57) * 1.45;
        let trail_time = if willow { 0.46 } else { 0.26 };
        let b = pos((t - trail_time).max(0.));
        trail(&mut tails, b, a, 2.6 * fade);
        trail(
            &mut core,
            pos((t - trail_time * 0.7).max(0.)),
            a,
            0.95 * fade,
        );
        sparks.push((a, hot * fade + 0.3));
        for j in 0..7 {
            let q = noise(id * 11 + j);
            let delay = trail_time * q * 1.95;
            if delay >= t {
                continue;
            }
            let [x, y] = pos(t - delay);
            let flicker = (noise(id + j) * TAU + t * 19.).sin().abs();
            let spot = (1.6 - q) * flicker * fade + 0.4;
            c.light::<true>(
                [
                    x + (noise(id + j + 71) - 0.5) * q * 7.,
                    y + q * q * 11.,
                    spot,
                    spot * 1.3,
                ],
                if willow { LEMON } else { rgb },
                (opacity * 225.) as u8,
            );
        }
        if j % 16 == 0 && t > 0.15 && fade > 0.32 {
            glint(c, a[0], a[1], 5.8 * fade, t * 18. + j as f32);
        }
    }
    for (builder, color, alpha) in [(tails, edge, 191.), (core, hue, 254.)] {
        if let Some(path) = builder.finish() {
            c.tint(&path, color, (opacity * alpha) as u8);
        }
    }
    for ([x, y], r) in sparks {
        c.halo([x, y, r * 3.7, r * 3.7], hue, (opacity * 128.) as u8);
        c.light::<true>(
            [x, y, r + 0.82, r * 1.25 + 0.82],
            edge,
            (opacity * 174.) as u8,
        );
        c.light::<true>([x, y, r, r * 1.25], WHITE, (opacity * 255.) as u8);
    }
}

// Время и положение залпов задают также короткие блики на переднем плане.
const SALVO: [(f32, f32, f32, f32); 13] = [
    (0., 0.20, 0.30, 158.),
    (0.10, 0.81, 0.22, 134.),
    (0.6, 0.48, 0.15, 148.),
    (1.21, 0.11, 0.42, 124.),
    (1.62, 0.70, 0.35, 170.),
    (2.26, 0.29, 0.19, 137.),
    (2.7, 0.88, 0.31, 165.),
    (3.15, 0.40, 0.37, 140.),
    (3.75, 0.61, 0.18, 134.),
    (4.28, 0.10, 0.21, 177.),
    (4.97, 0.78, 0.32, 171.),
    (5.1, 0.27, 0.27, 161.),
    (5.43, 0.5, 0.22, 245.),
];

/// Добавляет у линии лап короткие отсветы ближайших залпов.
pub(super) fn reflections(c: &mut Canvas<'_>, t: f32, scale: f32, floor: f32) {
    let width = c.pixels.width() as f32;
    for (i, (at, x, _, radius)) in SALVO.into_iter().enumerate() {
        let age = t - at;
        if !(0.0..0.65).contains(&age) {
            continue;
        }
        let power = (1. - smooth(age / 0.65)) * smooth(age / 0.08);
        let color = if i.is_multiple_of(3) {
            0xffbc55
        } else {
            LIGHTS[i % 5]
        };
        c.halo(
            [x * width, floor, scale * radius * 1.4, scale * 40.],
            color,
            (105. * power) as u8,
        );
        c.halo(
            [
                x * width,
                floor - 105. * scale,
                scale * radius * 1.05,
                scale * 57.,
            ],
            color,
            (46. * power) as u8,
        );
    }
}

/// Запускает последовательность ракет от первого удара полуночи до финального залпа.
pub(super) fn fireworks(c: &mut Canvas<'_>, t: f32, scale: f32) {
    let width = c.pixels.width() as f32;
    let height = c.pixels.height() as f32;
    for (i, (at, x, y, r)) in SALVO.into_iter().enumerate() {
        burst(
            &mut c.at(width * x, height * y, 0., scale, scale),
            i as u32,
            t - at,
            r,
            LIGHTS[i % 5],
        );
    }
    for i in 0..126 {
        let y = height * ((t * 0.22 + noise(i) * 0.69) - 0.69);
        if y < 0. || y > height {
            continue;
        }
        let x = width * noise(i + 151) + scale * 52. * (t * 3. + i as f32).sin();
        let a = TAU * noise(i + 350) + t * 4.;
        let mut piece = c.at(x, y, a.to_degrees(), scale, scale);
        piece.line(
            &segment([0., -4.], [0., 4.]),
            LIGHTS[i as usize % 5],
            1.5 + 2.7 * a.cos().abs(),
        );
    }
}
