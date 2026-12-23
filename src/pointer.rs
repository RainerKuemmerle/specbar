//! Hover, press and click. Targets are identified by any comparable key, such as a bar and item.

use crate::style::State;

#[derive(Debug)]
pub struct Pointer<T> {
    over: Option<T>,
    /// What a button went down on, and which button.
    held: Option<(T, u32)>,
}

impl<T> Default for Pointer<T> {
    fn default() -> Self {
        Self {
            over: None,
            held: None,
        }
    }
}

impl<T: Copy + PartialEq> Pointer<T> {
    /// The pointer is over `target`, or over none.
    pub fn moved(&mut self, target: Option<T>) {
        self.over = target;
    }

    /// The pointer left all surfaces: a held button no longer counts.
    pub fn left(&mut self) {
        self.over = None;
        self.held = None;
    }

    /// The first button down counts until it is released.
    pub fn pressed(&mut self, button: u32) {
        if self.held.is_none() {
            self.held = self.over.map(|target| (target, button));
        }
    }

    /// Returns the target and button of a click: released where it was pressed.
    pub fn released(&mut self, button: u32) -> Option<(T, u32)> {
        let (target, held) = self.held?;
        if held != button {
            return None;
        }
        self.held = None;
        (self.over == Some(target)).then_some((target, button))
    }

    /// How to draw `target`.
    pub fn state(&self, target: T) -> State {
        match (self.over == Some(target), self.held) {
            (false, _) => State::Normal,
            (true, None) => State::Hover,
            (true, Some((held, _))) if held == target => State::Pressed,
            (true, Some(_)) => State::Normal,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hover_press_click() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.state(1), State::Normal);
        pointer.moved(Some(1));
        assert_eq!(pointer.state(1), State::Hover);
        assert_eq!(pointer.state(2), State::Normal);
        pointer.pressed(272);
        assert_eq!(pointer.state(1), State::Pressed);
        assert_eq!(pointer.released(272), Some((1, 272)));
        assert_eq!(pointer.state(1), State::Hover);
        assert_eq!(pointer.released(272), None);
    }

    #[test]
    fn released_elsewhere_is_no_click() {
        let mut pointer = Pointer::default();
        pointer.moved(Some(1));
        pointer.pressed(272);
        pointer.moved(None);
        assert_eq!(pointer.state(1), State::Normal);
        assert_eq!(pointer.released(272), None);

        pointer.moved(Some(1));
        pointer.pressed(272);
        pointer.moved(Some(2));
        assert_eq!(pointer.state(2), State::Normal);
        assert_eq!(pointer.released(272), None);
    }

    #[test]
    fn pressing_outside_and_releasing_inside_is_no_click() {
        let mut pointer = Pointer::default();
        pointer.moved(None);
        pointer.pressed(272);
        pointer.moved(Some(1));
        assert_eq!(pointer.released(272), None);
    }

    #[test]
    fn other_buttons_and_leaving() {
        let mut pointer = Pointer::default();
        pointer.moved(Some(1));
        pointer.pressed(272);
        pointer.pressed(273);
        assert_eq!(pointer.released(273), None);
        assert_eq!(pointer.released(272), Some((1, 272)));
        pointer.pressed(272);
        pointer.left();
        pointer.moved(Some(1));
        assert_eq!(pointer.released(272), None);
    }
}
