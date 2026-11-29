#![no_std]
#![no_main]

use defmt::{Debug2Format, info};
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant};
use hw_nixie_fw::{
    bsp::nixie_rev2,
    button::{Button, ButtonEvent, ButtonEventsParser},
    indication,
    tube::Cathode,
};
use panic_probe as _;

#[embassy_executor::main]
pub async fn main(_spawner: Spawner) {
    let mut board = nixie_rev2::init();
    info!("Nixie Rev2 initialized!");

    board.set_boost_v(Some(190));

    const LONG_PRESS: Duration = Duration::from_millis(500);
    let mut parser = ButtonEventsParser::new(LONG_PRESS.as_ticks());
    let index = 0;

    const VARIANTS: [[Cathode; 2]; 4] = [
        [Cathode::Seven, Cathode::Seven],
        [Cathode::Seven, Cathode::Nine],
        [Cathode::Nine, Cathode::Seven],
        [Cathode::Nine, Cathode::Nine],
    ];

    loop {
        board.poll_buttons();
        let events = parser.poll(Instant::now().as_ticks(), |button| {
            board.read_button(button)
        });
        for (button, event) in [
            (Button::Plus, events.plus),
            (Button::Minus, events.minus),
            (Button::Set, events.set),
        ] {
            if event != ButtonEvent::NoEvent {
                info!("{:?}: {:?}", Debug2Format(&button), Debug2Format(&event));
            }
        }

        indication::refresh(
            &mut board,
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
