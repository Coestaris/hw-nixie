use defmt::info;
use embassy_executor::Spawner;
use embassy_stm32::rtc::{DateTime, DayOfWeek};
use embassy_time::Timer;
use hw_nixie_fw::bsp::nixie_rev2;
use panic_probe as _;

const COMPILE_DATE: (u16, u8, u8, DayOfWeek) =
    include!(concat!(env!("OUT_DIR"), "/compile_date.inc"));

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let (mut board, tube_matrix, led_pwm) = nixie_rev2::init();
    info!("Nixie Rev2 initialized!");

    let (year, month, day, weekday) = COMPILE_DATE;
    let initial =
        DateTime::from(year, month, day, weekday, 0, 0, 0, 0).expect("valid compile date");
    board.seed_rtc(initial).expect("seed RTC calendar");

    board.set_boost_v(Some(200));
    nixie_rev2::start_indicators(spawner, tube_matrix, led_pwm);

    let mut state = crate::State::new(board);
    state.publish_indication();

    loop {
        state.process_inputs().await;
        Timer::after_millis(5).await;
    }
}
