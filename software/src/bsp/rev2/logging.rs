//! Rev2 defmt logging over USART1.

use core::cell::RefCell;

use cortex_m::peripheral::{SCB, scb::VectActive};
use critical_section::Mutex;
use embassy_stm32::{
    Peri,
    mode::Blocking,
    peripherals::{PA9, USART1},
    usart::{Config, UartTx},
};

#[defmt::global_logger]
struct UartLogger;

struct LoggerState {
    transport: Option<LogTransport>,
    owner: Option<VectActive>,
}

struct LogTransport {
    uart: UartTx<'static, Blocking>,
    encoder: defmt::Encoder,
}

static LOGGER: Mutex<RefCell<LoggerState>> = Mutex::new(RefCell::new(LoggerState {
    transport: None,
    owner: None,
}));

pub(super) fn init(usart: Peri<'static, USART1>, tx: Peri<'static, PA9>) {
    let mut config = Config::default();
    config.baudrate = 115_200;
    // USART1_TX on PA9 reaches pin 1 of J2 through R61.
    let uart = UartTx::new_blocking(usart, tx, config).expect("Rev2 log UART configuration");

    critical_section::with(|cs| {
        LOGGER.borrow_ref_mut(cs).transport = Some(LogTransport {
            uart,
            encoder: defmt::Encoder::new(),
        });
    });
}

impl LogTransport {
    fn encode(&mut self, encode: impl FnOnce(&mut defmt::Encoder, &mut dyn FnMut(&[u8]))) {
        encode(&mut self.encoder, &mut |bytes| {
            let _ = self.uart.blocking_write(bytes);
        });
    }
}

impl UartLogger {
    fn with_transport(use_transport: impl FnOnce(&mut LogTransport)) {
        let context = SCB::vect_active();
        let transport = critical_section::with(|cs| {
            let mut state = LOGGER.borrow_ref_mut(cs);
            if state.owner == Some(context) {
                state.transport.take()
            } else {
                None
            }
        });
        if let Some(mut transport) = transport {
            use_transport(&mut transport);
            critical_section::with(|cs| LOGGER.borrow_ref_mut(cs).transport = Some(transport));
        }
    }
}

// A frame owns the UART across defmt callbacks, while transmission can be preempted.
// An interrupt that logs during another context's frame skips its own frame.
unsafe impl defmt::Logger for UartLogger {
    fn acquire() {
        let context = SCB::vect_active();
        critical_section::with(|cs| {
            let mut state = LOGGER.borrow_ref_mut(cs);
            assert_ne!(state.owner, Some(context), "reentrant defmt logging");
            state.owner.get_or_insert(context);
        });
        Self::with_transport(|transport| {
            transport.encode(|encoder, emit| encoder.start_frame(emit))
        });
    }

    unsafe fn flush() {
        Self::with_transport(|transport| {
            let _ = transport.uart.blocking_flush();
        });
    }

    unsafe fn release() {
        Self::with_transport(|transport| transport.encode(|encoder, emit| encoder.end_frame(emit)));
        let context = SCB::vect_active();
        critical_section::with(|cs| {
            let mut state = LOGGER.borrow_ref_mut(cs);
            if state.owner == Some(context) {
                state.owner = None;
            }
        });
    }

    unsafe fn write(bytes: &[u8]) {
        Self::with_transport(|transport| {
            transport.encode(|encoder, emit| encoder.write(bytes, emit));
        });
    }
}
