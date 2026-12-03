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

/// Multiplex a tube matrix by driving one tube at a time.
pub struct TubeDynamicIndication<M> {
    port: M,
}

impl<M: TubeMatrixPortTrait> TubeDynamicIndication<M> {
    pub const fn new(port: M) -> Self {
        Self { port }
    }

    /// Light a cathode on the selected tube continuously.
    pub fn show_indicator(&mut self, tube: Tube, cathode: TubeCathode) {
        self.port.clear_cathodes();
        self.port.set_cathode(cathode, true);
        self.port.set_anode(tube, true);
    }

    /// Scan the supplied tube and cathode pairs in order using a delay in microseconds.
    pub async fn refresh(
        &mut self,
        frame: impl IntoIterator<Item = (Tube, TubeCathode)>,
        mut wait_us: impl AsyncFnMut(u64),
    ) {
        self.port.clear_cathodes();

        for (tube, cathode) in frame {
            // Give the previous tube time to extinguish before enabling the next one.
            wait_us(50).await;
            self.port.set_cathode(cathode, true);
            self.port.set_anode(tube, true);
            wait_us(3_000).await;
            self.port.set_anode(tube, false);
            self.port.set_cathode(cathode, false);
        }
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

    use super::{Tube, TubeCathode, TubeDynamicIndication, TubeMatrixPortTrait};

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
        let mut indication = TubeDynamicIndication::new(Recorder(&actions));
        let mut refresh = pin!(indication.refresh(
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
