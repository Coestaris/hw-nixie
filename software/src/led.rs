//! Status LED blinks and breathing over hardware PWM.

const BLINK_US: u64 = 25_000;
const DOUBLE_GAP_US: u64 = 100_000;
const BREATHE_RAMP_US: u64 = 1_000_000;
const BREATHE_STEP_US: u64 = 5_000;
const FULL_DUTY: u32 = 1_000;

#[derive(Clone, Copy)]
pub enum LedEvent {
    Single,
    Double,
    SetBreathe(bool),
}

#[derive(Default)]
struct LedIndication {
    breathe_since_us: Option<u64>,
    blink: Option<Blink>,
}

impl LedIndication {
    fn show(&mut self, event: LedEvent, now_us: u64) {
        match event {
            LedEvent::Single | LedEvent::Double => {
                self.blink = Some(Blink {
                    start_us: now_us,
                    double: matches!(event, LedEvent::Double),
                });
            }
            LedEvent::SetBreathe(true) => {
                self.breathe_since_us.get_or_insert(now_us);
            }
            LedEvent::SetBreathe(false) => self.breathe_since_us = None,
        }
    }

    /// Return the duty in parts per thousand and the next update time.
    fn output(&mut self, now_us: u64) -> (u32, Option<u64>) {
        let next_blink_us = match self.blink.as_ref().and_then(|blink| blink.phase(now_us)) {
            Some((true, end_us)) => {
                let duty = if self.breathe_since_us.is_some() {
                    0
                } else {
                    FULL_DUTY
                };
                return (duty, Some(end_us));
            }
            Some((false, next_us)) => Some(next_us),
            None => {
                self.blink = None;
                None
            }
        };

        let Some(start_us) = self.breathe_since_us else {
            return (0, next_blink_us);
        };
        let cycle_us = 2 * BREATHE_RAMP_US;
        let phase_us = (now_us - start_us) % cycle_us;
        let step_offset_us = phase_us % BREATHE_STEP_US;
        let step_us = phase_us - step_offset_us;
        let ramp_us = step_us.min(cycle_us - step_us);
        let duty = (u64::from(FULL_DUTY) * ramp_us / BREATHE_RAMP_US) as u32;
        let next_step_us = now_us + BREATHE_STEP_US - step_offset_us;
        let next_us = next_blink_us.map_or(next_step_us, |blink_us| blink_us.min(next_step_us));
        (duty, Some(next_us))
    }
}

struct Blink {
    start_us: u64,
    double: bool,
}

impl Blink {
    /// Return whether a pulse is active and when the current phase ends.
    fn phase(&self, now_us: u64) -> Option<(bool, u64)> {
        let first_end_us = self.start_us + BLINK_US;
        if now_us < first_end_us {
            return Some((true, first_end_us));
        }
        if !self.double {
            return None;
        }

        let second_start_us = first_end_us + DOUBLE_GAP_US;
        if now_us < second_start_us {
            return Some((false, second_start_us));
        }
        let second_end_us = second_start_us + BLINK_US;
        (now_us < second_end_us).then_some((true, second_end_us))
    }
}

#[cfg(all(target_arch = "arm", target_os = "none"))]
mod driver {
    use embassy_futures::select::{Either, select};
    use embassy_stm32::{peripherals::TIM1, timer::simple_pwm::SimplePwm};
    use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
    use embassy_time::{Duration, Instant, Timer};

    use super::{FULL_DUTY, LedEvent, LedIndication};

    static EVENTS: Channel<CriticalSectionRawMutex, LedEvent, 3> = Channel::new();

    pub async fn show(event: LedEvent) {
        EVENTS.send(event).await;
    }

    #[embassy_executor::task]
    pub async fn run(mut pwm: SimplePwm<'static, TIM1>) {
        let mut channel = pwm.ch1();
        let mut led = LedIndication::default();
        loop {
            let now = Instant::now();
            let now_us = now.as_micros();
            let (duty, next_us) = led.output(now_us);
            channel.set_duty_cycle_fraction(duty, FULL_DUTY);

            let event = match next_us {
                Some(next_us) => {
                    let deadline = now + Duration::from_micros(next_us - now_us);
                    match select(EVENTS.receive(), Timer::at(deadline)).await {
                        Either::First(event) => event,
                        Either::Second(()) => continue,
                    }
                }
                None => EVENTS.receive().await,
            };
            led.show(event, Instant::now().as_micros());
        }
    }
}

#[cfg(all(target_arch = "arm", target_os = "none"))]
pub use driver::{run, show};

#[cfg(test)]
mod tests {
    use super::{LedEvent, LedIndication};

    #[test]
    fn shows_one_or_two_timed_blinks() {
        let mut led = LedIndication::default();

        led.show(LedEvent::Single, 0);
        assert_eq!(led.output(0), (1_000, Some(25_000)));
        assert_eq!(led.output(25_000), (0, None));

        led.show(LedEvent::Double, 100_000);
        assert_eq!(led.output(100_000), (1_000, Some(125_000)));
        assert_eq!(led.output(125_000), (0, Some(225_000)));
        assert_eq!(led.output(225_000), (1_000, Some(250_000)));
        assert_eq!(led.output(250_000), (0, None));
    }

    #[test]
    fn breathes_from_zero_to_full_and_back() {
        let mut led = LedIndication::default();
        led.show(LedEvent::SetBreathe(true), 0);

        assert_eq!(led.output(0), (0, Some(5_000)));
        assert_eq!(led.output(500_000), (500, Some(505_000)));
        assert_eq!(led.output(502_500), (500, Some(505_000)));
        assert_eq!(led.output(1_004_999), (1_000, Some(1_005_000)));
        assert_eq!(led.output(1_500_000), (500, Some(1_505_000)));
        assert_eq!(led.output(2_000_000), (0, Some(2_005_000)));

        led.show(LedEvent::SetBreathe(false), 2_005_000);
        assert_eq!(led.output(2_005_000), (0, None));
    }

    #[test]
    fn single_blink_turns_the_led_off_during_breathing() {
        let mut led = LedIndication::default();
        led.show(LedEvent::SetBreathe(true), 0);
        assert_eq!(led.output(1_000_000), (1_000, Some(1_005_000)));

        led.show(LedEvent::Single, 1_000_000);
        assert_eq!(led.output(1_000_000), (0, Some(1_025_000)));
        assert_eq!(led.output(1_025_000), (975, Some(1_030_000)));
    }

    #[test]
    fn double_blink_resumes_breathing_between_dark_pulses() {
        let mut led = LedIndication::default();
        led.show(LedEvent::SetBreathe(true), 0);
        led.show(LedEvent::Double, 1_000_500);

        assert_eq!(led.output(1_000_500), (0, Some(1_025_500)));
        assert_eq!(led.output(1_025_500), (975, Some(1_030_000)));
        assert_eq!(led.output(1_030_000), (970, Some(1_035_000)));
        assert_eq!(led.output(1_125_000), (875, Some(1_125_500)));
        assert_eq!(led.output(1_125_500), (0, Some(1_150_500)));
        assert_eq!(led.output(1_150_500), (850, Some(1_155_000)));
    }
}
