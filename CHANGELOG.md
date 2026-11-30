# Changelog

## 0.0.2 — unreleased

- **On crates.io**, so published libraries can depend on it (lucem's libraries first; a crates.io
  package cannot depend on git). The first version is published by hand; later ones through trusted
  publishing.
- **CUDA (or HIP) before wgpu** when no backend is named and its driver works: a program on an
  NVIDIA GPU took wgpu even where CUDA ran, and ran slower. CUDA counts as usable only when its
  driver starts (`cuInit`), so a driver whose library differs from its kernel module (after an
  update, until a reboot) falls back to wgpu instead of failing on the first launch.

## 0.0.1 — 2026-11-29

- **Its own repository** (kitchen's decision 0018): `kitchen-compute` moves out of
  [kitchen](https://github.com/neuro-kitchen/kitchen) with its history. Kitchen and the projects
  depend on it through this repository's tags. The crate is unchanged from kitchen's `main`
  (2026-11-28). Before this, it was in kitchen's 0.0.9 CHANGELOG.
- **The GPU porting spec** (`docs/gpu-porting.md`) moves here from kitchen#51. It now says
  "backend" where it means CubeCL's backends.
- CI tests without a backend and on the CPU backend. cargo-deny runs on every change and weekly.
- `tracing` and `web-time` come only with the `compute` feature: a crate that only names a target
  no longer builds them.
