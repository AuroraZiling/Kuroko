//! Has the browser fetch and read the pictures of a stage.

use std::{path::PathBuf, sync::mpsc::Sender};

use kuroko_model::{Files, Opened, Texture};
use nsh_gpu::GpuWaker;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Blob, ImageBitmap, ImageBitmapOptions, PremultiplyAlpha, Response};

use crate::shelf::{Art, Done, Film, Job, Made, Pixels, cut, decode, drawn};

/// Whoever brings the pictures.
pub(crate) struct Readers {
    largest: u32,
    waker: GpuWaker,
    outbox: Sender<Done>,
    models: kuroko_model::Readers,
}

impl Readers {
    /// They put what they have into `outbox` and call `waker`. On the web
    /// every file has an address.
    pub(crate) fn new(
        _: Option<PathBuf>,
        largest: u32,
        waker: GpuWaker,
        outbox: Sender<Done>,
        models: kuroko_model::Readers,
    ) -> Self {
        Self {
            largest,
            waker,
            outbox,
            models,
        }
    }

    /// Whether somebody takes the job.
    pub(crate) fn ask(&self, Job { art, size }: Job) -> bool {
        let (largest, waker, outbox) = (self.largest, self.waker.clone(), self.outbox.clone());
        let models = self.models.clone();
        spawn_local(async move {
            let made = match &art {
                Art::File(source) => {
                    let read = fetch(source, largest).await;
                    read.map(Made::from)
                        .map_err(|error| format!("{source}: {error:?}"))
                }
                Art::Model(source) => open(source, largest, &models).await,
                Art::Card(card) => Ok(vec![(drawn(card, size, largest), 0.0)].into()),
                Art::Stack(_) => Err("a stack is put together by the painter".to_owned()),
            };
            if outbox.send(Done { art, size, made }).is_ok() {
                waker.wake();
            }
        });
        true
    }
}

/// Opens a model with every file it asks for.
async fn open(source: &str, largest: u32, models: &kuroko_model::Readers) -> Result<Made, String> {
    let mut files = Files::new();
    let mut model = loop {
        let opened = models.open(source, &files);
        match opened.map_err(|error| error.to_string())? {
            Opened::Model(model) => break model,
            Opened::Needs(asked) => {
                if asked.iter().all(|file| files.contains_key(file)) {
                    return Err(format!("{source} asks for the same files again"));
                }
                for file in asked {
                    let read = async { bytes(&download(&file).await?).await };
                    let read = read.await.map_err(|error| format!("{file}: {error:?}"))?;
                    files.insert(file, read.into());
                }
            }
        }
    };
    let mut film = Vec::new();
    for texture in model.take_textures() {
        let pixels = match texture {
            Texture::File {
                bytes,
                premultiplied: false,
            } => {
                let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(&bytes[..]));
                let read = async {
                    let blob = Blob::new_with_u8_array_sequence(&parts)?;
                    bitmap(&blob, largest).await
                };
                read.await.map_err(|error| format!("{source}: {error:?}"))?
            }
            texture => cut(texture, largest).map_err(|error| format!("{source}: {error}"))?,
        };
        film.push((pixels, 0.0));
    }
    Ok(Made {
        film,
        model: Some(model),
    })
}

async fn download(source: &str) -> Result<Blob, JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let response: Response = JsFuture::from(window.fetch_with_str(source))
        .await?
        .dyn_into()?;
    if !response.ok() {
        return Err(response.status().into());
    }
    Ok(JsFuture::from(response.blob()?).await?.dyn_into()?)
}

async fn bytes(blob: &Blob) -> Result<Vec<u8>, JsValue> {
    let bytes = JsFuture::from(blob.array_buffer()).await?;
    Ok(js_sys::Uint8Array::new(&bytes).to_vec())
}

async fn fetch(source: &str, largest: u32) -> Result<Film<Pixels>, JsValue> {
    let blob = download(source).await?;
    // The browser reads pictures beside the page, but only the first of one
    // that moves.
    let head = JsFuture::from(blob.slice_with_i32_and_i32(0, HEAD)?.array_buffer()).await?;
    if moves(&js_sys::Uint8Array::new(&head).to_vec()) {
        let bytes = bytes(&blob).await?;
        return decode(&bytes, largest).map_err(|error| error.to_string().into());
    }
    Ok(vec![(bitmap(&blob, largest).await?, 0.0)])
}

/// A picture as the browser reads it.
async fn bitmap(blob: &Blob, largest: u32) -> Result<Pixels, JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let options = ImageBitmapOptions::new();
    options.set_premultiply_alpha(PremultiplyAlpha::Premultiply);
    let read = |options: &ImageBitmapOptions| {
        window
            .create_image_bitmap_with_blob_and_image_bitmap_options(blob, options)
            .map(JsFuture::from)
    };
    let mut bitmap: ImageBitmap = read(&options)?.await?.dyn_into()?;
    let (width, height) = (bitmap.width(), bitmap.height());
    if width.max(height) > largest {
        let fits = f64::from(largest) / f64::from(width.max(height));
        let side = |side: u32| (f64::from(side) * fits).round().max(1.0) as u32;
        bitmap.close();
        options.set_resize_width(side(width));
        options.set_resize_height(side(height));
        bitmap = read(&options)?.await?.dyn_into()?;
    }
    Ok(Pixels {
        width: bitmap.width(),
        height: bitmap.height(),
        drawn: (width, height),
        rgba: Vec::new(),
        bitmap: Some(bitmap),
    })
}

/// What tells whether a picture moves is within so many bytes.
const HEAD: i32 = 4096;

fn moves(head: &[u8]) -> bool {
    let has = |name: &[u8]| head.windows(name.len()).any(|part| part == name);
    (head.starts_with(b"\x89PNG") && has(b"acTL")) || (head.starts_with(b"RIFF") && has(b"ANIM"))
}
