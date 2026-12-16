//! A retained AppKit child view owns the Metal surface on the main thread.
//! Only the CSS viewport rectangle crosses IPC. Vertex buffers never leave Rust.
use objc2::{define_class, msg_send, rc::Retained, MainThreadOnly};
use objc2_app_kit::NSView;
use objc2_foundation::{MainThreadMarker, NSPoint, NSRect, NSSize};
use optica::scene::{Scene, STOPS};
use raw_window_handle::{AppKitDisplayHandle, AppKitWindowHandle};
use std::{cell::RefCell, ptr::NonNull};
use tauri::WebviewWindow;
use wgpu::{util::DeviceExt, *};
thread_local! {static GPU:RefCell<Option<Renderer>>=const{RefCell::new(None)};}
define_class!(
    // SAFETY: This main-thread NSView subclass supplies the standard hitTest: ABI.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    struct RenderView;

    impl RenderView {
        #[unsafe(method(hitTest:))]
        fn hit_test(&self, _point: NSPoint) -> *mut NSView {
            // The WebView underneath owns pointer interaction.
            std::ptr::null_mut()
        }
    }
);
struct Renderer {
    surface: Surface<'static>,
    device: Device,
    queue: Queue,
    config: SurfaceConfiguration,
    pipeline: RenderPipeline,
    // Keep alive through surface drop.
    view: Retained<NSView>,
}
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    xy: [f32; 2],
    color: [f32; 4],
}
fn mesh(scene: &Scene) -> Vec<Vertex> {
    let mut out = Vec::new();
    let vertex = |[x, y]: [f64; 2], color: [u8; 4]| Vertex {
        xy: [
            (2. * x / scene.width - 1.) as f32,
            (1. - 2. * y / scene.height) as f32,
        ],
        color: color.map(|v| v as f32 / 255.),
    };
    for (rows, _) in &scene.glass {
        for pair in rows.windows(2) {
            let point = |i: usize, (t, [r, g, b]): (f32, [u8; 3])| {
                let [[x, y], [u, _]] = pair[i];
                vertex([x + (u - x) * t as f64, y], [r, g, b, 255])
            };
            for p in STOPS.windows(2) {
                let (a, b, c, d) = (
                    point(0, p[0]),
                    point(0, p[1]),
                    point(1, p[1]),
                    point(1, p[0]),
                );
                out.extend([a, b, c, a, c, d]);
            }
        }
    }
    for (path, color, width) in scene.lines.iter().chain(&scene.controls) {
        for seg in path.windows(2) {
            let [x, y] = seg[0];
            let [u, v] = seg[1];
            let len = (u - x).hypot(v - y);
            if len < 1e-8 {
                continue;
            }
            let dx = (v - y) * width / (2. * len);
            let dy = (x - u) * width / (2. * len);
            let [a, b, c, d] = [
                [x + dx, y + dy],
                [x - dx, y - dy],
                [u - dx, v - dy],
                [u + dx, v + dy],
            ]
            .map(|v| vertex(v, *color));
            out.extend([a, b, c, a, c, d]);
        }
    }
    out
}
impl Renderer {
    fn new(parent: &NSView, frame: NSRect, mtm: MainThreadMarker) -> Option<Self> {
        // SAFETY: AppKit initializes this NSView subclass on the main thread.
        let render_view: Retained<RenderView> =
            unsafe { msg_send![RenderView::alloc(mtm), initWithFrame: frame] };
        let view = Retained::into_super(render_view);
        view.setWantsLayer(true);
        let instance = Instance::default();
        // SAFETY: Built on the main thread. Renderer retains the NSView until after the surface.
        let surface = unsafe {
            instance.create_surface_unsafe(SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: AppKitDisplayHandle::new().into(),
                raw_window_handle: AppKitWindowHandle::new(NonNull::from(&*view).cast()).into(),
            })
        }
        .ok()?;
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .ok()?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default())).ok()?;
        let mut config = surface.get_default_config(&adapter, 1, 1)?;
        config.format = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| !f.is_srgb())?;
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(
                r#"
 struct Output { @builtin(position) pos:vec4f, @location(0) color:vec4f }
 @vertex fn vs(@location(0) pos:vec2f,@location(1) color:vec4f)->Output{
 return Output(vec4f(pos,0.,1.),color);
 }
 @fragment fn fs(input:Output)->@location(0) vec4f { return input.color; }
 "#
                .into(),
            ),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0=>Float32x2,1=>Float32x4],
                }],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: MultisampleState {
                count: 4,
                ..Default::default()
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: config.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        parent.addSubview(&view);
        Some(Self {
            surface,
            device,
            queue,
            config,
            pipeline,
            view,
        })
    }
    fn render(&mut self, scene: &Scene, scale: f64) -> Option<()> {
        let w = (scene.width * scale).round() as u32;
        let h = (scene.height * scale).round() as u32;
        if w.max(h) > self.device.limits().max_texture_dimension_2d || w.min(h) == 0 {
            return None;
        }
        if (w, h) != (self.config.width, self.config.height) {
            self.config.width = w;
            self.config.height = h;
            self.surface.configure(&self.device, &self.config);
        }
        let frame = self.surface.get_current_texture().ok()?;
        let target = frame.texture.create_view(&Default::default());
        let msaa = self
            .device
            .create_texture(&TextureDescriptor {
                label: None,
                size: frame.texture.size(),
                mip_level_count: 1,
                sample_count: 4,
                dimension: TextureDimension::D2,
                format: self.config.format,
                usage: TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let verts = mesh(scene);
        let buffer = self.device.create_buffer_init(&util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&verts),
            usage: BufferUsages::VERTEX,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let [r, g, b, a] = scene.bg.map(|x| x as f64 / 255.);
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: &msaa,
                    depth_slice: None,
                    resolve_target: Some(&target),
                    ops: Operations {
                        load: LoadOp::Clear(Color { r, g, b, a }),
                        store: StoreOp::Discard,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..verts.len() as u32, 0..1);
        }
        self.queue.submit([encoder.finish()]);
        frame.present();
        Some(())
    }
}
pub fn draw(window: &WebviewWindow, scene: &Scene, x: f64, y: f64, viewport: f64) -> Option<()> {
    let mtm = MainThreadMarker::new()?;
    let scale = window.scale_factor().ok()?;
    // SAFETY: Tauri owns this content view for the duration of this main-thread call.
    let parent = unsafe { window.ns_view().ok()?.cast::<NSView>().as_ref()? };
    let y = if parent.isFlipped() {
        parent.bounds().size.height - viewport + y
    } else {
        viewport - y - scene.height
    };
    let frame = NSRect::new(NSPoint::new(x, y), NSSize::new(scene.width, scene.height));
    GPU.with_borrow_mut(|slot| {
        if slot.is_none() {
            *slot = Renderer::new(parent, frame, mtm)
        }
        let r = slot.as_mut()?;
        r.view.setFrame(frame);
        r.view.setHidden(false);
        let result = r.render(scene, scale);
        if result.is_none() {
            r.view.setHidden(true);
            r.config.width = 0;
        }
        result
    })
}
