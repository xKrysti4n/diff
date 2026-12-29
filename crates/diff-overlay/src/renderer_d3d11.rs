//! Native Direct3D 11 + DirectComposition renderer for `egui`.
//!
//! Profiling showed that `wgpu` on DX12 loads `amdxc64.dll` (78 MiB) plus DX12 command/suballocator
//! pools, keeping `diff-overlay` above 103 MiB Private Working Set even when hidden and configured
//! with `MemoryHints::Manual(4..8 MiB)` and `PresentMode::Fifo`.
//!
//! This lightweight native D3D11 + DirectComposition renderer implements the exact `egui`
//! premultiplied-alpha rendering contract directly over `windows` Win32 bindings:
//! - Single-threaded D3D11 device + 2-buffer `DXGI_ALPHA_MODE_PREMULTIPLIED` flip-discard swapchain
//! - DirectComposition visual attached to the transparent HWND (zero `ShowWindow` calls on TAB)
//! - Reusable dynamic vertex/index buffers (grow-only, zero per-frame GPU buffer allocations)
//! - Exact nearest vs linear texture sampling for crisp Bayer 4x4 dithering and smooth fonts
//! - Explicit `IDXGIDevice3::Trim()` on hide / match end to release driver working set pages

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::ptr;

    use anyhow::{Context, Result};
    use egui_winit::egui::{
        self, ClippedPrimitive, ImageData, TextureFilter, TextureId,
        epaint::{ImageDelta, Primitive},
    };
    use egui_winit::winit::window::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use tracing::info;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
    use windows::Win32::Graphics::Direct3D::{
        D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
        D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, ID3DBlob,
    };
    use windows::Win32::Graphics::Direct3D11::{
        D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_INDEX_BUFFER, D3D11_BIND_SHADER_RESOURCE,
        D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC, D3D11_BLEND_INV_DEST_ALPHA,
        D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BOX,
        D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_ALWAYS,
        D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_BGRA_SUPPORT,
        D3D11_CREATE_DEVICE_SINGLETHREADED, D3D11_CULL_NONE, D3D11_FILL_SOLID,
        D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_FILTER_MIN_MAG_MIP_POINT, D3D11_INPUT_ELEMENT_DESC,
        D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE,
        D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC,
        D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA, D3D11_TEXTURE_ADDRESS_CLAMP,
        D3D11_TEXTURE2D_DESC, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11_VIEWPORT,
        D3D11CreateDevice, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext,
        ID3D11InputLayout, ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView,
        ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
    };
    use windows::Win32::Graphics::DirectComposition::{
        DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
    };
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R32G32_FLOAT, DXGI_SAMPLE_DESC,
    };
    use windows::Win32::Graphics::Dxgi::{
        DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_EFFECT_FLIP_DISCARD,
        DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISwapChain1,
    };
    use windows::core::{Interface, PCSTR};

    const EGUI_HLSL: &str = r#"
cbuffer ScreenCB : register(b0) {
    float2 screen_size;
    float2 _pad;
};

struct VSIn {
    float2 pos : POSITION;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

struct VSOut {
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

VSOut vs_main(VSIn v) {
    VSOut o;
    o.pos = float4(
        2.0 * v.pos.x / screen_size.x - 1.0,
        1.0 - 2.0 * v.pos.y / screen_size.y,
        0.0,
        1.0
    );
    o.uv = v.uv;
    o.col = v.col;
    return o;
}

Texture2D tex0 : register(t0);
SamplerState samp0 : register(s0);

float4 ps_main(VSOut i) : SV_TARGET {
    return i.col * tex0.Sample(samp0, i.uv);
}
"#;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct ScreenConstants {
        screen_size: [f32; 2],
        _pad: [f32; 2],
    }

    struct ManagedTexture {
        texture: ID3D11Texture2D,
        srv: ID3D11ShaderResourceView,
        width: u32,
        height: u32,
        nearest: bool,
    }

    pub struct D3d11OverlayRenderer {
        device: ID3D11Device,
        context: ID3D11DeviceContext,
        swap_chain: IDXGISwapChain1,
        rtv: Option<ID3D11RenderTargetView>,
        // Keep DirectComposition objects alive for the lifetime of the swapchain.
        _dcomp_device: IDCompositionDevice,
        _dcomp_target: IDCompositionTarget,
        _dcomp_visual: IDCompositionVisual,
        vs: ID3D11VertexShader,
        ps: ID3D11PixelShader,
        input_layout: ID3D11InputLayout,
        blend_state: ID3D11BlendState,
        rasterizer_state: ID3D11RasterizerState,
        sampler_linear: ID3D11SamplerState,
        sampler_nearest: ID3D11SamplerState,
        constant_buffer: ID3D11Buffer,
        vertex_buffer: Option<ID3D11Buffer>,
        vertex_capacity: usize,
        index_buffer: Option<ID3D11Buffer>,
        index_capacity: usize,
        textures: HashMap<TextureId, ManagedTexture>,
        // Reusable CPU upload scratch buffers (avoid per-frame heap churn).
        scratch_vertices: Vec<egui::epaint::Vertex>,
        scratch_indices: Vec<u32>,
        width: u32,
        height: u32,
    }

    fn hwnd_from_window(window: &Window) -> Result<HWND> {
        let handle = window
            .window_handle()
            .map_err(|e| anyhow::anyhow!("window_handle failed: {e}"))?;
        match handle.as_raw() {
            RawWindowHandle::Win32(h) => Ok(HWND(h.hwnd.get() as *mut c_void)),
            _ => Err(anyhow::anyhow!("Expected Win32 window handle")),
        }
    }

    fn compile_shader(entry: &str, target: &str) -> Result<ID3DBlob> {
        let entry_c = std::ffi::CString::new(entry)?;
        let target_c = std::ffi::CString::new(target)?;
        let mut blob: Option<ID3DBlob> = None;
        let mut err_blob: Option<ID3DBlob> = None;
        let hr = unsafe {
            D3DCompile(
                EGUI_HLSL.as_ptr() as *const c_void,
                EGUI_HLSL.len(),
                PCSTR::null(),
                None,
                None,
                PCSTR(entry_c.as_ptr() as *const u8),
                PCSTR(target_c.as_ptr() as *const u8),
                0,
                0,
                &mut blob,
                Some(&mut err_blob),
            )
        };
        if let Err(err) = hr {
            let msg = err_blob
                .map(|b| unsafe {
                    let slice = std::slice::from_raw_parts(
                        b.GetBufferPointer() as *const u8,
                        b.GetBufferSize(),
                    );
                    String::from_utf8_lossy(slice).into_owned()
                })
                .unwrap_or_default();
            return Err(anyhow::anyhow!(
                "D3DCompile({entry}, {target}) failed: {err} {msg}"
            ));
        }
        blob.ok_or_else(|| anyhow::anyhow!("D3DCompile returned null shader blob"))
    }

    fn create_rtv(
        device: &ID3D11Device,
        swap_chain: &IDXGISwapChain1,
    ) -> Result<ID3D11RenderTargetView> {
        unsafe {
            let back_buffer: ID3D11Texture2D = swap_chain
                .GetBuffer(0)
                .context("SwapChain::GetBuffer(0) failed")?;
            let mut rtv = None;
            device
                .CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))
                .context("CreateRenderTargetView failed")?;
            rtv.ok_or_else(|| anyhow::anyhow!("CreateRenderTargetView returned None"))
        }
    }

    impl D3d11OverlayRenderer {
        pub fn new(window: &Window, width: u32, height: u32) -> Result<Self> {
            let width = width.max(1);
            let height = height.max(1);
            let hwnd = hwnd_from_window(window)?;

            let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
            let mut device: Option<ID3D11Device> = None;
            let mut context: Option<ID3D11DeviceContext> = None;
            unsafe {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    Default::default(),
                    D3D11_CREATE_DEVICE_BGRA_SUPPORT | D3D11_CREATE_DEVICE_SINGLETHREADED,
                    Some(&feature_levels),
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut context),
                )
                .context("D3D11CreateDevice failed")?;
            }
            let device =
                device.ok_or_else(|| anyhow::anyhow!("D3D11CreateDevice returned None"))?;
            let context =
                context.ok_or_else(|| anyhow::anyhow!("D3D11CreateDevice returned no context"))?;

            let dxgi_device: IDXGIDevice = device.cast().context("QueryInterface IDXGIDevice")?;
            let adapter = unsafe { dxgi_device.GetAdapter().context("GetAdapter failed")? };
            let adapter_desc = unsafe { adapter.GetDesc().ok() };
            let factory: IDXGIFactory2 = unsafe {
                adapter
                    .GetParent()
                    .context("Adapter::GetParent(IDXGIFactory2) failed")?
            };

            let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                Stereo: false.into(),
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                Flags: 0,
            };

            let swap_chain = unsafe {
                factory
                    .CreateSwapChainForComposition(&device, &sc_desc, None)
                    .context("CreateSwapChainForComposition failed")?
            };

            let dcomp_device: IDCompositionDevice = unsafe {
                DCompositionCreateDevice(&dxgi_device).context("DCompositionCreateDevice failed")?
            };
            let dcomp_target = unsafe {
                dcomp_device
                    .CreateTargetForHwnd(hwnd, true)
                    .context("CreateTargetForHwnd failed")?
            };
            let dcomp_visual =
                unsafe { dcomp_device.CreateVisual().context("CreateVisual failed")? };
            unsafe {
                dcomp_visual
                    .SetContent(&swap_chain)
                    .context("Visual::SetContent failed")?;
                dcomp_target
                    .SetRoot(&dcomp_visual)
                    .context("Target::SetRoot failed")?;
                dcomp_device.Commit().context("DComp::Commit failed")?;
            }

            let rtv = create_rtv(&device, &swap_chain)?;

            let vs_blob = compile_shader("vs_main", "vs_4_0")?;
            let ps_blob = compile_shader("ps_main", "ps_4_0")?;

            let vs_bytes = unsafe {
                std::slice::from_raw_parts(
                    vs_blob.GetBufferPointer() as *const u8,
                    vs_blob.GetBufferSize(),
                )
            };
            let ps_bytes = unsafe {
                std::slice::from_raw_parts(
                    ps_blob.GetBufferPointer() as *const u8,
                    ps_blob.GetBufferSize(),
                )
            };

            let mut vs = None;
            let mut ps = None;
            unsafe {
                device
                    .CreateVertexShader(vs_bytes, None, Some(&mut vs))
                    .context("CreateVertexShader failed")?;
                device
                    .CreatePixelShader(ps_bytes, None, Some(&mut ps))
                    .context("CreatePixelShader failed")?;
            }
            let vs = vs.ok_or_else(|| anyhow::anyhow!("CreateVertexShader returned None"))?;
            let ps = ps.ok_or_else(|| anyhow::anyhow!("CreatePixelShader returned None"))?;

            let pos_sem = c"POSITION";
            let uv_sem = c"TEXCOORD";
            let col_sem = c"COLOR";
            let layout_desc = [
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: PCSTR(pos_sem.as_ptr() as *const u8),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 0,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: PCSTR(uv_sem.as_ptr() as *const u8),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R32G32_FLOAT,
                    InputSlot: 0,
                    AlignedByteOffset: 8,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
                D3D11_INPUT_ELEMENT_DESC {
                    SemanticName: PCSTR(col_sem.as_ptr() as *const u8),
                    SemanticIndex: 0,
                    Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                    InputSlot: 0,
                    AlignedByteOffset: 16,
                    InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                    InstanceDataStepRate: 0,
                },
            ];
            let mut input_layout = None;
            unsafe {
                device
                    .CreateInputLayout(&layout_desc, vs_bytes, Some(&mut input_layout))
                    .context("CreateInputLayout failed")?;
            }
            let input_layout =
                input_layout.ok_or_else(|| anyhow::anyhow!("CreateInputLayout returned None"))?;

            // Premultiplied alpha blending matching egui's Color32 & DXGI_ALPHA_MODE_PREMULTIPLIED.
            let mut blend_desc = D3D11_BLEND_DESC::default();
            blend_desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                BlendEnable: true.into(),
                SrcBlend: D3D11_BLEND_ONE,
                DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                BlendOp: D3D11_BLEND_OP_ADD,
                SrcBlendAlpha: D3D11_BLEND_INV_DEST_ALPHA,
                DestBlendAlpha: D3D11_BLEND_ONE,
                BlendOpAlpha: D3D11_BLEND_OP_ADD,
                RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
            };
            let mut blend_state = None;
            unsafe {
                device
                    .CreateBlendState(&blend_desc, Some(&mut blend_state))
                    .context("CreateBlendState failed")?;
            }
            let blend_state =
                blend_state.ok_or_else(|| anyhow::anyhow!("CreateBlendState returned None"))?;

            let rast_desc = D3D11_RASTERIZER_DESC {
                FillMode: D3D11_FILL_SOLID,
                CullMode: D3D11_CULL_NONE,
                ScissorEnable: true.into(),
                DepthClipEnable: false.into(),
                ..Default::default()
            };
            let mut rasterizer_state = None;
            unsafe {
                device
                    .CreateRasterizerState(&rast_desc, Some(&mut rasterizer_state))
                    .context("CreateRasterizerState failed")?;
            }
            let rasterizer_state = rasterizer_state
                .ok_or_else(|| anyhow::anyhow!("CreateRasterizerState returned None"))?;

            let make_sampler = |filter| -> Result<ID3D11SamplerState> {
                let desc = D3D11_SAMPLER_DESC {
                    Filter: filter,
                    AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                    AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                    ComparisonFunc: D3D11_COMPARISON_ALWAYS,
                    MaxLOD: f32::MAX,
                    ..Default::default()
                };
                let mut samp = None;
                unsafe {
                    device
                        .CreateSamplerState(&desc, Some(&mut samp))
                        .context("CreateSamplerState failed")?;
                }
                samp.ok_or_else(|| anyhow::anyhow!("CreateSamplerState returned None"))
            };
            let sampler_linear = make_sampler(D3D11_FILTER_MIN_MAG_MIP_LINEAR)?;
            let sampler_nearest = make_sampler(D3D11_FILTER_MIN_MAG_MIP_POINT)?;

            let cb_desc = D3D11_BUFFER_DESC {
                ByteWidth: std::mem::size_of::<ScreenConstants>() as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            let mut constant_buffer = None;
            unsafe {
                device
                    .CreateBuffer(&cb_desc, None, Some(&mut constant_buffer))
                    .context("CreateBuffer(constant) failed")?;
            }
            let constant_buffer =
                constant_buffer.ok_or_else(|| anyhow::anyhow!("CreateBuffer returned None"))?;

            if let Some(desc) = adapter_desc {
                let name_len = desc
                    .Description
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(desc.Description.len());
                let name = String::from_utf16_lossy(&desc.Description[..name_len]);
                info!(
                    adapter = %name,
                    width,
                    height,
                    "Initialized native D3D11 + DirectComposition overlay renderer"
                );
            }

            Ok(Self {
                device,
                context,
                swap_chain,
                rtv: Some(rtv),
                _dcomp_device: dcomp_device,
                _dcomp_target: dcomp_target,
                _dcomp_visual: dcomp_visual,
                vs,
                ps,
                input_layout,
                blend_state,
                rasterizer_state,
                sampler_linear,
                sampler_nearest,
                constant_buffer,
                vertex_buffer: None,
                vertex_capacity: 0,
                index_buffer: None,
                index_capacity: 0,
                textures: HashMap::new(),
                scratch_vertices: Vec::new(),
                scratch_indices: Vec::new(),
                width,
                height,
            })
        }

        pub fn resize(&mut self, width: u32, height: u32) {
            if width == 0 || height == 0 || (width == self.width && height == self.height) {
                return;
            }
            self.width = width;
            self.height = height;
            unsafe {
                self.context.OMSetRenderTargets(None, None);
            }
            self.rtv = None;
            unsafe {
                if self
                    .swap_chain
                    .ResizeBuffers(
                        2,
                        width,
                        height,
                        DXGI_FORMAT_B8G8R8A8_UNORM,
                        Default::default(),
                    )
                    .is_ok()
                {
                    self.rtv = create_rtv(&self.device, &self.swap_chain).ok();
                }
            }
        }

        pub fn update_texture(&mut self, id: TextureId, delta: &ImageDelta) {
            let ImageData::Color(image) = &delta.image;
            let width = image.width() as u32;
            let height = image.height() as u32;
            if width == 0 || height == 0 {
                return;
            }
            let pixels = image.pixels();
            let bytes: &[u8] = unsafe {
                std::slice::from_raw_parts(pixels.as_ptr() as *const u8, pixels.len() * 4)
            };
            let row_pitch = width * 4;
            let nearest = matches!(delta.options.magnification, TextureFilter::Nearest);

            if let Some([x, y]) = delta.pos
                && let Some(existing) = self.textures.get_mut(&id)
            {
                let x = x as u32;
                let y = y as u32;
                if x + width <= existing.width && y + height <= existing.height {
                    let dst_box = D3D11_BOX {
                        left: x,
                        top: y,
                        front: 0,
                        right: x + width,
                        bottom: y + height,
                        back: 1,
                    };
                    unsafe {
                        self.context.UpdateSubresource(
                            &existing.texture,
                            0,
                            Some(&dst_box),
                            bytes.as_ptr() as *const c_void,
                            row_pitch,
                            0,
                        );
                    }
                    existing.nearest = nearest;
                    return;
                }
            }

            let tex_desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                CPUAccessFlags: 0,
                MiscFlags: 0,
            };
            let init = D3D11_SUBRESOURCE_DATA {
                pSysMem: bytes.as_ptr() as *const c_void,
                SysMemPitch: row_pitch,
                SysMemSlicePitch: 0,
            };
            let mut texture = None;
            let ok = unsafe {
                self.device
                    .CreateTexture2D(&tex_desc, Some(&init), Some(&mut texture))
                    .is_ok()
            };
            if !ok {
                return;
            }
            let Some(texture) = texture else {
                return;
            };
            let mut srv = None;
            if unsafe {
                self.device
                    .CreateShaderResourceView(&texture, None, Some(&mut srv))
                    .is_err()
            } {
                return;
            }
            let Some(srv) = srv else {
                return;
            };
            self.textures.insert(
                id,
                ManagedTexture {
                    texture,
                    srv,
                    width,
                    height,
                    nearest,
                },
            );
        }

        pub fn free_texture(&mut self, id: &TextureId) {
            self.textures.remove(id);
        }

        pub fn clear_transparent(&mut self) {
            let Some(ref rtv) = self.rtv else {
                return;
            };
            unsafe {
                self.context
                    .OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                self.context
                    .ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 0.0]);
                // DirectComposition synchronizes composition with DWM vsync atomically;
                // SyncInterval=0 avoids stalling the UI thread on hide/show transitions.
                let _ = self.swap_chain.Present(0, Default::default());
            }
        }

        pub fn trim_memory(&self) {
            if let Ok(dxgi3) = self.device.cast::<IDXGIDevice3>() {
                unsafe {
                    dxgi3.Trim();
                }
            }
        }

        fn ensure_buffers(&mut self, vert_count: usize, idx_count: usize) -> bool {
            if vert_count > self.vertex_capacity {
                let cap = vert_count.next_power_of_two().max(1024);
                let desc = D3D11_BUFFER_DESC {
                    ByteWidth: (cap * std::mem::size_of::<egui::epaint::Vertex>()) as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                };
                let mut buf = None;
                if unsafe {
                    self.device
                        .CreateBuffer(&desc, None, Some(&mut buf))
                        .is_err()
                } {
                    return false;
                }
                self.vertex_buffer = buf;
                self.vertex_capacity = cap;
            }
            if idx_count > self.index_capacity {
                let cap = idx_count.next_power_of_two().max(2048);
                let desc = D3D11_BUFFER_DESC {
                    ByteWidth: (cap * std::mem::size_of::<u32>()) as u32,
                    Usage: D3D11_USAGE_DYNAMIC,
                    BindFlags: D3D11_BIND_INDEX_BUFFER.0 as u32,
                    CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                    ..Default::default()
                };
                let mut buf = None;
                if unsafe {
                    self.device
                        .CreateBuffer(&desc, None, Some(&mut buf))
                        .is_err()
                } {
                    return false;
                }
                self.index_buffer = buf;
                self.index_capacity = cap;
            }
            true
        }

        pub fn render(&mut self, primitives: &[ClippedPrimitive], pixels_per_point: f32) {
            let Some(ref rtv) = self.rtv else {
                return;
            };
            let ppp = pixels_per_point.max(0.5);
            let screen_w = self.width as f32 / ppp;
            let screen_h = self.height as f32 / ppp;

            // Gather all mesh geometry into reusable scratch slices so we do a single GPU map/copy per frame.
            self.scratch_vertices.clear();
            self.scratch_indices.clear();
            for prim in primitives {
                if let Primitive::Mesh(mesh) = &prim.primitive {
                    self.scratch_vertices.extend_from_slice(&mesh.vertices);
                    self.scratch_indices.extend_from_slice(&mesh.indices);
                }
            }

            unsafe {
                self.context
                    .OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
                self.context
                    .ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 0.0]);
            }

            if self.scratch_vertices.is_empty() || self.scratch_indices.is_empty() {
                unsafe {
                    let _ = self.swap_chain.Present(0, Default::default());
                }
                return;
            }

            if !self.ensure_buffers(self.scratch_vertices.len(), self.scratch_indices.len()) {
                return;
            }

            let (Some(vb), Some(ib)) = (&self.vertex_buffer, &self.index_buffer) else {
                return;
            };

            unsafe {
                // Upload constant buffer (logical screen size)
                let mut mapped_cb = D3D11_MAPPED_SUBRESOURCE::default();
                if self
                    .context
                    .Map(
                        &self.constant_buffer,
                        0,
                        D3D11_MAP_WRITE_DISCARD,
                        0,
                        Some(&mut mapped_cb),
                    )
                    .is_ok()
                {
                    let constants = ScreenConstants {
                        screen_size: [screen_w, screen_h],
                        _pad: [0.0, 0.0],
                    };
                    ptr::copy_nonoverlapping(
                        &constants as *const ScreenConstants as *const u8,
                        mapped_cb.pData as *mut u8,
                        std::mem::size_of::<ScreenConstants>(),
                    );
                    self.context.Unmap(&self.constant_buffer, 0);
                }

                // Upload vertex buffer
                let mut mapped_vb = D3D11_MAPPED_SUBRESOURCE::default();
                if self
                    .context
                    .Map(vb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped_vb))
                    .is_ok()
                {
                    ptr::copy_nonoverlapping(
                        self.scratch_vertices.as_ptr() as *const u8,
                        mapped_vb.pData as *mut u8,
                        self.scratch_vertices.len() * std::mem::size_of::<egui::epaint::Vertex>(),
                    );
                    self.context.Unmap(vb, 0);
                }

                // Upload index buffer
                let mut mapped_ib = D3D11_MAPPED_SUBRESOURCE::default();
                if self
                    .context
                    .Map(ib, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped_ib))
                    .is_ok()
                {
                    ptr::copy_nonoverlapping(
                        self.scratch_indices.as_ptr() as *const u8,
                        mapped_ib.pData as *mut u8,
                        self.scratch_indices.len() * std::mem::size_of::<u32>(),
                    );
                    self.context.Unmap(ib, 0);
                }

                let viewport = D3D11_VIEWPORT {
                    TopLeftX: 0.0,
                    TopLeftY: 0.0,
                    Width: self.width as f32,
                    Height: self.height as f32,
                    MinDepth: 0.0,
                    MaxDepth: 1.0,
                };
                self.context.RSSetViewports(Some(&[viewport]));
                self.context.RSSetState(&self.rasterizer_state);
                self.context.OMSetBlendState(
                    &self.blend_state,
                    Some(&[0.0, 0.0, 0.0, 0.0]),
                    0xFFFF_FFFF,
                );

                let stride = std::mem::size_of::<egui::epaint::Vertex>() as u32;
                let offset = 0u32;
                self.context.IASetInputLayout(&self.input_layout);
                self.context.IASetVertexBuffers(
                    0,
                    1,
                    Some(&Some(vb.clone())),
                    Some(&stride),
                    Some(&offset),
                );
                self.context.IASetIndexBuffer(ib, DXGI_FORMAT_R32_UINT, 0);
                self.context
                    .IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);

                self.context.VSSetShader(&self.vs, None);
                self.context
                    .VSSetConstantBuffers(0, Some(&[Some(self.constant_buffer.clone())]));
                self.context.PSSetShader(&self.ps, None);

                let mut v_offset: i32 = 0;
                let mut i_offset: u32 = 0;
                let mut bound_tex: Option<TextureId> = None;

                for prim in primitives {
                    let Primitive::Mesh(mesh) = &prim.primitive else {
                        continue;
                    };
                    let v_len = mesh.vertices.len() as i32;
                    let i_len = mesh.indices.len() as u32;

                    let clip = prim.clip_rect;
                    let left = (clip.min.x * ppp).round().clamp(0.0, self.width as f32) as i32;
                    let top = (clip.min.y * ppp).round().clamp(0.0, self.height as f32) as i32;
                    let right = (clip.max.x * ppp).round().clamp(0.0, self.width as f32) as i32;
                    let bottom = (clip.max.y * ppp).round().clamp(0.0, self.height as f32) as i32;

                    if right > left
                        && bottom > top
                        && let Some(tex) = self.textures.get(&mesh.texture_id)
                    {
                        if bound_tex != Some(mesh.texture_id) {
                            self.context
                                .PSSetShaderResources(0, Some(&[Some(tex.srv.clone())]));
                            let sampler = if tex.nearest {
                                &self.sampler_nearest
                            } else {
                                &self.sampler_linear
                            };
                            self.context
                                .PSSetSamplers(0, Some(&[Some(sampler.clone())]));
                            bound_tex = Some(mesh.texture_id);
                        }
                        let scissor = RECT {
                            left,
                            top,
                            right,
                            bottom,
                        };
                        self.context.RSSetScissorRects(Some(&[scissor]));
                        self.context.DrawIndexed(i_len, i_offset, v_offset);
                    }

                    v_offset += v_len;
                    i_offset += i_len;
                }

                // Unbind SRVs cleanly before presenting.
                self.context.PSSetShaderResources(0, Some(&[None]));
                let _ = self.swap_chain.Present(0, Default::default());
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use anyhow::Result;
    use egui_winit::egui::{ClippedPrimitive, TextureId, epaint::ImageDelta};
    use egui_winit::winit::window::Window;

    pub struct D3d11OverlayRenderer;

    impl D3d11OverlayRenderer {
        pub fn new(_window: &Window, _width: u32, _height: u32) -> Result<Self> {
            Err(anyhow::anyhow!(
                "D3D11 overlay renderer is only supported on Windows"
            ))
        }
        pub fn resize(&mut self, _width: u32, _height: u32) {}
        pub fn update_texture(&mut self, _id: TextureId, _delta: &ImageDelta) {}
        pub fn free_texture(&mut self, _id: &TextureId) {}
        pub fn clear_transparent(&mut self) {}
        pub fn trim_memory(&self) {}
        pub fn render(&mut self, _primitives: &[ClippedPrimitive], _pixels_per_point: f32) {}
    }
}

pub use imp::D3d11OverlayRenderer;
