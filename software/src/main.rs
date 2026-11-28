#![no_std]
#![no_main]

use core::time::Duration;
use defmt::export::usize;
use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Instant, Timer};
use hw_nixie_fw::tube::{Cathode, Tube};
use hw_nixie_fw::{bsp::nixie_rev2, indication};
use panic_probe as _;

#[embassy_executor::main]
pub async fn main(_spawner: Spawner) {
    let mut board = nixie_rev2::init();
    info!("Nixie Rev2 initialized!");

    board.set_boost_v(Some(190));

    let mut index = 0;
    let mut ts = Instant::now();

    const VARIANTS: [[Cathode; 2]; 4] = [
        [Cathode::Seven, Cathode::Seven],
        [Cathode::Seven, Cathode::Nine],
        [Cathode::Nine, Cathode::Seven],
        [Cathode::Nine, Cathode::Nine],
    ];

    loop {
        if ts.elapsed() > Duration::from_millis(1000).try_into().unwrap() {
            ts = Instant::now();
            index = (index + 1) % VARIANTS.len();
        }

        indication::refresh(
            &mut board,
            [
                Cathode::Seven,
                Cathode::Seven,
                VARIANTS[index][0],
                VARIANTS[index][1],
            ],
        ).await;
    }
}
