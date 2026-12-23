use super::{Canvas, Character, WHITE, curve, oval};
use crate::pet::Pose;

/// Рисует реквизит в локальной системе контактов каталога.
pub(super) fn draw(layer: &mut Canvas<'_>, pose: Pose, character: Character) -> bool {
    use Pose::*;
    match pose {
        MealFxWhole | MealFxBitten => {
            super::food::serving(
                &mut layer.at(25., 25., 0., 1., 1.),
                character,
                pose == MealFxBitten,
            );
        }
        FoodFxTreat => super::food::draw(&mut layer.at(16., 16., 0., 1., 1.), character),
        HeartFxGrow | HeartFxRise | HeartFxFade => {
            let (size, alpha) = match pose {
                HeartFxGrow => (0.62, 215),
                HeartFxFade => (0.86, 105),
                _ => (1., 255),
            };
            let mut heart = layer.at(16., 16., -8., size, size);
            let shape = curve(
                [0., 13.],
                &[
                    [-22., -1., -11., -19., 0., -9.],
                    [11., -19., 22., -1., 0., 13.],
                ],
            );
            heart.tint(&shape, 0xf54873, alpha);
            heart.tint(&oval(-6., -7., 2.3, 1.7), WHITE, alpha / 2);
        }
        SleepFxZ => {
            let z = curve(
                [7., 8.],
                &[
                    [7., 8., 26., 5., 26., 5.],
                    [26., 5., 9., 27., 9., 27.],
                    [9., 27., 28., 24., 28., 24.],
                ],
            );
            layer.line(&z, 0x544278, 7.);
            layer.line(&z, 0xe6dcff, 3.5);
        }
        _ => return false,
    }
    true
}
