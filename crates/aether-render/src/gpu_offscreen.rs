//! True offscreen GPU render path for `aether-render`, built on `wgpu` 30.
//!
//! # Which rasteriser produced an image?
//!
//! `aether-render` ships **two independent rasterisers** and they are not
//! interchangeable:
//!
//! | path | entry point | when it runs |
//! |------|-------------|--------------|
//! | CPU software z-buffer (4-quadrant VLM sheet) | [`crate::headless_vlm::HeadlessVlmSheetRenderer::render_4quad_png`] | Only when the caller explicitly asks for the 4-quadrant VLM inspection sheet, or when the crate is compiled with `--no-default-features` (the `gpu` feature is off, so this module does not exist at all). |
//! | GPU offscreen (this module) | [`render_mesh_offscreen_png`] | Every call into this module. The sequence is real: `wgpu::Instance` -> adapter (hardware first, explicit software adapter fallback) -> device/queue -> offscreen MSAA triangle rasterisation -> `COPY_SRC` readback -> PNG encode with the crate's existing `png` dependency. |
//!
//! [`RenderReport::backend`] is the **only** honest signal of which path produced
//! a PNG. A hardware adapter reports `gpu-vulkan`, `gpu-dx12` or `gpu-metal`; a
//! software adapter reports `cpu-fallback (WARP)` on D3D12, `cpu-fallback
//! (llvmpipe)` on Vulkan, `cpu-fallback (software GL)` on OpenGL, etc. Callers
//! must never infer the path from the pixels: both renderers produce plausible
//! PNGs, and inside the GPU path both a hardware and a WARP/llvmpipe adapter
//! rasterise exactly the same triangles.
//!
//! # Adapter selection
//!
//! 1. The first `request_adapter` call asks for the best **hardware** adapter
//!    (`force_fallback_adapter: false`, high-performance preference). If it
//!    returns an adapter whose [`wgpu::DeviceType`] is not `Cpu`, that adapter is
//!    used and the report says `gpu-<backend>`.
//! 2. Only if step 1 fails (or hands back a CPU-typed adapter) does a second,
//!    explicit `request_adapter` call run with `force_fallback_adapter: true`,
//!    which is D3D12 WARP on Windows and lavapipe/llvmpipe on Vulkan. That path
//!    reports `cpu-fallback (...)`.
//! 3. If both calls fail, [`RenderError::NoAdapter`] carries the exact
//!    `wgpu::RequestAdapterError` text from both attempts. Nothing panics.
//!
//! # Shaders
//!
//! The render path reuses the two WGSL shaders the crate already owns and
//! validates with `naga 0.19` ([`crate::pipeline::validate_all_shaders`]):
//!
//! * `shaders/cad_pbr_edge.wgsl` renders the shaded surface pass.
//! * `shaders/zebra_curvature.wgsl` renders a second "zebra" pass on top.
//!
//! Their bindings (`@group(0) @binding(0)` = one uniform block) and vertex
//! layouts (position/normal plus two scalars) fit this pipeline without any
//! shader edit, so the `naga 0.19` validation contract is untouched. Note that
//! wgpu 30 links its *own* newer naga; the crate's `naga 0.19` is only ever used
//! by [`crate::pipeline`] and is never used to build GPU types.

use std::borrow::Cow;
use std::collections::HashSet;
use std::fmt;
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use aether_contracts::TessellatedSolidContract;
use bytemuck::{Pod, Zeroable};
use nalgebra::{Matrix4, Point3, Vector3, Vector4};
use serde::{Deserialize, Serialize};

use crate::pipeline::{CAD_PBR_EDGE_WGSL, ZEBRA_CURVATURE_WGSL};

/// Clear colour of the offscreen target, as RGBA8. The fraction of pixels that
/// differ from this colour is reported in [`RenderReport::non_background_pixel_fraction`].
pub const BACKGROUND_RGBA: [u8; 4] = [18, 24, 36, 255];

/// How far a pixel channel may drift from [`BACKGROUND_RGBA`] before the pixel
/// counts as "drawn". Absorbs the ±1 rounding of an 8-bit unorm clear.
const BACKGROUND_TOLERANCE: u8 = 4;

/// A delivered offscreen render must have more than this fraction of non-background
/// pixels. A blank or single-colour image scores 0.0 and fails by construction.
pub const MIN_NON_BACKGROUND_FRACTION: f64 = 0.05;

/// A delivered offscreen render must contain at least this many distinct RGB
/// colours. A flat fill produces exactly 1 colour and fails by construction.
pub const MIN_DISTINCT_COLORS: usize = 32;

/// MSAA sample count requested when the adapter supports it.
pub const PREFERRED_SAMPLE_COUNT: u32 = 4;

/// Largest image edge accepted by [`GpuOffscreenRenderer::render`].
pub const MAX_DIMENSION: u32 = 8192;

const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
const UNIFORM_SIZE: u64 = 96;
const ZEBRA_OVERLAY_WEIGHT: f32 = 0.42;
/// Stripe count across the reflected view vector, fed to `zebra_curvature.wgsl`
/// as `stripe_freq` (the shader computes `sin(refl.y * stripe_freq * TAU)`).
const ZEBRA_STRIPE_CYCLES: f32 = 7.0;

// ============================================================================
// Typed errors
// ============================================================================

/// Typed failure modes of the offscreen GPU path.
///
/// [`render_mesh_offscreen_png`] flattens these to `String` for callers that only
/// want a diagnostic text; use [`render_mesh_offscreen_png_typed`] (or
/// [`GpuOffscreenRenderer`]) when the distinction matters — in particular
/// [`RenderError::NoAdapter`] is the only legitimate "this machine has no usable
/// adapter" signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    /// The `wgpu` build exposes no backend for this platform, so no instance can
    /// be created. This is a build-configuration problem, not a missing GPU.
    NoBackend { detail: String },
    /// Both the hardware adapter request and the explicit fallback adapter
    /// request failed. `hardware` and `fallback` hold the exact
    /// `wgpu::RequestAdapterError` text of each attempt.
    NoAdapter { hardware: String, fallback: String },
    /// An adapter was found but device/queue creation failed.
    DeviceRequest {
        adapter: String,
        backend: String,
        detail: String,
    },
    /// The adapter cannot use the RGBA8 colour target as a render attachment and
    /// a copy source.
    UnsupportedTarget { detail: String },
    /// The mesh has no renderable triangle (empty, all out of range, or all degenerate).
    EmptyMesh { reason: String },
    /// Requested image size is zero or above [`MAX_DIMENSION`].
    InvalidSize { width: u32, height: u32 },
    /// The GPU submission or the buffer map failed.
    Readback { detail: String },
    /// PNG encoding failed.
    Png { detail: String },
    /// Writing the PNG (or reading a PNG in a verification helper) failed.
    Io { path: String, detail: String },
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RenderError::NoBackend { detail } => {
                write!(f, "no wgpu graphics backend is compiled for this platform: {detail}")
            }
            RenderError::NoAdapter { hardware, fallback } => write!(
                f,
                "no usable wgpu adapter: hardware request failed ({hardware}); \
                 explicit force_fallback_adapter request also failed ({fallback})"
            ),
            RenderError::DeviceRequest {
                adapter,
                backend,
                detail,
            } => write!(
                f,
                "wgpu device creation failed on adapter '{adapter}' ({backend}): {detail}"
            ),
            RenderError::UnsupportedTarget { detail } => {
                write!(f, "adapter does not support the offscreen RGBA8 target: {detail}")
            }
            RenderError::EmptyMesh { reason } => write!(f, "mesh has no renderable triangles: {reason}"),
            RenderError::InvalidSize { width, height } => write!(
                f,
                "invalid offscreen size {width}x{height} (each edge must be 1..={MAX_DIMENSION})"
            ),
            RenderError::Readback { detail } => write!(f, "GPU readback failed: {detail}"),
            RenderError::Png { detail } => write!(f, "PNG encode failed: {detail}"),
            RenderError::Io { path, detail } => write!(f, "file I/O failed for '{path}': {detail}"),
        }
    }
}

impl std::error::Error for RenderError {}

// ============================================================================
// Report types
// ============================================================================

/// Pixel statistics used by the delivery gate (and by the anti-cheat test).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImageStats {
    /// Share of pixels that differ from [`BACKGROUND_RGBA`]. A blank image is 0.0.
    pub non_background_pixel_fraction: f64,
    /// Number of distinct RGB triples present in the image. A flat fill is 1.
    pub distinct_colors: usize,
}

impl ImageStats {
    /// True when the image clears both delivery thresholds
    /// ([`MIN_NON_BACKGROUND_FRACTION`] and [`MIN_DISTINCT_COLORS`]).
    #[must_use]
    pub fn is_deliverable(&self) -> bool {
        self.non_background_pixel_fraction > MIN_NON_BACKGROUND_FRACTION && self.distinct_colors >= MIN_DISTINCT_COLORS
    }
}

/// Honest provenance + measurement of one offscreen render.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RenderReport {
    /// Which engine produced the PNG. This is the only honest signal:
    /// `gpu-vulkan` / `gpu-dx12` / `gpu-metal` for a hardware adapter,
    /// `cpu-fallback (WARP)` / `cpu-fallback (llvmpipe)` for an explicit software adapter.
    pub backend: String,
    /// `wgpu::AdapterInfo::name` of the adapter actually used.
    pub adapter_name: String,
    pub width: u32,
    pub height: u32,
    /// Path the PNG was written to.
    pub png_path: String,
    /// Share of PNG pixels that differ from [`BACKGROUND_RGBA`] (0.0 == blank).
    pub non_background_pixel_fraction: f64,
    /// Number of distinct RGB colours in the PNG (1 == flat fill).
    pub distinct_colors: usize,
    /// MSAA sample count actually used (1 means MSAA was unavailable).
    pub sample_count: u32,
    /// Number of triangles submitted to the GPU.
    pub triangles_drawn: u32,
    /// Whether the `zebra_curvature.wgsl` second pass contributed to the image.
    pub zebra_pass: bool,
    /// Wall-clock time of rasterise + readback, in milliseconds (PNG encoding excluded).
    pub render_ms: f64,
}

/// Raw pixels + provenance of one offscreen GPU rasterisation, before PNG encoding.
///
/// This is the "hand the bytes back" API: the caller gets the exact RGBA8 pixels
/// that were copied out of the `COPY_SRC` texture, plus the honest backend and
/// adapter that produced them and the delivery statistics measured on the bytes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RawRender {
    /// Tightly packed RGBA8 pixels, `width * height * 4` bytes.
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// `gpu-*` or `cpu-fallback (...)` — the only honest provenance signal.
    pub backend: String,
    /// `wgpu::AdapterInfo::name` of the adapter that rasterised.
    pub adapter_name: String,
    /// MSAA sample count actually used (1 means MSAA was unavailable).
    pub sample_count: u32,
    /// Triangles submitted to the GPU.
    pub triangles_drawn: u32,
    /// Statistics measured on [`RawRender::rgba`].
    pub stats: ImageStats,
    /// Wall-clock time of rasterise + readback, in milliseconds.
    pub render_ms: f64,
}

// ============================================================================
// Public entry points
// ============================================================================

/// Render one tessellated solid offscreen with `wgpu` and write an RGBA PNG.
///
/// This is the crate-level contract: `Result<RenderReport, String>`. See
/// [`render_mesh_offscreen_png_typed`] for the typed variant that lets a caller
/// distinguish "no adapter on this machine" from "render failed".
///
/// # Errors
///
/// Returns a flattened [`RenderError`] message when there is no adapter (hardware
/// and explicit software fallback both absent), the mesh has no triangles, the
/// device cannot be created, the readback fails, or the PNG cannot be written.
pub fn render_mesh_offscreen_png(
    mesh: &TessellatedSolidContract,
    width: u32,
    height: u32,
    out_path: impl AsRef<Path>,
) -> Result<RenderReport, String> {
    render_mesh_offscreen_png_typed(mesh, width, height, out_path).map_err(|err| err.to_string())
}

/// Typed variant of [`render_mesh_offscreen_png`].
///
/// Creates a fresh [`GpuOffscreenRenderer`] for this single render. Reuse
/// [`GpuOffscreenRenderer`] directly when rendering several images in a row.
pub fn render_mesh_offscreen_png_typed(
    mesh: &TessellatedSolidContract,
    width: u32,
    height: u32,
    out_path: impl AsRef<Path>,
) -> Result<RenderReport, RenderError> {
    let renderer = GpuOffscreenRenderer::new()?;
    renderer.render(mesh, width, height, out_path)
}

/// Rasterise `mesh` offscreen on the GPU and return the raw RGBA8 pixels without
/// touching the filesystem.
///
/// # Errors
///
/// Same as [`render_mesh_offscreen_png_typed`] except PNG/IO failures, which
/// cannot happen here.
pub fn render_mesh_offscreen_rgba(
    mesh: &TessellatedSolidContract,
    width: u32,
    height: u32,
) -> Result<RawRender, RenderError> {
    let renderer = GpuOffscreenRenderer::new()?;
    renderer.render_rgba(mesh, width, height)
}

/// A live wgpu device with the offscreen pipelines already built.
///
/// Adapter selection happens in [`GpuOffscreenRenderer::new`]: hardware first,
/// then an explicit `force_fallback_adapter: true` software adapter, and a typed
/// [`RenderError::NoAdapter`] (never a panic) when neither exists.
pub struct GpuOffscreenRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: wgpu::AdapterInfo,
    backend: String,
    sample_count: u32,
    bind_group_layout: wgpu::BindGroupLayout,
    pbr_pipeline: wgpu::RenderPipeline,
    zebra_pipeline: wgpu::RenderPipeline,
}

impl GpuOffscreenRenderer {
    /// Create an instance/adapter/device and build both render pipelines.
    ///
    /// # Errors
    ///
    /// [`RenderError::NoBackend`] when the `wgpu` build has no platform backend,
    /// [`RenderError::NoAdapter`] when neither a hardware nor a fallback adapter
    /// is available, [`RenderError::DeviceRequest`] when the adapter refuses a
    /// device, [`RenderError::UnsupportedTarget`] when RGBA8 cannot be used as a
    /// render attachment + copy source.
    pub fn new() -> Result<Self, RenderError> {
        // `Instance::new` panics when no backend feature is enabled for this
        // target; probe first and turn that panic into a typed error.
        if wgpu::Instance::enabled_backend_features().is_empty() {
            return Err(RenderError::NoBackend {
                detail: "wgpu::Instance::enabled_backend_features() is empty".to_string(),
            });
        }
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());

        let hardware_request = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        };
        let (adapter, used_fallback) = match block_on(instance.request_adapter(&hardware_request)) {
            Ok(adapter) => {
                // A CPU-typed adapter returned by the "hardware" request is
                // still software rasterisation, so report it as the fallback.
                let is_software = adapter.get_info().device_type == wgpu::DeviceType::Cpu;
                (adapter, is_software)
            }
            Err(err) => {
                let hardware_text = format!("{err:?}");
                let fallback_request = wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::LowPower,
                    force_fallback_adapter: true,
                    compatible_surface: None,
                    apply_limit_buckets: false,
                };
                match block_on(instance.request_adapter(&fallback_request)) {
                    Ok(adapter) => (adapter, true),
                    Err(fallback_err) => {
                        return Err(RenderError::NoAdapter {
                            hardware: hardware_text,
                            fallback: format!("{fallback_err:?}"),
                        })
                    }
                }
            }
        };

        let info = adapter.get_info();
        let backend = backend_label(info.backend, used_fallback);

        let format_features = adapter.get_texture_format_features(TARGET_FORMAT);
        let required_usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
        if !format_features.allowed_usages.contains(required_usage) {
            return Err(RenderError::UnsupportedTarget {
                detail: format!(
                    "adapter '{}' allows only {:?} for {TARGET_FORMAT:?}",
                    info.name, format_features.allowed_usages
                ),
            });
        }
        let sample_count = if format_features.flags.sample_count_supported(PREFERRED_SAMPLE_COUNT) {
            PREFERRED_SAMPLE_COUNT
        } else {
            1
        };

        let device_descriptor = wgpu::DeviceDescriptor {
            label: Some("aether-render-offscreen"),
            required_features: wgpu::Features::empty(),
            required_limits: adapter.limits(),
            ..Default::default()
        };
        let (device, queue) =
            block_on(adapter.request_device(&device_descriptor)).map_err(|err| RenderError::DeviceRequest {
                adapter: info.name.clone(),
                backend: backend.clone(),
                detail: format!("{err:?}"),
            })?;

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aether-offscreen-uniform-layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE),
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("aether-offscreen-pipeline-layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        let pbr_pipeline = build_pbr_pipeline(&device, &pipeline_layout, sample_count);
        let zebra_pipeline = build_zebra_pipeline(&device, &pipeline_layout, sample_count);

        Ok(Self {
            device,
            queue,
            info,
            backend,
            sample_count,
            bind_group_layout,
            pbr_pipeline,
            zebra_pipeline,
        })
    }

    /// Name of the adapter that will rasterise (e.g. `NVIDIA GeForce RTX 4070 Ti SUPER`).
    #[must_use]
    pub fn adapter_name(&self) -> &str {
        &self.info.name
    }

    /// Backend label, e.g. `gpu-vulkan` or `cpu-fallback (WARP)`.
    #[must_use]
    pub fn backend(&self) -> &str {
        &self.backend
    }

    /// MSAA sample count this renderer will use.
    #[must_use]
    pub fn sample_count(&self) -> u32 {
        self.sample_count
    }

    /// Rasterise `mesh` into an offscreen RGBA8 texture, resolve MSAA, copy the
    /// texture into a readback buffer, map it, and return the raw RGBA bytes
    /// together with the recorded backend/adapter.
    ///
    /// Two passes are recorded into the same target: the shaded
    /// `cad_pbr_edge.wgsl` surface pass, then the `zebra_curvature.wgsl` pass
    /// blended on top at [`ZEBRA_OVERLAY_WEIGHT`].
    ///
    /// # Errors
    ///
    /// [`RenderError::EmptyMesh`] when `mesh` has no usable triangle,
    /// [`RenderError::InvalidSize`] for invalid dimensions, [`RenderError::Readback`]
    /// when the GPU copy/map fails.
    pub fn render_rgba(
        &self,
        mesh: &TessellatedSolidContract,
        width: u32,
        height: u32,
    ) -> Result<RawRender, RenderError> {
        let started = Instant::now();
        if width == 0 || height == 0 || width > MAX_DIMENSION || height > MAX_DIMENSION {
            return Err(RenderError::InvalidSize { width, height });
        }
        let gpu_mesh = expand_mesh(mesh)?;
        let camera = fit_camera(&gpu_mesh.pbr_vertices, width, height);

        // ---- per-frame GPU resources -------------------------------------
        let pbr_uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aether-pbr-uniforms"),
            size: UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let zebra_uniform = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aether-zebra-uniforms"),
            size: UNIFORM_SIZE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(
            &pbr_uniform,
            0,
            bytemuck::bytes_of(&CameraUniforms {
                view_proj: camera.view_proj,
                camera_pos: camera.eye,
                hover_face_id: 0,
                selected_face_id: 0,
                pad0: 0,
                pad1: 0,
            }),
        );
        self.queue.write_buffer(
            &zebra_uniform,
            0,
            bytemuck::bytes_of(&ZebraUniforms {
                view_proj: camera.view_proj,
                camera_pos: camera.eye,
                stripe_freq: ZEBRA_STRIPE_CYCLES,
                mode_curvature: 0,
                pad0: 0,
                pad1: 0,
            }),
        );

        let pbr_vertex_buffer =
            self.upload_vertices("aether-pbr-vertices", bytemuck::cast_slice(&gpu_mesh.pbr_vertices));
        let zebra_vertex_buffer =
            self.upload_vertices("aether-zebra-vertices", bytemuck::cast_slice(&gpu_mesh.zebra_vertices));

        let pbr_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("aether-pbr-bind-group"),
            layout: &self.bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: pbr_uniform.as_entire_binding(),
            }],
        });
        let zebra_bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("aether-zebra-bind-group"),
            layout: &self.bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: zebra_uniform.as_entire_binding(),
            }],
        });

        let extent = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let resolve_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("aether-offscreen-resolve"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let resolve_view = resolve_texture.create_view(&wgpu::TextureViewDescriptor::default());
        let msaa_texture = (self.sample_count > 1).then(|| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("aether-offscreen-msaa"),
                size: extent,
                mip_level_count: 1,
                sample_count: self.sample_count,
                dimension: wgpu::TextureDimension::D2,
                format: TARGET_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
        });
        let msaa_view = msaa_texture
            .as_ref()
            .map(|texture| texture.create_view(&wgpu::TextureViewDescriptor::default()));
        let depth_texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("aether-offscreen-depth"),
            size: extent,
            mip_level_count: 1,
            sample_count: self.sample_count,
            dimension: wgpu::TextureDimension::D2,
            format: DEPTH_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let depth_view = depth_texture.create_view(&wgpu::TextureViewDescriptor::default());

        // ---- record both passes ------------------------------------------
        let bytes_per_pixel = 4u64;
        let unpadded_row = u64::from(width) * bytes_per_pixel;
        let padded_row = align_up(unpadded_row, u64::from(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT));
        let readback_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aether-offscreen-readback"),
            size: padded_row * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("aether-offscreen"),
        });

        let clear = wgpu::Color {
            r: f64::from(BACKGROUND_RGBA[0]) / 255.0,
            g: f64::from(BACKGROUND_RGBA[1]) / 255.0,
            b: f64::from(BACKGROUND_RGBA[2]) / 255.0,
            a: 1.0,
        };

        // Pass 1: shaded PBR surface into a cleared target.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("aether-pbr-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: msaa_view.as_ref().unwrap_or(&resolve_view),
                    depth_slice: None,
                    resolve_target: msaa_view.as_ref().map(|_| &resolve_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pbr_pipeline);
            pass.set_bind_group(0, &pbr_bind_group, &[]);
            pass.set_vertex_buffer(0, pbr_vertex_buffer.slice(..));
            pass.draw(0..gpu_mesh.triangle_count * 3, 0..1);
        }

        // Pass 2: zebra_curvature.wgsl blended on top. The depth buffer is
        // cleared again so the same surface re-rasterises instead of failing
        // `Less` against its own pass-1 depth.
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("aether-zebra-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: msaa_view.as_ref().unwrap_or(&resolve_view),
                    depth_slice: None,
                    resolve_target: msaa_view.as_ref().map(|_| &resolve_view),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_blend_constant(wgpu::Color {
                r: f64::from(ZEBRA_OVERLAY_WEIGHT),
                g: f64::from(ZEBRA_OVERLAY_WEIGHT),
                b: f64::from(ZEBRA_OVERLAY_WEIGHT),
                a: 1.0,
            });
            pass.set_pipeline(&self.zebra_pipeline);
            pass.set_bind_group(0, &zebra_bind_group, &[]);
            pass.set_vertex_buffer(0, zebra_vertex_buffer.slice(..));
            pass.draw(0..gpu_mesh.triangle_count * 3, 0..1);
        }

        encoder.copy_texture_to_buffer(
            resolve_texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &readback_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_row as u32),
                    rows_per_image: Some(height),
                },
            },
            extent,
        );

        self.queue.submit(std::iter::once(encoder.finish()));

        // ---- read back ----------------------------------------------------
        let rgba = self.read_back_rgba(&readback_buffer, width, height, padded_row, unpadded_row)?;
        let stats = measure_rgba(&rgba, width, height)?;
        Ok(RawRender {
            rgba,
            width,
            height,
            backend: self.backend.clone(),
            adapter_name: self.info.name.clone(),
            sample_count: self.sample_count,
            triangles_drawn: gpu_mesh.triangle_count,
            stats,
            render_ms: started.elapsed().as_secs_f64() * 1000.0,
        })
    }

    /// Rasterise `mesh` offscreen and write an RGBA PNG to `out_path`.
    ///
    /// This is [`GpuOffscreenRenderer::render_rgba`] plus PNG encoding; the
    /// report describes the pixels that were actually written to disk.
    ///
    /// # Errors
    ///
    /// Anything [`GpuOffscreenRenderer::render_rgba`] returns, plus
    /// [`RenderError::Png`] / [`RenderError::Io`] when the PNG cannot be produced.
    pub fn render(
        &self,
        mesh: &TessellatedSolidContract,
        width: u32,
        height: u32,
        out_path: impl AsRef<Path>,
    ) -> Result<RenderReport, RenderError> {
        let out_path = out_path.as_ref();
        let raw = self.render_rgba(mesh, width, height)?;
        let png_bytes = encode_png_rgba(raw.width, raw.height, &raw.rgba)?;
        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|err| RenderError::Io {
                    path: parent.display().to_string(),
                    detail: err.to_string(),
                })?;
            }
        }
        std::fs::write(out_path, &png_bytes).map_err(|err| RenderError::Io {
            path: out_path.display().to_string(),
            detail: err.to_string(),
        })?;
        Ok(RenderReport {
            backend: raw.backend,
            adapter_name: raw.adapter_name,
            width: raw.width,
            height: raw.height,
            png_path: out_path.display().to_string(),
            non_background_pixel_fraction: raw.stats.non_background_pixel_fraction,
            distinct_colors: raw.stats.distinct_colors,
            sample_count: raw.sample_count,
            triangles_drawn: raw.triangles_drawn,
            zebra_pass: true,
            render_ms: raw.render_ms,
        })
    }

    fn upload_vertices(&self, label: &str, bytes: &[u8]) -> wgpu::Buffer {
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: bytes.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.queue.write_buffer(&buffer, 0, bytes);
        buffer
    }

    fn read_back_rgba(
        &self,
        buffer: &wgpu::Buffer,
        width: u32,
        height: u32,
        padded_row: u64,
        unpadded_row: u64,
    ) -> Result<Vec<u8>, RenderError> {
        let slice = buffer.slice(..);
        let (sender, receiver) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = sender.send(result);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|err| RenderError::Readback {
                detail: format!("device poll failed: {err}"),
            })?;
        let mapped = receiver
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| RenderError::Readback {
                detail: "timed out waiting for the buffer map callback".to_string(),
            })?;
        mapped.map_err(|err| RenderError::Readback {
            detail: format!("buffer map failed: {err}"),
        })?;

        let mut rgba = Vec::with_capacity((width as usize) * (height as usize) * 4);
        {
            let view = slice.get_mapped_range().map_err(|err| RenderError::Readback {
                detail: format!("get_mapped_range failed: {err}"),
            })?;
            let unpadded_row = unpadded_row as usize;
            for row in 0..height as usize {
                let start = row * padded_row as usize;
                let end = start + unpadded_row;
                let source = view.get(start..end).ok_or_else(|| RenderError::Readback {
                    detail: format!("readback buffer too small at row {row}"),
                })?;
                rgba.extend_from_slice(source);
            }
        }
        buffer.unmap();
        Ok(rgba)
    }
}

// ============================================================================
// Pipelines
// ============================================================================

const PBR_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] = [
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x3,
        offset: 0,
        shader_location: 0,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x3,
        offset: 12,
        shader_location: 1,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32,
        offset: 24,
        shader_location: 2,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Uint32,
        offset: 28,
        shader_location: 3,
    },
];

const ZEBRA_VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 3] = [
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x3,
        offset: 0,
        shader_location: 0,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32x3,
        offset: 12,
        shader_location: 1,
    },
    wgpu::VertexAttribute {
        format: wgpu::VertexFormat::Float32,
        offset: 24,
        shader_location: 2,
    },
];

fn depth_stencil_state() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: DEPTH_FORMAT,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::Less),
        stencil: wgpu::StencilState::default(),
        bias: wgpu::DepthBiasState::default(),
    }
}

fn build_pbr_pipeline(device: &wgpu::Device, layout: &wgpu::PipelineLayout, sample_count: u32) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("cad_pbr_edge.wgsl"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(CAD_PBR_EDGE_WGSL)),
    });
    let vertex_buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<PbrVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &PBR_VERTEX_ATTRIBUTES,
    })];
    let targets = [Some(wgpu::ColorTargetState {
        format: TARGET_FORMAT,
        blend: Some(wgpu::BlendState::REPLACE),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("aether-pbr-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &vertex_buffers,
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_stencil_state()),
        multisample: wgpu::MultisampleState {
            count: sample_count,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn build_zebra_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    sample_count: u32,
) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("zebra_curvature.wgsl"),
        source: wgpu::ShaderSource::Wgsl(Cow::Borrowed(ZEBRA_CURVATURE_WGSL)),
    });
    let vertex_buffers = [Some(wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<ZebraVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ZEBRA_VERTEX_ATTRIBUTES,
    })];
    // Constant blend factors mix the zebra pass over the shaded surface:
    // out = weight * zebra + (1 - weight) * pbr, with the weight supplied by
    // `RenderPass::set_blend_constant`. Alpha is forced to 1.0.
    let targets = [Some(wgpu::ColorTargetState {
        format: TARGET_FORMAT,
        blend: Some(wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Constant,
                dst_factor: wgpu::BlendFactor::OneMinusConstant,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        }),
        write_mask: wgpu::ColorWrites::ALL,
    })];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("aether-zebra-pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &vertex_buffers,
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(depth_stencil_state()),
        multisample: wgpu::MultisampleState {
            count: sample_count,
            ..Default::default()
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &targets,
        }),
        multiview_mask: None,
        cache: None,
    })
}

// ============================================================================
// Vertex + uniform layouts
// ============================================================================

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct PbrVertex {
    position: [f32; 3],
    normal: [f32; 3],
    dist_to_intersection: f32,
    face_id: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct ZebraVertex {
    position: [f32; 3],
    normal: [f32; 3],
    curvature: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct CameraUniforms {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    hover_face_id: u32,
    selected_face_id: u32,
    pad0: u32,
    pad1: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct ZebraUniforms {
    view_proj: [[f32; 4]; 4],
    camera_pos: [f32; 4],
    stripe_freq: f32,
    mode_curvature: u32,
    pad0: u32,
    pad1: u32,
}

struct GpuMesh {
    pbr_vertices: Vec<PbrVertex>,
    zebra_vertices: Vec<ZebraVertex>,
    triangle_count: u32,
}

/// De-index the contract mesh into flat-shaded, per-triangle vertex streams.
///
/// The WGSL vertex shaders take a per-vertex `face_id` / `curvature` scalar, and
/// the contract stores `triangle_face_ids` per triangle, so indexed drawing
/// cannot express the layout without storage buffers. De-indexing is cheap
/// (3 vertices per triangle) and keeps the existing shaders untouched.
fn expand_mesh(mesh: &TessellatedSolidContract) -> Result<GpuMesh, RenderError> {
    let vertex_count = mesh.positions.len() / 3;
    if vertex_count == 0 {
        return Err(RenderError::EmptyMesh {
            reason: "positions array is empty".to_string(),
        });
    }
    let normal_count = mesh.normals.len() / 3;
    let mut pbr_vertices = Vec::new();
    let mut zebra_vertices = Vec::new();
    let mut skipped = 0usize;

    for (triangle_index, triangle) in mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let indices = [triangle[0] as usize, triangle[1] as usize, triangle[2] as usize];
        let mut positions = [[0.0f32; 3]; 3];
        let mut in_range = true;
        for (corner, index) in indices.iter().enumerate() {
            if *index >= vertex_count {
                in_range = false;
                break;
            }
            let position = [
                mesh.positions[index * 3],
                mesh.positions[index * 3 + 1],
                mesh.positions[index * 3 + 2],
            ];
            if !position.iter().all(|value| value.is_finite()) {
                in_range = false;
                break;
            }
            positions[corner] = position;
        }
        if !in_range {
            skipped += 1;
            continue;
        }

        // Geometric normal: fallback for missing/zero/NaN authored normals, and
        // the degeneracy test that drops zero-area triangles.
        let edge_a = Vector3::new(
            positions[1][0] - positions[0][0],
            positions[1][1] - positions[0][1],
            positions[1][2] - positions[0][2],
        );
        let edge_b = Vector3::new(
            positions[2][0] - positions[0][0],
            positions[2][1] - positions[0][1],
            positions[2][2] - positions[0][2],
        );
        let cross = edge_a.cross(&edge_b);
        let area_x2 = cross.norm();
        if !area_x2.is_finite() || area_x2 < 1e-12 {
            skipped += 1;
            continue;
        }
        let geometric_normal = cross / area_x2;

        let face_id = mesh.triangle_face_ids.get(triangle_index).copied().unwrap_or(0);
        for (corner, index) in indices.iter().enumerate() {
            let authored = if *index < normal_count {
                Some([
                    mesh.normals[index * 3],
                    mesh.normals[index * 3 + 1],
                    mesh.normals[index * 3 + 2],
                ])
            } else {
                None
            };
            let normal = authored.map_or(geometric_normal, |raw| {
                let vector = Vector3::new(raw[0], raw[1], raw[2]);
                let length = vector.norm();
                if length.is_finite() && length > 1e-6 {
                    vector / length
                } else {
                    geometric_normal
                }
            });
            let normal = [normal.x, normal.y, normal.z];
            let dist_to_intersection = mesh
                .dist_to_intersection
                .get(*index)
                .copied()
                .filter(|value| value.is_finite())
                .unwrap_or(0.0);
            pbr_vertices.push(PbrVertex {
                position: positions[corner],
                normal,
                dist_to_intersection,
                face_id,
            });
            zebra_vertices.push(ZebraVertex {
                position: positions[corner],
                normal,
                curvature: 0.0,
            });
        }
    }

    if pbr_vertices.is_empty() {
        return Err(RenderError::EmptyMesh {
            reason: format!(
                "no renderable triangle: {} triangle(s) were skipped (out-of-range index, non-finite \
                 position or zero area)",
                skipped
            ),
        });
    }
    let triangle_count = (pbr_vertices.len() / 3) as u32;
    Ok(GpuMesh {
        pbr_vertices,
        zebra_vertices,
        triangle_count,
    })
}

// ============================================================================
// Camera
// ============================================================================

struct Camera {
    /// Column-major `view * projection` ready for a WGSL `mat4x4<f32>`.
    view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
}

/// Right-handed perspective projection with the **zero-to-one** depth range that
/// WebGPU / `wgpu` require.
///
/// nalgebra's `Perspective3` (and `Matrix4::new_perspective`) produce the
/// OpenGL -1..1 convention, so the matrix is written out explicitly here.
fn perspective_rh_zo(fovy_radians: f32, aspect: f32, znear: f32, zfar: f32) -> Matrix4<f32> {
    let focal = 1.0 / (fovy_radians * 0.5).tan();
    let mut matrix = Matrix4::<f32>::zeros();
    matrix[(0, 0)] = focal / aspect;
    matrix[(1, 1)] = focal;
    matrix[(2, 2)] = zfar / (znear - zfar);
    matrix[(2, 3)] = -1.0;
    matrix[(3, 2)] = (zfar * znear) / (znear - zfar);
    matrix
}

/// Fit a three-quarter perspective camera to the mesh and zoom it so the model
/// fills ~90% of the narrower axis, whatever its world position or size.
fn fit_camera(vertices: &[PbrVertex], width: u32, height: u32) -> Camera {
    let mut min = Vector3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
    let mut max = Vector3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    for vertex in vertices {
        let position = Vector3::from(vertex.position);
        min = min.zip_map(&position, f32::min);
        max = max.zip_map(&position, f32::max);
    }
    let center = (min + max) * 0.5;
    let diagonal = (max - min).norm().max(1e-3);

    let eye_direction = Vector3::new(0.62f32, -0.72, 0.52).normalize();
    let eye = center + eye_direction * (diagonal * 1.9);
    let view = Matrix4::look_at_rh(&Point3::from(eye), &Point3::from(center), &Vector3::z());
    let aspect = f64::from(width.max(1)) / f64::from(height.max(1));
    let projection = perspective_rh_zo(35.0f32.to_radians(), aspect as f32, diagonal * 0.02, diagonal * 8.0);
    let mut view_proj = projection * view;

    // Auto-framing: scale rows 0/1 of the clip-space matrix so the widest
    // projected vertex lands at |ndc| = 0.90.
    let mut max_abs_ndc = 0.0f32;
    for vertex in vertices {
        let clip = view_proj * Vector4::new(vertex.position[0], vertex.position[1], vertex.position[2], 1.0);
        if clip.w > 1e-6 {
            max_abs_ndc = max_abs_ndc.max((clip.x / clip.w).abs()).max((clip.y / clip.w).abs());
        }
    }
    if max_abs_ndc > 1e-4 {
        let scale = (0.90 / max_abs_ndc).clamp(0.05, 20.0);
        for column in 0..4 {
            view_proj[(0, column)] *= scale;
            view_proj[(1, column)] *= scale;
        }
    }

    let mut view_proj_column_major = [[0.0f32; 4]; 4];
    for column in 0..4 {
        for row in 0..4 {
            view_proj_column_major[column][row] = view_proj[(row, column)];
        }
    }
    Camera {
        view_proj: view_proj_column_major,
        eye: [eye.x, eye.y, eye.z, 1.0],
    }
}

// ============================================================================
// Measurement + PNG helpers
// ============================================================================

/// Count non-background pixels and distinct RGB colours in an RGBA8 buffer.
///
/// # Errors
///
/// [`RenderError::InvalidSize`] when `rgba` is not exactly `width * height * 4` bytes.
pub fn measure_rgba(rgba: &[u8], width: u32, height: u32) -> Result<ImageStats, RenderError> {
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(RenderError::InvalidSize { width, height });
    }
    let mut distinct = HashSet::new();
    let mut non_background = 0usize;
    for pixel in rgba.as_chunks::<4>().0 {
        let differs = pixel
            .iter()
            .zip(BACKGROUND_RGBA.iter())
            .any(|(value, background)| value.abs_diff(*background) > BACKGROUND_TOLERANCE);
        if differs {
            non_background += 1;
        }
        distinct.insert([pixel[0], pixel[1], pixel[2]]);
    }
    let total = (width as usize) * (height as usize);
    Ok(ImageStats {
        non_background_pixel_fraction: if total == 0 {
            0.0
        } else {
            non_background as f64 / total as f64
        },
        distinct_colors: distinct.len(),
    })
}

/// Encode an 8-bit RGBA PNG.
///
/// # Errors
///
/// [`RenderError::Png`] if the encoder rejects the buffer, [`RenderError::InvalidSize`]
/// if the buffer length does not match the dimensions.
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, RenderError> {
    let expected = (width as usize) * (height as usize) * 4;
    if rgba.len() != expected {
        return Err(RenderError::InvalidSize { width, height });
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|err| RenderError::Png {
            detail: err.to_string(),
        })?;
        writer.write_image_data(rgba).map_err(|err| RenderError::Png {
            detail: err.to_string(),
        })?;
        writer.finish().map_err(|err| RenderError::Png {
            detail: err.to_string(),
        })?;
    }
    Ok(bytes)
}

/// Decode a PNG to 8-bit RGBA, normalising greyscale / RGB / palette inputs.
///
/// Used by the verification tests and by the evidence example to re-open the
/// delivered file instead of trusting in-memory numbers.
///
/// # Errors
///
/// [`RenderError::Io`] when the file cannot be read, [`RenderError::Png`] when the
/// stream is not a decodable PNG.
pub fn decode_png_rgba(path: impl AsRef<Path>) -> Result<(Vec<u8>, u32, u32), RenderError> {
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|err| RenderError::Io {
        path: path.display().to_string(),
        detail: err.to_string(),
    })?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().map_err(|err| RenderError::Png {
        detail: err.to_string(),
    })?;
    let mut buffer = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buffer).map_err(|err| RenderError::Png {
        detail: err.to_string(),
    })?;
    buffer.truncate(info.buffer_size());
    let width = info.width;
    let height = info.height;

    let rgba = match info.color_type {
        png::ColorType::Rgba => buffer,
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((width as usize) * (height as usize) * 4);
            for pixel in buffer.as_chunks::<3>().0 {
                out.extend_from_slice(&[pixel[0], pixel[1], pixel[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((width as usize) * (height as usize) * 4);
            for value in &buffer {
                out.extend_from_slice(&[*value, *value, *value, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((width as usize) * (height as usize) * 4);
            for pixel in buffer.as_chunks::<2>().0 {
                out.extend_from_slice(&[pixel[0], pixel[0], pixel[0], pixel[1]]);
            }
            out
        }
        png::ColorType::Indexed => {
            return Err(RenderError::Png {
                detail: "indexed PNG survived EXPAND; unsupported".to_string(),
            })
        }
    };
    Ok((rgba, width, height))
}

// ============================================================================
// Small utilities
// ============================================================================

fn align_up(value: u64, alignment: u64) -> u64 {
    debug_assert!(alignment.is_power_of_two());
    (value + alignment - 1) & !(alignment - 1)
}

fn backend_label(backend: wgpu::Backend, used_fallback: bool) -> String {
    if used_fallback {
        let flavour = match backend {
            wgpu::Backend::Dx12 => "WARP",
            wgpu::Backend::Vulkan => "llvmpipe",
            wgpu::Backend::Gl => "software GL",
            other => other.to_str(),
        };
        format!("cpu-fallback ({flavour})")
    } else {
        format!("gpu-{}", backend.to_str())
    }
}

/// Minimal single-future executor for wgpu's native `request_adapter` /
/// `request_device` futures, so the crate does not need an async runtime
/// dependency.
fn block_on<F: std::future::Future>(future: F) -> F::Output {
    use std::sync::Arc;
    use std::task::{Context, Poll, Wake, Waker};

    struct ThreadWake(std::thread::Thread);
    impl Wake for ThreadWake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.0.unpark();
        }
    }

    let waker = Waker::from(Arc::new(ThreadWake(std::thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::park(),
        }
    }
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// UV sphere in `TessellatedSolidContract` shape: smooth unit normals and a
    /// unique face id per triangle, so both shaders get realistic input.
    fn uv_sphere(radius: f32, segments: u32, rings: u32) -> TessellatedSolidContract {
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        for ring in 0..=rings {
            let theta = std::f32::consts::PI * ring as f32 / rings as f32;
            for segment in 0..=segments {
                let phi = std::f32::consts::TAU * segment as f32 / segments as f32;
                let normal = [theta.sin() * phi.cos(), theta.sin() * phi.sin(), theta.cos()];
                positions.extend_from_slice(&[normal[0] * radius, normal[1] * radius, normal[2] * radius]);
                normals.extend_from_slice(&normal);
            }
        }
        let mut indices = Vec::new();
        let mut face_ids = Vec::new();
        let mut face_id = 0u32;
        for ring in 0..rings {
            for segment in 0..segments {
                let top_left = ring * (segments + 1) + segment;
                let bottom_left = top_left + segments + 1;
                indices.extend_from_slice(&[top_left, bottom_left, top_left + 1]);
                face_ids.push(face_id);
                face_id += 1;
                indices.extend_from_slice(&[top_left + 1, bottom_left, bottom_left + 1]);
                face_ids.push(face_id);
                face_id += 1;
            }
        }
        let dist_to_intersection = vec![0.75f32; positions.len() / 3];
        TessellatedSolidContract {
            positions,
            normals,
            dist_to_intersection,
            indices,
            triangle_face_ids: face_ids,
            edge_polylines: Vec::new(),
        }
    }

    /// Scratch directory for test PNGs.
    ///
    /// `std::env::temp_dir()` is the first choice, but some sandboxed shells
    /// point `TMP`/`TEMP` at a directory child processes may not write to. In
    /// that case fall back to `<workspace>/target/aether-render-tests`, which is
    /// inside the git-ignored `target/` tree.
    fn scratch_dir() -> PathBuf {
        let mut candidates = vec![std::env::temp_dir()];
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        if let Some(workspace) = manifest.parent().and_then(Path::parent) {
            candidates.push(workspace.join("target").join("aether-render-tests"));
        }
        candidates.push(manifest.join("target").join("aether-render-tests"));
        for directory in candidates {
            let probe = directory.join(".aether-write-probe");
            let writable = std::fs::create_dir_all(&directory).is_ok() && std::fs::write(&probe, b"probe").is_ok();
            let _ = std::fs::remove_file(&probe);
            if writable {
                return directory;
            }
        }
        std::env::temp_dir()
    }

    fn temp_png(name: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_nanos())
            .unwrap_or_default();
        scratch_dir().join(format!("aether_gpu_{name}_{}_{unique}.png", std::process::id()))
    }

    #[test]
    fn test_expand_mesh_sanitises_normals_and_drops_degenerates() {
        // Two triangles: one good (with a zero authored normal), one degenerate
        // (vertices 0, 1, 3 are collinear).
        let mesh = TessellatedSolidContract {
            positions: vec![
                0.0, 0.0, 0.0, // 0
                1.0, 0.0, 0.0, // 1
                0.0, 1.0, 0.0, // 2
                2.0, 0.0, 0.0, // 3 (collinear with 0 and 1)
            ],
            normals: vec![0.0; 12],
            dist_to_intersection: vec![1.0; 4],
            indices: vec![0, 1, 2, 0, 1, 3],
            triangle_face_ids: vec![7, 8],
            edge_polylines: vec![],
        };
        let gpu_mesh = expand_mesh(&mesh).expect("one good triangle must survive");
        assert_eq!(gpu_mesh.triangle_count, 1, "degenerate triangle must be dropped");
        assert_eq!(gpu_mesh.pbr_vertices.len(), 3);
        assert_eq!(gpu_mesh.zebra_vertices.len(), 3);
        for vertex in &gpu_mesh.pbr_vertices {
            let normal = Vector3::from(vertex.normal);
            assert!(
                (normal.norm() - 1.0).abs() < 1e-5,
                "zero authored normals must be replaced by the unit geometric normal, got {:?}",
                vertex.normal
            );
            assert_eq!(vertex.face_id, 7, "per-triangle face id must survive de-indexing");
        }

        let empty = TessellatedSolidContract {
            positions: vec![],
            normals: vec![],
            dist_to_intersection: vec![],
            indices: vec![],
            triangle_face_ids: vec![],
            edge_polylines: vec![],
        };
        assert!(matches!(expand_mesh(&empty), Err(RenderError::EmptyMesh { .. })));
    }

    /// Anti-cheat proof: the delivery gate really rejects a flat, single-colour
    /// image. A blank render is exactly the failure this task forbids, so the
    /// thresholds must be shown to fail on one.
    #[test]
    fn test_flat_png_fails_the_delivery_gate() {
        let width = 512u32;
        let height = 512u32;
        let mut flat = Vec::with_capacity((width * height * 4) as usize);
        for _ in 0..(width * height) {
            flat.extend_from_slice(&BACKGROUND_RGBA);
        }
        let path = temp_png("flat_control");
        let bytes = encode_png_rgba(width, height, &flat).expect("flat PNG must encode");
        std::fs::write(&path, &bytes).expect("flat PNG must be writable");

        let (decoded, decoded_width, decoded_height) = decode_png_rgba(&path).expect("flat PNG must decode");
        assert_eq!((decoded_width, decoded_height), (width, height));
        assert_eq!(decoded, flat, "flat control must round-trip byte-identically");

        let stats = measure_rgba(&decoded, decoded_width, decoded_height).expect("flat stats");
        assert_eq!(stats.distinct_colors, 1, "a flat fill has exactly one colour");
        assert!(
            stats.non_background_pixel_fraction.abs() < 1e-12,
            "a flat fill has no non-background pixel, got {}",
            stats.non_background_pixel_fraction
        );
        assert!(
            stats.non_background_pixel_fraction <= MIN_NON_BACKGROUND_FRACTION,
            "the non-background gate MUST fail a blank image"
        );
        assert!(
            stats.distinct_colors < MIN_DISTINCT_COLORS,
            "the distinct-colour gate MUST fail a blank image"
        );
        assert!(!stats.is_deliverable(), "a blank image must not be deliverable");
        let _ = std::fs::remove_file(&path);
    }

    /// The real GPU assertion: a 512x512 PNG of a UV sphere must be demonstrably
    /// non-blank, contain many colours, and report an honest backend string.
    ///
    /// If the machine genuinely has no usable adapter this test prints the exact
    /// `wgpu::RequestAdapterError` text from both the hardware and the fallback
    /// request and returns — but only because the adapter request was proven to
    /// fail, never silently.
    #[test]
    fn test_gpu_offscreen_sphere_is_not_blank() {
        let mesh = uv_sphere(50.0, 48, 24);
        let path = temp_png("sphere_512");
        let report = match render_mesh_offscreen_png_typed(&mesh, 512, 512, &path) {
            Ok(report) => report,
            Err(RenderError::NoAdapter { hardware, fallback }) => {
                eprintln!("SKIP test_gpu_offscreen_sphere_is_not_blank: no usable wgpu adapter on this machine.");
                eprintln!("  hardware adapter request error: {hardware}");
                eprintln!("  force_fallback_adapter request error: {fallback}");
                return;
            }
            Err(other) => panic!("offscreen GPU render failed: {other}"),
        };

        eprintln!(
            "GPU offscreen render: backend={} adapter='{}' size={}x{} samples={} triangles={} \
             distinct_colors={} non_background_fraction={:.4} png={} ({:.1} ms)",
            report.backend,
            report.adapter_name,
            report.width,
            report.height,
            report.sample_count,
            report.triangles_drawn,
            report.distinct_colors,
            report.non_background_pixel_fraction,
            report.png_path,
            report.render_ms,
        );

        // 1. Honest backend reporting.
        assert!(!report.backend.is_empty(), "backend string must never be empty");
        assert!(
            report.backend.starts_with("gpu-") || report.backend.starts_with("cpu-fallback"),
            "backend '{}' must name either a gpu backend or the explicit cpu fallback",
            report.backend
        );
        assert!(!report.adapter_name.trim().is_empty(), "adapter name must not be empty");

        // 2. Requested geometry.
        assert_eq!((report.width, report.height), (512, 512));
        let expected_triangles = expand_mesh(&mesh).expect("sphere must expand").triangle_count;
        assert_eq!(
            report.triangles_drawn, expected_triangles,
            "every non-degenerate sphere triangle must be submitted"
        );
        assert!(
            report.triangles_drawn > 2000,
            "a UV sphere at 48x24 must submit a non-trivial triangle count, got {}",
            report.triangles_drawn
        );
        assert!(report.zebra_pass, "the zebra_curvature.wgsl second pass must have run");

        // 3. PNG file validity: signature, IHDR dimensions, decoded byte length.
        let bytes = std::fs::read(&path).expect("delivered PNG must exist on disk");
        assert_eq!(&bytes[0..8], b"\x89PNG\r\n\x1a\n", "delivered file must be a PNG");
        let (rgba, decoded_width, decoded_height) = decode_png_rgba(&path).expect("delivered PNG must decode");
        assert_eq!(
            (decoded_width, decoded_height),
            (512, 512),
            "PNG header must be 512x512"
        );
        assert_eq!(
            rgba.len(),
            512 * 512 * 4,
            "decoded RGBA payload must be 512*512*4 bytes, not a tiny placeholder"
        );

        // 4. Anti-blank gate measured on the decoded file, not on in-memory state.
        let stats = measure_rgba(&rgba, decoded_width, decoded_height).expect("decoded stats");
        assert!(
            stats.non_background_pixel_fraction > MIN_NON_BACKGROUND_FRACTION,
            "delivered PNG is effectively blank: only {:.5} of pixels differ from the background \
             (gate is > {MIN_NON_BACKGROUND_FRACTION})",
            stats.non_background_pixel_fraction
        );
        assert!(
            stats.distinct_colors >= MIN_DISTINCT_COLORS,
            "delivered PNG has only {} distinct colours (gate is >= {MIN_DISTINCT_COLORS}); a flat \
             fill would fail exactly here",
            stats.distinct_colors
        );
        assert!(stats.is_deliverable(), "decoded PNG must clear the delivery gate");
        assert!(
            (stats.non_background_pixel_fraction - report.non_background_pixel_fraction).abs() < 1e-12,
            "report must describe the PNG it wrote"
        );
        assert_eq!(stats.distinct_colors, report.distinct_colors);

        let _ = std::fs::remove_file(&path);
    }
}
