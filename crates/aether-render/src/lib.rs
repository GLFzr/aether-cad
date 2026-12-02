pub mod constructive_player;
pub mod headless_vlm;
pub mod pipeline;
pub mod visual_diff;

/// True offscreen `wgpu` render path. Gated behind the (default-on) `gpu`
/// feature so a machine without a wgpu toolchain can still build the crate for
/// the CPU-only rasteriser with `--no-default-features`.
#[cfg(feature = "gpu")]
pub mod gpu_offscreen;
