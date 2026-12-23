//! Куранты и время жизни Esc только во время явного праздника.
use std::{
    f32::consts::TAU,
    ptr::{null, null_mut},
    sync::LazyLock,
};

use crate::windows::diagnostics;
use windows_sys::Win32::{
    Foundation::HWND,
    Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
    UI::{
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_ESCAPE,
        },
        WindowsAndMessaging::{MSG, WM_HOTKEY, WM_INPUT, WM_KEYDOWN},
    },
};

const HOTKEY: i32 = 27;
const RATE: u32 = 24000;

/// Владеет регистрацией клавиши и воспроизведением на время одной сцены.
pub(super) struct Chimes {
    hwnd: HWND,
    registered: bool,
    last: u8,
}

impl Chimes {
    /// Подключает отмену без смены активного окна.
    pub(super) fn new(hwnd: HWND) -> Self {
        // SAFETY: Регистрация связана с живым окном на текущем потоке до Drop.
        let registered =
            unsafe { RegisterHotKey(hwnd, HOTKEY, MOD_NOREPEAT, u32::from(VK_ESCAPE)) != 0 };
        Self {
            hwnd,
            registered,
            last: 0,
        }
    }

    /// Проверяет только Esc при поступившем вводе, если сочетание уже занято другим приложением.
    pub(super) fn cancelled(&self, msg: &MSG) -> bool {
        match msg.message {
            WM_HOTKEY => msg.hwnd == self.hwnd && msg.wParam == HOTKEY as usize,
            WM_KEYDOWN => msg.wParam == VK_ESCAPE as usize,
            // SAFETY: Запрашиваем старший бит единственной клавиши по сообщению ввода.
            WM_INPUT if !self.registered => unsafe { GetAsyncKeyState(i32::from(VK_ESCAPE)) < 0 },
            _ => false,
        }
    }

    /// Проигрывает очередной удар один раз без накопления пропущенных звуков.
    pub(super) fn strike(&mut self, strike: Option<(u8, f32)>) {
        let Some((number, phase)) = strike else {
            return;
        };
        if number <= self.last || phase >= 1. {
            return;
        }
        self.last = number;
        static BELL: LazyLock<Vec<u8>> = LazyLock::new(|| wave(false));
        static CHORD: LazyLock<Vec<u8>> = LazyLock::new(|| wave(true));
        let sound = if number == 12 { &*CHORD } else { &*BELL };
        // SAFETY: SND_MEMORY читает статический RIFF до завершения асинхронного воспроизведения.
        if unsafe {
            PlaySoundW(
                sound.as_ptr().cast(),
                null_mut(),
                SND_MEMORY | SND_ASYNC | SND_NODEFAULT,
            )
        } == 0
        {
            diagnostics::failure("new-year.chime", &std::io::Error::other("PlaySoundW"));
        }
    }
}

impl Drop for Chimes {
    fn drop(&mut self) {
        // SAFETY: Нулевой звук останавливает воспроизведение процесса, клавишу снимает зарегистрировавший поток.
        unsafe {
            if self.last != 0 {
                PlaySoundW(null(), null_mut(), 0);
            }
            if self.registered {
                UnregisterHotKey(self.hwnd, HOTKEY);
            }
        }
    }
}

// Короткая атака и разная скорость затухания негармонических обертонов колокола.
fn wave(finale: bool) -> Vec<u8> {
    let count = if finale { RATE * 3 } else { RATE };
    let mut sound = Vec::with_capacity((44 + 2 * count) as usize);
    sound.extend(b"RIFF");
    sound.extend((36 + 2 * count).to_le_bytes());
    sound.extend(b"WAVEfmt ");
    sound.extend(16u32.to_le_bytes());
    sound.extend([1, 0, 1, 0]);
    sound.extend(RATE.to_le_bytes());
    sound.extend((2 * RATE).to_le_bytes());
    sound.extend([2, 0, 16, 0]);
    sound.extend(b"data");
    sound.extend((2 * count).to_le_bytes());
    for i in 0..count {
        let t = i as f32 / RATE as f32;
        let note = |freq: f32| {
            let phase = TAU * freq * t;
            // Гул на октаву ниже основного тона и медленные биения близких обертонов.
            let hum = (phase * 0.501).sin() * 0.15;
            let prime = phase.sin() * 0.24 + (phase * 1.004).sin() * 0.12;
            let partials = (phase * 1.197).sin() * 0.105
                + (phase * 1.504).sin() * 0.06
                + (phase * 2.006).sin() * 0.18;
            let strike = (phase * 2.98).sin() * 0.075
                + (phase * 4.19).sin() * 0.04
                + (phase * 5.43).sin() * 0.03;
            (hum + prime) * (-1.65 * t).exp()
                + partials * (-2.85 * t).exp()
                + strike * (-10.2 * t).exp()
        };
        let v = if finale {
            0.52 * note(261.63) + 0.28 * note(392.) + 0.2 * note(523.25)
        } else {
            note(329.63)
        };
        let envelope = (t * 160.).min(1.) * ((count - i) as f32 / (0.14 * RATE as f32)).min(1.);
        let echo = |delay: usize| {
            let Some(sample) = (i as usize).checked_sub(delay) else {
                return 0.;
            };
            let p = 44 + sample * 2;
            f32::from(i16::from_le_bytes([sound[p], sound[p + 1]]))
        };
        let reflected = echo(1392) * 0.13 + echo(3084) * 0.085;
        sound.extend((((v * 11300. + reflected) * envelope) as i16).to_le_bytes());
    }
    sound
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chimes_are_finite_faded_pcm_with_a_longer_final_chord() {
        for (finale, seconds) in [(false, 1), (true, 3)] {
            let data = wave(finale);
            assert_eq!(&data[..4], b"RIFF");
            assert_eq!(data.len(), 44 + seconds * 48000);
            let samples = data[44..]
                .as_chunks::<2>()
                .0
                .iter()
                .copied()
                .map(i16::from_le_bytes)
                .collect::<Vec<_>>();
            assert_eq!(samples[0], 0);
            assert!(samples.last().unwrap().abs() < 10);
            assert!(samples.iter().any(|&value| value > 2000));
            assert!(samples.iter().all(|v| v.abs() < 13000));
        }
    }
}
