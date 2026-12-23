//! The stage without a window.

use std::{collections::BTreeMap, path::PathBuf, time::Duration};

use image::RgbaImage;
use kuroko_vm::StageSnapshot;
use nsh_core::Rgba;
use nsh_gpu::{GpuContext, GpuFrame, GpuFrameParts, GpuRenderer, wgpu};

use crate::{scene::StageState, view::StageView};

/// How long one picture may take to be read.
const PATIENCE: Duration = Duration::from_secs(30);
/// When a still is taken: late enough for snow to be everywhere.
const MOMENT: Duration = Duration::from_secs(4);
/// The color of an empty stage, as the player's interface has it.
const GROUND: Rgba = Rgba {
    r: 11.0 / 255.0,
    g: 11.0 / 255.0,
    b: 16.0 / 255.0,
    a: 1.0,
};
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Why there is no picture.
#[derive(Debug, thiserror::Error)]
pub enum OffscreenError {
    /// No graphics card and no program that stands in for one.
    #[error("nothing on this computer can draw the stage: {0}")]
    NoDevice(String),
    /// It cannot be that large.
    #[error("a picture has between 1 and {0} pixels on a side")]
    Size(u32),
    /// The picture was drawn and could not be read.
    #[error("the picture could not be read back: {0}")]
    Read(String),
}

/// A graphics card to take pictures with, and no screen.
#[derive(Debug)]
pub struct Offscreen {
    device: wgpu::Device,
    queue: wgpu::Queue,
    adapter: String,
}

impl Offscreen {
    /// Opens the best graphics card there is, or the system's software
    /// renderer without one.
    pub fn open() -> Result<Self, OffscreenError> {
        pollster::block_on(async {
            let descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
            let instance = wgpu::Instance::new(descriptor);
            let ask = |force_fallback_adapter| {
                instance.request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    force_fallback_adapter,
                    ..Default::default()
                })
            };
            let none = |error: &dyn std::fmt::Display| OffscreenError::NoDevice(error.to_string());
            let adapter = match ask(false).await {
                Ok(adapter) => adapter,
                Err(_) => ask(true).await.map_err(|error| none(&error))?,
            };
            let descriptor = wgpu::DeviceDescriptor {
                label: Some("kuroko stage"),
                required_limits: adapter.limits(),
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            };
            let opened = adapter.request_device(&descriptor).await;
            let (device, queue) = opened.map_err(|error| none(&error))?;
            Ok(Self {
                device,
                queue,
                adapter: adapter.get_info().name,
            })
        })
    }

    /// What draws.
    pub fn adapter(&self) -> &str {
        &self.adapter
    }

    /// The stage once everything on it is in its place, `width` pixels wide.
    /// Its files are in `root`, and `effects` has the programs of the game's own
    /// effects. A card stands in for a video.
    pub fn still(
        &self,
        mut snapshot: StageSnapshot,
        root: impl Into<PathBuf>,
        effects: BTreeMap<String, String>,
        width: u32,
    ) -> Result<RgbaImage, OffscreenError> {
        let shape = f64::from(snapshot.height.max(1)) / f64::from(snapshot.width.max(1));
        let height = (f64::from(width) * shape).round() as u32;
        if let Some(video) = &mut snapshot.video {
            video.path = None;
        }
        let stage = StageView::new().with_root(root).with_ground(GROUND);
        let mut stage = stage.with_effects(effects);
        stage.show(StageState::settled(snapshot));
        self.take(&mut stage, (width, height), MOMENT)
    }

    /// `stage` as it is at `time`, once the pictures it needs are there.
    pub fn take(
        &self,
        stage: &mut StageView,
        (width, height): (u32, u32),
        time: Duration,
    ) -> Result<RgbaImage, OffscreenError> {
        let largest = self.device.limits().max_texture_dimension_2d;
        if !(1..=largest).contains(&width) || !(1..=largest).contains(&height) {
            return Err(OffscreenError::Size(largest));
        }
        stage.prepare_once(&GpuContext::new(&self.device, &self.queue));
        stage.develop((width, height), FORMAT, PATIENCE);

        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let picture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("kuroko still"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let target = picture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let mut events = Vec::new();
        stage.render(&mut GpuFrame::new(GpuFrameParts::new(
            &self.device,
            &self.queue,
            &target,
            FORMAT,
            (width, height),
            1.0,
            time,
            &mut encoder,
            &mut events,
        )));

        // Rows are read at multiples of 256 bytes.
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kuroko still"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            picture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);
        let failed = |error: &dyn std::fmt::Display| OffscreenError::Read(error.to_string());
        let (told, heard) = std::sync::mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |mapped| {
            // Nobody listens any more once the device is lost.
            let _ = told.send(mapped);
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|error| failed(&error))?;
        let mapped = heard.recv().map_err(|error| failed(&error))?;
        mapped.map_err(|error| failed(&error))?;
        let bytes = buffer
            .get_mapped_range(..)
            .map_err(|error| failed(&error))?;
        let rows = bytes.chunks_exact(row as usize);
        let rgba: Vec<u8> = rows
            .flat_map(|bytes| &bytes[..width as usize * 4])
            .copied()
            .collect();
        Ok(RgbaImage::from_raw(width, height, rgba).expect("every row was read"))
    }
}
