#![no_std]
#![no_main]

use defmt::{Debug2Format, debug, info, warn};
use embassy_executor::Spawner;
use embassy_stm32::rtc::{DateTime, DayOfWeek};
use embassy_time::{Duration, Instant};
use hw_nixie_fw::bsp::nixie_rev2::Board;
use hw_nixie_fw::{
    bsp::nixie_rev2,
    button::{Button, ButtonEvent, ButtonEventsParser},
    indication,
    tube::Cathode,
};
use panic_probe as _;

const COMPILE_DATE: (u16, u8, u8, DayOfWeek) =
    include!(concat!(env!("OUT_DIR"), "/compile_date.inc"));
const BUILD_INFO: &str =
    build_info::format!("{} for {} with {} at {}", $, $.target, $.compiler, $.timestamp);

struct LEDIndication {
    led_on: Instant,
}

impl LEDIndication {
    fn new() -> Self {
        LEDIndication {
            led_on: Instant::now(),
        }
    }

    fn show_event(&mut self, board: &mut Board) {
        self.led_on = Instant::now();
        board.set_led(true);
    }

    fn tick(&mut self, board: &mut Board) {
        if self.led_on.elapsed() > Duration::from_millis(25) {
            board.set_led(false);
        }
    }
}

struct State {
    board: Board,
    parser: ButtonEventsParser,
    led: LEDIndication,

    index: i32, // TODO: Remove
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

    fn board_init() -> Board {
        let mut board = nixie_rev2::init();
        info!("Nixie Rev2 initialized!");

        let (year, month, day, weekday) = COMPILE_DATE;
        let initial =
            DateTime::from(year, month, day, weekday, 0, 0, 0, 0).expect("valid compile date");
        board.seed_rtc(initial).expect("seed RTC calendar");

        board.set_boost_v(Some(200));

        board
    }

    fn new() -> State {
        State {
            board: Self::board_init(),
            parser: ButtonEventsParser::new(Duration::from_millis(1000).as_ticks()),
            led: LEDIndication::new(),
            index: 0,
        }
    }

    fn process_inputs(&mut self) {
        // Input
        self.board.poll_buttons();
        let events = self.parser.poll(Instant::now().as_ticks(), |button| {
            self.board.read_button(button)
        });

        // Handling
        for (button, event) in [
            (Button::Plus, events.plus),
            (Button::Minus, events.minus),
            (Button::Set, events.set),
        ] {
            if event != ButtonEvent::NoEvent {
                debug!("{:?}: {:?}", Debug2Format(&button), Debug2Format(&event));
            }
        }

        match events.plus {
            ButtonEvent::NoEvent => {}
            ButtonEvent::Pressed => {
                self.index += 1;
                self.led.show_event(&mut self.board);
            }
            ButtonEvent::Released => {}
            ButtonEvent::LongPressed => {
                self.print_rtc_now();
            }
        }
        match events.minus {
            ButtonEvent::NoEvent => {}
            ButtonEvent::Pressed => {
                self.index -= 1;
                self.led.show_event(&mut self.board);
            }
            ButtonEvent::Released => {}
            ButtonEvent::LongPressed => {}
        }
        match events.set {
            ButtonEvent::NoEvent => {}
            ButtonEvent::Pressed => {}
            ButtonEvent::Released => {}
            ButtonEvent::LongPressed => {
                self.led.show_event(&mut self.board);
            }
        }
    }

    fn process_led(&mut self) {
        self.led.tick(&mut self.board);
    }

    async fn dynamic_indication(&mut self) {
        const VARIANTS: [[Cathode; 2]; 4] = [
            [Cathode::Seven, Cathode::Seven],
            [Cathode::Seven, Cathode::Nine],
            [Cathode::Nine, Cathode::Seven],
            [Cathode::Nine, Cathode::Nine],
        ];

        let index = self.index as usize % VARIANTS.len();
        indication::refresh(
            &mut self.board,
            [
                Cathode::Seven,
                Cathode::Seven,
                VARIANTS[index][0],
                VARIANTS[index][1],
            ],
        )
        .await;
    }
}

#[embassy_executor::main]
pub async fn main(_spawner: Spawner) {
    let mut state = State::new();

    loop {
        state.process_inputs();
        state.process_led();
        state.dynamic_indication().await;
    }
}
