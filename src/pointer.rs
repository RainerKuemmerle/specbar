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

    /// A button that went down on a target is still down.
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// The target under the pointer.
    pub fn over(&self) -> Option<T> {
        self.over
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

/// The travel of a touchpad that counts as one notch of a wheel, as libinput has it.
const NOTCH_DISTANCE: f64 = 15.0;
/// A notch, as `axis_value120` counts.
const NOTCH: i32 = 120;
/// More notches in one frame than this are not believed.
const MAX_NOTCHES: i32 = 8;

/// Turns the vertical axis events of a pointer into notches, one per detent of a wheel.
#[derive(Debug)]
pub struct Scroll<T> {
    /// What this frame has told: distance, `axis_value120` and `axis_discrete`.
    distance: f64,
    value120: i32,
    discrete: i32,
    /// Not yet a whole notch, in 120ths.
    rest: i32,
    /// Where the rest was scrolled.
    target: Option<T>,
}

impl<T> Default for Scroll<T> {
    fn default() -> Self {
        Self {
            distance: 0.0,
            value120: 0,
            discrete: 0,
            rest: 0,
            target: None,
        }
    }
}

impl<T: Copy + PartialEq> Scroll<T> {
    pub fn distance(&mut self, value: f64) {
        self.distance += value;
    }

    pub fn value120(&mut self, value: i32) {
        self.value120 = self.value120.saturating_add(value);
    }

    pub fn discrete(&mut self, value: i32) {
        self.discrete = self.discrete.saturating_add(value);
    }

    /// The finger was lifted, or the pointer left.
    pub fn stop(&mut self) {
        *self = Self::default();
    }

    /// Ends a frame over `target`: the notches it completes, negative for up.
    pub fn frame(&mut self, target: Option<T>) -> i32 {
        let amount = if self.value120 != 0 {
            self.value120
        } else if self.discrete != 0 {
            self.discrete.saturating_mul(NOTCH)
        } else {
            // A cast of a float saturates, and NaN becomes 0.
            (self.distance * f64::from(NOTCH) / NOTCH_DISTANCE).round() as i32
        };
        (self.distance, self.value120, self.discrete) = (0.0, 0, 0);
        if target != self.target || amount.signum() * self.rest.signum() < 0 {
            self.rest = 0;
        }
        self.target = target;
        let total = self.rest.saturating_add(amount);
        self.rest = total % NOTCH;
        (total / NOTCH).clamp(-MAX_NOTCHES, MAX_NOTCHES)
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

    #[test]
    fn one_notch_per_detent_of_a_wheel() {
        let mut scroll = Scroll::default();
        // as `wl_pointer` 8 tells it, and as 5 does
        scroll.distance(15.0);
        scroll.value120(120);
        assert_eq!(scroll.frame(Some(1)), 1);
        scroll.distance(-30.0);
        scroll.discrete(-2);
        assert_eq!(scroll.frame(Some(1)), -2);
        // a wheel of high resolution
        for expected in [0, 0, 0, 1] {
            scroll.value120(30);
            assert_eq!(scroll.frame(Some(1)), expected);
        }
        assert_eq!(scroll.frame(Some(1)), 0);
    }

    #[test]
    fn a_touchpad_accumulates_to_notches() {
        let mut scroll = Scroll::default();
        let feed = |scroll: &mut Scroll<u8>, value: f64, target| {
            scroll.distance(value);
            scroll.frame(Some(target))
        };
        assert_eq!(feed(&mut scroll, 6.0, 1), 0);
        assert_eq!(feed(&mut scroll, 6.0, 1), 0);
        assert_eq!(feed(&mut scroll, 6.0, 1), 1);
        // turning back, another target and lifting the finger drop the rest
        assert_eq!(feed(&mut scroll, -12.0, 1), 0);
        assert_eq!(feed(&mut scroll, -3.0, 1), -1);
        assert_eq!(feed(&mut scroll, 12.0, 1), 0);
        assert_eq!(feed(&mut scroll, 12.0, 2), 0);
        scroll.stop();
        assert_eq!(feed(&mut scroll, 12.0, 2), 0);
    }

    #[test]
    fn absurd_amounts_are_bounded() {
        let mut scroll = Scroll::<u8>::default();
        for value in [1e300, f64::INFINITY] {
            scroll.distance(value);
            assert_eq!(scroll.frame(None), MAX_NOTCHES);
        }
        scroll.distance(f64::NAN);
        assert_eq!(scroll.frame(None), 0);
        scroll.value120(i32::MIN);
        scroll.value120(i32::MIN);
        assert_eq!(scroll.frame(None), -MAX_NOTCHES);
    }
}
