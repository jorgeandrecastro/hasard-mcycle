// Example snippet (adapt to your own RP2350 project, e.g. with rp235x-hal).
// It needs your board's runtime and entry point, so it only builds a stub here.
//
// use hazard3_mcycle as mcycle;
//
// fn bench() {
//     mcycle::enable();
//     mcycle::reset();
//
//     let (result, cycles) =
//         mcycle::measure(|| (0..1000u32).fold(0u32, |a, x| a.wrapping_add(x * x)));
//     let _us = mcycle::cycles_to_us(cycles, 150_000_000);
//     let _ = result;
//
//     // Busy-wait exactly 1 microsecond at 150 MHz
//     mcycle::delay_cycles(mcycle::us_to_cycles(1, 150_000_000));
// }
fn main() {}
