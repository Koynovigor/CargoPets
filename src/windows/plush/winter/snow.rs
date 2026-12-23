use super::*;
// Шестилучевой кристалл. Веточки рисуются одним контуром с контрастной кромкой.
fn crystal(c: &mut Canvas<'_>, alpha: u8, gold: bool) {
    let mut p = PathBuilder::new();
    for i in 0..6 {
        let a = i as f32 * TAU / 6.;
        let (s, k) = a.sin_cos();
        p.move_to(0., 0.);
        p.line_to(0.97 * k, 0.97 * s);
        for side in [-1., 1.] {
            p.move_to(0.53 * k, 0.53 * s);
            p.line_to(0.8 * k + side * s * 0.25, 0.8 * s - side * k * 0.25);
        }
    }
    if let Some(path) = p.finish() {
        c.line_with_alpha(
            &path,
            if gold { 0xd2722a } else { 0x548bb9 },
            0.25,
            alpha / 2,
        );
        c.line_with_alpha(&path, if gold { LEMON } else { 0xe0faff }, 0.15, alpha);
        c.tint(&oval(0., 0., 0.21, 0.21), WHITE, alpha);
    }
}

// Для дальнего плана кристаллы отличаются только углом, размером и прозрачностью.
fn flake(c: &mut Canvas<'_>, x: f32, y: f32, r: f32, angle: f32, opacity: u8) {
    use std::sync::LazyLock;
    static SPRITE: LazyLock<Option<Pixmap>> = LazyLock::new(|| {
        let mut sprite = Pixmap::new(32, 32)?;
        let mut layer = Canvas {
            pixels: &mut sprite,
            transform: Transform::from_translate(16., 16.).pre_scale(13., 13.),
        };
        crystal(&mut layer, 255, false);
        Some(sprite)
    });
    if let Some(image) = SPRITE.as_ref() {
        let transform = Transform::from_translate(x, y)
            .pre_rotate(angle)
            .pre_scale(r / 13., r / 13.)
            .pre_translate(-16., -16.);
        let paint = PixmapPaint {
            opacity: opacity as f32 / 255.,
            quality: tiny_skia::FilterQuality::Bilinear,
            ..Default::default()
        };
        c.pixels
            .draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
    }
}

/// Распределяет частицы по глубине с общими порывами ветра.
pub(super) fn snowfall(c: &mut Canvas<'_>, seconds: f32, seed: u32, depth: f32) {
    let w = c.pixels.width() as f32;
    let h = c.pixels.height() as f32;
    let factor = (h / 980.).clamp(0.8, 2.);
    let count = ((w * h / 6600.) as u32).clamp(52, 500);
    for i in 0..count {
        let id = seed.wrapping_add(i * 8);
        let f = |index| noise(id.wrapping_add(index));
        let d = f(1);
        let y = ((seconds * (50. + 145. * d) * factor + f(2) * (h + 36.)) % (h + 36.)) - 18.;
        let sway = seconds * (0.75 + 0.65 * f(3)) + TAU * f(4);
        let gust = (seconds * 0.77 + y / h * 1.8).sin() * 29. + (seconds * 0.35).cos() * 83.;
        let drift = (sway.sin() * 28. + (gust + seconds * 13.) * (0.38 + 0.82 * d)) * factor;
        let x = (w * f(5) + drift).rem_euclid(w + 44.) - 22.;
        let r = (1.5 + 6. * d * d) * factor;
        let opacity = ((105. + 149. * d) * depth * (0.88 + 0.12 * sway.sin())) as u8;
        if d > 0.955 {
            c.halo([x, y, r * 2.45, r * 2.45], 0xe4faff, opacity / 2);
            c.halo([x, y, r * 1.43, r * 1.43], WHITE, opacity / 2);
        } else if d > 0.74 {
            let flutter = 0.85 + 0.15 * (sway * 2.2).sin();
            flake(c, x, y, r * flutter, sway * 33., opacity);
        } else if d > 0.47 {
            c.halo([x, y, r * 1.8, r * 1.8], 0x5789b8, opacity / 2);
            c.halo([x, y, r * 1.45, r * 1.45], WHITE, opacity);
        } else {
            c.halo([x, y, r * 2.3, r * 2.3], 0xeafbff, opacity);
        }
    }
}

/// Покрывает физическую область экрана снегом и выделяет цель на экране ловли.
pub(in crate::windows) fn snow(pixels: &mut Pixmap, snow: &Snow, screen: Screen, size: Size) {
    let mut c = Canvas {
        pixels,
        transform: Transform::identity(),
    };
    let salt = (screen.origin.x as u32).rotate_left(13) ^ (screen.origin.y as u32);
    snowfall(&mut c, snow.seconds, snow.seed as u32 ^ salt, 1.);
    // Снежная кромка растёт на рабочей границе каждого монитора.
    let width = (screen.right - screen.left) as f32;
    let left = (screen.left - screen.origin.x) as f32;
    let floor = (screen.floor - screen.origin.y) as f32;
    let rise = smooth(snow.seconds / 8.);
    if rise > 0.01 {
        for i in 0..28 {
            let x = left + i as f32 * width / 27.;
            let r = rise * (2. + 8. * noise(i + 82));
            c.tint(&oval(x, floor + 1., width / 24., r), 0xc7e7ff, 125);
            c.tint(&oval(x, floor + 0.4, width / 28., r * 0.68), WHITE, 188);
        }
    }
    if screen != snow.stage {
        return;
    }
    let Some((point, age)) = snow.flake else {
        return;
    };
    let scale = (size.percent() as f32 / 100.).clamp(0.6, 1.6);
    let x = (point.x - screen.origin.x) as f32;
    let y = (point.y - screen.origin.y) as f32;
    let mut target = c.at(x, y, 0., scale, scale);
    if age < 0. {
        target.halo([0., 0., 44., 44.], GOLD, 185);
        crystal(&mut target.at(0., 0., age * 128., 12., 12.), 255, true);
        for j in 1..5 {
            let k = j as f32;
            glint(
                &mut target,
                (age * 9. + k).sin() * 6.,
                -12. * k,
                4.7 - k * 0.8,
                age * 12. + k,
            );
        }
    } else if age < 0.5 {
        let t = age * 2.;
        for j in 0..11 {
            let a = TAU * j as f32 / 11.;
            let r = (1. - (1. - t).powi(2)) * (25. + noise(j) * 31.);
            glint(
                &mut target,
                r * a.cos(),
                r * a.sin() - 11. * t,
                6. * (1. - t) + 0.4,
                a + age * 12.,
            );
        }
    }
}
