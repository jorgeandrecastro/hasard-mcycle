//! # hazard3-mcycle
//!
//! Minimal, zero-dependency, `no_std` clock cycle counter for the
//! **Hazard3 RISC-V cores of the RP2350** (Raspberry Pi Pico 2, etc.).
//!
//! It wraps the 64-bit `mcycle`/`mcycleh` machine CSRs and the
//! `mcountinhibit` CSR, and gives you a small API to:
//!
//! * enable / disable the counter,
//! * read a consistent 64-bit cycle count,
//! * measure the cycles taken by a closure,
//! * busy-wait for an exact number of cycles,
//! * convert cycles to time.
//!
//! ## Quick example
//!
//! ```ignore
//! use hazard3_mcycle as mcycle;
//!
//! mcycle::enable();
//!
//! let start = mcycle::Stopwatch::start();
//! heavy_computation();
//! let cycles = start.elapsed();
//!
//! // RP2350 default sys clock is 150 MHz
//! let us = mcycle::cycles_to_us(cycles, 150_000_000);
//! ```
//!
//! ## Notes
//!
//! * The counter counts **core clock cycles** of the Hazard3 core that
//!   executes the code. Each core has its own counter.
//! * On the RP2350, `mcycle` may be inhibited at reset: call [`enable`]
//!   once before use.
//! * Build for `riscv32imac-unknown-none-elf`. On other targets (e.g. your PC)
//!   the crate compiles with an inert stub (counter always 0) so that
//!   `cargo check` / `cargo doc` / `cargo test` work; unit tests use a
//!   software mock.

#![cfg_attr(not(test), no_std)]
#![deny(missing_docs)]

// ---------------------------------------------------------------------------
// Low-level CSR access
// CSR addresses: mcycle=0xB00, mcycleh=0xB80, mcountinhibit=0x320 (bit 0 = CY)
// ---------------------------------------------------------------------------

#[cfg(target_arch = "riscv32")]
mod csr {
    use core::arch::asm;

    // No `nomem`: keeps the compiler from reordering memory accesses around the read.
    #[inline(always)]
    pub fn read_low() -> u32 {
        let v: u32;
        unsafe { asm!("csrr {0}, 0xB00", out(reg) v, options(nostack)) };
        v
    }

    #[inline(always)]
    pub fn read_high() -> u32 {
        let v: u32;
        unsafe { asm!("csrr {0}, 0xB80", out(reg) v, options(nostack)) };
        v
    }

    #[inline(always)]
    pub fn write_low(v: u32) {
        unsafe { asm!("csrw 0xB00, {0}", in(reg) v, options(nostack)) };
    }

    #[inline(always)]
    pub fn write_high(v: u32) {
        unsafe { asm!("csrw 0xB80, {0}", in(reg) v, options(nostack)) };
    }

    #[inline(always)]
    pub fn inhibit_cycle() {
        unsafe { asm!("csrsi 0x320, 1", options(nostack)) };
    }

    #[inline(always)]
    pub fn allow_cycle() {
        unsafe { asm!("csrci 0x320, 1", options(nostack)) };
    }

    #[inline(always)]
    pub fn is_inhibited() -> bool {
        let v: u32;
        unsafe { asm!("csrr {0}, 0x320", out(reg) v, options(nostack)) };
        v & 1 != 0
    }
}

/// Inert stub for non-RISC-V hosts (so `cargo check`, `cargo doc`, examples and
/// doctests compile on a PC). Counter always reads 0; it is NOT a real timer.
#[cfg(all(not(target_arch = "riscv32"), not(test)))]
mod csr {
    #[inline(always)]
    pub fn read_low() -> u32 {
        0
    }
    #[inline(always)]
    pub fn read_high() -> u32 {
        0
    }
    #[inline(always)]
    pub fn write_low(_v: u32) {}
    #[inline(always)]
    pub fn write_high(_v: u32) {}
    #[inline(always)]
    pub fn inhibit_cycle() {}
    #[inline(always)]
    pub fn allow_cycle() {}
    #[inline(always)]
    pub fn is_inhibited() -> bool {
        false
    }
}

/// Software mock used for host-side unit tests only.
#[cfg(all(not(target_arch = "riscv32"), test))]
mod csr {
    use std::cell::Cell;

    thread_local! {
        pub static COUNTER: Cell<u64> = const { Cell::new(0) };
        pub static INHIBIT: Cell<bool> = const { Cell::new(true) };
    }

    pub fn read_low() -> u32 {
        COUNTER.with(|c| c.get() as u32)
    }
    pub fn read_high() -> u32 {
        COUNTER.with(|c| (c.get() >> 32) as u32)
    }
    pub fn write_low(v: u32) {
        COUNTER.with(|c| c.set((c.get() & !0xFFFF_FFFF) | v as u64));
    }
    pub fn write_high(v: u32) {
        COUNTER.with(|c| c.set((c.get() & 0xFFFF_FFFF) | ((v as u64) << 32)));
    }
    pub fn inhibit_cycle() {
        INHIBIT.with(|i| i.set(true));
    }
    pub fn allow_cycle() {
        INHIBIT.with(|i| i.set(false));
    }
    pub fn is_inhibited() -> bool {
        INHIBIT.with(|i| i.get())
    }
    /// Advance the mock counter, as the hardware would while running.
    pub fn advance(n: u64) {
        if !is_inhibited() {
            COUNTER.with(|c| c.set(c.get().wrapping_add(n)));
        }
    }
}

// ---------------------------------------------------------------------------
// Public API
// ---------------------------------------------------------------------------

/// Starts the cycle counter (clears the `CY` bit of `mcountinhibit`).
///
/// Safe to call multiple times.
#[inline]
pub fn enable() {
    csr::allow_cycle();
}

/// Stops the cycle counter (sets the `CY` bit of `mcountinhibit`).
///
/// The current value is preserved and can still be read.
#[inline]
pub fn disable() {
    csr::inhibit_cycle();
}

/// Returns `true` if the cycle counter is currently running.
#[inline]
pub fn is_enabled() -> bool {
    !csr::is_inhibited()
}

/// Reads the lower 32 bits of the cycle counter.
///
/// Fastest way to read the counter. It wraps every 2^32 cycles
/// (about 28.6 s at 150 MHz): fine for short measurements with
/// `wrapping_sub`.
#[inline(always)]
pub fn read_low() -> u32 {
    csr::read_low()
}

/// Reads the full, consistent 64-bit cycle counter.
///
/// Handles the rollover race between `mcycle` and `mcycleh`
/// (reads high, low, high again, and retries if the high word changed).
#[inline]
pub fn read() -> u64 {
    loop {
        let hi1 = csr::read_high();
        let lo = csr::read_low();
        let hi2 = csr::read_high();
        if hi1 == hi2 {
            return ((hi1 as u64) << 32) | lo as u64;
        }
    }
}

/// Resets the cycle counter to zero.
///
/// The counter is paused during the write, then restored to its previous
/// running/stopped state.
pub fn reset() {
    let was_running = is_enabled();
    csr::inhibit_cycle();
    csr::write_low(0);
    csr::write_high(0);
    if was_running {
        csr::allow_cycle();
    }
}

/// Measures the number of cycles taken by a closure.
///
/// Returns the closure result and the elapsed cycles. The counter must be
/// enabled (see [`enable`]). The measurement includes a few cycles of
/// overhead for reading the counter.
#[inline]
pub fn measure<R>(f: impl FnOnce() -> R) -> (R, u64) {
    let start = read();
    let r = f();
    let end = read();
    (r, end.wrapping_sub(start))
}

/// Busy-waits for at least `cycles` clock cycles.
///
/// The counter must be enabled, otherwise this function never returns.
#[inline]
pub fn delay_cycles(cycles: u64) {
    let start = read();
    while read().wrapping_sub(start) < cycles {}
}

/// A simple stopwatch based on the cycle counter.
#[derive(Debug, Clone, Copy)]
pub struct Stopwatch {
    start: u64,
}

impl Stopwatch {
    /// Starts a new stopwatch at the current cycle count.
    #[inline]
    pub fn start() -> Self {
        Self { start: read() }
    }

    /// Cycles elapsed since the stopwatch was started.
    #[inline]
    pub fn elapsed(&self) -> u64 {
        read().wrapping_sub(self.start)
    }

    /// Restarts the stopwatch and returns the cycles elapsed before the restart.
    #[inline]
    pub fn lap(&mut self) -> u64 {
        let now = read();
        let d = now.wrapping_sub(self.start);
        self.start = now;
        d
    }
}

/// Converts a cycle count to nanoseconds for a given clock frequency (Hz).
///
/// Uses 128-bit arithmetic: no overflow. Returns 0 if `hz` is 0.
#[inline]
pub const fn cycles_to_ns(cycles: u64, hz: u32) -> u64 {
    if hz == 0 {
        return 0;
    }
    ((cycles as u128 * 1_000_000_000u128) / hz as u128) as u64
}

/// Converts a cycle count to microseconds for a given clock frequency (Hz).
///
/// Returns 0 if `hz` is 0.
#[inline]
pub const fn cycles_to_us(cycles: u64, hz: u32) -> u64 {
    if hz == 0 {
        return 0;
    }
    ((cycles as u128 * 1_000_000u128) / hz as u128) as u64
}

/// Converts a duration in microseconds to a cycle count for a given clock frequency (Hz).
#[inline]
pub const fn us_to_cycles(us: u64, hz: u32) -> u64 {
    ((us as u128 * hz as u128) / 1_000_000u128) as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reset_mock() {
        csr::COUNTER.with(|c| c.set(0));
        csr::INHIBIT.with(|i| i.set(true));
    }

    #[test]
    fn enable_disable() {
        reset_mock();
        assert!(!is_enabled());
        enable();
        assert!(is_enabled());
        disable();
        assert!(!is_enabled());
    }

    #[test]
    fn read_64bit() {
        reset_mock();
        csr::COUNTER.with(|c| c.set(0x1_0000_0005));
        assert_eq!(read(), 0x1_0000_0005);
        assert_eq!(read_low(), 5);
    }

    #[test]
    fn reset_keeps_state() {
        reset_mock();
        enable();
        csr::advance(1000);
        reset();
        assert_eq!(read(), 0);
        assert!(is_enabled());
    }

    #[test]
    fn measure_and_stopwatch() {
        reset_mock();
        enable();
        let (v, c) = measure(|| {
            csr::advance(42);
            7
        });
        assert_eq!(v, 7);
        assert_eq!(c, 42);

        let mut sw = Stopwatch::start();
        csr::advance(10);
        assert_eq!(sw.elapsed(), 10);
        assert_eq!(sw.lap(), 10);
        csr::advance(3);
        assert_eq!(sw.elapsed(), 3);
    }

    #[test]
    fn conversions() {
        assert_eq!(cycles_to_us(150, 150_000_000), 1);
        assert_eq!(cycles_to_ns(150, 150_000_000), 1000);
        assert_eq!(us_to_cycles(1000, 150_000_000), 150_000);
        assert_eq!(cycles_to_us(1, 0), 0);
    }
}
