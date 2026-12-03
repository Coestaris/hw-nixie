//! Rev2 status LED on TIM1 channel 1.

use embassy_executor::Spawner;
use embassy_futures::select::{Either, select};
use embassy_stm32::{
    Peri,
    gpio::{OutputType, Pull, Speed},
    peripherals::{PA8, TIM1},
    time::Hertz,
    timer::{
        low_level::CountingMode,
        simple_pwm::{PwmPin, PwmPinConfig, SimplePwm},
    },
};
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    channel::{Channel, Receiver},
};
use embassy_time::{Duration, Instant, Timer};

use crate::led::{LedEvent, LedPattern};

const QUEUE_CAPACITY: usize = 3;

pub(super) fn init(
    timer: Peri<'static, TIM1>,
    pin: Peri<'static, PA8>,
) -> SimplePwm<'static, TIM1> {
    // PA8 uses AF1 for TIM1_CH1.
    let pin = PwmPin::new_with_config(
        pin,
        PwmPinConfig {
            output_type: OutputType::PushPull,
            speed: Speed::Low,
            pull: Pull::None,
        },
    );
    let mut pwm = SimplePwm::new(
        timer,
        Some(pin),
        None,
        None,
        None,
        Hertz(1_000),
        CountingMode::EdgeAlignedUp,
    );
    {
        let mut channel = pwm.ch1();
        channel.set_duty_cycle_fully_off();
        channel.enable();
    }
    pwm
}

/// Start the PWM task and return a closure that sends LED commands to it.
pub fn start(spawner: Spawner, pwm: SimplePwm<'static, TIM1>) -> impl AsyncFnMut(LedEvent) {
    static EVENTS: Channel<CriticalSectionRawMutex, LedEvent, QUEUE_CAPACITY> = Channel::new();

    spawner.spawn(run_led(pwm, EVENTS.receiver()).expect("spawn status LED task"));
    let events = EVENTS.sender();
    async move |event| events.send(event).await
}

#[embassy_executor::task]
async fn run_led(
    mut pwm: SimplePwm<'static, TIM1>,
    events: Receiver<'static, CriticalSectionRawMutex, LedEvent, QUEUE_CAPACITY>,
) {
    let mut channel = pwm.ch1();
    let mut pattern = LedPattern::new(move |duty, max| channel.set_duty_cycle_fraction(duty, max));
    loop {
        let now = Instant::now();
        let now_us = now.as_micros();
        let event = match pattern.update(now_us) {
            Some(next_us) => {
                let deadline = now + Duration::from_micros(next_us - now_us);
                match select(events.receive(), Timer::at(deadline)).await {
                    Either::First(event) => event,
                    Either::Second(()) => continue,
                }
            }
            None => events.receive().await,
        };
        pattern.show(event, Instant::now().as_micros());
    }
}
