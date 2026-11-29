/// Logical clock controls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Button {
    Plus,
    Minus,
    Set,
}

pub struct ButtonEventsParser {
    plus: PressState,
    minus: PressState,
    set: PressState,
    long_press_ticks: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonEvent {
    NoEvent,
    Pressed,
    Released,
    LongPressed,
}

pub struct ParseResults {
    pub plus: ButtonEvent,
    pub minus: ButtonEvent,
    pub set: ButtonEvent,
}

#[derive(Clone, Copy)]
enum PressState {
    Released,
    PressedSince(u64),
    LongPressed,
}

impl ButtonEventsParser {
    pub const fn new(long_press_ticks: u64) -> Self {
        Self {
            plus: PressState::Released,
            minus: PressState::Released,
            set: PressState::Released,
            long_press_ticks,
        }
    }

    /// Read the debounced buttons using a shared timestamp in the configured tick units.
    ///
    /// Use a monotonic counter that may wrap at `u64::MAX`.
    /// A long press fires once while the button is held. A release sample emits
    /// `Released` even if the long-press threshold has elapsed.
    pub fn poll(
        &mut self,
        now_ticks: u64,
        mut is_pressed: impl FnMut(Button) -> bool,
    ) -> ParseResults {
        ParseResults {
            plus: self
                .plus
                .update(is_pressed(Button::Plus), now_ticks, self.long_press_ticks),
            minus: self
                .minus
                .update(is_pressed(Button::Minus), now_ticks, self.long_press_ticks),
            set: self
                .set
                .update(is_pressed(Button::Set), now_ticks, self.long_press_ticks),
        }
    }
}

impl PressState {
    fn update(&mut self, pressed: bool, now_ticks: u64, long_press_ticks: u64) -> ButtonEvent {
        match (*self, pressed) {
            (Self::Released, true) => {
                *self = Self::PressedSince(now_ticks);
                ButtonEvent::Pressed
            }
            (Self::PressedSince(start), true)
                if now_ticks.wrapping_sub(start) >= long_press_ticks =>
            {
                *self = Self::LongPressed;
                ButtonEvent::LongPressed
            }
            (Self::PressedSince(_) | Self::LongPressed, false) => {
                *self = Self::Released;
                ButtonEvent::Released
            }
            _ => ButtonEvent::NoEvent,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Debouncer {
    state: bool,
    interval_ticks: u64,
    pending_since: Option<u64>,
}

impl Debouncer {
    pub const fn new(initial_state: bool, interval_ticks: u64) -> Self {
        Self {
            state: initial_state,
            interval_ticks,
            pending_since: None,
        }
    }

    pub fn state(&self) -> bool {
        self.state
    }

    /// Sample the input in the same tick units as the configured interval.
    ///
    /// Timestamps must come from a monotonic counter and may wrap at `u64::MAX`.
    /// Call regularly so the filter can observe brief returns to the stable state.
    pub fn update(&mut self, input: bool, now_ticks: u64) {
        if input == self.state {
            self.pending_since = None;
            return;
        }

        let pending_since = *self.pending_since.get_or_insert(now_ticks);
        if now_ticks.wrapping_sub(pending_since) >= self.interval_ticks {
            self.state = input;
            self.pending_since = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Button, ButtonEvent::*, ButtonEventsParser, Debouncer};

    #[test]
    fn emits_independent_press_and_release_events() {
        let mut parser = ButtonEventsParser::new(10);

        let events = parser.poll(0, |button| button == Button::Plus);
        assert_eq!(
            [events.plus, events.minus, events.set],
            [Pressed, NoEvent, NoEvent]
        );

        let events = parser.poll(5, |button| button != Button::Plus);
        assert_eq!(
            [events.plus, events.minus, events.set],
            [Released, Pressed, Pressed]
        );

        let events = parser.poll(6, |_| false);
        assert_eq!(
            [events.plus, events.minus, events.set],
            [NoEvent, Released, Released]
        );
    }

    #[test]
    fn emits_long_press_once_at_the_threshold() {
        let mut parser = ButtonEventsParser::new(10);
        let set_held = |button| button == Button::Set;

        assert_eq!(parser.poll(0, set_held).set, Pressed);
        assert_eq!(parser.poll(9, set_held).set, NoEvent);
        assert_eq!(parser.poll(10, set_held).set, LongPressed);
        assert_eq!(parser.poll(11, set_held).set, NoEvent);
        assert_eq!(parser.poll(12, |_| false).set, Released);
        assert_eq!(parser.poll(13, set_held).set, Pressed);
        assert_eq!(parser.poll(23, set_held).set, LongPressed);
    }

    #[test]
    fn release_takes_priority_at_the_threshold() {
        let mut parser = ButtonEventsParser::new(10);

        assert_eq!(parser.poll(0, |_| true).plus, Pressed);
        assert_eq!(parser.poll(10, |_| false).plus, Released);
        assert_eq!(parser.poll(11, |_| true).plus, Pressed);
        assert_eq!(parser.poll(12, |_| true).plus, NoEvent);
    }

    #[test]
    fn debounces_both_edges_and_restarts_after_bounce() {
        let mut input = Debouncer::new(false, 20);

        input.update(true, 0);
        input.update(false, 5);
        input.update(true, 6);
        input.update(true, 25);
        assert!(!input.state());
        input.update(true, 26);
        assert!(input.state());

        input.update(false, 30);
        input.update(true, 35);
        input.update(false, 36);
        input.update(false, 55);
        assert!(input.state());
        input.update(false, 56);
        assert!(!input.state());
    }

    #[test]
    fn keeps_inputs_independent() {
        let mut first = Debouncer::new(false, 20);
        let mut second = Debouncer::new(false, 20);

        first.update(true, 0);
        second.update(true, 10);
        first.update(true, 20);
        second.update(true, 20);
        assert!(first.state());
        assert!(!second.state());
        second.update(true, 30);
        assert!(second.state());
    }

    #[test]
    fn measures_elapsed_time_across_tick_wrap() {
        let mut input = Debouncer::new(false, 20);

        input.update(true, u64::MAX - 9);
        input.update(true, 9);
        assert!(!input.state());
        input.update(true, 10);
        assert!(input.state());
    }
}
