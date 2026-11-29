use std::ffi::c_void;
use std::num::NonZeroIsize;
use std::time::Instant;

use egui::epaint::Primitive;
use egui::{ClippedPrimitive, TexturesDelta};
use egui_wgpu::wgpu;
use egui_wgpu::{Renderer as EguiWgpuRenderer, ScreenDescriptor};
use raw_window_handle::{
    RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle,
};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct GpuAdapterSummary {
    pub name: String,
    pub backend: String,
    pub device_type: String,
    pub driver: String,
    pub driver_info: String,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GpuPaintStats {
    pub triangles_total: usize,
    pub upload_ms: f64,
    pub encode_submit_ms: f64,
    pub present_ms: f64,
}

fn srgb_u8_to_linear_f64(c: u8) -> f64 {
    let s = c as f64 / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

fn clear_color_for_format(format: wgpu::TextureFormat, clear_rgb: u32) -> wgpu::Color {
    let r = ((clear_rgb >> 16) & 0xFF) as u8;
    let g = ((clear_rgb >> 8) & 0xFF) as u8;
    let b = (clear_rgb & 0xFF) as u8;
    if format.is_srgb() {
        wgpu::Color {
            r: srgb_u8_to_linear_f64(r),
            g: srgb_u8_to_linear_f64(g),
            b: srgb_u8_to_linear_f64(b),
            a: 1.0,
        }
    } else {
        wgpu::Color {
            r: r as f64 / 255.0,
            g: g as f64 / 255.0,
            b: b as f64 / 255.0,
            a: 1.0,
        }
    }
}

fn count_triangles(clipped_primitives: &[ClippedPrimitive]) -> usize {
    clipped_primitives
        .iter()
        .filter_map(|cp| match &cp.primitive {
            Primitive::Mesh(m) => Some(m.indices.len() / 3),
            Primitive::Callback(_) => None,
        })
        .sum()
}

fn create_instance_adapter_device(
    compatible_surface: Option<&wgpu::Surface<'_>>,
) -> Result<(wgpu::Instance, wgpu::Adapter, wgpu::Device, wgpu::Queue, GpuAdapterSummary), String> {
    let backends = if cfg!(target_os = "windows") {
        wgpu::Backends::DX12
    } else {
        wgpu::Backends::PRIMARY
    };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..Default::default()
    });

    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface,
        force_fallback_adapter: false,
    }))
    .ok_or_else(|| {
        "No DirectX 12 hardware GPU adapter found. y-storage requires a DirectX 12-capable GPU."
            .to_string()
    })?;

    let info = adapter.get_info();
    if info.device_type == wgpu::DeviceType::Cpu {
        return Err(format!(
            "Refusing CPU/software fallback adapter '{}' — hardware GPU required.",
            info.name
        ));
    }

    let summary = GpuAdapterSummary {
        name: info.name.clone(),
        backend: format!("{:?}", info.backend),
        device_type: format!("{:?}", info.device_type),
        driver: info.driver.clone(),
        driver_info: info.driver_info.clone(),
    };

    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: Some("y-storage-gpu-device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
        },
        None,
    ))
    .map_err(|e| format!("Failed to create GPU device on '{}': {e}", summary.name))?;

    Ok((instance, adapter, device, queue, summary))
}

/// Applies texture deltas, encodes and submits the egui render pass, and returns timings `(upload_ms, encode_submit_ms)`.
#[allow(clippy::too_many_arguments)]
fn encode_and_submit_egui_pass(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    egui_renderer: &mut EguiWgpuRenderer,
    target_view: &wgpu::TextureView,
    target_format: wgpu::TextureFormat,
    width: u32,
    height: u32,
    pixels_per_point: f32,
    clipped_primitives: &[ClippedPrimitive],
    textures_delta: &TexturesDelta,
    clear_rgb: u32,
    post_copy: Option<&wgpu::Buffer>,
    copy_target: Option<(&wgpu::Texture, u32)>,
) -> (f64, f64) {
    let t_upload = Instant::now();
    for (id, image_delta) in &textures_delta.set {
        egui_renderer.update_texture(device, queue, *id, image_delta);
    }
    let upload_ms = t_upload.elapsed().as_secs_f64() * 1000.0;

    let t_encode = Instant::now();
    let screen_desc = ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point,
    };
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("y-storage-egui-encoder"),
    });
    let user_cmds = egui_renderer.update_buffers(
        device,
        queue,
        &mut encoder,
        clipped_primitives,
        &screen_desc,
    );

    {
        let render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("y-storage-egui-pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(clear_color_for_format(target_format, clear_rgb)),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
        });
        egui_renderer.render(
            &mut render_pass.forget_lifetime(),
            clipped_primitives,
            &screen_desc,
        );
    }

    if let (Some(staging), Some((tex, padded_bpr))) = (post_copy, copy_target) {
        encoder.copy_texture_to_buffer(
            wgpu::ImageCopyTexture {
                texture: tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::ImageCopyBuffer {
                buffer: staging,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bpr),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
    }

    queue.submit(user_cmds.into_iter().chain(std::iter::once(encoder.finish())));
    let encode_submit_ms = t_encode.elapsed().as_secs_f64() * 1000.0;

    for id in &textures_delta.free {
        egui_renderer.free_texture(id);
    }
    (upload_ms, encode_submit_ms)
}

pub struct GpuWindowRenderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    egui_renderer: EguiWgpuRenderer,
    adapter_summary: GpuAdapterSummary,
    presented_size: Option<(u32, u32)>,
}

impl GpuWindowRenderer {
    pub fn new_for_hwnd(
        hwnd: *mut c_void,
        hinstance: *mut c_void,
        width: u32,
        height: u32,
        prefer_immediate: bool,
    ) -> Result<Self, String> {
        let hwnd_nz = NonZeroIsize::new(hwnd as isize)
            .ok_or_else(|| "Cannot create GPU surface for null HWND".to_string())?;
        let mut win_handle = Win32WindowHandle::new(hwnd_nz);
        win_handle.hinstance = NonZeroIsize::new(hinstance as isize);
        let raw_window_handle = RawWindowHandle::Win32(win_handle);
        let raw_display_handle = RawDisplayHandle::Windows(WindowsDisplayHandle::new());

        let backends = if cfg!(target_os = "windows") {
            wgpu::Backends::DX12
        } else {
            wgpu::Backends::PRIMARY
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle,
                raw_window_handle,
            })
        }
        .map_err(|e| format!("Failed to create DirectX 12 window surface: {e}"))?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
        }))
        .ok_or_else(|| {
            "No DirectX 12 hardware GPU adapter compatible with the window surface was found."
                .to_string()
        })?;

        let info = adapter.get_info();
        if info.device_type == wgpu::DeviceType::Cpu {
            return Err(format!(
                "Refusing CPU/software fallback adapter '{}' — hardware GPU required.",
                info.name
            ));
        }

        let adapter_summary = GpuAdapterSummary {
            name: info.name.clone(),
            backend: format!("{:?}", info.backend),
            device_type: format!("{:?}", info.device_type),
            driver: info.driver.clone(),
            driver_info: info.driver_info.clone(),
        };

        let (device, queue) = pollster::block_on(adapter.request_device(
            &wgpu::DeviceDescriptor {
                label: Some("y-storage-gpu-device"),
                required_features: wgpu::Features::empty(),
                required_limits: wgpu::Limits::default(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
            },
            None,
        ))
        .map_err(|e| format!("Failed to create GPU device on '{}': {e}", adapter_summary.name))?;

        let caps = surface.get_capabilities(&adapter);
        if caps.formats.is_empty() {
            return Err(format!(
                "Surface reported no supported swapchain formats on '{}'.",
                adapter_summary.name
            ));
        }

        // Prefer non-sRGB Bgra8Unorm / Rgba8Unorm so egui-wgpu writes exact gamma-space WT palette hexes.
        let surface_format = caps
            .formats
            .iter()
            .copied()
            .find(|f| *f == wgpu::TextureFormat::Bgra8Unorm)
            .or_else(|| {
                caps.formats
                    .iter()
                    .copied()
                    .find(|f| *f == wgpu::TextureFormat::Rgba8Unorm)
            })
            .or_else(|| caps.formats.iter().copied().find(|f| !f.is_srgb()))
            .unwrap_or(caps.formats[0]);

        let present_mode = if prefer_immediate {
            [
                wgpu::PresentMode::Immediate,
                wgpu::PresentMode::Mailbox,
                wgpu::PresentMode::Fifo,
            ]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(caps.present_modes[0])
        } else {
            [wgpu::PresentMode::Fifo, wgpu::PresentMode::AutoVsync]
                .into_iter()
                .find(|m| caps.present_modes.contains(m))
                .unwrap_or(caps.present_modes[0])
        };

        let alpha_mode = caps
            .alpha_modes
            .iter()
            .copied()
            .find(|m| *m == wgpu::CompositeAlphaMode::Opaque)
            .unwrap_or(caps.alpha_modes[0]);

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: surface_format,
            width: width.max(1),
            height: height.max(1),
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let egui_renderer = EguiWgpuRenderer::new(&device, surface_format, None, 1, false);

        Ok(Self {
            surface,
            device,
            queue,
            config,
            egui_renderer,
            adapter_summary,
            presented_size: None,
        })
    }

    pub fn adapter_summary(&self) -> &GpuAdapterSummary {
        &self.adapter_summary
    }

    pub fn has_presented_size(&self, w: usize, h: usize) -> bool {
        self.presented_size == Some((w as u32, h as u32))
    }

    pub fn render_frame(
        &mut self,
        width: u32,
        height: u32,
        pixels_per_point: f32,
        clipped_primitives: &[ClippedPrimitive],
        textures_delta: &TexturesDelta,
        clear_rgb: u32,
        mut stats_out: Option<&mut GpuPaintStats>,
    ) -> Result<(), String> {
        if width == 0 || height == 0 {
            return Ok(());
        }
        if self.config.width != width || self.config.height != height {
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
        }

        let frame = match self.surface.get_current_texture() {
            Ok(f) => f,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.config);
                match self.surface.get_current_texture() {
                    Ok(f) => f,
                    Err(wgpu::SurfaceError::Timeout) => return Ok(()),
                    Err(e) => return Err(format!("GPU swapchain reacquire failed: {e}")),
                }
            }
            Err(wgpu::SurfaceError::Timeout) => return Ok(()),
            Err(wgpu::SurfaceError::OutOfMemory) => {
                return Err("GPU out of memory acquiring swapchain image".to_string());
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let (upload_ms, encode_submit_ms) = encode_and_submit_egui_pass(
            &self.device,
            &self.queue,
            &mut self.egui_renderer,
            &view,
            self.config.format,
            width,
            height,
            pixels_per_point,
            clipped_primitives,
            textures_delta,
            clear_rgb,
            None,
            None,
        );

        let t_present = Instant::now();
        frame.present();
        let present_ms = t_present.elapsed().as_secs_f64() * 1000.0;
        self.presented_size = Some((width, height));

        if let Some(st) = stats_out.as_deref_mut() {
            st.triangles_total = count_triangles(clipped_primitives);
            st.upload_ms = upload_ms;
            st.encode_submit_ms = encode_submit_ms;
            st.present_ms = present_ms;
        }
        Ok(())
    }
}

pub struct GpuOffscreenRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    egui_renderer: EguiWgpuRenderer,
    #[cfg_attr(not(test), allow(dead_code))]
    adapter_summary: GpuAdapterSummary,
}

impl GpuOffscreenRenderer {
    pub fn new() -> Result<Self, String> {
        let (_instance, _adapter, device, queue, adapter_summary) =
            create_instance_adapter_device(None)?;
        let egui_renderer =
            EguiWgpuRenderer::new(&device, wgpu::TextureFormat::Bgra8Unorm, None, 1, false);
        Ok(Self {
            device,
            queue,
            egui_renderer,
            adapter_summary,
        })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn adapter_summary(&self) -> &GpuAdapterSummary {
        &self.adapter_summary
    }

    pub fn apply_textures(&mut self, delta: &TexturesDelta) {
        for (id, image_delta) in &delta.set {
            self.egui_renderer
                .update_texture(&self.device, &self.queue, *id, image_delta);
        }
    }

    pub fn free_textures(&mut self, delta: &TexturesDelta) {
        for id in &delta.free {
            self.egui_renderer.free_texture(id);
        }
    }

    pub fn render_to_bgra_u32(
        &mut self,
        width: u32,
        height: u32,
        pixels_per_point: f32,
        clipped_primitives: &[ClippedPrimitive],
        clear_rgb: u32,
    ) -> Result<Vec<u32>, String> {
        let w = width.max(1);
        let h = height.max(1);
        let format = wgpu::TextureFormat::Bgra8Unorm;
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("y-storage-offscreen-target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());

        let unpadded_bpr = w * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bpr = unpadded_bpr.div_ceil(align) * align;
        let staging = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("y-storage-offscreen-readback"),
            size: u64::from(padded_bpr) * u64::from(h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let empty_delta = TexturesDelta::default();
        encode_and_submit_egui_pass(
            &self.device,
            &self.queue,
            &mut self.egui_renderer,
            &view,
            format,
            w,
            h,
            pixels_per_point,
            clipped_primitives,
            &empty_delta,
            clear_rgb,
            Some(&staging),
            Some((&tex, padded_bpr)),
        );

        let slice = staging.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| format!("GPU readback channel failed: {e}"))?
            .map_err(|e| format!("GPU readback map failed: {e:?}"))?;

        let data = slice.get_mapped_range();
        let mut out = vec![0u32; (w as usize) * (h as usize)];
        for y in 0..h as usize {
            let row = &data[y * padded_bpr as usize..y * padded_bpr as usize + unpadded_bpr as usize];
            for x in 0..w as usize {
                let b = row[x * 4] as u32;
                let g = row[x * 4 + 1] as u32;
                let r = row[x * 4 + 2] as u32;
                out[y * (w as usize) + x] = (r << 16) | (g << 8) | b;
            }
        }
        drop(data);
        staging.unmap();
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{CLEAR_BG_DARK_RGB, CLEAR_BG_LIGHT_RGB, ThemePalette};
    use crate::ui::configure_fonts_and_theme;
    use egui::{Color32, Pos2, RawInput, Rect, Vec2};
    use y_core::config::ThemeMode;

    fn pack_rgb(c: Color32) -> u32 {
        ((c.r() as u32) << 16) | ((c.g() as u32) << 8) | (c.b() as u32)
    }

    #[test]
    fn gpu_renderer_selects_integrated_gpu_and_preserves_exact_wt_palette_hexes() {
        let mut gpu = GpuOffscreenRenderer::new().expect("hardware DX12 GPU must be available");
        let summary = gpu.adapter_summary().clone();
        assert_ne!(summary.device_type, "Cpu");
        assert_eq!(summary.backend, "Dx12");
        assert_eq!(summary.device_type, "IntegratedGpu");

        for mode in [ThemeMode::Dark, ThemeMode::Light] {
            let pal = ThemePalette::for_mode(mode);
            let clear_rgb = match mode {
                ThemeMode::Dark => CLEAR_BG_DARK_RGB,
                ThemeMode::Light => CLEAR_BG_LIGHT_RGB,
            };
            let swatches = [
                ("bg", pal.bg, Rect::from_min_size(Pos2::new(10.0, 10.0), Vec2::new(40.0, 40.0))),
                ("panel", pal.panel, Rect::from_min_size(Pos2::new(60.0, 10.0), Vec2::new(40.0, 40.0))),
                ("accent_line", pal.accent_line, Rect::from_min_size(Pos2::new(110.0, 10.0), Vec2::new(40.0, 40.0))),
                ("border", pal.border, Rect::from_min_size(Pos2::new(160.0, 10.0), Vec2::new(40.0, 40.0))),
                ("accent_soft_fill", pal.accent_soft_fill, Rect::from_min_size(Pos2::new(210.0, 10.0), Vec2::new(40.0, 40.0))),
            ];

            let ctx = egui::Context::default();
            configure_fonts_and_theme(&ctx, mode);
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(280.0, 80.0))),
                ..Default::default()
            };
            raw.viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(1.0);

            let out = ctx.run(raw, |c| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(pal.bg))
                    .show(c, |ui| {
                        let p = ui.painter();
                        for &(_, col, rect) in &swatches {
                            p.rect_filled(rect, 0.0, col);
                        }
                    });
            });
            gpu.apply_textures(&out.textures_delta);
            let clipped = ctx.tessellate(out.shapes, out.pixels_per_point);
            let fb = gpu
                .render_to_bgra_u32(280, 80, out.pixels_per_point, &clipped, clear_rgb)
                .expect("GPU offscreen render failed");
            gpu.free_textures(&out.textures_delta);

            for &(name, col, rect) in &swatches {
                let expected = pack_rgb(col);
                let cx = rect.center().x as usize;
                let cy = rect.center().y as usize;
                for dy in -4isize..=4 {
                    for dx in -4isize..=4 {
                        let x = (cx as isize + dx) as usize;
                        let y = (cy as isize + dy) as usize;
                        let actual = fb[y * 280 + x];
                        assert_eq!(
                            actual, expected,
                            "WT palette hex drift for {name} in {mode:?} at ({x},{y}): got #{actual:06X}, expected #{expected:06X}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn gpu_renderer_renders_at_100_125_150_dpi() {
        let mut gpu = GpuOffscreenRenderer::new().expect("hardware DX12 GPU must be available");
        let pal = ThemePalette::for_mode(ThemeMode::Dark);
        for ppp in [1.0_f32, 1.25, 1.5] {
            let ctx = egui::Context::default();
            configure_fonts_and_theme(&ctx, ThemeMode::Dark);
            let lw = 240.0_f32;
            let lh = 140.0_f32;
            let pw = (lw * ppp).round() as u32;
            let ph = (lh * ppp).round() as u32;
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(lw, lh))),
                ..Default::default()
            };
            raw.viewports
                .entry(egui::ViewportId::ROOT)
                .or_default()
                .native_pixels_per_point = Some(ppp);
            let out = ctx.run(raw, |c| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(pal.bg))
                    .show(c, |ui| {
                        ui.painter().rect_filled(
                            Rect::from_min_size(Pos2::new(20.0, 20.0), Vec2::new(100.0, 40.0)),
                            0.0,
                            pal.panel,
                        );
                    });
            });
            gpu.apply_textures(&out.textures_delta);
            let clipped = ctx.tessellate(out.shapes, out.pixels_per_point);
            let fb = gpu
                .render_to_bgra_u32(pw, ph, out.pixels_per_point, &clipped, CLEAR_BG_DARK_RGB)
                .expect("GPU DPI render failed");
            gpu.free_textures(&out.textures_delta);

            assert_eq!(fb.len(), (pw * ph) as usize);
            let sx = (70.0 * ppp).round() as usize;
            let sy = (40.0 * ppp).round() as usize;
            assert_eq!(fb[sy * pw as usize + sx], pack_rgb(pal.panel));
            let bx = (180.0 * ppp).round() as usize;
            let by = (100.0 * ppp).round() as usize;
            assert_eq!(fb[by * pw as usize + bx], pack_rgb(pal.bg));
        }
    }
}
