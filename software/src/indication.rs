//! Multiplexed lamp indication for the Rev2 display.

use crate::{
    bsp::nixie_rev2::LampDrivers,
    tube::{Cathode, Tube},
};
use embassy_executor::InterruptExecutor;
use embassy_stm32::interrupt::{self, InterruptExt, Priority};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::Timer;

static EXECUTOR: InterruptExecutor = InterruptExecutor::new();
static FRAME: Signal<CriticalSectionRawMutex, [Cathode; 4]> = Signal::new();

#[cortex_m_rt::interrupt]
fn TIM3() {
    // SAFETY: EXECUTOR.start() initializes the executor before enabling TIM3.
    unsafe { EXECUTOR.on_interrupt() };
}

pub fn start(lamps: LampDrivers) {
    // TIM3's IRQ is dedicated to the display executor. The timer itself stays idle.
    interrupt::TIM3.set_priority(Priority::P0);
    let spawner = EXECUTOR.start(interrupt::TIM3);
    spawner.spawn(run(lamps).expect("spawn lamp indication task"));
}

/// Publish the latest digits for the next complete scan.
pub fn show(cathodes: [Cathode; 4]) {
    FRAME.signal(cathodes);
}

#[embassy_executor::task]
async fn run(mut lamps: LampDrivers) {
    let mut cathodes = FRAME.wait().await;
    loop {
        if let Some(frame) = FRAME.try_take() {
            cathodes = frame;
        }
        refresh(&mut lamps, cathodes).await;
    }
}

/// Light a cathode on the selected tube continuously.
pub fn show_indicator(lamps: &mut LampDrivers, tube: Tube, cathode: Cathode) {
    lamps.clear_cathodes();
    lamps.set_cathode(cathode, true);
    lamps.set_anode(tube, true);
}

async fn refresh(lamps: &mut LampDrivers, cathodes: [Cathode; 4]) {
    let [_, _, n3, n4] = cathodes;
    lamps.clear_cathodes();

    for (tube, cathode) in [(Tube::N3, n3), (Tube::N4, n4)] {
        // Give the previous tube time to extinguish before enabling the next one.
        Timer::after_micros(50).await;
        lamps.set_cathode(cathode, true);
        lamps.set_anode(tube, true);
        Timer::after_millis(3).await;
        lamps.set_anode(tube, false);
        lamps.set_cathode(cathode, false);
    }
}
