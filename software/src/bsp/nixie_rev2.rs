//! Board support for the STM32U073-based Nixie Rev2 motherboard.

use core::cell::RefCell;

use cortex_m::peripheral::{SCB, scb::VectActive};
use critical_section::Mutex;
use defmt::{Debug2Format, info, warn};
use embassy_executor::Spawner;
use embassy_stm32::{
    dac::{DacChannel, Value},
    gpio::{Input, Level, Output, Pull, Speed},
    mode::Blocking,
    pac,
    peripherals::TIM1,
    rcc::{LsConfig, MSIRange},
    rtc::{DateTime, Rtc, RtcConfig, RtcError, RtcTimeProvider},
    timer::simple_pwm::SimplePwm,
    usart::{Config as UartConfig, UartTx},
};
use embassy_time::{Duration, Instant};

use crate::button::Debouncer;

pub mod led;
pub mod tube;

pub use led::show_led;
pub use tube::{TubePort, show_tubes};

pub use crate::{
    button::Button,
    tube::{Tube, TubeCathode},
};

const BUTTON_DEBOUNCE_TICKS: u64 = Duration::from_millis(20).as_ticks();
const BUILD_INFO: &str =
    build_info::format!("{} for {} with {} at {}", $, $.target, $.compiler, $.timestamp);

#[defmt::global_logger]
struct UartLogger;

struct LoggerState {
    transport: Option<LogTransport>,
    owner: Option<VectActive>,
}

struct LogTransport {
    uart: UartTx<'static, Blocking>,
    encoder: defmt::Encoder,
}

static LOGGER: Mutex<RefCell<LoggerState>> = Mutex::new(RefCell::new(LoggerState {
    transport: None,
    owner: None,
}));

pub struct Board {
    buttons: [Input<'static>; 3],
    button_states: [Debouncer; 3],
    boost_enable: Output<'static>,
    boost_control: DacChannel<'static, Blocking>,
    rtc: Rtc,
    rtc_time: RtcTimeProvider,
}

/// Initialize the board with the LED, tube drivers, and boost converter off.
/// Return the tube matrix and LED PWM separately for their respective tasks.
/// Call once at startup.
pub fn init() -> (Board, TubePort, SimplePwm<'static, TIM1>) {
    let mut config = embassy_stm32::Config::default();
    config.rcc.msi = Some(MSIRange::RANGE32M);
    config.rcc.ls = LsConfig::default_lse(); // Y1 is a 32.768 kHz crystal.
    let p = embassy_stm32::init(config);

    let led_pwm = led::init(p.TIM1, p.PA8);
    let boost_enable = Output::new(p.PA3, Level::Low, Speed::Low);
    let anodes = tube::init_anodes([p.PA15.into(), p.PB3.into(), p.PB4.into(), p.PB5.into()]);
    let mut uart_config = UartConfig::default();
    uart_config.baudrate = 115_200;
    // USART1_TX on PA9 reaches pin 1 of J2 through R61.
    let log_uart =
        UartTx::new_blocking(p.USART1, p.PA9, uart_config).expect("Rev2 log UART configuration");

    critical_section::with(|cs| {
        LOGGER.borrow_ref_mut(cs).transport = Some(LogTransport {
            uart: log_uart,
            encoder: defmt::Encoder::new(),
        });
    });

    let tube_matrix = tube::init(anodes, p.SPI2, p.PB13, p.PB15, p.PB12);

    let (rtc, rtc_time) = Rtc::new(p.RTC, RtcConfig::default());
    let board = Board {
        buttons: [
            Input::new(p.PA7, Pull::None),
            Input::new(p.PA5, Pull::None),
            Input::new(p.PA6, Pull::None),
        ],
        button_states: [Debouncer::new(false, BUTTON_DEBOUNCE_TICKS); 3],
        boost_enable,
        boost_control: DacChannel::new_blocking(p.DAC1, p.PA4),
        rtc,
        rtc_time,
    };
    (board, tube_matrix, led_pwm)
}

pub fn start_indicators(
    spawner: Spawner,
    tube_matrix: TubePort,
    led_pwm: SimplePwm<'static, TIM1>,
) {
    led::start(spawner, led_pwm);
    tube::start(tube_matrix);
}

impl Board {
    /// Seed the calendar when the RTC backup domain has no initialized date.
    pub fn seed_rtc(&mut self, initial: DateTime) -> Result<(), RtcError> {
        if !pac::RTC.icsr().read().inits() {
            self.rtc.set_datetime(initial)?;
        }
        Ok(())
    }

    pub fn rtc_now(&self) -> Result<DateTime, RtcError> {
        self.rtc_time.now()
    }

    pub fn log_rtc_now(&self) {
        info!("{=str}", BUILD_INFO);
        match self.rtc_now() {
            Ok(now) => info!(
                "RTC {=u16}-{=u8:02}-{=u8:02} {=u8:02}:{=u8:02}:{=u8:02}",
                now.year(),
                now.month(),
                now.day(),
                now.hour(),
                now.minute(),
                now.second(),
            ),
            Err(err) => warn!("RTC startup read failed: {:?}", Debug2Format(&err)),
        }
    }

    /// Sample the active-high inputs and return the sample timestamp in microseconds.
    pub fn poll_buttons(&mut self) -> u64 {
        let now = Instant::now();
        for (input, state) in self.buttons.iter().zip(&mut self.button_states) {
            state.update(input.is_high(), now.as_ticks());
        }
        now.as_micros()
    }

    /// Read the debounced state from the latest calls to `poll_buttons`.
    pub fn read_button(&self, button: Button) -> bool {
        let index = match button {
            Button::Plus => 0,
            Button::Minus => 1,
            Button::Set => 2,
        };
        self.button_states[index].state()
    }

    /// Set the nominal boost output in whole volts, clamping requests to 120–180 V.
    ///
    /// The Rev2 feedback network has a nominal floor of 128.8 V at DAC code zero.
    /// Requests below that floor use code zero. The output depends on the actual
    /// reference voltage, component tolerances, and load.
    pub fn set_boost_v(&mut self, volts: Option<u16>) {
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
            let control_v = (f32::from(volts.clamp(120, 180)) - output_floor) / control_gain;
            (control_v.clamp(0.0, DAC_REFERENCE_V) * DAC_MAX_CODE / DAC_REFERENCE_V + 0.5) as u16
        }));
    }

    /// Enable or adjust the boost converter with a raw 12-bit DAC code.
    /// The code controls the feedback circuit. Pass `None` to disable the converter.
    pub fn set_boost(&mut self, control_code: Option<u16>) {
        if let Some(code) = control_code {
            self.boost_control.set(Value::Bit12Right(code.min(4095)));
            self.boost_enable.set_high();
        } else {
            self.boost_enable.set_low();
        }
    }
}

impl LogTransport {
    fn encode(&mut self, encode: impl FnOnce(&mut defmt::Encoder, &mut dyn FnMut(&[u8]))) {
        encode(&mut self.encoder, &mut |bytes| {
            let _ = self.uart.blocking_write(bytes);
        });
    }
}

impl UartLogger {
    fn with_transport(use_transport: impl FnOnce(&mut LogTransport)) {
        let context = SCB::vect_active();
        let transport = critical_section::with(|cs| {
            let mut state = LOGGER.borrow_ref_mut(cs);
            if state.owner == Some(context) {
                state.transport.take()
            } else {
                None
            }
        });
        if let Some(mut transport) = transport {
            use_transport(&mut transport);
            critical_section::with(|cs| LOGGER.borrow_ref_mut(cs).transport = Some(transport));
        }
    }
}

// A frame owns the UART across defmt callbacks, while transmission can be preempted.
// An interrupt that logs during another context's frame skips its own frame.
unsafe impl defmt::Logger for UartLogger {
    fn acquire() {
        let context = SCB::vect_active();
        critical_section::with(|cs| {
            let mut state = LOGGER.borrow_ref_mut(cs);
            assert_ne!(state.owner, Some(context), "reentrant defmt logging");
            state.owner.get_or_insert(context);
        });
        Self::with_transport(|transport| {
            transport.encode(|encoder, emit| encoder.start_frame(emit))
        });
    }

    unsafe fn flush() {
        Self::with_transport(|transport| {
            let _ = transport.uart.blocking_flush();
        });
    }

    unsafe fn release() {
        Self::with_transport(|transport| transport.encode(|encoder, emit| encoder.end_frame(emit)));
        let context = SCB::vect_active();
        critical_section::with(|cs| {
            let mut state = LOGGER.borrow_ref_mut(cs);
            if state.owner == Some(context) {
                state.owner = None;
            }
        });
    }

    unsafe fn write(bytes: &[u8]) {
        Self::with_transport(|transport| {
            transport.encode(|encoder, emit| encoder.write(bytes, emit));
        });
    }
}
