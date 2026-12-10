//! Which compute backend runs the kernels.
//!
//! [`ComputeTarget`] is the one name for a backend across a project: the CLI flag, Python argument,
//! app setting and the `<PREFIX>_BACKEND` environment variable all resolve to it. Choosing a target
//! needs no GPU libraries; running work on it needs the `compute` feature. Which targets can run
//! depends on the enabled backend features (`wgpu`, `cpu`, `cuda`, `hip`) and, for CUDA and HIP, on
//! the system's driver.

use serde::{Deserialize, Serialize};

use crate::ComputeError;
use crate::env::{BACKEND, RUNTIME, TEST_BACKENDS, TEST_RUNTIMES, env_name, env_value_or};

/// A CubeCL backend and its default device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ComputeTarget {
    /// WebGPU (Vulkan / Metal / DX12).
    Wgpu,
    /// Multi-threaded CPU (MLIR JIT).
    Cpu,
    /// NVIDIA CUDA.
    Cuda,
    /// AMD ROCm HIP.
    Hip,
}

impl ComputeTarget {
    /// Every backend, in preference order: a GPU vendor's own backend first when its driver
    /// works (CUDA, HIP: faster than the same GPU through wgpu), then wgpu (any GPU, through
    /// Vulkan, Metal or DirectX), then the CPU.
    pub const ALL: [ComputeTarget; 4] = [Self::Cuda, Self::Hip, Self::Wgpu, Self::Cpu];

    pub fn name(self) -> &'static str {
        match self {
            Self::Wgpu => "wgpu",
            Self::Cpu => "cpu",
            Self::Cuda => "cuda",
            Self::Hip => "hip",
        }
    }

    /// The backend called `name` (case-insensitive; `webgpu`, `vulkan`, `metal`, `gpu` → wgpu,
    /// `rocm` → hip).
    pub fn parse(name: &str) -> Result<Self, ComputeError> {
        match name.trim().to_ascii_lowercase().as_str() {
            "wgpu" | "webgpu" | "vulkan" | "metal" | "gpu" => Ok(Self::Wgpu),
            "cpu" => Ok(Self::Cpu),
            "cuda" => Ok(Self::Cuda),
            "hip" | "rocm" => Ok(Self::Hip),
            other => Err(ComputeError::Unknown(other.to_string())),
        }
    }

    /// Whether this backend is compiled in.
    pub fn is_available(self) -> bool {
        match self {
            Self::Wgpu => cfg!(feature = "wgpu"),
            Self::Cpu => cfg!(feature = "cpu"),
            Self::Cuda => cfg!(feature = "cuda"),
            Self::Hip => cfg!(feature = "hip"),
        }
    }

    /// Compiled-in backends in preference order.
    pub fn available() -> Vec<Self> {
        Self::ALL.into_iter().filter(|t| t.is_available()).collect()
    }

    /// Compiled in and its driver there. Opening CUDA or HIP without the driver panics on the
    /// backend's device thread and takes the caller down, so they are asked of the system first:
    /// the NVIDIA kernel module (`/proc/driver/nvidia/version`, Linux) or AMD's (`/dev/kfd`).
    pub fn is_usable(self) -> bool {
        self.is_available() && self.unusable_reason().is_none()
    }

    /// Why a compiled-in backend cannot run here (`None`: it can, as far as the system tells).
    pub fn unusable_reason(self) -> Option<&'static str> {
        match self {
            Self::Cuda
                if cfg!(target_os = "linux") && !std::path::Path::new("/proc/driver/nvidia/version").exists() =>
            {
                Some("the NVIDIA driver is not loaded")
            }
            Self::Cuda => cuda_starts(),
            Self::Hip if cfg!(target_os = "linux") && !std::path::Path::new("/dev/kfd").exists() => {
                Some("the AMD GPU driver (/dev/kfd) is not there")
            }
            Self::Wgpu => wgpu_has_gpu(),
            _ => None,
        }
    }

    /// Usable backends in preference order (CUDA when its driver starts: [`cuda_starts`]).
    pub fn usable() -> Vec<Self> {
        Self::ALL.into_iter().filter(|t| t.is_usable()).collect()
    }

    /// The backends tests run on: [`Self::usable`], limited to the names in
    /// `<PREFIX>_TEST_BACKENDS` when it is set. Compiled in is not the same as usable: a build with
    /// CUDA can run on a machine without an NVIDIA driver; those backends are skipped, and said so.
    ///
    /// # Panics
    /// If `<PREFIX>_TEST_BACKENDS` names an unknown backend (a typo would silently skip tests).
    pub fn for_tests() -> Vec<Self> {
        match env_value_or(TEST_BACKENDS, TEST_RUNTIMES) {
            Some(list) => {
                let wanted: Vec<Self> = list
                    .split(',')
                    .map(|name| Self::parse(name).unwrap_or_else(|e| panic!("{}: {e}", env_name(TEST_BACKENDS))))
                    .collect();
                Self::usable().into_iter().filter(|t| wanted.contains(t)).collect()
            }
            None => {
                let skipped: Vec<&str> =
                    Self::available().into_iter().filter_map(|t| t.unusable_reason().map(|_| t.name())).collect();
                if !skipped.is_empty() {
                    eprintln!("tests: skipping {} (no driver)", skipped.join(", "));
                }
                Self::usable()
            }
        }
    }

    /// The backend this thread was told to use ([`with_target`]), else `<PREFIX>_BACKEND` when
    /// set, else the first usable backend.
    pub fn from_env() -> Result<Self, ComputeError> {
        if let Some(t) = THREAD_TARGET.with(|t| t.get()) {
            return t.checked();
        }
        match env_value_or(BACKEND, RUNTIME) {
            Some(name) => Self::parse(&name)?.checked(),
            None => Self::usable().first().copied().ok_or(ComputeError::NoneAvailable),
        }
    }

    /// `self` if it is compiled in and its driver is there, else an error saying which.
    pub fn checked(self) -> Result<Self, ComputeError> {
        if !self.is_available() {
            return Err(ComputeError::Unavailable(self, self.name()));
        }
        match self.unusable_reason() {
            Some(why) => Err(ComputeError::NoDriver(self, why)),
            None => Ok(self),
        }
    }
}

impl std::fmt::Display for ComputeTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

impl std::str::FromStr for ComputeTarget {
    type Err = ComputeError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

thread_local! {
    /// The backend [`with_target`] set for this thread.
    static THREAD_TARGET: std::cell::Cell<Option<ComputeTarget>> = const { std::cell::Cell::new(None) };
}

/// Runs `f` with [`ComputeTarget::from_env`] answering `target` on this thread: e.g. a server's
/// view processed on the CPU while a long job holds the GPU.
pub fn with_target<T>(target: ComputeTarget, f: impl FnOnce() -> T) -> T {
    let before = THREAD_TARGET.with(|t| t.replace(Some(target)));
    struct Restore(Option<ComputeTarget>);
    impl Drop for Restore {
        fn drop(&mut self) {
            THREAD_TARGET.with(|t| t.set(self.0));
        }
    }
    let _restore = Restore(before);
    f()
}

/// Why CUDA's driver does not start here, asked once (`cuInit`): a driver whose kernel module and
/// library differ (after an update, until a reboot), or a library that is not there. `None`: it
/// starts. A backend that does not start is not usable, so a program falls back to the next
/// instead of failing on its first launch.
#[cfg(feature = "cuda")]
fn cuda_starts() -> Option<&'static str> {
    static STARTS: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    *STARTS.get_or_init(|| {
        // Loading the library panics in cudarc when it is not there: that is "not usable" too
        match std::panic::catch_unwind(cudarc::driver::result::init) {
            Ok(Ok(())) => None,
            Ok(Err(e)) if format!("{e:?}").contains("SYSTEM_DRIVER_MISMATCH") => {
                Some("the NVIDIA driver and its library differ (a driver update waits for a reboot)")
            }
            Ok(Err(_)) => Some("the NVIDIA driver did not start CUDA (cuInit failed)"),
            Err(_) => Some("the CUDA driver library (libcuda) could not be loaded"),
        }
    })
}

/// Whether wgpu finds a GPU here (cubecl-wgpu's own probe, under its instance lock: the Vulkan
/// loader crashes when instances come and go on several threads). A machine with none, or with
/// only a software rasterizer (llvmpipe, lavapipe, WARP), falls back to the CPU backend, which runs
/// kernels faster than a rasterizer does; without the CPU backend compiled in, wgpu is still
/// tried. In a browser the page opens WebGPU itself (`open_browser_gpu`) and says when it has none.
#[cfg(all(feature = "wgpu", not(target_family = "wasm")))]
fn wgpu_has_gpu() -> Option<&'static str> {
    static HAS: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| {
        if !cfg!(feature = "cpu") {
            return None;
        }
        // The probe should not panic; if a driver makes it, that is "no GPU" too
        let found =
            std::panic::catch_unwind(<cubecl::wgpu::WgpuRuntime as cubecl_runtime::runtime::Runtime>::is_available);
        match found {
            Ok(true) => None,
            Ok(false) => Some("no GPU adapter (none, or only a software one): the CPU backend runs instead"),
            Err(_) => Some("the GPU driver failed while being asked for adapters"),
        }
    })
}

/// wgpu not compiled in, or in a browser: never asked here.
#[cfg(not(all(feature = "wgpu", not(target_family = "wasm"))))]
fn wgpu_has_gpu() -> Option<&'static str> {
    None
}

/// CUDA is not compiled in: never asked.
#[cfg(not(feature = "cuda"))]
fn cuda_starts() -> Option<&'static str> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// wgpu counts only with a GPU; without one the CPU backend is chosen (run with the GPU's
    /// drivers hidden, `VK_ICD_FILENAMES=/nonexistent`, to see the fallback).
    #[cfg(all(feature = "wgpu", feature = "cpu"))]
    #[test]
    fn without_a_gpu_wgpu_steps_aside_for_the_cpu() {
        let gpu = <cubecl::wgpu::WgpuRuntime as cubecl_runtime::runtime::Runtime>::is_available();
        assert_eq!(ComputeTarget::Wgpu.is_usable(), gpu);
        let usable = ComputeTarget::usable();
        eprintln!("wgpu has a GPU: {gpu}; usable: {usable:?}");
        if !gpu && !ComputeTarget::Cuda.is_usable() && !ComputeTarget::Hip.is_usable() {
            assert_eq!(usable.first(), Some(&ComputeTarget::Cpu));
            assert!(matches!(ComputeTarget::Wgpu.checked(), Err(ComputeError::NoDriver(..))));
        }
    }

    #[test]
    fn a_vendors_backend_comes_before_wgpu_and_the_cpu_last() {
        let at = |t| ComputeTarget::ALL.iter().position(|x| *x == t).unwrap();
        assert!(at(ComputeTarget::Cuda) < at(ComputeTarget::Wgpu));
        assert!(at(ComputeTarget::Hip) < at(ComputeTarget::Wgpu));
        assert_eq!(ComputeTarget::ALL.last(), Some(&ComputeTarget::Cpu));
        // CUDA usable means its driver starts: then it is the first choice
        if ComputeTarget::Cuda.is_usable() {
            assert_eq!(ComputeTarget::usable().first(), Some(&ComputeTarget::Cuda));
        }
    }

    #[test]
    fn parses_names_and_reports_missing_backends() {
        assert_eq!(ComputeTarget::parse("ROCm").unwrap(), ComputeTarget::Hip);
        assert_eq!(ComputeTarget::parse(" Vulkan ").unwrap(), ComputeTarget::Wgpu);
        assert!(ComputeTarget::parse("tpu").is_err());
        for target in ComputeTarget::ALL.into_iter().filter(|t| !t.is_available()) {
            assert!(matches!(target.checked(), Err(ComputeError::Unavailable(..))));
        }
    }

    #[test]
    fn a_thread_target_overrides_and_is_restored() {
        let Some(&target) = ComputeTarget::usable().first() else { return };
        with_target(target, || assert_eq!(ComputeTarget::from_env().unwrap(), target));
        assert!(THREAD_TARGET.with(|t| t.get()).is_none());
    }
}
