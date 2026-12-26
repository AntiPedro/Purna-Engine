//! Native graphics host. No editor dependencies.
pub mod cache;
use std::sync::Arc;
use winit::{
    application::ApplicationHandler,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};
pub use {wgpu, winit};
/// Fallible host operation.
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
/// Device and presentation target owned by a single window.
pub struct Graphics {
    /// Native input and presentation window.
    pub window: Arc<Window>,
    /// Logical GPU device.
    pub device: wgpu::Device,
    /// Submission queue.
    pub queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}
impl Graphics {
    async fn open(window: Arc<Window>, backends: wgpu::Backends, srgb: bool) -> Result<Self> {
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends,
            ..Default::default()
        });
        let surface = instance.create_surface(window.clone())?;
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
            })
            .await
            .ok_or("No compatible adapter")?;
        let (device, queue) = adapter
            .request_device(
                &wgpu::DeviceDescriptor {
                    required_features: device_features(&adapter),
                    ..Default::default()
                },
                None,
            )
            .await?;
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("No surface configuration")?;
        if let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| f.is_srgb() == srgb)
        {
            config.format = format;
        }
        surface.configure(&device, &config);
        Ok(Self {
            window,
            device,
            queue,
            surface,
            config,
        })
    }
    /// Surface pixel format for compatible pipelines.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }
    /// Dimensions used by the acquired render target, even during a native resize.
    pub fn surface_size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }
    fn resize(&mut self) {
        let s = self.window.inner_size();
        if s.width > 0 && s.height > 0 {
            self.config.width = s.width;
            self.config.height = s.height;
            self.surface.configure(&self.device, &self.config);
            self.window.request_redraw();
        }
    }
}
/// Hooks supplied by a runtime or editor.
pub trait Client: Sized {
    const NATIVE_TITLE: bool = true;
    /// Prefer hardware sRGB conversion when compositing linear output.
    fn srgb() -> bool {
        false
    }
    /// Return false to defer a native close while the client asks for confirmation.
    fn request_close(&mut self) -> bool {
        true
    }
    /// Signal completion of a deferred exit after drawing the confirmation UI.
    fn finished(&self) -> bool {
        false
    }
    /// Initialize after device selection.
    fn init(g: &Graphics) -> Result<Self>;
    /// Consume a native window event.
    fn event(&mut self, g: &Graphics, e: &WindowEvent);
    /// Called after presentation with wall clock boundaries for successful frames.
    fn presented(&mut self, _g: &Graphics, _times: [std::time::Instant; 4]) -> Result<()> {
        Ok(())
    }
    /// Submit rendering before presentation.
    fn draw(&mut self, g: &Graphics, target: &wgpu::TextureView) -> Result<()>;
}
struct Host<C> {
    state: Option<(Graphics, C)>,
    title: String,
    error: Option<Box<dyn std::error::Error>>,
}
impl<C: Client> Host<C> {
    fn start(&self, el: &ActiveEventLoop) -> Result<(Graphics, C)> {
        let win = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title(&self.title)
                    .with_decorations(C::NATIVE_TITLE)
                    .with_maximized(true),
            )?,
        );
        let g = pollster::block_on(async {
            if cfg!(windows) {
                // Prefer SPIR-V to avoid legacy FXC compilation stalls on complex compute shaders.
                let mut backends = [wgpu::Backends::VULKAN, wgpu::Backends::DX12];
                if std::env::var("PURNA_BACKEND").is_ok_and(|v| v.eq_ignore_ascii_case("dx12")) {
                    backends.reverse();
                }
                match Graphics::open(win.clone(), backends[0], C::srgb()).await {
                    Ok(g) => return Ok(g),
                    Err(e) => eprintln!("Graphics {:?} unavailable: {e}", backends[0]),
                }
                return Graphics::open(win, backends[1], C::srgb()).await;
            }
            Graphics::open(win, wgpu::Backends::VULKAN, C::srgb()).await
        })?;
        let client = C::init(&g)?;
        g.window.request_redraw();
        Ok((g, client))
    }
}
impl<C: Client> ApplicationHandler for Host<C> {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.state.is_none() {
            match self.start(el) {
                Ok(s) => self.state = Some(s),
                Err(e) => {
                    self.error = Some(e);
                    el.exit()
                }
            }
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some((g, c)) = &mut self.state else {
            return;
        };
        c.event(g, &event);
        match event {
            WindowEvent::CloseRequested => {
                if c.request_close() {
                    el.exit()
                } else {
                    g.window.request_redraw()
                }
            }
            WindowEvent::Resized(_) => g.resize(),
            WindowEvent::RedrawRequested => {
                let size = g.window.inner_size();
                if size.width == 0 || size.height == 0 {
                    return;
                }
                if g.surface_size() != [size.width, size.height] {
                    g.resize();
                    return;
                }
                let start = std::time::Instant::now();
                match g.surface.get_current_texture() {
                    Ok(frame) => {
                        let acquired = std::time::Instant::now();
                        let view = frame.texture.create_view(&Default::default());
                        if let Err(e) = c.draw(g, &view) {
                            self.error = Some(e);
                            el.exit();
                            return;
                        }
                        let drawn = std::time::Instant::now();
                        drop(view);
                        frame.present();
                        if let Err(e) =
                            c.presented(g, [start, acquired, drawn, std::time::Instant::now()])
                        {
                            self.error = Some(e);
                            el.exit();
                            return;
                        }
                        if c.finished() {
                            el.exit()
                        }
                    }
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => g.resize(),
                    Err(wgpu::SurfaceError::Timeout) => g.window.request_redraw(),
                    Err(e) => {
                        self.error = Some(e.into());
                        el.exit()
                    }
                }
            }
            _ => (),
        }
    }
}
/// Run until window close or a fatal graphics failure.
pub fn run<C: Client>(title: &str) -> Result<()> {
    let mut host = Host::<C> {
        state: None,
        title: title.into(),
        error: None,
    };
    EventLoop::new()?.run_app(&mut host)?;
    host.error.map_or(Ok(()), Err)
}

/// Optional features to request from `adapter`.
pub fn device_features(adapter: &wgpu::Adapter) -> wgpu::Features {
    let mut wanted = wgpu::Features::TIMESTAMP_QUERY;
    // wgpu 24 on DX12 does not add `first_instance` of indirect draws to `instance_index`, so
    // GPU-culled batches would all read the wrong objects. Those adapters cull on the CPU.
    if adapter.get_info().backend != wgpu::Backend::Dx12 {
        wanted |= wgpu::Features::INDIRECT_FIRST_INSTANCE;
    }
    adapter.features() & wanted
}
