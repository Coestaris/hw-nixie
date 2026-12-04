//! Board support for the STM32U073-based Nixie Rev2 motherboard.

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use defmt::info;
use embassy_executor::Spawner;
use embassy_stm32::peripherals::RTC;
use embassy_stm32::{
    Peri,
    dac::{DacChannel, Value},
    gpio::{Input, Level, Output, Pull, Speed},
    mode::Blocking,
    pac,
    rcc::{LsConfig, MSIRange},
    rtc::{Rtc, RtcConfig, RtcError as EmbassyRtcError, RtcTimeProvider},
};
use embassy_time::{Duration, Instant, Timer};
use panic_probe as _;

use crate::{
    button::{ButtonPortTrait, Debouncer},
    state::{RTCPortTrait, VoltagePortTrait},
};

pub mod led;
mod logging;
pub mod tube;

pub(crate) use defmt;
pub use tube::TubeMatrixPort;

use crate::state::State;
pub use crate::{
    button::Button,
    tube::{Tube, TubeCathode},
};

const COMPILE_DATE: (i32, u32, u32) = include!(concat!(env!("OUT_DIR"), "/compile_date.inc"));
const BUTTON_DEBOUNCE_TICKS: u64 = Duration::from_millis(20).as_ticks();

pub struct VoltageControl {
    boost_enable: Output<'static>,
    boost_control: DacChannel<'static, Blocking>,
}

pub struct RTCControl {
    rtc: Rtc,
    rtc_time: RtcTimeProvider,
}

#[derive(Debug)]
pub enum RtcError {
    UnsupportedDateTime,
    InvalidCalendar,
    Driver(EmbassyRtcError),
}

pub struct ButtonPort {
    buttons: [Input<'static>; 3],
    button_states: [Debouncer; 3],
}

impl RTCControl {
    pub fn new(rtc: Peri<'static, RTC>, rtc_config: RtcConfig) -> Self {
        let (mut rtc, rtc_time) = Rtc::new(rtc, rtc_config);

        if !pac::RTC.icsr().read().inits() {
            let (year, month, day) = COMPILE_DATE;
            let initial = NaiveDate::from_ymd_opt(year, month, day)
                .and_then(|date| date.and_hms_opt(0, 0, 0))
                .expect("valid compile date");
            rtc.set_datetime(initial.into()).expect("datetime failed");
        }

        RTCControl { rtc, rtc_time }
    }
}

impl RTCPortTrait for RTCControl {
    type RtcError = RtcError;

    fn rtc_now(&self) -> Result<NaiveDateTime, RtcError> {
        let value = self.rtc_time.now().map_err(RtcError::Driver)?;
        NaiveDate::from_ymd_opt(
            value.year().into(),
            value.month().into(),
            value.day().into(),
        )
        .and_then(|date| {
            date.and_hms_micro_opt(
                value.hour().into(),
                value.minute().into(),
                value.second().into(),
                value.microsecond(),
            )
        })
        .ok_or(RtcError::InvalidCalendar)
    }

    /// Write the calendar at whole-second precision.
    fn set_rtc(&mut self, value: NaiveDateTime) -> Result<(), RtcError> {
        // The RTC stores a two-digit year offset from 2000 and seconds from 0 to 59.
        if !(2000..=2099).contains(&value.year()) || value.nanosecond() >= 1_000_000_000 {
            return Err(RtcError::UnsupportedDateTime);
        }
        self.rtc
            .set_datetime(value.into())
            .map_err(RtcError::Driver)
    }
}

impl VoltagePortTrait for VoltageControl {
    /// Set the nominal boost output in whole volts, clamping requests to 120–180 V.
    ///
    /// The Rev2 feedback network has a nominal floor of 128.8 V at DAC code zero.
    /// Requests below that floor use code zero. The output depends on the actual
    /// reference voltage, component tolerances, and load.
    fn set_boost_v(&mut self, volts: Option<u16>) {
        self.set_boost(volts.map(|volts| {
            const FEEDBACK_V: f32 = 1.25;
            const UPPER_FEEDBACK_OHMS: f32 = 3_000_000.0; // R10 + R11 + R12
            const LOWER_FEEDBACK_OHMS: f32 = 29_400.0; // R13
            const CONTROL_DIVIDER: f32 = 5_100.0 / (62_000.0 + 5_100.0); // R4 / (R3 + R4)
            const SENSE_OHMS: f32 = 14_700.0; // R7
            const DAC_REFERENCE_V: f32 = 3.3;
            const DAC_MAX_CODE: f32 = 4095.0;

            // Q1 sinks the current set by the divided DAC voltage and R7 from FB.
            let output_floor = FEEDBACK_V * (1.0 + UPPER_FEEDBACK_OHMS / LOWER_FEEDBACK_OHMS);
            let control_gain = UPPER_FEEDBACK_OHMS * CONTROL_DIVIDER / SENSE_OHMS;
            let control_v =
                (f32::from(volts.clamp(self.min(), self.max())) - output_floor) / control_gain;
            (control_v.clamp(0.0, DAC_REFERENCE_V) * DAC_MAX_CODE / DAC_REFERENCE_V + 0.5) as u16
        }));
    }

    /// Enable or adjust the boost converter with a raw 12-bit DAC code.
    /// The code controls the feedback circuit. Pass `None` to disable the converter.
    fn set_boost(&mut self, control_code: Option<u16>) {
        if let Some(code) = control_code {
            self.boost_control.set(Value::Bit12Right(code.min(4095)));
            self.boost_enable.set_high();
        } else {
            self.boost_enable.set_low();
        }
    }

    fn max(&self) -> u16 {
        180
    }

    fn min(&self) -> u16 {
        120
    }
}

impl ButtonPortTrait for ButtonPort {
    /// Sample and debounce the active-high inputs.
    fn read_buttons(&mut self) {
        let now = Instant::now();
        for (input, state) in self.buttons.iter().zip(&mut self.button_states) {
            state.update(input.is_high(), now.as_ticks());
        }
    }

    /// Read the debounced state from the latest call to `read_buttons`.
    fn get_button(&self, button: Button) -> bool {
        let index = match button {
            Button::Plus => 0,
            Button::Minus => 1,
            Button::Set => 2,
        };
        self.button_states[index].state()
    }
}

/// Initialize the board with the LED, tube drivers, and boost converter off.
/// Return the buttons, tube matrix, and LED PWM separately for their owners.
/// Call once at startup.
#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let mut config = embassy_stm32::Config::default();
    config.rcc.msi = Some(MSIRange::RANGE32M);
    config.rcc.ls = LsConfig::default_lse(); // Y1 is a 32.768 kHz crystal.
    let p = embassy_stm32::init(config);

    let led_pwm = led::init(p.TIM1, p.PA8);
    let boost_enable = Output::new(p.PA3, Level::Low, Speed::Low);
    let anodes = tube::init_anodes([p.PA15.into(), p.PB3.into(), p.PB4.into(), p.PB5.into()]);
    logging::init(p.USART1, p.PA9);
    let tube_matrix = tube::init(anodes, p.SPI2, p.PB13, p.PB15, p.PB12);

    let rtc = RTCControl::new(p.RTC, RtcConfig::default());

    let mut state = State::new(
        ButtonPort {
            buttons: [
                Input::new(p.PA7, Pull::None),
                Input::new(p.PA5, Pull::None),
                Input::new(p.PA6, Pull::None),
            ],
            button_states: [Debouncer::new(false, BUTTON_DEBOUNCE_TICKS); 3],
        },
        VoltageControl {
            boost_enable,
            boost_control: DacChannel::new_blocking(p.DAC1, p.PA4),
        },
        rtc,
        led::start(spawner, led_pwm),
        tube::start(tube_matrix),
    );

    info!("Nixie Rev2 initialized!");

    state.on_start().await;
    loop {
        state.process_inputs(Instant::now().as_micros()).await;
        Timer::after_millis(5).await;
    }
}
