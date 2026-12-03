#![no_std]
#![no_main]

use defmt::{Debug2Format, info};
use hw_nixie_fw::{
    bsp::nixie_rev2::{Board, show_led, show_tubes},
    button::{Button, ButtonEvent, ButtonEventsParser},
    led::LedEvent,
    tube::TubeCathode,
};

#[path = "bsp/firmware.rs"]
mod firmware;

const BUTTON_LONG_PRESS_US: u64 = 1_000_000;

enum Mode {
    Clock,
    Countdown,
    SetTime,
    SetVoltage,
    NixieDemo,
}

struct State {
    board: Board,
    parser: ButtonEventsParser,
    mode: Mode,

    demo_index: i32,
}

impl State {
    fn new(board: Board) -> State {
        State {
            board,
            parser: ButtonEventsParser::new(BUTTON_LONG_PRESS_US).without_long_press_releases(),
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

    async fn process_inputs(&mut self) {
        let displayed_index = self.demo_index;
        let now_us = self.board.poll_buttons();
        loop {
            let event = self
                .parser
                .poll(now_us, |button| self.board.read_button(button));
            if event == ButtonEvent::NoEvent {
                break;
            }

            info!("{:?}", Debug2Format(&event));
            match self.mode {
                Mode::Clock | Mode::Countdown => match event {
                    ButtonEvent::LongPressedSingle(Button::Plus) => {
                        // Silent debug print
                        self.board.log_rtc_now()
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        if matches!(self.mode, Mode::SetTime) {
                            info!("Entered clock mode");
                            self.mode = Mode::Clock;
                        } else {
                            info!("Entered count down mode");
                            self.mode = Mode::Countdown;
                        }
                        show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedDouble(Button::Plus, Button::Minus)
                    | ButtonEvent::LongPressedDouble(Button::Minus, Button::Plus) => {
                        info!("Entered time edit mode");
                        show_led(LedEvent::Single).await;
                        show_led(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::SetTime;
                    }

                    ButtonEvent::LongPressedDouble(Button::Minus, Button::Set)
                    | ButtonEvent::LongPressedDouble(Button::Set, Button::Minus) => {
                        info!("Entered voltage edit mode");
                        show_led(LedEvent::Single).await;
                        show_led(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::SetVoltage;
                    }

                    ButtonEvent::LongPressedDouble(Button::Plus, Button::Set)
                    | ButtonEvent::LongPressedDouble(Button::Set, Button::Plus) => {
                        info!("Entered demo mode");
                        show_led(LedEvent::Single).await;
                        show_led(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::NixieDemo;
                    }
                    _ => {}
                },

                Mode::SetTime => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_time(true).await;
                        show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_time(false).await;
                        show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        show_led(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },

                Mode::SetVoltage => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_voltage(true).await;
                        show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_voltage(false).await;
                        show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        show_led(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },

                Mode::NixieDemo => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_demo(true).await;
                        show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_demo(false).await;
                        show_led(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        show_led(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },
            }
        }
        if self.demo_index != displayed_index {
            self.publish_indication();
        }
    }

    fn publish_indication(&self) {
        const VARIANTS: [[TubeCathode; 2]; 4] = [
            [TubeCathode::Seven, TubeCathode::Seven],
            [TubeCathode::Seven, TubeCathode::Nine],
            [TubeCathode::Nine, TubeCathode::Seven],
            [TubeCathode::Nine, TubeCathode::Nine],
        ];

        let index = self.demo_index as usize % VARIANTS.len();
        show_tubes([
            TubeCathode::Seven,
            TubeCathode::Seven,
            VARIANTS[index][0],
            VARIANTS[index][1],
        ]);
    }
}
