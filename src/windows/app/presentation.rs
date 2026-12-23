//! Вывод одного снимка модели на поток окон и время жизни декоративных слоёв.
use std::io;

use windows_sys::Win32::{
    Foundation::HWND,
    UI::WindowsAndMessaging::{MSG, SW_HIDE, SW_SHOWNOACTIVATE, ShowWindow},
};

use crate::{
    pet::{Frame, Scene, View},
    windows::{
        art::Surface, festival::Festival, plush::Character, popup::Placement, props, speech,
    },
};

use super::{calendar, chimes::Chimes, window};

/// Содержит переданный Windows кадр и ресурсы, нужные до его замены.
pub(super) struct Presentation {
    surface: Surface,
    props: props::Layers,
    festival: Festival,
    bells: Option<Chimes>,
    bubble: Option<speech::Bubble>,
    character: Character,
    festive: bool,
    /// Последний показанный кадр для привязки панелей и сохранения размера.
    pub(super) frame: Frame,
    /// Выбор видимости пользователя, сохраняемый на время общей встречи.
    pub(super) visible: bool,
}

impl Presentation {
    /// Создаёт слои, заполняет первый кадр и показывает питомца без активации.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку инициализации поверхности, окон или вывода первого кадра.
    pub(super) fn new(hwnd: HWND, initial: &View, character: Character) -> io::Result<Self> {
        let mut surface = Surface::new()?;
        let props = props::Layers::new()?;
        surface.set_character(character);
        surface.set_festive(initial.festive);
        surface.show(hwnd, initial.frame)?;
        // SAFETY: Окно принадлежит текущему потоку и содержит первый готовый кадр.
        unsafe { ShowWindow(hwnd, SW_SHOWNOACTIVATE) };
        Ok(Self {
            surface,
            props,
            festival: Festival::default(),
            bells: None,
            bubble: None,
            character,
            festive: initial.festive,
            frame: initial.frame,
            visible: initial.visible,
        })
    }

    /// Проверяет, относится ли сообщение к интерактивному реквизиту питомца.
    pub(super) fn owns_prop(&self, hwnd: HWND) -> bool {
        self.props.contains(hwnd)
    }

    /// Проверяет отмену общей встречи, пока действуют куранты.
    pub(super) fn cancelled(&self, message: &MSG) -> bool {
        self.bells
            .as_ref()
            .is_some_and(|bells| bells.cancelled(message))
    }

    /// Можно ли привязать уведомление к одиночному питомцу.
    pub(super) fn solo_visible(&self) -> bool {
        self.visible && self.bells.is_none()
    }

    /// Подготавливает декорации до смены одиночного кадра и запуска звука.
    ///
    /// # Errors
    ///
    /// Освобождает частично показанные слои и возвращает ошибку построения сцены.
    pub(super) fn decorate(&mut self, view: &View, character: Character) -> io::Result<()> {
        self.festival
            .show(view.scene.as_ref(), view.frame, character)
            .inspect_err(|_| self.festival = Festival::default())
    }

    /// Обновляет тело и реквизит с учётом видимости, костюма и активной постановки.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку вывода кадра или размещения реквизита.
    pub(super) fn present(
        &mut self,
        hwnd: HWND,
        view: &View,
        character: Character,
    ) -> io::Result<()> {
        let changed = self.festive != view.festive || self.character != character;
        if changed {
            self.festive = view.festive;
            self.character = character;
            self.surface.set_festive(view.festive);
            self.surface.set_character(character);
            self.bubble = None;
        }
        let was_visible = self.solo_visible();
        if let Some(Scene::Party(party)) = &view.scene {
            self.bells
                .get_or_insert_with(|| Chimes::new(hwnd))
                .strike(party.strike);
        } else {
            self.bells = None;
        }
        self.visible = view.visible;
        let visible = self.solo_visible();
        if visible {
            if was_visible && !changed {
                window::update_frame(hwnd, &mut self.surface, self.frame, view.frame)?;
            } else {
                self.surface.show(hwnd, view.frame)?;
            }
        }
        if was_visible != visible {
            // SAFETY: Окно питомца принадлежит текущему потоку и живёт дольше всех слоёв.
            unsafe { ShowWindow(hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
        }
        self.frame = view.frame;
        self.props.show(hwnd, &mut self.surface, view.props)
    }

    /// Размещает реплику после перемещения панели, чтобы не перекрыть её.
    ///
    /// # Errors
    ///
    /// Возвращает ошибку создания, измерения или обновления облачка.
    pub(super) fn sync_bubble(
        &mut self,
        hwnd: HWND,
        view: &View,
        panel: Option<Placement>,
        desktop_changed: bool,
    ) -> io::Result<()> {
        let countdown = view.countdown.map(calendar::countdown);
        speech::Bubble::sync(
            &mut self.bubble,
            hwnd,
            &mut self.surface,
            view.frame,
            view.speech
                .map(|(kind, _)| speech::reminder(kind))
                .or(countdown.as_deref()),
            panel,
            desktop_changed,
        )
    }
}
