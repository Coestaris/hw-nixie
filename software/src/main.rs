#![no_std]
#![no_main]

use core::{fmt::Debug, future::Future};

use chrono::{Datelike, NaiveDateTime, Timelike};
use defmt::{Debug2Format, info, warn};
use hw_nixie_fw::{
    button::{Button, ButtonEvent, ButtonEventsParser, ButtonPortTrait},
    led::LedEvent,
    tube::TubeCathode,
};

#[path = "bsp/rev2/startup.rs"]
mod startup;

const BUTTON_LONG_PRESS_US: u64 = 1_000_000;
const BUILD_INFO: &str =
    build_info::format!("{} for {} with {} at {}", $, $.target, $.compiler, $.timestamp);

pub trait PortTrait {
    type RtcError: Debug;

    fn show_led(&mut self, event: LedEvent) -> impl Future<Output = ()>;
    fn show_tubes(&mut self, cathodes: [TubeCathode; 4]);

    /// Set the nominal boost output in whole volts. Pass `None` to disable it.
    fn set_boost_v(&mut self, volts: Option<u16>);

    /// Set the boost output using a raw 12-bit DAC code. Pass `None` to disable it.
    fn set_boost(&mut self, control_code: Option<u16>);

    fn rtc_now(&self) -> Result<NaiveDateTime, Self::RtcError>;
    fn set_rtc(&mut self, value: NaiveDateTime) -> Result<(), Self::RtcError>;
}

enum Mode {
    Clock,
    Countdown,
    SetTime,
    SetVoltage,
    NixieDemo,
}

pub struct State<B: ButtonPortTrait, P: PortTrait> {
    parser: ButtonEventsParser<B>,
    port: P,
    mode: Mode,

    demo_index: i32,
}

impl<B: ButtonPortTrait, P: PortTrait> State<B, P> {
    fn new(buttons_port: B, port: P) -> Self {
        Self {
            parser: ButtonEventsParser::new(buttons_port, BUTTON_LONG_PRESS_US)
                .without_long_press_releases(),
            port,
            mode: Mode::Clock,
            demo_index: 0,
        }
    }

    async fn adjust_time(&mut self, sign: bool) {
        info!("Adjusting time: {}", sign);
    }

    async fn adjust_voltage(&mut self, sign: bool) {
        info!("Adjusting voltage: {}", sign);
    }

    async fn adjust_demo(&mut self, sign: bool) {
        info!("Adjusting demo: {}", sign);
        self.demo_index += if sign { 1 } else { -1 };
    }

    fn log_rtc_now(&self) {
        let value = self.port.rtc_now();
        info!("{=str}", BUILD_INFO);
        match value {
            Ok(now) => info!(
                "RTC {=i32}-{=u32:02}-{=u32:02} {=u32:02}:{=u32:02}:{=u32:02}",
                now.year(),
                now.month(),
                now.day(),
                now.hour(),
                now.minute(),
                now.second(),
            ),
            Err(err) => warn!("RTC read failed: {:?}", Debug2Format(&err)),
        }
    }

    async fn process_inputs(&mut self, now_us: u64) {
        let displayed_index = self.demo_index;
        loop {
            let event = self.parser.poll(now_us);
            if event == ButtonEvent::NoEvent {
                break;
            }

            info!("{:?}", Debug2Format(&event));
            match self.mode {
                Mode::Clock | Mode::Countdown => match event {
                    ButtonEvent::LongPressedSingle(Button::Plus) => {
                        // Silent debug print
                        self.log_rtc_now()
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        if matches!(self.mode, Mode::SetTime) {
                            info!("Entered clock mode");
                            self.mode = Mode::Clock;
                        } else {
                            info!("Entered count down mode");
                            self.mode = Mode::Countdown;
                        }
                        self.port.show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedDouble(Button::Plus, Button::Minus)
                    | ButtonEvent::LongPressedDouble(Button::Minus, Button::Plus) => {
                        info!("Entered time edit mode");
                        self.port.show_led(LedEvent::Single).await;
                        self.port.show_led(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::SetTime;
                    }

                    ButtonEvent::LongPressedDouble(Button::Minus, Button::Set)
                    | ButtonEvent::LongPressedDouble(Button::Set, Button::Minus) => {
                        info!("Entered voltage edit mode");
                        self.port.show_led(LedEvent::Single).await;
                        self.port.show_led(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::SetVoltage;
                    }

                    ButtonEvent::LongPressedDouble(Button::Plus, Button::Set)
                    | ButtonEvent::LongPressedDouble(Button::Set, Button::Plus) => {
                        info!("Entered demo mode");
                        self.port.show_led(LedEvent::Single).await;
                        self.port.show_led(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::NixieDemo;
                    }
                    _ => {}
                },

                Mode::SetTime => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_time(true).await;
                        self.port.show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_time(false).await;
                        self.port.show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        self.port.show_led(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },

                Mode::SetVoltage => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_voltage(true).await;
                        self.port.show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_voltage(false).await;
                        self.port.show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        self.port.show_led(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },

                Mode::NixieDemo => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_demo(true).await;
                        self.port.show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_demo(false).await;
                        self.port.show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        self.port.show_led(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },
            }
        }
        if self.demo_index != displayed_index {
            const VARIANTS: [[TubeCathode; 2]; 4] = [
                [TubeCathode::Seven, TubeCathode::Seven],
                [TubeCathode::Seven, TubeCathode::Nine],
                [TubeCathode::Nine, TubeCathode::Seven],
                [TubeCathode::Nine, TubeCathode::Nine],
            ];

            let index = self.demo_index as usize % VARIANTS.len();
            self.port.show_tubes([
                TubeCathode::Seven,
                TubeCathode::Seven,
                VARIANTS[index][0],
                VARIANTS[index][1],
            ]);
        }
    }
}
