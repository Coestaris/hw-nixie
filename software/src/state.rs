#[cfg(all(target_arch = "arm", target_os = "none"))]
use crate::bsp::rev2::defmt::{Debug2Format as debug_value, info, warn};
pub(crate) use crate::bsp::{RTCPortTrait, VoltagePortTrait};
use crate::button::{Button, ButtonEvent, ButtonEventsParser, ButtonPortTrait};
use crate::led::{LedEvent, LedIndication};
use crate::tube::{TubeCathode, TubeDynamicIndication};
use chrono::{Datelike, Timelike};
#[cfg(not(target_os = "none"))]
use core::convert::identity as debug_value;
#[cfg(not(target_os = "none"))]
use log::{info, warn};

const BUTTON_LONG_PRESS_US: u64 = 1_000_000;
const BUILD_INFO: &str =
    build_info::format!("{} for {} with {} at {}", $, $.target, $.compiler, $.timestamp);

const VOLTAGE_STEP: i16 = 5;
const INIT_VOLTAGE: u16 = 180;

enum Mode {
    Clock,
    Countdown,
    SetTime,
    SetVoltage,
    NixieDemo,
}

pub struct State<B: ButtonPortTrait, V: VoltagePortTrait, R: RTCPortTrait, L, T> {
    parser: ButtonEventsParser<B>,
    voltage: V,
    rtc: R,
    led: LedIndication<L>,
    display: TubeDynamicIndication<T>,
    mode: Mode,

    current_voltage: u16,

    demo_index: i32,
}

impl<B, V, R, L, T> State<B, V, R, L, T>
where
    B: ButtonPortTrait,
    V: VoltagePortTrait,
    R: RTCPortTrait,
    L: AsyncFnMut(LedEvent),
    T: FnMut([TubeCathode; 4]),
{
    pub fn new(buttons_port: B, voltage: V, rtc: R, led_port: L, tube_port: T) -> Self {
        Self {
            parser: ButtonEventsParser::new(buttons_port, BUTTON_LONG_PRESS_US)
                .without_long_press_releases(),
            voltage,
            rtc,
            led: LedIndication::new(led_port),
            display: TubeDynamicIndication::new(tube_port),
            mode: Mode::Clock,
            current_voltage: INIT_VOLTAGE,
            demo_index: 0,
        }
    }

    async fn adjust_time(&mut self, sign: bool) {
        info!("Adjusting time: {}", sign);
    }

    async fn adjust_voltage(&mut self, sign: bool) {
        self.current_voltage =
            (self.current_voltage as i16 + if sign { VOLTAGE_STEP } else { -VOLTAGE_STEP }) as u16;
        self.current_voltage = self
            .current_voltage
            .clamp(self.voltage.min(), self.voltage.max());

        info!("Adjusting voltage: {}, {}", sign, self.current_voltage);
        self.voltage.set_boost_v(Some(self.current_voltage));
    }

    async fn adjust_demo(&mut self, sign: bool) {
        info!("Adjusting demo: {}", sign);
        self.demo_index += if sign { 1 } else { -1 };
    }

    fn log_rtc_now(&self) {
        let value = self.rtc.rtc_now();
        info!("{}", BUILD_INFO);
        match value {
            Ok(now) => info!(
                "RTC {}-{:02}-{:02} {:02}:{:02}:{:02}",
                now.year(),
                now.month(),
                now.day(),
                now.hour(),
                now.minute(),
                now.second(),
            ),
            Err(err) => warn!("RTC read failed: {:?}", debug_value(&err)),
        }
    }

    pub async fn on_start(&mut self) {
        self.voltage.set_boost_v(Some(self.current_voltage));
        self.display.show([
            TubeCathode::Nine,
            TubeCathode::Nine,
            TubeCathode::Nine,
            TubeCathode::Nine,
        ]);
    }

    pub async fn process_inputs(&mut self, now_us: u64) {
        let displayed_index = self.demo_index;
        loop {
            let event = self.parser.poll(now_us);
            if event == ButtonEvent::NoEvent {
                break;
            }

            info!("{:?}", debug_value(&event));
            match self.mode {
                Mode::Clock | Mode::Countdown => match event {
                    ButtonEvent::LongPressedSingle(Button::Plus) => {
                        // Silent debug print
                        self.log_rtc_now()
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        if matches!(self.mode, Mode::Countdown) {
                            info!("Entered clock mode");
                            self.mode = Mode::Clock;
                        } else {
                            info!("Entered count down mode");
                            self.mode = Mode::Countdown;
                        }
                        self.led.show(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedDouble(Button::Plus, Button::Minus)
                    | ButtonEvent::LongPressedDouble(Button::Minus, Button::Plus) => {
                        info!("Entered time edit mode");
                        self.led.show(LedEvent::Single).await;
                        self.led.show(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::SetTime;
                    }

                    ButtonEvent::LongPressedDouble(Button::Minus, Button::Set)
                    | ButtonEvent::LongPressedDouble(Button::Set, Button::Minus) => {
                        info!("Entered voltage edit mode");
                        self.led.show(LedEvent::Single).await;
                        self.led.show(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::SetVoltage;
                    }

                    ButtonEvent::LongPressedDouble(Button::Plus, Button::Set)
                    | ButtonEvent::LongPressedDouble(Button::Set, Button::Plus) => {
                        info!("Entered demo mode");
                        self.led.show(LedEvent::Single).await;
                        self.led.show(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::NixieDemo;
                    }
                    _ => {}
                },

                Mode::SetTime => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_time(true).await;
                        self.led.show(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_time(false).await;
                        self.led.show(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        self.led.show(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },

                Mode::SetVoltage => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_voltage(true).await;
                        self.led.show(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_voltage(false).await;
                        self.led.show(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        self.led.show(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },

                Mode::NixieDemo => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_demo(true).await;
                        self.led.show(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_demo(false).await;
                        self.led.show(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        self.led.show(LedEvent::SetBreathe(false)).await;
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
            self.display.show([
                TubeCathode::Seven,
                TubeCathode::Seven,
                VARIANTS[index][0],
                VARIANTS[index][1],
            ]);
        }
    }
}
