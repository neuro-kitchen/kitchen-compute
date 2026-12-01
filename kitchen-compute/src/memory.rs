//! Sizes of memory: byte counts as people write them, and how much memory the GPU really has.
//!
//! A backend does not always say how large its device is: wgpu on Vulkan without the memory-budget
//! extension reports nothing, and a browser's WebGPU never does. [`gpu_memory`] asks the system
//! instead (NVIDIA's `nvidia-smi`, AMD's `mem_info_vram_total` on Linux), once per process.
//! [`device_memory`] (the `compute` feature) takes the backend's own figure first.

/// Bytes like `6GiB`, `512MiB`, `800MB` or a plain number (`None`: not a size, or zero).
pub fn parse_bytes(s: &str) -> Option<u64> {
    let s = s.trim();
    let split = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
    let (num, unit) = s.split_at(split);
    let value: f64 = num.parse().ok()?;
    let scale = match unit.trim().to_ascii_lowercase().as_str() {
        "" | "b" => 1.0,
        "kib" | "k" => 1024.0,
        "mib" | "m" => 1024.0 * 1024.0,
        "gib" | "g" => 1024.0 * 1024.0 * 1024.0,
        "kb" => 1e3,
        "mb" => 1e6,
        "gb" => 1e9,
        _ => return None,
    };
    Some((value * scale) as u64).filter(|&b| b > 0)
}

/// `bytes` for people: `1.5 GiB`, `300 MiB`.
pub fn format_bytes(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= (1u64 << 30) as f64 {
        format!("{:.1} GiB", b / (1u64 << 30) as f64)
    } else {
        format!("{:.0} MiB", b / (1u64 << 20) as f64)
    }
}

/// The GPU's memory as the system reports it: the largest NVIDIA GPU's (`nvidia-smi`), else the
/// largest AMD GPU's (`/sys/class/drm/*/device/mem_info_vram_total`, Linux). Asked once per
/// process. `None` in a browser, or where neither answers (an Intel GPU, no driver tools).
pub fn gpu_memory() -> Option<u64> {
    #[cfg(not(target_family = "wasm"))]
    {
        static TOTAL: std::sync::OnceLock<Option<u64>> = std::sync::OnceLock::new();
        *TOTAL.get_or_init(|| nvidia_memory().or_else(amd_memory))
    }
    #[cfg(target_family = "wasm")]
    None
}

#[cfg(not(target_family = "wasm"))]
fn nvidia_memory() -> Option<u64> {
    let out = std::process::Command::new("nvidia-smi")
        .args(["--query-gpu=memory.total", "--format=csv,noheader,nounits"])
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    String::from_utf8_lossy(&out.stdout).lines().filter_map(|l| l.trim().parse::<u64>().ok()).max().map(|mib| mib << 20)
}

#[cfg(not(target_family = "wasm"))]
fn amd_memory() -> Option<u64> {
    std::fs::read_dir("/sys/class/drm")
        .ok()?
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join("device/mem_info_vram_total")).ok())
        .filter_map(|t| t.trim().parse::<u64>().ok())
        .max()
}

/// The memory of `client`'s device: what the backend reports (`max_memory`: Vulkan's largest heap,
/// CUDA, Metal), else what the system reports ([`gpu_memory`]). `None` in a browser.
#[cfg(feature = "compute")]
pub fn device_memory(client: &cubecl::prelude::Client) -> Option<u64> {
    client.properties().memory.max_memory().or_else(gpu_memory)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_parse_and_print() {
        assert_eq!(parse_bytes("6GiB"), Some(6 << 30));
        assert_eq!(parse_bytes("512 MiB"), Some(512 << 20));
        assert_eq!(parse_bytes("800MB"), Some(800_000_000));
        assert_eq!(parse_bytes("1024"), Some(1024));
        assert_eq!(parse_bytes("lots"), None);
        assert_eq!(parse_bytes("0"), None);
        assert_eq!(format_bytes(3 << 29), "1.5 GiB");
        assert_eq!(format_bytes(300 << 20), "300 MiB");
    }

    #[test]
    #[ignore = "prints what the system says of the GPU's memory"]
    fn prints_the_gpu_memory() {
        println!("GPU memory: {:?}", gpu_memory().map(format_bytes));
    }
}
