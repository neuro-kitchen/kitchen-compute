//! A lost GPU, and the CPU in its place.
//!
//! wgpu poisons a device that runs out of memory or resets: every later launch on it fails until
//! the process restarts. A program that serves views (a server, an app) should not fail every view
//! from then on. [`note_device_error`] reads a failure and, when it says the device is gone, marks
//! the GPU lost for the rest of the process; [`gpu_lost`] says so; [`on_gpu_or_cpu`] runs work on
//! the GPU and, when the GPU is or becomes lost, runs the same work on the CPU backend
//! ([`with_target`](crate::with_target)). Nothing here needs CubeCL: it is about errors and the
//! chosen target.

use std::sync::atomic::{AtomicBool, Ordering};

use crate::{ComputeTarget, with_target};

/// Whether the GPU was lost in this process.
static GPU_LOST: AtomicBool = AtomicBool::new(false);

/// What a poisoned device answers: the out-of-memory itself, then every later launch's missing
/// buffers (wgpu, CubeCL's device runner).
const LOST_MARKS: [&str; 7] = [
    "Out of Memory",
    "device runner",
    "poison",
    "Device lost",
    "DeviceLost",
    "Memory location was never initialized",
    "couldn't find resource for that handle",
];

/// Whether `error` says the device is gone, not that one piece of work failed.
pub fn is_device_lost(error: &str) -> bool {
    LOST_MARKS.iter().any(|m| error.contains(m))
}

/// Notes a failure: when it says the device is gone, the GPU is lost from now on (logged once).
/// True when it did: the caller runs the work again, on the CPU.
pub fn note_device_error(error: &str) -> bool {
    if !is_device_lost(error) {
        return false;
    }
    if !GPU_LOST.swap(true, Ordering::Relaxed) {
        #[cfg(feature = "compute")]
        tracing::error!("the GPU was lost ({error}): work runs on the CPU until the process restarts");
    }
    true
}

/// Whether the GPU was lost in this process ([`note_device_error`]).
pub fn gpu_lost() -> bool {
    GPU_LOST.load(Ordering::Relaxed)
}

/// Marks the GPU lost (`true`) or usable again (`false`): a test, or a program that reopened its
/// device.
pub fn set_gpu_lost(lost: bool) {
    GPU_LOST.store(lost, Ordering::Relaxed);
}

/// Runs `work` on the GPU (`work(false)`), or on the CPU backend (`work(true)`, with
/// [`ComputeTarget::Cpu`] as this thread's target) when `cpu` asks for it, when the GPU is lost,
/// or when the GPU run fails with an error that says the device is gone.
pub fn on_gpu_or_cpu<T, E: std::fmt::Display>(cpu: bool, work: impl Fn(bool) -> Result<T, E>) -> Result<T, E> {
    let on_cpu = || with_target(ComputeTarget::Cpu, || work(true));
    if cpu || gpu_lost() {
        return on_cpu();
    }
    match work(false) {
        Err(e) if note_device_error(&e.to_string()) => on_cpu(),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_device_moves_work_to_the_cpu_for_good() {
        assert!(is_device_lost("wgpu error: Out of Memory"));
        assert!(!is_device_lost("channel 40 is outside the recording"));
        set_gpu_lost(false);
        // A failure that is not the device's stays a failure, on the GPU
        let failed: Result<bool, String> =
            on_gpu_or_cpu(false, |cpu| if cpu { Ok(true) } else { Err("bad view".into()) });
        assert_eq!(failed, Err("bad view".into()));
        assert!(!gpu_lost());
        // A lost device: the same work again on the CPU, and from then on
        let again: Result<bool, String> =
            on_gpu_or_cpu(false, |cpu| if cpu { Ok(true) } else { Err("Device lost".into()) });
        assert_eq!(again, Ok(true));
        assert!(gpu_lost());
        let next: Result<bool, String> = on_gpu_or_cpu(false, Ok);
        assert_eq!(next, Ok(true), "the CPU, without trying the GPU");
        set_gpu_lost(false);
    }
}
