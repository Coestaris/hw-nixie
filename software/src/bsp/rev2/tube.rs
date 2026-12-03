//! Rev2 GPIO anodes, SPI cathodes, and multiplexed tube display.

use embassy_executor::InterruptExecutor;
use embassy_stm32::{
    Peri,
    gpio::{AnyPin, Level, Output, Speed},
    interrupt::{self, InterruptExt, Priority},
    mode::Blocking,
    peripherals::{PB12, PB13, PB15, SPI2},
    spi::{Config as SpiConfig, Spi, mode::Master},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::Timer;

use crate::tube::{Tube, TubeCathode, TubeDynamicIndication, TubeMatrixPortTrait};

static TUBE_EXECUTOR: InterruptExecutor = InterruptExecutor::new();

type DisplayFrame = Signal<CriticalSectionRawMutex, [TubeCathode; 4]>;

pub struct TubeDisplayPort {
    frame: &'static DisplayFrame,
}

/// Rev2 tube driver with GPIO anodes and SPI cathodes.
pub struct TubeMatrixPort {
    anodes: [Output<'static>; 4],
    cathode_spi: Spi<'static, Blocking, Master>,
    cathode_latch: Output<'static>,
    cathode_state: u16,
}

pub(super) fn init_anodes(pins: [Peri<'static, AnyPin>; 4]) -> [Output<'static>; 4] {
    pins.map(|pin| Output::new(pin, Level::Low, Speed::Low))
}

pub(super) fn init(
    anodes: [Output<'static>; 4],
    spi: Peri<'static, SPI2>,
    sck: Peri<'static, PB13>,
    mosi: Peri<'static, PB15>,
    latch: Peri<'static, PB12>,
) -> TubeMatrixPort {
    // SPI defaults to mode 0, MSB first, at 1 MHz. PB12 is the GPIO latch.
    let mut spi_config = SpiConfig::default();
    spi_config.gpio_speed = Speed::Low;
    let cathode_spi = Spi::new_blocking_txonly(spi, sck, mosi, spi_config);

    let mut tube_matrix = TubeMatrixPort {
        anodes,
        cathode_spi,
        cathode_latch: Output::new(latch, Level::Low, Speed::Low),
        cathode_state: 0,
    };
    tube_matrix.clear_cathodes();
    tube_matrix
}

#[cortex_m_rt::interrupt]
fn TIM3() {
    // SAFETY: TUBE_EXECUTOR.start() initializes the executor before enabling TIM3.
    unsafe { TUBE_EXECUTOR.on_interrupt() };
}

impl TubeDisplayPort {
    pub fn start(tube_matrix: TubeMatrixPort) -> Self {
        static FRAME: DisplayFrame = Signal::new();

        // TIM3's IRQ is dedicated to the display executor. The timer itself stays idle.
        interrupt::TIM3.set_priority(Priority::P0);
        let spawner = TUBE_EXECUTOR.start(interrupt::TIM3);
        spawner.spawn(run_tubes(tube_matrix, &FRAME).expect("spawn tube indication task"));
        Self { frame: &FRAME }
    }

    pub fn show(&mut self, cathodes: [TubeCathode; 4]) {
        self.frame.signal(cathodes);
    }
}

#[embassy_executor::task]
async fn run_tubes(tube_matrix: TubeMatrixPort, frame: &'static DisplayFrame) {
    let mut indication = TubeDynamicIndication::new(tube_matrix);
    let mut cathodes = frame.wait().await;
    loop {
        if let Some(next) = frame.try_take() {
            cathodes = next;
        }
        let [_, _, n3, n4] = cathodes;
        indication
            .refresh([(Tube::N3, n3), (Tube::N4, n4)], async |us| {
                Timer::after_micros(us).await
            })
            .await;
    }
}

impl TubeMatrixPortTrait for TubeMatrixPort {
    fn set_anode(&mut self, tube: Tube, enabled: bool) {
        let index = match tube {
            Tube::N1 => 0,
            Tube::N2 => 1,
            Tube::N3 => 2,
            Tube::N4 => 3,
        };
        self.anodes[index].set_level(enabled.into());
    }

    fn set_cathode(&mut self, cathode: TubeCathode, enabled: bool) {
        let mask = cathode_mask(cathode);
        if enabled {
            self.cathode_state |= mask;
        } else {
            self.cathode_state &= !mask;
        }
        self.write_cathodes();
    }

    fn clear_cathodes(&mut self) {
        self.cathode_state = 0;
        self.write_cathodes();
    }
}

impl TubeMatrixPort {
    fn write_cathodes(&mut self) {
        // Shift the high byte through U13 into U12, then latch both registers.
        self.cathode_latch.set_low();
        self.cathode_spi
            .blocking_write(&self.cathode_state.to_be_bytes())
            .expect("Rev2 cathode SPI write");
        self.cathode_latch.set_high();
        self.cathode_latch.set_low();
    }
}

fn cathode_mask(cathode: TubeCathode) -> u16 {
    // U13 receives the low byte and U12 receives the high byte.
    // In each byte, QA is bit 0 and QH is bit 7.
    let bit = match cathode {
        TubeCathode::Zero => 2,
        TubeCathode::One => 4,
        TubeCathode::Two => 5,
        TubeCathode::Three => 3,
        TubeCathode::Four => 1,
        TubeCathode::Five => 13,
        TubeCathode::Six => 11,
        TubeCathode::Seven => 9,
        TubeCathode::Eight => 10,
        TubeCathode::Nine => 12,
        TubeCathode::DecimalPoint => 14,
    };
    1 << bit
}
