use crate::tube::{Tube, TubeCathode};
use chrono::NaiveDateTime;
use core::fmt::Debug;

#[cfg(all(target_arch = "arm", target_os = "none"))]
pub mod rev2;

pub trait RTCPortTrait {
    type RtcError: Debug;

    fn rtc_now(&self) -> Result<NaiveDateTime, Self::RtcError>;
    fn set_rtc(&mut self, value: NaiveDateTime) -> Result<(), Self::RtcError>;
}

pub trait VoltagePortTrait {
    /// Set the nominal boost output in whole volts. Pass `None` to disable it.
    fn set_boost_v(&mut self, volts: Option<u16>);

    /// Set the boost output using a raw 12-bit DAC code. Pass `None` to disable it.
    fn set_boost(&mut self, control_code: Option<u16>);
    
    fn max(&self) -> u16;
    fn min(&self) -> u16;
}

/// Hardware control for tube anodes and the shared cathode bus.
pub trait TubeMatrixPortTrait {
    fn set_anode(&mut self, tube: Tube, enabled: bool);

    /// Update one cathode while preserving the other cathode states.
    fn set_cathode(&mut self, cathode: TubeCathode, enabled: bool);

    fn clear_cathodes(&mut self);
}
