# kitchen-compute

The compute layer of the neuro-kitchen projects ([kitchen](https://github.com/neuro-kitchen/kitchen),
[dsp-kitchen](https://github.com/neuro-kitchen/dsp-kitchen), lucem, garnish, neuro-convert). Every crate
reaches the GPU through it. It picks a CubeCL backend (wgpu, CUDA, HIP or the CPU) at run time and
manages the device's lifetime. It also provides launch geometry, autotune and pinning helpers,
timing, one device-memory budget per process, the GPU's real memory size, and a fall back to the
CPU when the GPU is lost.

Compute is the bottom layer and depends on nothing else of ours. It pins CubeCL and re-exports it,
so a program never holds two CubeCL versions and CubeCL is upgraded in one place. Libraries
(dsp-kitchen's ops, lucem's ops, models) and kitchen's runtime depend on it. It depends on none of
them. See kitchen's decision
[0018](https://github.com/neuro-kitchen/kitchen/blob/main/standard/decisions/0018-compute-below-everything.md).

Status: early work in progress.

## License

MIT or Apache-2.0, at your option.
