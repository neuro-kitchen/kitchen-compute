# Changelog

All notable changes to kitchen-compute are written here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/); versions follow
[Semantic Versioning](https://semver.org/). The release notes of a tag are its section here.

## [Unreleased]

## [0.0.3] - 2026-12-10

- **No GPU, no panic: the CPU backend runs instead.** wgpu counts as usable only when it finds a GPU
  adapter (cubecl-wgpu's own probe, under its instance lock); a machine with none, or with only a
  software rasterizer (llvmpipe, lavapipe, WARP), falls back to the CPU backend, which runs kernels
  faster. Without the CPU backend compiled in, wgpu is still tried. `ComputeTarget::checked`
  says why (`NoDriver`). Test: `without_a_gpu_wgpu_steps_aside_for_the_cpu` (run it with
  `VK_ICD_FILENAMES=/nonexistent` to see the fallback).

## [0.0.2] - 2026-12-01

- **Releases from a tag** (`.github/workflows/release.yml`, as kitchen's): the tag is checked against
  the version and the changelog, the crate is packaged and checked with cargo-deny, published
  through trusted publishing after approval in the `crates-io` environment, and the GitHub release
  takes its notes from this file. CI packages the crate on every change.
- **On crates.io**, so published libraries can depend on it (lucem's libraries first; a crates.io
  package cannot depend on git). The first version is published by hand; later ones through trusted
  publishing.
- **CUDA (or HIP) before wgpu** when no backend is named and its driver works: a program on an
  NVIDIA GPU took wgpu even where CUDA ran, and ran slower. CUDA counts as usable only when its
  driver starts (`cuInit`), so a driver whose library differs from its kernel module (after an
  update, until a reboot) falls back to wgpu instead of failing on the first launch.
- **The device-memory budget** (`budget`: `DeviceBudget`, `Holder`, `size_class`, `device_limit`),
  moved from dsp-kitchen's `dspk-pipeline`: holders charge what they keep on the device and make
  room before they allocate, off screen first, so wgpu never runs out of memory and poisons the
  device. `<PREFIX>_DEVICE_MEMORY` sets the budget.
- **A lost GPU** (`lost`: `note_device_error`, `gpu_lost`, `on_gpu_or_cpu`), moved from
  dsp-kitchen's `dspk-stream`: once a failure says the device is gone, work runs on the CPU backend
  for the rest of the process instead of failing.
- **The GPU's real memory** (`memory`: `gpu_memory`, `device_memory`, `parse_bytes`,
  `format_bytes`): the backend's figure, else `nvidia-smi` or AMD's `mem_info_vram_total`, for
  wgpu on Vulkan, which reports none.

## [0.0.1] - 2026-11-29

- **Its own repository** (kitchen's decision 0018): `kitchen-compute` moves out of
  [kitchen](https://github.com/neuro-kitchen/kitchen) with its history. Kitchen and the projects
  depend on it through this repository's tags. The crate is unchanged from kitchen's `main`
  (2026-11-28). Before this, it was in kitchen's 0.0.9 CHANGELOG.
- **The GPU porting spec** (`docs/gpu-porting.md`) moves here from kitchen#51. It now says
  "backend" where it means CubeCL's backends.
- CI tests without a backend and on the CPU backend. cargo-deny runs on every change and weekly.
- `tracing` and `web-time` come only with the `compute` feature: a crate that only names a target
  no longer builds them.
