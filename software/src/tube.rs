//! Nixie tube types and multiplexed indication.

/// One of the four tube positions in the clock display.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tube {
    N1,
    N2,
    N3,
    N4,
}

/// A digit or decimal point on a Nixie tube.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TubeCathode {
    Zero,
    One,
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    DecimalPoint,
}

/// Hardware control for tube anodes and the shared cathode bus.
pub trait TubeMatrixPortTrait {
    fn set_anode(&mut self, tube: Tube, enabled: bool);

    /// Update one cathode while preserving the other cathode states.
    fn set_cathode(&mut self, cathode: TubeCathode, enabled: bool);

    fn clear_cathodes(&mut self);
}

/// Publish digits to the task that multiplexes the tube matrix.
pub struct TubeDynamicIndication<P> {
    port: P,
}

impl<P: FnMut([TubeCathode; 4])> TubeDynamicIndication<P> {
    pub const fn new(port: P) -> Self {
        Self { port }
    }

    pub fn show(&mut self, cathodes: [TubeCathode; 4]) {
        (self.port)(cathodes);
    }
}

/// Scan the supplied tube and cathode pairs in order using a delay in microseconds.
pub async fn scan_frame(
    port: &mut impl TubeMatrixPortTrait,
    frame: impl IntoIterator<Item = (Tube, TubeCathode)>,
    mut wait_us: impl AsyncFnMut(u64),
) {
    port.clear_cathodes();

    for (tube, cathode) in frame {
        // Give the previous tube time to extinguish before enabling the next one.
        wait_us(50).await;
        port.set_cathode(cathode, true);
        port.set_anode(tube, true);
        wait_us(3_000).await;
        port.set_anode(tube, false);
        port.set_cathode(cathode, false);
    }
}

#[cfg(test)]
mod tests {
    extern crate std;

    use core::{
        cell::RefCell,
        future::Future,
        pin::pin,
        task::{Context, Poll, Waker},
    };
    use std::vec::Vec;

    use super::{Tube, TubeCathode, TubeMatrixPortTrait, scan_frame};

    #[derive(Debug, PartialEq, Eq)]
    enum Action {
        ClearCathodes,
        SetAnode(Tube, bool),
        SetCathode(TubeCathode, bool),
        Wait(u64),
    }

    struct Recorder<'a>(&'a RefCell<Vec<Action>>);

    impl TubeMatrixPortTrait for Recorder<'_> {
        fn set_anode(&mut self, tube: Tube, enabled: bool) {
            self.0.borrow_mut().push(Action::SetAnode(tube, enabled));
        }

        fn set_cathode(&mut self, cathode: TubeCathode, enabled: bool) {
            self.0
                .borrow_mut()
                .push(Action::SetCathode(cathode, enabled));
        }

        fn clear_cathodes(&mut self) {
            self.0.borrow_mut().push(Action::ClearCathodes);
        }
    }

    #[test]
    fn scan_turns_off_each_anode_before_changing_cathodes() {
        use Action::*;

        let actions = RefCell::new(Vec::new());
        let mut port = Recorder(&actions);
        let mut refresh = pin!(scan_frame(
            &mut port,
            [(Tube::N2, TubeCathode::One), (Tube::N1, TubeCathode::Two)],
            async |us| actions.borrow_mut().push(Wait(us)),
        ));
        assert_eq!(
            refresh
                .as_mut()
                .poll(&mut Context::from_waker(Waker::noop())),
            Poll::Ready(())
        );

        assert_eq!(
            *actions.borrow(),
            [
                ClearCathodes,
                Wait(50),
                SetCathode(TubeCathode::One, true),
                SetAnode(Tube::N2, true),
                Wait(3_000),
                SetAnode(Tube::N2, false),
                SetCathode(TubeCathode::One, false),
                Wait(50),
                SetCathode(TubeCathode::Two, true),
                SetAnode(Tube::N1, true),
                Wait(3_000),
                SetAnode(Tube::N1, false),
                SetCathode(TubeCathode::Two, false),
            ]
        );
    }
}
