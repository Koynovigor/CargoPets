//! Постоянные контуры исходного эскиза в логических координатах.
//! Движение задают локальные преобразования, поэтому контуры строятся один раз.

use std::sync::LazyLock;
use tiny_skia::{Path, PathBuilder};

fn finish(path: PathBuilder) -> Path {
    // Каждый контур ниже задаёт хотя бы один сегмент с конечными координатами.
    path.finish().expect("контур эскиза содержит сегменты")
}

/// Контур туловища и маска для окраски.
pub(super) static BODY: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(71., 65.);
    p.cubic_to(92., 63., 108., 79., 119., 97.);
    p.quad_to(135., 123., 118., 141.);
    p.cubic_to(109., 151., 96., 153., 74., 153.);
    p.cubic_to(48., 153., 25., 147., 23., 126.);
    p.cubic_to(21., 110., 30., 99., 40., 87.);
    p.quad_to(53., 67., 71., 65.);
    p.close();
    finish(p)
});

/// Левое ухо с внешней стороны.
pub(super) static EAR: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(48., 76.);
    p.quad_to(38., 60., 26., 74.);
    p.cubic_to(17., 85., 30., 97., 40., 91.);
    p.line_to(50., 83.);
    p.close();
    finish(p)
});

/// Светлая внутренняя часть уха.
pub(super) static LINING: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(44., 83.);
    p.quad_to(33., 72., 27., 81.);
    p.quad_to(24., 88., 37., 91.);
    p.close();
    finish(p)
});

/// Блик на ухе.
pub(super) static RIM: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(26., 78.);
    p.quad_to(33., 68., 41., 74.);
    finish(p)
});

/// Рожок, открытый у основания.
pub(super) static HORN: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(55., 77.);
    p.line_to(51., 70.);
    p.cubic_to(41., 70., 43., 56., 50., 56.);
    p.cubic_to(56., 55., 60., 60., 58., 65.);
    p.line_to(63., 72.);
    finish(p)
});

/// Лапа относительно её центра.
pub(super) static PAW: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(-11., 0.);
    p.cubic_to(-11., -8., -2., -10., 5., -5.);
    p.cubic_to(12., -1., 12., 6., 5., 7.);
    p.quad_to(-10., 9., -11., 0.);
    p.close();
    finish(p)
});

/// Светлая кромка лапы.
pub(super) static PAW_LIGHT: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(-8., 0.);
    p.quad_to(-7., -6., -1., -5.);
    finish(p)
});

/// Стежки на лапе.
pub(super) static TOES: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(-4., 6.);
    p.quad_to(-6., 3., -4., 1.);
    p.move_to(1., 6.);
    p.quad_to(-1., 3., 1., 2.);
    finish(p)
});

/// Основа хвоста.
pub(super) static TAIL: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(116., 129.);
    p.quad_to(139., 124., 132., 107.);
    finish(p)
});

/// Кисточка хвоста.
pub(super) static BRUSH: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(130., 119.);
    p.quad_to(116., 112., 125., 95.);
    p.line_to(129., 100.);
    p.line_to(132., 93.);
    p.quad_to(142., 101., 137., 111.);
    p.line_to(141., 110.);
    p.quad_to(138., 117., 130., 119.);
    p.close();
    finish(p)
});

/// Светлые пятна по краям кремовой полосы.
pub(super) static SPOTS: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(19., 111.);
    p.line_to(38., 91.);
    p.quad_to(41., 88., 42., 93.);
    p.line_to(35., 105.);
    p.quad_to(31., 113., 23., 114.);
    p.close();
    p.move_to(29., 113.);
    p.quad_to(35., 105., 42., 106.);
    p.line_to(48., 117.);
    p.quad_to(44., 128., 32., 127.);
    p.quad_to(24., 122., 29., 113.);
    p.close();
    p.move_to(39., 97.);
    p.quad_to(41., 86., 50., 85.);
    p.quad_to(57., 85., 51., 97.);
    p.quad_to(45., 107., 40., 104.);
    p.close();
    p.move_to(22., 123.);
    p.line_to(31., 131.);
    p.quad_to(40., 133., 44., 140.);
    p.line_to(34., 144.);
    p.line_to(23., 137.);
    p.close();
    p.move_to(80., 129.);
    p.quad_to(84., 120., 95., 119.);
    p.line_to(105., 129.);
    p.quad_to(106., 140., 91., 145.);
    p.line_to(79., 143.);
    p.quad_to(72., 141., 80., 129.);
    p.close();
    p.move_to(85., 85.);
    p.quad_to(96., 86., 102., 96.);
    p.line_to(97., 102.);
    p.quad_to(85., 102., 83., 92.);
    p.close();
    p.move_to(91., 105.);
    p.quad_to(97., 102., 103., 110.);
    p.line_to(99., 116.);
    p.quad_to(81., 124., 82., 113.);
    p.close();
    p.move_to(94., 74.);
    p.quad_to(104., 68., 118., 91.);
    p.line_to(112., 101.);
    p.quad_to(105., 102., 100., 93.);
    p.close();
    p.move_to(104., 104.);
    p.line_to(114., 101.);
    p.line_to(121., 111.);
    p.quad_to(120., 118., 112., 119.);
    p.line_to(103., 112.);
    p.close();
    finish(p)
});

/// Пятна на теневой стороне.
pub(super) static DARK_SPOTS: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(44., 128.);
    p.quad_to(54., 122., 60., 124.);
    p.line_to(72., 135.);
    p.quad_to(79., 143., 67., 145.);
    p.line_to(53., 143.);
    p.quad_to(39., 137., 44., 128.);
    p.close();
    p.move_to(107., 119.);
    p.line_to(115., 122.);
    p.line_to(119., 132.);
    p.quad_to(115., 139., 108., 138.);
    p.line_to(101., 123.);
    p.close();
    p.move_to(119., 117.);
    p.line_to(124., 111.);
    p.line_to(131., 115.);
    p.line_to(126., 135.);
    p.close();
    p.move_to(98., 143.);
    p.line_to(112., 140.);
    p.line_to(122., 143.);
    p.line_to(90., 157.);
    p.close();
    finish(p)
});

/// Тень по нижнему краю туловища.
pub(super) static SHADE: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(20., 115.);
    p.quad_to(34., 155., 94., 143.);
    p.quad_to(120., 139., 128., 113.);
    p.line_to(131., 160.);
    p.line_to(18., 160.);
    p.close();
    finish(p)
});

/// Силуэт чёлки.
pub(super) static MANE: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(62., 68.);
    p.quad_to(65., 55., 57., 47.);
    p.quad_to(65., 48., 68., 54.);
    p.quad_to(70., 45., 81., 42.);
    p.quad_to(76., 47., 76., 52.);
    p.quad_to(85., 43., 92., 50.);
    p.quad_to(82., 51., 82., 65.);
    p.quad_to(71., 63., 62., 68.);
    p.close();
    finish(p)
});

/// Светлые пряди чёлки.
pub(super) static LOCKS: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(68., 63.);
    p.quad_to(69., 57., 65., 54.);
    p.move_to(72., 59.);
    p.quad_to(72., 52., 76., 48.);
    finish(p)
});

/// Выступающая мордочка.
pub(super) static MUZZLE: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(-23., -5.);
    p.cubic_to(-24., -15., -14., -23., 0., -23.);
    p.cubic_to(15., -23., 23., -16., 22., -5.);
    p.cubic_to(21., 6., 12., 11., -1., 11.);
    p.cubic_to(-16., 11., -23., 6., -23., -5.);
    p.close();
    finish(p)
});

/// Вышитые ноздри.
pub(super) static NOSTRILS: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(-9., -11.);
    p.line_to(-9., -8.);
    p.move_to(5., -11.);
    p.line_to(5., -8.);
    finish(p)
});

/// Контур улыбки под пятачком для радостных реакций.
pub(super) static SMILE: LazyLock<Path> = LazyLock::new(|| {
    let mut p = PathBuilder::new();
    p.move_to(-7., 0.);
    p.quad_to(-1., 6., 6., 0.);
    finish(p)
});
