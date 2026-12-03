use crate::{PortTrait, State};
use chrono::{NaiveDate, NaiveDateTime};
use defmt::info;
use embassy_executor::Spawner;
use embassy_time::{Instant, Timer};
use hw_nixie_fw::{
    bsp::rev2::{LedPort, RTCControl, RtcError, TubeDisplayPort, VoltageControl, init},
    led::LedEvent,
    tube::TubeCathode,
};
use panic_probe as _;

const COMPILE_DATE: (i32, u32, u32) = include!(concat!(env!("OUT_DIR"), "/compile_date.inc"));

struct Rev2Port {
    voltage_control: VoltageControl,
    rtc_control: RTCControl,
    led: LedPort,
    display: TubeDisplayPort,
}

impl PortTrait for Rev2Port {
    type RtcError = RtcError;

    async fn show_led(&mut self, event: LedEvent) {
        self.led.show(event).await;
    }

    fn show_tubes(&mut self, cathodes: [TubeCathode; 4]) {
        self.display.show(cathodes);
    }

    fn set_boost_v(&mut self, volts: Option<u16>) {
        self.voltage_control.set_boost_v(volts);
    }

    fn set_boost(&mut self, control_code: Option<u16>) {
        self.voltage_control.set_boost(control_code);
    }

    fn rtc_now(&self) -> Result<NaiveDateTime, RtcError> {
        self.rtc_control.rtc_now()
    }

    fn set_rtc(&mut self, value: NaiveDateTime) -> Result<(), RtcError> {
        self.rtc_control.set_rtc(value)
    }
}

#[embassy_executor::main]
async fn main(spawner: Spawner) {
    let (voltage, mut rtc, buttons, tube_matrix, led_pwm) = init();
    info!("Nixie Rev2 initialized!");

    let (year, month, day) = COMPILE_DATE;
    let initial = NaiveDate::from_ymd_opt(year, month, day)
        .and_then(|date| date.and_hms_opt(0, 0, 0))
        .expect("valid compile date");
    rtc.seed_rtc(initial).expect("seed RTC calendar");

    let mut port = Rev2Port {
        voltage_control: voltage,
        rtc_control: rtc,
        led: LedPort::start(spawner, led_pwm),
        display: TubeDisplayPort::start(tube_matrix),
    };
    port.set_boost_v(Some(200));

    let mut state = State::new(buttons, port);
    loop {
        state.process_inputs(Instant::now().as_micros()).await;
        Timer::after_millis(5).await;
    }
}
