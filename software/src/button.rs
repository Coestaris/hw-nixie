/// Logical clock controls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Button {
    Plus,
    Minus,
    Set,
}

const BUTTONS: [Button; 3] = [Button::Plus, Button::Minus, Button::Set];

pub struct ButtonEventsParser {
    states: [PressState; BUTTONS.len()],
    long_press_ticks: u64,
    suppress_long_press_releases: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ButtonEvent {
    NoEvent,
    Pressed(Button),
    Released(Button),
    LongPressedSingle(Button),
    LongPressedDouble(Button, Button),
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
            states: [PressState::Released; BUTTONS.len()],
            long_press_ticks,
            suppress_long_press_releases: false,
        }
    }

    /// Suppress `Released` for each button that has emitted a long-press event.
    pub const fn without_long_press_releases(mut self) -> Self {
        self.suppress_long_press_releases = true;
        self
    }

    /// Return the next event from the debounced sample. Call with the same sample
    /// and timestamp until `NoEvent` to drain all its events.
    ///
    /// Use a monotonic timestamp in the configured tick units. It may wrap at
    /// `u64::MAX`. Press and release events precede long-press detection.
    ///
    /// A long press requires one or two held buttons, each down for at least the
    /// configured duration. Each press can participate in one long-press event.
    /// Double events list their buttons in Plus, Minus, Set order.
    pub fn poll(&mut self, now_ticks: u64, is_pressed: impl FnMut(Button) -> bool) -> ButtonEvent {
        let pressed = BUTTONS.map(is_pressed);
        for ((button, state), pressed) in BUTTONS.into_iter().zip(&mut self.states).zip(pressed) {
            match (*state, pressed) {
                (PressState::Released, true) => {
                    *state = PressState::PressedSince(now_ticks);
                    return ButtonEvent::Pressed(button);
                }
                (previous @ (PressState::PressedSince(_) | PressState::LongPressed), false) => {
                    *state = PressState::Released;
                    if self.suppress_long_press_releases
                        && matches!(previous, PressState::LongPressed)
                    {
                        continue;
                    }
                    return ButtonEvent::Released(button);
                }
                _ => {}
            }
        }

        let mut held = BUTTONS
            .into_iter()
            .zip(&mut self.states)
            .filter(|(_, state)| !matches!(state, PressState::Released));
        let Some((first, first_state)) = held.next() else {
            return ButtonEvent::NoEvent;
        };
        if !first_state.long_press_due(now_ticks, self.long_press_ticks) {
            return ButtonEvent::NoEvent;
        }

        match (held.next(), held.next()) {
            (None, _) => {
                *first_state = PressState::LongPressed;
                ButtonEvent::LongPressedSingle(first)
            }
            (Some((second, second_state)), None)
                if second_state.long_press_due(now_ticks, self.long_press_ticks) =>
            {
                *first_state = PressState::LongPressed;
                *second_state = PressState::LongPressed;
                ButtonEvent::LongPressedDouble(first, second)
            }
            _ => ButtonEvent::NoEvent,
        }
    }
}

impl PressState {
    fn long_press_due(self, now_ticks: u64, long_press_ticks: u64) -> bool {
        matches!(self, Self::PressedSince(start) if now_ticks.wrapping_sub(start) >= long_press_ticks)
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
        let plus_held = |button| button == Button::Plus;
        let minus_and_set_held = |button| button != Button::Plus;

        assert_eq!(parser.poll(0, plus_held), Pressed(Button::Plus));
        assert_eq!(parser.poll(0, plus_held), NoEvent);

        for event in [
            Released(Button::Plus),
            Pressed(Button::Minus),
            Pressed(Button::Set),
            NoEvent,
        ] {
            assert_eq!(parser.poll(5, minus_and_set_held), event);
        }

        for event in [Released(Button::Minus), Released(Button::Set), NoEvent] {
            assert_eq!(parser.poll(6, |_| false), event);
        }
    }

    #[test]
    fn emits_long_press_once_at_the_threshold() {
        let mut parser = ButtonEventsParser::new(10);
        let set_held = |button| button == Button::Set;

        assert_eq!(parser.poll(0, set_held), Pressed(Button::Set));
        assert_eq!(parser.poll(9, set_held), NoEvent);
        assert_eq!(parser.poll(10, set_held), LongPressedSingle(Button::Set));
        assert_eq!(parser.poll(11, set_held), NoEvent);
        assert_eq!(parser.poll(12, |_| false), Released(Button::Set));
        assert_eq!(parser.poll(13, set_held), Pressed(Button::Set));
        assert_eq!(parser.poll(23, set_held), LongPressedSingle(Button::Set));
    }

    #[test]
    fn release_takes_priority_at_the_threshold() {
        let mut parser = ButtonEventsParser::new(10);
        let plus_held = |button| button == Button::Plus;

        assert_eq!(parser.poll(0, plus_held), Pressed(Button::Plus));
        assert_eq!(parser.poll(10, |_| false), Released(Button::Plus));
        assert_eq!(parser.poll(10, |_| false), NoEvent);
        assert_eq!(parser.poll(11, plus_held), Pressed(Button::Plus));
        assert_eq!(parser.poll(12, plus_held), NoEvent);
    }

    #[test]
    fn suppresses_release_only_after_a_single_long_press_event() {
        let mut parser = ButtonEventsParser::new(10).without_long_press_releases();
        let set_held = |button| button == Button::Set;

        assert_eq!(parser.poll(0, set_held), Pressed(Button::Set));
        assert_eq!(parser.poll(10, set_held), LongPressedSingle(Button::Set));
        assert_eq!(parser.poll(11, |_| false), NoEvent);
        assert_eq!(parser.poll(12, set_held), Pressed(Button::Set));
        assert_eq!(parser.poll(22, |_| false), Released(Button::Set));
    }

    #[test]
    fn skips_both_releases_after_a_double_long_press_without_losing_other_edges() {
        let mut parser = ButtonEventsParser::new(10).without_long_press_releases();
        let plus_and_minus_held = |button| button != Button::Set;
        let minus_and_set_held = |button| button != Button::Plus;

        assert_eq!(parser.poll(0, plus_and_minus_held), Pressed(Button::Plus));
        assert_eq!(parser.poll(0, plus_and_minus_held), Pressed(Button::Minus));
        assert_eq!(
            parser.poll(10, plus_and_minus_held),
            LongPressedDouble(Button::Plus, Button::Minus)
        );
        assert_eq!(parser.poll(11, minus_and_set_held), Pressed(Button::Set));
        assert_eq!(parser.poll(12, |_| false), Released(Button::Set));
        assert_eq!(parser.poll(12, |_| false), NoEvent);
    }

    #[test]
    fn emits_one_long_press_for_each_two_button_combination() {
        for (first, second) in [
            (Button::Plus, Button::Minus),
            (Button::Plus, Button::Set),
            (Button::Minus, Button::Set),
        ] {
            let mut parser = ButtonEventsParser::new(10);
            let both_held = |button| button == first || button == second;

            assert_eq!(parser.poll(0, both_held), Pressed(first));
            assert_eq!(parser.poll(0, both_held), Pressed(second));
            assert_eq!(parser.poll(9, both_held), NoEvent);
            assert_eq!(parser.poll(10, both_held), LongPressedDouble(first, second));
            assert_eq!(parser.poll(11, both_held), NoEvent);
            assert_eq!(parser.poll(12, |button| button == second), Released(first));
            assert_eq!(parser.poll(22, |button| button == second), NoEvent);
            assert_eq!(parser.poll(23, |_| false), Released(second));
            assert_eq!(parser.poll(24, both_held), Pressed(first));
            assert_eq!(parser.poll(24, both_held), Pressed(second));
            assert_eq!(parser.poll(34, both_held), LongPressedDouble(first, second));
        }
    }

    #[test]
    fn times_staggered_pair_from_the_second_press_across_tick_wrap() {
        let mut parser = ButtonEventsParser::new(10);
        let set_held = |button| button == Button::Set;
        let plus_and_set_held = |button| button != Button::Minus;

        assert_eq!(parser.poll(u64::MAX - 9, set_held), Pressed(Button::Set));
        assert_eq!(
            parser.poll(u64::MAX - 4, plus_and_set_held),
            Pressed(Button::Plus)
        );
        assert_eq!(parser.poll(0, plus_and_set_held), NoEvent);
        assert_eq!(parser.poll(4, plus_and_set_held), NoEvent);
        assert_eq!(
            parser.poll(5, plus_and_set_held),
            LongPressedDouble(Button::Plus, Button::Set)
        );
    }

    #[test]
    fn can_emit_a_single_if_the_other_button_releases_at_the_threshold() {
        let mut parser = ButtonEventsParser::new(10);
        let plus_held = |button| button == Button::Plus;
        let plus_and_set_held = |button| button != Button::Minus;

        assert_eq!(parser.poll(0, plus_and_set_held), Pressed(Button::Plus));
        assert_eq!(parser.poll(0, plus_and_set_held), Pressed(Button::Set));
        assert_eq!(parser.poll(10, plus_held), Released(Button::Set));
        assert_eq!(parser.poll(10, plus_held), LongPressedSingle(Button::Plus));

        assert_eq!(parser.poll(11, plus_and_set_held), Pressed(Button::Set));
        assert_eq!(parser.poll(21, plus_and_set_held), NoEvent);
    }

    #[test]
    fn requires_at_most_two_held_buttons_for_a_long_press() {
        let mut parser = ButtonEventsParser::new(10);

        for button in [Button::Plus, Button::Minus, Button::Set] {
            assert_eq!(parser.poll(0, |_| true), Pressed(button));
        }
        assert_eq!(parser.poll(10, |_| true), NoEvent);
        assert_eq!(
            parser.poll(11, |button| button != Button::Set),
            Released(Button::Set)
        );
        assert_eq!(
            parser.poll(11, |button| button != Button::Set),
            LongPressedDouble(Button::Plus, Button::Minus)
        );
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
