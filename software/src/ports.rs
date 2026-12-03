use core::fmt::Debug;

use chrono::NaiveDateTime;

pub trait VoltagePortTrait {
    /// Set the nominal boost output in whole volts. Pass `None` to disable it.
    fn set_boost_v(&mut self, volts: Option<u16>);

    /// Set the boost output using a raw 12-bit DAC code. Pass `None` to disable it.
    fn set_boost(&mut self, control_code: Option<u16>);
}

pub trait RTCPortTrait {
    type RtcError: Debug;

    fn rtc_now(&self) -> Result<NaiveDateTime, Self::RtcError>;
    fn set_rtc(&mut self, value: NaiveDateTime) -> Result<(), Self::RtcError>;
}
