//! Временные окна сезонных декораций и их растровые буферы.
use std::io;
use tiny_skia::{Color, Pixmap};
use windows_sys::Win32::UI::WindowsAndMessaging::{SW_SHOWNOACTIVATE, ShowWindow};

use super::{art::Bitmap, plush::winter, props};
use crate::{
    pet::{Frame, Point, Scene, Screen},
    text::resource,
};

struct Layer {
    window: props::Layer,
    output: Bitmap,
    pixels: Pixmap,
    shown: bool,
}

impl Layer {
    fn new(width: i32, height: i32) -> io::Result<Self> {
        Ok(Self {
            window: props::Layer::decoration()?,
            output: Bitmap::new(width, height)?,
            pixels: Pixmap::new(width as u32, height as u32)
                .ok_or_else(|| io::Error::other(resource!(ERROR_FRAME_SIZE)))?,
            shown: false,
        })
    }

    fn present(&mut self, origin: Point, opacity: f32) -> io::Result<()> {
        let hwnd = self.window.hwnd();
        self.output.show(
            hwnd,
            &self.pixels,
            origin,
            false,
            (255. * opacity).round() as u8,
        )?;
        if !self.shown {
            // SAFETY: Декорация принадлежит потоку приложения и уже получила кадр.
            unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
            self.shown = true;
        }
        Ok(())
    }
}

/// Хранит только буферы текущей сцены, по одному на задействованный монитор.
#[derive(Default)]
pub(super) struct Festival {
    layers: Vec<Layer>,
    party: Option<winter::PartyArt>,
}

impl Festival {
    /// Создаёт и обновляет прозрачные слои, при завершении освобождает их вместе с DIB.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания, растеризации или вывода слоя.
    pub(super) fn show(
        &mut self,
        scene: Option<&Scene>,
        frame: Frame,
        character: super::plush::Character,
    ) -> io::Result<()> {
        if !matches!(scene, Some(Scene::Party(_))) {
            self.party = None;
        }
        match scene {
            None => self.layers.clear(),
            Some(Scene::Gift(gift)) => {
                self.layers.truncate(1);
                let size = frame.size;
                let width = size.scale(winter::GIFT_WIDTH);
                let height = size.scale(winter::GIFT_HEIGHT);
                let mut origin = frame.draw_origin();
                origin.y -= size.scale(winter::GIFT_TOP);
                if frame.mirrored {
                    origin.x -= width - size.width();
                }
                let layer = layer(&mut self.layers, 0, width, height)?;
                layer.pixels.fill(Color::TRANSPARENT);
                winter::gift(&mut layer.pixels, *gift, frame.mirrored, character);
                layer.present(origin, 1.)?;
            }
            Some(Scene::Snow(snow)) => {
                self.layers.truncate(snow.screens.len());
                for (index, &screen) in snow.screens.iter().enumerate() {
                    let layer = screen_layer(&mut self.layers, index, screen)?;
                    layer.pixels.fill(Color::TRANSPARENT);
                    winter::snow(&mut layer.pixels, snow, screen, frame.size);
                    layer.present(screen.origin, snow.opacity)?;
                }
            }
            Some(Scene::Party(party)) => {
                self.layers.truncate(1);
                let layer = screen_layer(&mut self.layers, 0, party.stage)?;
                if self.party.as_ref().is_none_or(|art| !art.fits(party.stage)) {
                    self.party = winter::PartyArt::new(party);
                }
                let art = self
                    .party
                    .as_mut()
                    .ok_or_else(|| io::Error::other(resource!(ERROR_FRAME_SIZE)))?;
                art.draw(&mut layer.pixels, party);
                layer.present(party.stage.origin, party.opacity)?;
            }
        }
        Ok(())
    }
}

fn screen_layer(layers: &mut Vec<Layer>, index: usize, screen: Screen) -> io::Result<&mut Layer> {
    layer(
        layers,
        index,
        screen.end.x - screen.origin.x,
        screen.end.y - screen.origin.y,
    )
}

fn layer(layers: &mut Vec<Layer>, index: usize, width: i32, height: i32) -> io::Result<&mut Layer> {
    if layers.len() == index {
        layers.push(Layer::new(width, height)?);
    }
    let slot = &mut layers[index];
    if slot.pixels.width() != width as u32 || slot.pixels.height() != height as u32 {
        *slot = Layer::new(width, height)?;
    }
    Ok(slot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pet::{Action, Desktop, Monitor, Pet, PetCommand, Season, Size};
    use crate::windows::plush::Character;
    use std::{
        ptr::{null, null_mut},
        time::Duration,
    };
    use windows_sys::{
        Win32::{
            Foundation::{POINT, RECT},
            System::Threading::GetCurrentThreadId,
            UI::{
                Input::KeyboardAndMouse::GetActiveWindow,
                WindowsAndMessaging::{
                    FindWindowExW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible,
                    WindowFromPoint,
                },
            },
        },
        w,
    };

    // Измеряем окна именно этого тестового потока, включая отрицательные координаты экрана.
    fn visible_decorations() -> Vec<[i32; 4]> {
        let mut rects = Vec::new();
        let mut hwnd = null_mut();
        loop {
            // SAFETY: Ищем только верхнеуровневые окна нашего зарегистрированного класса.
            hwnd = unsafe { FindWindowExW(null_mut(), hwnd, w!("CargoPets.Prop"), null()) };
            if hwnd.is_null() {
                break;
            }
            // SAFETY: Проверяем поток перед чтением координат окна, RECT выделен на стеке.
            unsafe {
                if GetWindowThreadProcessId(hwnd, null_mut()) != GetCurrentThreadId()
                    || IsWindowVisible(hwnd) == 0
                {
                    continue;
                }
                let mut r = RECT::default();
                assert_ne!(GetWindowRect(hwnd, &mut r), 0);
                let middle = POINT {
                    x: (r.left + r.right) / 2,
                    y: (r.top + r.bottom) / 2,
                };
                assert_ne!(WindowFromPoint(middle), hwnd);
                rects.push([r.left, r.top, r.right, r.bottom]);
            }
        }
        rects.sort();
        rects
    }

    #[test]
    fn snow_covers_both_monitors_then_the_party_uses_one_and_escape_releases_it() {
        let _props = props::Layers::new().unwrap();
        let mut festival = Festival::default();
        let primary = Monitor::new(Point::new(0, 0), Point::new(480, 360), 320);
        let secondary = Monitor::new(Point::new(-400, -60), Point::new(0, 240), 220);
        let mut pet = Pet::new(
            Point::new(90, 164),
            Point::new(4, 4),
            Size::NORMAL,
            Desktop::new(primary, vec![secondary], vec![]),
        );
        pet.update(
            Action::SetSeason(Season::local(2026, 12, 31, Duration::from_secs(900))),
            Duration::ZERO,
        );
        pet.update(Action::Tick, Duration::from_secs(600));
        // SAFETY: Читаем активное окно этого потока, не меняя фокус.
        let active = unsafe { GetActiveWindow() };
        let mut display = |action, second| {
            let now = Duration::from_secs(second);
            pet.update(action, now);
            let view = pet.view(now);
            festival
                .show(view.scene.as_ref(), view.frame, Character::default())
                .unwrap();
            // SAFETY: Дескриптор нужен только для сравнения в этом потоке.
            assert_eq!(unsafe { GetActiveWindow() }, active);
            visible_decorations()
        };
        assert_eq!(
            display(Action::Tick, 602),
            [[-400, -60, 0, 240], [0, 0, 480, 360]]
        );
        display(Action::Command(PetCommand::Celebrate), 603);
        assert_eq!(display(Action::Tick, 607), [[0, 0, 480, 360]]);
        assert!(display(Action::EndScene, 608).is_empty());
    }
}
