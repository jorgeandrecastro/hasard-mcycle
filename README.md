# hazard3-mcycle

[![Crates.io](https://img.shields.io/crates/v/hazard3-mcycle.svg)](https://crates.io/crates/hazard3-mcycle)
[![Docs.rs](https://docs.rs/hazard3-mcycle/badge.svg)](https://docs.rs/hazard3-mcycle)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue.svg)](#license)

Minimal, zero-dependency, `no_std` **clock cycle counter** for the **Hazard3 RISC-V cores of the RP2350** (Raspberry Pi Pico 2 and friends).

It wraps the 64-bit `mcycle` / `mcycleh` CSRs and `mcountinhibit`, and provides a tiny, safe API for cycle-accurate benchmarking and delays.

## Features

- Enable / disable the cycle counter
- Consistent 64-bit read (no rollover race between `mcycle` and `mcycleh`)
- Fast 32-bit read for short measurements
- `measure(|| ...)` to count the cycles of a closure
- `Stopwatch` with `elapsed()` and `lap()`
- `delay_cycles(n)` busy-wait
- `const fn` helpers: `cycles_to_ns`, `cycles_to_us`, `us_to_cycles`
- No dependencies, no allocation, no `unsafe` in your code

## Installation

```toml
[dependencies]
hazard3-mcycle = "0.1"
```

Or from Git:

```toml
[dependencies]
hazard3-mcycle = { git = "https://github.com/jorgeandrecastro/hazard3-mcycle" }
```

Build for the RP2350 RISC-V target:

```sh
rustup target add riscv32imac-unknown-none-elf
cargo build --target riscv32imac-unknown-none-elf
```

## Usage

```rust
use hazard3_mcycle as mcycle;

const SYS_CLK_HZ: u32 = 150_000_000;

fn main() {
    // The counter may be inhibited at reset: enable it once.
    mcycle::enable();

    // Measure a closure
    let (value, cycles) = mcycle::measure(|| compute());
    let us = mcycle::cycles_to_us(cycles, SYS_CLK_HZ);

    // Stopwatch
    let mut sw = mcycle::Stopwatch::start();
    step_one();
    let c1 = sw.lap();
    step_two();
    let c2 = sw.elapsed();

    // Busy-wait exactly 10 microseconds
    mcycle::delay_cycles(mcycle::us_to_cycles(10, SYS_CLK_HZ));
}
```

## API overview

| Function / type | Description |
|---|---|
| `enable()` / `disable()` / `is_enabled()` | Control the counter via `mcountinhibit.CY` |
| `read()` | Consistent 64-bit cycle count |
| `read_low()` | Fast 32-bit read (wraps every 2^32 cycles) |
| `reset()` | Set the counter to 0 (preserves running state) |
| `measure(f)` | Run `f`, return `(result, cycles)` |
| `delay_cycles(n)` | Busy-wait `n` cycles |
| `Stopwatch` | `start()`, `elapsed()`, `lap()` |
| `cycles_to_ns/us`, `us_to_cycles` | Conversion helpers |

## Notes

- Each Hazard3 core has its **own** counter; `mcycle` counts the cycles of the core running the code.
- Measurements include a few cycles of overhead from reading the counter.
- Interrupts firing during a measurement are counted in the result.
- If you change the system clock, use the real frequency when converting to time.
- If the counter is disabled, `delay_cycles` never returns: call `enable()` first.

## Testing

Unit tests run on the host using a software mock of the CSRs:

```sh
cargo test --lib
```

The real implementation targets `riscv32imac-unknown-none-elf` and should be validated on hardware. On non-RISC-V targets the crate compiles with an inert stub (the counter always reads 0), so it never breaks `cargo check`/`cargo test` on a PC.

## Contributing

Issues and pull requests are welcome at <https://github.com/jorgeandrecastro/hazard3-mcycle>.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
