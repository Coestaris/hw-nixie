#![no_std]
#![no_main]

use defmt::{Debug2Format, info, warn};
use embassy_executor::Spawner;
use embassy_stm32::rtc::{DateTime, DayOfWeek};
use embassy_time::{Duration, Instant, Timer};
use hw_nixie_fw::bsp::nixie_rev2::Board;
use hw_nixie_fw::{
    bsp::nixie_rev2,
    button::{Button, ButtonEvent, ButtonEventsParser},
    indication,
    led::{self, LedEvent},
    tube::Cathode,
};
use panic_probe as _;

const COMPILE_DATE: (u16, u8, u8, DayOfWeek) =
    include!(concat!(env!("OUT_DIR"), "/compile_date.inc"));
const BUILD_INFO: &str =
    build_info::format!("{} for {} with {} at {}", $, $.target, $.compiler, $.timestamp);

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
    fn print_rtc_now(&self) {
        info!("{=str}", BUILD_INFO);
        match self.board.rtc_now() {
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

    fn board_init(spawner: Spawner) -> Board {
        let (mut board, lamps, led_pwm) = nixie_rev2::init();
        info!("Nixie Rev2 initialized!");

        let (year, month, day, weekday) = COMPILE_DATE;
        let initial =
            DateTime::from(year, month, day, weekday, 0, 0, 0, 0).expect("valid compile date");
        board.seed_rtc(initial).expect("seed RTC calendar");

        board.set_boost_v(Some(200));
        spawner.spawn(led::run(led_pwm).expect("spawn status LED task"));
        indication::start(lamps);

        board
    }

    fn new(spawner: Spawner) -> State {
        State {
            board: Self::board_init(spawner),
            parser: ButtonEventsParser::new(Duration::from_millis(1000).as_ticks())
                .without_long_press_releases(),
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
        self.board.poll_buttons();
        let now_ticks = Instant::now().as_ticks();
        loop {
            let event = self
                .parser
                .poll(now_ticks, |button| self.board.read_button(button));
            if event == ButtonEvent::NoEvent {
                break;
            }

            info!("{:?}", Debug2Format(&event));
            match self.mode {
                Mode::Clock | Mode::Countdown => match event {
                    ButtonEvent::LongPressedSingle(Button::Plus) => {
                        // Silent debug print
                        self.print_rtc_now()
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        if matches!(self.mode, Mode::SetTime) {
                            info!("Entered clock mode");
                            self.mode = Mode::Clock;
                        } else {
                            info!("Entered count down mode");
                            self.mode = Mode::Countdown;
                        }
                        led::show(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedDouble(Button::Plus, Button::Minus)
                    | ButtonEvent::LongPressedDouble(Button::Minus, Button::Plus) => {
                        info!("Entered time edit mode");
                        led::show(LedEvent::Single).await;
                        led::show(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::SetTime;
                    }

                    ButtonEvent::LongPressedDouble(Button::Minus, Button::Set)
                    | ButtonEvent::LongPressedDouble(Button::Set, Button::Minus) => {
                        info!("Entered voltage edit mode");
                        led::show(LedEvent::Single).await;
                        led::show(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::SetVoltage;
                    }

                    ButtonEvent::LongPressedDouble(Button::Plus, Button::Set)
                    | ButtonEvent::LongPressedDouble(Button::Set, Button::Plus) => {
                        info!("Entered demo mode");
                        led::show(LedEvent::Single).await;
                        led::show(LedEvent::SetBreathe(true)).await;
                        self.mode = Mode::NixieDemo;
                    }
                    _ => {}
                },

                Mode::SetTime => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_time(true).await;
                        led::show(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_time(false).await;
                        led::show(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        led::show(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },

                Mode::SetVoltage => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_voltage(true).await;
                        led::show(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_voltage(false).await;
                        led::show(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        led::show(LedEvent::SetBreathe(false)).await;
                        self.mode = Mode::Clock;
                    }
                    _ => {}
                },

                Mode::NixieDemo => match event {
                    ButtonEvent::Released(Button::Plus) => {
                        self.adjust_demo(true).await;
                        led::show(LedEvent::Single).await;
                    }
                    ButtonEvent::Released(Button::Minus) => {
                        self.adjust_demo(false).await;
                        led::show(LedEvent::Single).await;
                    }
                    ButtonEvent::LongPressedSingle(Button::Set) => {
                        info!("Entered clock mode");
                        led::show(LedEvent::SetBreathe(false)).await;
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
        const VARIANTS: [[Cathode; 2]; 4] = [
            [Cathode::Seven, Cathode::Seven],
            [Cathode::Seven, Cathode::Nine],
            [Cathode::Nine, Cathode::Seven],
            [Cathode::Nine, Cathode::Nine],
        ];

        let index = self.demo_index as usize % VARIANTS.len();
        indication::show([
            Cathode::Seven,
            Cathode::Seven,
            VARIANTS[index][0],
            VARIANTS[index][1],
        ]);
    }
}

#[embassy_executor::main]
pub async fn main(spawner: Spawner) {
    let mut state = State::new(spawner);
    state.publish_indication();

    loop {
        state.process_inputs().await;
        Timer::after_millis(5).await;
    }
}
