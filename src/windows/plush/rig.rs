use crate::pet::Pose;

/// Параметры в системе координат тела с неподвижной линией опоры.
#[derive(Clone, Copy, Default)]
pub(super) struct Rig {
    /// Доля сжатия корпуса по вертикали.
    pub(super) squash: f32,
    /// Горизонтальный сдвиг корпуса относительно опоры.
    pub(super) lean: f32,
    /// Наклон головы в градусах.
    pub(super) tilt: f32,
    /// Угол отклонения ушей в градусах.
    pub(super) ears: f32,
    /// Угол хвоста в градусах.
    pub(super) tail: f32,
    /// Размах шага со знаком ведущей лапы.
    pub(super) step: f32,
    /// Высота переноса шагающей лапы со знаком её стороны.
    pub(super) swing: f32,
    /// Насколько лапы и мордочка подобраны для сна.
    pub(super) curl: f32,
    /// Степень поджатия лап.
    pub(super) tuck: f32,
    /// Смещение мордочки при взгляде вверх или вниз.
    pub(super) nod: f32,
    /// Степень прикрытия век.
    pub(super) blink: f32,
    /// Выраженность улыбки или грусти.
    pub(super) smile: f32,
    /// Раскрытие рта.
    pub(super) open: f32,
    /// Направление взгляда по горизонтали.
    pub(super) glance: f32,
    /// Координата рта по горизонтали.
    pub(super) mouth_x: f32,
    /// Координата рта по вертикали.
    pub(super) mouth_y: f32,
}

impl Rig {
    /// Высота центра мордочки с учётом сжатия тела до наклона к еде.
    pub(super) fn face_y(self) -> f32 {
        122. + self.squash * 34. + self.nod
    }

    /// Смешивает положения суставов до построения контуров.
    pub(super) fn sample(pose: Pose, blend: Option<(Pose, u8)>, kind: super::Character) -> Self {
        let mut rig = Self::key(pose, kind);
        if let Some((other, weight)) = blend {
            let from = Self::key(other, kind);
            let t = f32::from(weight) / 255.0;
            let mix = |a: f32, b: f32| a + (b - a) * t;
            rig.squash = mix(rig.squash, from.squash);
            rig.lean = mix(rig.lean, from.lean);
            rig.tilt = mix(rig.tilt, from.tilt);
            rig.step = mix(rig.step, from.step);
            rig.swing = mix(rig.swing, from.swing);
            rig.curl = mix(rig.curl, from.curl);
            rig.tuck = mix(rig.tuck, from.tuck);
            rig.nod = mix(rig.nod, from.nod);
            rig.blink = mix(rig.blink, from.blink);
            if matches!(pose, Pose::ToastLeft | Pose::ToastCheer | Pose::ToastRight) {
                // Короткое моргание в верхней точке кивка.
                rig.blink = ((rig.blink - 0.49) / 0.4).clamp(0., 1.);
            }
            rig.smile = mix(rig.smile, from.smile);
            rig.open = mix(rig.open, from.open);
            rig.glance = mix(rig.glance, from.glance);
            rig.mouth_x = mix(rig.mouth_x, from.mouth_x);
            rig.mouth_y = mix(rig.mouth_y, from.mouth_y);
            // Мягкие части догоняют движение корпуса в конце перехода.
            let lag = t * (2.0 - t);
            rig.ears += (from.ears - rig.ears) * lag;
            rig.tail += (from.tail - rig.tail) * lag;
        }
        rig
    }

    fn stride(step: f32, swing: f32, tuck: f32, squash: f32) -> Self {
        Self {
            step,
            swing,
            tuck,
            squash,
            lean: 5.0,
            glance: 1.0,
            tilt: 3.0 * step,
            ears: 14.0 * step,
            tail: -23.0 * step,
            ..Self::default()
        }
    }

    fn key(pose: Pose, kind: super::Character) -> Self {
        use Pose::*;
        let mut rig = match pose {
            Idle => Self::default(),
            GiftOpenWatch => Self {
                glance: 1.,
                tilt: -7.,
                nod: -5.,
                ears: 12.,
                ..Self::default()
            },
            GiftOpenReach => Self {
                glance: 1.,
                lean: 16.,
                tilt: 6.,
                squash: 0.08,
                tail: -15.,
                ..Self::default()
            },
            GiftOpenPull => Self {
                glance: 1.,
                lean: -5.,
                tilt: -8.,
                blink: 0.6,
                tail: 22.,
                ..Self::default()
            },
            GiftOpenUnwrap => Self {
                glance: 1.,
                tilt: 9.,
                squash: 0.12,
                ears: -14.,
                ..Self::default()
            },
            GiftOpenDelight => Self {
                glance: 0.6,
                smile: 1.,
                open: 0.65,
                nod: -4.,
                squash: -0.06,
                ears: 17.,
                ..Self::default()
            },
            SnowLeapCoil => Self {
                squash: 0.15,
                glance: 1.,
                tilt: -9.,
                ears: -14.,
                ..Self::default()
            },
            SnowLeapSpring | SnowLeapCatch => Self {
                glance: 1.,
                tilt: -8.,
                squash: -0.055,
                tuck: 0.7,
                open: 1.,
                ears: 16.,
                ..Self::default()
            },
            SnowLeapFloat => Self {
                smile: 1.,
                blink: 1.,
                tuck: 0.8,
                tail: 21.,
                ears: -11.,
                ..Self::default()
            },
            SnowLeapLand => Self {
                smile: 1.,
                squash: 0.09,
                tail: -16.,
                ..Self::default()
            },
            ToastLeft | ToastRight => Self {
                tilt: if pose == ToastLeft { -8. } else { 8. },
                smile: 1.,
                glance: 0.45,
                ears: 7.,
                ..Self::default()
            },
            ToastCheer => Self {
                nod: -5.,
                blink: 1.,
                smile: 1.,
                ears: 18.,
                squash: -0.055,
                tail: -22.,
                ..Self::default()
            },
            Crouch | LedgeJumpAnticipate => Self {
                nod: 2.,
                squash: 0.14,
                ears: -22.,
                tail: 18.,
                ..Self::default()
            },
            Takeoff | LedgeJumpLaunch => Self {
                squash: -0.09,
                ears: 23.,
                tail: -18.,
                nod: -5.,
                ..Self::default()
            },
            Airborne | LedgeJumpTuck => Self {
                tuck: 1.,
                smile: 1.,
                ears: 14.,
                tail: 22.,
                ..Self::default()
            },
            Descent | LedgeJumpReach => Self {
                nod: 5.,
                squash: -0.04,
                tuck: 0.28,
                ears: -25.,
                open: 0.55,
                tail: -18.,
                ..Self::default()
            },
            Landing | LandSoftContact | LandHardContact => Self {
                squash: 0.14,
                blink: 1.,
                ears: 20.,
                tail: 23.,
                ..Self::default()
            },
            LandHardSquash => Self {
                squash: 0.20,
                blink: 1.,
                ears: 25.,
                tail: 32.,
                ..Self::default()
            },
            LandHardShakeA => Self {
                tilt: -12.,
                lean: -5.,
                ears: -21.,
                ..Self::default()
            },
            LandHardShakeB => Self {
                tilt: 10.,
                lean: 4.,
                ears: 19.,
                ..Self::default()
            },
            Recovery | LandSoftSpringBack | LandHardRecover => Self {
                squash: -0.035,
                ears: -12.,
                tail: -12.,
                ..Self::default()
            },
            DragRunNearContact | LedgeWalkNearPlace => Self::stride(1., 0., 0., 0.02),
            DragRunNearLoad | LedgeWalkNearLoad => Self::stride(0.55, -0.35, 0., 0.06),
            DragRunNearPass | LedgeWalkFarPass => Self::stride(0., -1., 0., 0.01),
            DragRunNearFlight => Self::stride(-0.68, -0.5, 0.48, -0.04),
            LedgeWalkFarReach => Self::stride(-0.67, -0.55, 0., -0.03),
            DragRunFarContact | LedgeWalkFarPlace => Self::stride(-1., 0., 0., 0.02),
            DragRunFarLoad | LedgeWalkFarLoad => Self::stride(-0.55, 0.35, 0., 0.06),
            DragRunFarPass | LedgeWalkNearPass => Self::stride(0., 1., 0., 0.01),
            DragRunFarFlight => Self::stride(0.68, 0.5, 0.48, -0.04),
            LedgeWalkNearReach => Self::stride(0.67, 0.55, 0., -0.03),
            DragBrakePlant | LedgeStopPlant => Self {
                lean: -2.,
                tilt: -5.,
                ..Self::stride(0.75, 0., 0., 0.095)
            },
            DragBrakeGather | LedgeStopSettle => Self {
                lean: 1.,
                glance: 0.4,
                ..Self::stride(0.15, -0.33, 0., 0.035)
            },
            DragBrakeHeld => Self {
                tuck: 0.3,
                open: 0.38,
                tilt: 4.,
                ..Self::default()
            },
            DragDownTuck | SupportSurpriseTuck => Self {
                nod: 6.,
                tuck: 1.,
                ears: -24.,
                open: 0.8,
                ..Self::default()
            },
            DragDownLean => Self {
                nod: 4.,
                squash: -0.045,
                tilt: -9.,
                lean: -3.,
                ears: -18.,
                tuck: 0.55,
                ..Self::default()
            },
            DragDownRecover => Self {
                nod: 3.,
                tilt: 6.,
                ears: -10.,
                tuck: 0.2,
                ..Self::default()
            },
            DragUpReach => Self {
                nod: -8.,
                tuck: 0.65,
                squash: -0.08,
                ears: 24.,
                tail: 20.,
                ..Self::default()
            },
            DragUpGather => Self {
                nod: -4.,
                tilt: 7.,
                tuck: 0.38,
                ears: 13.,
                ..Self::default()
            },
            DragUpExtend => Self {
                nod: -6.,
                tuck: 0.7,
                tilt: -6.,
                squash: -0.06,
                ears: 17.,
                ..Self::default()
            },
            DragTurnCenter => Self {
                tuck: 0.5,
                squash: 0.08,
                blink: 0.7,
                ..Self::default()
            },
            DragTurnReady => Self {
                tilt: -7.,
                glance: 1.,
                ..Self::default()
            },
            FeedNotice => Self {
                glance: 1.,
                tilt: -7.,
                open: 0.38,
                ..Self::default()
            },
            FeedReachFirst | FeedBiteFirst | FeedReachSecond | FeedBiteSecond => {
                let biting = matches!(pose, FeedBiteFirst | FeedBiteSecond);
                Self {
                    lean: 8.,
                    glance: 1.,
                    tilt: 4.,
                    open: if biting { 0. } else { 0.65 },
                    blink: if biting { 1. } else { 0.26 },
                    ears: -12.,
                    ..Self::default()
                }
            }
            FeedChewFirst | FeedChewSecond | FeedChewClose | FoodFoundChew => Self {
                open: if pose == FeedChewClose { 0. } else { 0.32 },
                lean: 6.,
                glance: 0.62,
                squash: if pose == FeedChewClose { 0.045 } else { 0.085 },
                tilt: if pose == FeedChewClose { 3. } else { 7. },
                blink: 1.,
                ..Self::default()
            },
            FeedSwallow | FoodFoundSwallow | HeartReactionSmile => Self {
                blink: 1.,
                smile: 1.,
                squash: -0.055,
                ears: 16.,
                tail: -25.,
                ..Self::default()
            },
            HeartReactionRelax | PetStrokeRelease | RestoreStretchRelax => Self {
                smile: 0.75,
                squash: 0.04,
                tilt: 3.,
                ..Self::default()
            },
            FoodBlockedSad => Self {
                squash: 0.1,
                tilt: -7.,
                ears: -32.,
                smile: -1.,
                ..Self::default()
            },
            FoodFoundNotice | FoodSniffLower => Self {
                squash: 0.08,
                lean: 4.,
                tilt: 6.,
                glance: 1.,
                ..Self::default()
            },
            FoodSniffSniffA => Self {
                nod: 6.,
                squash: 0.095,
                lean: 6.,
                tilt: 9.,
                glance: 1.,
                ears: 12.,
                ..Self::default()
            },
            FoodSniffSniffB => Self {
                nod: 2.,
                squash: 0.07,
                lean: 5.,
                tilt: 11.,
                glance: 1.,
                ears: -9.,
                ..Self::default()
            },
            FoodFoundReach | FoodFoundBite => Self {
                squash: 0.16,
                lean: 6.,
                open: if pose == FoodFoundBite { 0. } else { 0.65 },
                glance: 1.,
                ..Self::default()
            },
            LookDownLean | WindowRideLean => Self {
                lean: 7.,
                tilt: 7.,
                glance: 1.,
                ..Self::default()
            },
            LookDownLook => Self {
                nod: 6.,
                lean: 8.,
                tilt: 11.,
                squash: 0.12,
                glance: 1.,
                ..Self::default()
            },
            LookDownWithdraw | WindowRideBalance => Self {
                lean: -5.,
                tilt: -7.,
                ears: 15.,
                ..Self::default()
            },
            LookDownBackStep => Self::stride(-0.68, 0.75, 0., 0.03),
            LookDownSafe | WindowRideRecover => Self {
                tilt: -3.,
                squash: 0.02,
                ..Self::default()
            },
            PetStrokeNotice => Self {
                tilt: -6.,
                ..Self::default()
            },
            PetStrokeLean => Self {
                tilt: 8.,
                lean: 5.,
                smile: 0.4,
                blink: 0.6,
                ears: 15.,
                ..Self::default()
            },
            PetStrokeEnjoy => Self {
                tilt: 10.,
                lean: 4.,
                blink: 1.,
                smile: 1.,
                squash: 0.09,
                ears: -14.,
                tail: 24.,
                ..Self::default()
            },
            RestoreStretchBrace => Self {
                squash: 0.1,
                blink: 0.5,
                ..Self::default()
            },
            RestoreStretchStretch => Self {
                squash: -0.13,
                blink: 1.,
                ears: 22.,
                tail: -25.,
                smile: 1.,
                ..Self::default()
            },
            RestoreStretchSurveyLeft => Self {
                lean: -5.,
                tilt: -7.,
                glance: -1.,
                ..Self::default()
            },
            RestoreStretchSurveyRight => Self {
                lean: 5.,
                tilt: 7.,
                glance: 1.,
                ..Self::default()
            },
            SleepEnterYawn => Self {
                tilt: 3.,
                nod: -3.,
                ears: 12.,
                open: 1.,
                blink: 1.,
                squash: -0.035,
                ..Self::default()
            },
            SleepEnterFold | SleepWakeRise => Self {
                blink: 1.,
                squash: 0.05,
                curl: 0.52,
                tilt: -5.,
                ears: -12.,
                ..Self::default()
            },
            SleepEnterCurl | SleepWakeBlink => Self {
                blink: 1.,
                squash: 0.09,
                curl: 1.,
                tilt: -8.,
                ears: -20.,
                tail: -21.,
                ..Self::default()
            },
            SleepWakeStand => Self {
                nod: -3.,
                ears: 10.,
                tail: 16.,
                squash: -0.07,
                tilt: 4.,
                ..Self::default()
            },
            SupportSurpriseStartle => Self {
                open: 1.,
                squash: -0.085,
                ears: 26.,
                ..Self::default()
            },
            MealFxWhole | MealFxBitten | HeartFxFade | HeartFxGrow | HeartFxRise | FoodFxTreat
            | SleepFxZ => Self::default(),
        };
        match pose {
            LedgeJumpAnticipate | LedgeJumpLaunch | LedgeJumpTuck | LedgeJumpReach => {
                rig.glance = 1.;
                rig.lean = if pose == LedgeJumpAnticipate { 2. } else { 6. };
                rig.tilt = match pose {
                    LedgeJumpLaunch => -6.,
                    LedgeJumpReach => 6.,
                    _ => 1.,
                };
            }
            DragDownTuck => rig.squash = -0.045,
            _ => {}
        }
        rig.mouth_x = 72. + rig.lean + rig.glance * 9. - rig.curl * 4.;
        rig.mouth_y = rig.face_y() + rig.curl * 3. + kind.snout_drop() * (1. - rig.squash);
        if let Some(point) = pose.mouth() {
            rig.mouth_x = point.x as f32;
            rig.mouth_y = point.y as f32;
        }
        rig
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::windows::plush::Character;

    #[test]
    fn mouth_clears_the_round_snout_at_rest_and_tracks_food_when_reaching() {
        for (kind, lower_edge) in [(Character::Giraffe, 133.), (Character::Pig, 128.)] {
            let resting = Rig::sample(Pose::Idle, None, kind);
            assert!(
                resting.mouth_y > lower_edge,
                "{kind:?}: {}",
                resting.mouth_y
            );
            for (pose, x, y) in [
                (Pose::FeedBiteFirst, 96., 132.),
                (Pose::FeedBiteSecond, 112., 128.),
                (Pose::FoodFoundBite, 104., 138.),
            ] {
                let contact = Rig::sample(pose, None, kind);
                assert_eq!((contact.mouth_x, contact.mouth_y), (x, y));
            }
        }
    }
}
