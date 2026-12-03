# Nixie clock firmware

Rust firmware for the Rev2 clock motherboard (STM32U073CB). It drives the four Nixie tubes, reads the buttons and
real-time clock, and controls the tube supply and status LED.

## Clock controls

The clock starts in clock mode. Hold the indicated button or pair together for about one second.

➕ **Plus** · ➖ **Minus** · ⚙️ **Set**

| Hold      | Action                                                                                                                                                                          |
|-----------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| ➕ and ➖ | Edit the time with ➕ or ➖. Tap ⚙️ to return to clock mode.                                                                                                                    |
| ➖ and ⚙️ | Adjust the tube supply voltage with ➕ or ➖. Tap ⚙️ to return to clock mode.                                                                                                   |
| ➕ and ⚙️ | Enter tube debug (demo) mode. Use ➕ or ➖ to change the output value. Tap ⚙️ to return to clock mode.                                                                          |
| ⚙️        | Enter countdown mode. The target is fixed at 6 PM. At 6 PM the display blinks for five minutes, then the clock returns to clock mode. Hold ⚙️ again to re-enter countdown mode. |

The status LED slowly fades in and out while editing time or voltage and in demo mode.

## Install, build, and flash

1. Install [Rust with rustup](https://rustup.rs/) and [probe-rs](https://probe.rs/docs/getting-started/installation/).
   Add the ARM target.

   ```sh
   rustup target add --toolchain stable thumbv6m-none-eabi
   ```

2. From the repository root, change to `software` and build the release firmware.

   ```sh
   cd software
   cargo +stable build --locked --release
   ```

3. Connect a probe-rs-compatible SWD probe to the motherboard and power the board over USB-C. From `software`, flash the
   firmware and reset the board.

   ```sh
   probe-rs download --chip STM32U073CB --protocol swd --reset target/thumbv6m-none-eabi/release/hw-nixie-fw
   ```

## Run unit tests

From `software`, run the unit tests on your computer. The `host-tuple` target overrides the default ARM target, so the
tests run without the clock or an SWD probe.

```sh
cargo +stable test --locked --bin hw-nixie-fw --target host-tuple
```
