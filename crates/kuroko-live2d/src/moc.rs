//! A model in the memory of Live2D's core library.
#![allow(unsafe_code)]

use std::{
    alloc::{Layout, alloc_zeroed, dealloc, handle_alloc_error},
    ffi::{CStr, c_char},
    ptr::NonNull,
    slice,
    sync::Arc,
};

use kuroko_model::ModelError;

use crate::core::{self, Core};

/// What the library asks of the memory of a file, and of that of a model.
const FILE_ALIGNMENT: usize = 64;
const MODEL_ALIGNMENT: usize = 16;

/// Memory that begins at a multiple of something.
struct Memory {
    at: NonNull<u8>,
    layout: Layout,
}

impl Memory {
    fn new(size: usize, alignment: usize) -> Result<Self, ModelError> {
        let layout = Layout::from_size_align(size.max(1), alignment);
        let layout = layout.map_err(|error| ModelError::Broken(error.to_string()))?;
        // SAFETY: it is at least one byte.
        let at = unsafe { alloc_zeroed(layout) };
        let at = NonNull::new(at).unwrap_or_else(|| handle_alloc_error(layout));
        Ok(Self { at, layout })
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: it was allocated with this layout, and is given back once.
        unsafe { dealloc(self.at.as_ptr(), self.layout) };
    }
}

/// A `.moc3` file that the library has read.
pub(crate) struct Moc {
    core: Arc<Core>,
    moc: NonNull<core::Moc>,
    _memory: Memory,
}

// SAFETY: once it is read, nobody writes to it, and the library has no state
// that belongs to a thread.
unsafe impl Send for Moc {}
// SAFETY: as above.
unsafe impl Sync for Moc {}

impl Moc {
    pub(crate) fn new(core: &Arc<Core>, content: &[u8]) -> Result<Arc<Self>, ModelError> {
        let broken = |message: &str| ModelError::Broken(message.to_owned());
        let size = u32::try_from(content.len()).map_err(|_| broken("the .moc3 is too large"))?;
        let memory = Memory::new(content.len(), FILE_ALIGNMENT)?;
        let at = memory.at.as_ptr();
        // SAFETY: the memory is as long as the content, and aligned as the
        // library asks for.
        let moc = unsafe {
            at.copy_from_nonoverlapping(content.as_ptr(), content.len());
            // Without this, a broken file could have the library read anywhere.
            if let Some(consistent) = core.functions.consistent
                && consistent(at.cast(), size) == 0
            {
                return Err(broken(
                    "the .moc3 is broken, or newer than the library can read",
                ));
            }
            (core.functions.revive)(at.cast(), size)
        };
        let moc = NonNull::new(moc);
        let moc = moc.ok_or_else(|| broken("the library cannot read the .moc3"))?;
        Ok(Arc::new(Self {
            core: Arc::clone(core),
            moc,
            _memory: memory,
        }))
    }
}

/// One model of a file.
pub(crate) struct Body {
    moc: Arc<Moc>,
    body: NonNull<core::Body>,
    _memory: Memory,
}

// SAFETY: all of its memory is its own, and the library has no state that
// belongs to a thread.
unsafe impl Send for Body {}

/// Something that is drawn: a mesh, or what others were drawn as.
pub(crate) struct Look<'a> {
    pub(crate) flags: u8,
    pub(crate) opacity: f32,
    pub(crate) tint: [f32; 3],
    pub(crate) screen: [f32; 3],
    /// The meshes that say where it is to be seen; less than 0 for one that was
    /// left out.
    pub(crate) masks: &'a [i32],
    /// The part it is in, or less than 0.
    pub(crate) parent: i32,
    pub(crate) order: i32,
}

impl Body {
    pub(crate) fn new(moc: &Arc<Moc>) -> Result<Self, ModelError> {
        let functions = &moc.core.functions;
        // SAFETY: the file was read, and the memory is as large and aligned as
        // the library asks for.
        let (memory, body) = unsafe {
            let size = (functions.size_of_model)(moc.moc.as_ptr());
            let memory = Memory::new(size as usize, MODEL_ALIGNMENT)?;
            let at = memory.at.as_ptr().cast();
            let body = (functions.initialize)(moc.moc.as_ptr(), at, size);
            (memory, body)
        };
        let body = NonNull::new(body);
        let body = body.ok_or_else(|| {
            let message = "the library cannot make a model of the .moc3";
            ModelError::Broken(message.to_owned())
        })?;
        Ok(Self {
            moc: Arc::clone(moc),
            body,
            _memory: memory,
        })
    }

    /// Another one of the same file.
    pub(crate) fn again(&self) -> Result<Self, ModelError> {
        Self::new(&self.moc)
    }

    fn functions(&self) -> &core::Functions {
        &self.moc.core.functions
    }

    /// Has everything follow from the parameters and the parts.
    pub(crate) fn update(&mut self) {
        // SAFETY: the model is whole, and nobody else has it.
        unsafe { (self.functions().update)(self.body.as_ptr()) };
    }

    /// The middle in pixels from the left top, and the pixels a unit has.
    pub(crate) fn canvas(&self) -> ([f32; 2], f32) {
        let (mut size, mut origin, mut unit) = ([0.0; 2], [0.0; 2], 0.0);
        // SAFETY: the model is whole, and the three are there to be written.
        unsafe {
            (self.functions().canvas)(self.body.as_ptr(), &mut size, &mut origin, &mut unit);
        }
        (origin, unit)
    }

    /// An array that belongs to the model.
    ///
    /// # Safety
    ///
    /// `at` is null, or an array of the model with `count` in it.
    unsafe fn all<T>(&self, at: *const T, count: i32) -> &[T] {
        match usize::try_from(count) {
            // SAFETY: as the caller says; the model lives as long as `self`.
            Ok(count) if count > 0 && !at.is_null() => unsafe { slice::from_raw_parts(at, count) },
            _ => &[],
        }
    }

    /// # Safety
    ///
    /// As [`Self::all`], for an array of texts.
    unsafe fn names(&self, at: *const *const c_char, count: i32) -> Vec<String> {
        // SAFETY: as the caller says; each ends with a zero.
        let names = unsafe { self.all(at, count) }.iter();
        names
            .map(|&name| match name.is_null() {
                true => String::new(),
                // SAFETY: as above.
                false => unsafe { CStr::from_ptr(name) }
                    .to_string_lossy()
                    .into_owned(),
            })
            .collect()
    }

    /// The name, the least, the usual and the most of each parameter.
    pub(crate) fn parameters(&self) -> Vec<(String, [f32; 3])> {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        // SAFETY: the arrays are the model's, with one for each parameter.
        unsafe {
            let count = (functions.parameter_count)(body);
            let names = self.names((functions.parameter_ids)(body), count);
            let least = self.all((functions.parameter_least)(body), count);
            let usual = self.all((functions.parameter_usual)(body), count);
            let most = self.all((functions.parameter_most)(body), count);
            let values = least.iter().zip(usual).zip(most);
            let values = values.map(|((&least, &usual), &most)| [least, usual, most]);
            names.into_iter().zip(values).collect()
        }
    }

    /// What the parameters are, to be changed.
    pub(crate) fn values(&mut self) -> &mut [f32] {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        // SAFETY: the array is the model's, with one for each parameter, and is
        // there to be written.
        unsafe {
            let count = (functions.parameter_count)(body);
            let at = (functions.parameter_values)(body);
            match usize::try_from(count) {
                Ok(count) if !at.is_null() => slice::from_raw_parts_mut(at, count),
                _ => &mut [],
            }
        }
    }

    pub(crate) fn parts(&self) -> Vec<String> {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        // SAFETY: the array is the model's, with one for each part.
        unsafe {
            let count = (functions.part_count)(body);
            self.names((functions.part_ids)(body), count)
        }
    }

    /// How opaque the parts are, to be changed.
    pub(crate) fn part_opacities(&mut self) -> &mut [f32] {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        // SAFETY: as for the parameters.
        unsafe {
            let count = (functions.part_count)(body);
            let at = (functions.part_opacities)(body);
            match usize::try_from(count) {
                Ok(count) if !at.is_null() => slice::from_raw_parts_mut(at, count),
                _ => &mut [],
            }
        }
    }

    /// The part that each part is in; nothing where the library does not say.
    pub(crate) fn part_parents(&self) -> &[i32] {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        let Some(parents) = functions.part_parents else {
            return &[];
        };
        // SAFETY: the array is the model's, with one for each part.
        unsafe { self.all(parents(body), (functions.part_count)(body)) }
    }

    /// How many meshes there are.
    pub(crate) fn len(&self) -> usize {
        // SAFETY: the model is whole.
        let count = unsafe { (self.functions().count)(self.body.as_ptr()) };
        usize::try_from(count).unwrap_or_default()
    }

    /// How each mesh is drawn, whether it is to be seen, and the picture it is
    /// cut out of.
    pub(crate) fn looks(&self) -> Vec<(Look<'_>, bool, i32)> {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        // SAFETY: the arrays are the model's, with one for each mesh, and those
        // of the masks as long as the counts say.
        unsafe {
            let count = (functions.count)(body);
            let flags = self.all((functions.constant_flags)(body), count);
            let now = self.all((functions.dynamic_flags)(body), count);
            let textures = self.all((functions.textures)(body), count);
            let opacities = self.all((functions.opacities)(body), count);
            let mask_counts = self.all((functions.mask_counts)(body), count);
            let masks = self.all((functions.masks)(body), count);
            let orders = functions.orders.or(functions.drawable_orders);
            let orders = orders.map_or(&[][..], |orders| self.all(orders(body), count));
            let tints = functions.tints;
            let tints = tints.map_or(&[][..], |tints| self.all(tints(body), count));
            let screens = functions.screens;
            let screens = screens.map_or(&[][..], |screens| self.all(screens(body), count));
            let parents = functions.parents;
            let parents = parents.map_or(&[][..], |parents| self.all(parents(body), count));
            let look = |at: usize| {
                let look = Look {
                    flags: *flags.get(at)?,
                    opacity: *opacities.get(at)?,
                    tint: tints.get(at).map_or([1.0; 3], |&[r, g, b, _]| [r, g, b]),
                    screen: screens.get(at).map_or([0.0; 3], |&[r, g, b, _]| [r, g, b]),
                    masks: self.all(*masks.get(at)?, *mask_counts.get(at)?),
                    parent: parents.get(at).copied().unwrap_or(-1),
                    order: orders.get(at).copied().unwrap_or(at as i32),
                };
                Some((look, now.get(at)? & 1 != 0, *textures.get(at)?))
            };
            (0..self.len()).map_while(look).collect()
        }
    }

    /// The parts that are drawn by themselves first, and what they are put on
    /// the others as. Their parent is the part itself.
    pub(crate) fn offscreens(&self) -> Vec<Look<'_>> {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        let (Some(count), Some(owners), Some(opacities), Some(orders)) = (
            functions.offscreen_count,
            functions.offscreen_owners,
            functions.offscreen_opacities,
            functions.orders,
        ) else {
            return Vec::new();
        };
        // SAFETY: the arrays are the model's, with one for each offscreen; the
        // order has those of the meshes first.
        unsafe {
            let (count, meshes) = (count(body), (functions.count)(body));
            if count <= 0 {
                return Vec::new();
            }
            let owners = self.all(owners(body), count);
            let opacities = self.all(opacities(body), count);
            let orders = self.all(orders(body), meshes.saturating_add(count));
            let orders = orders.get(self.len()..).unwrap_or_default();
            let tints = functions.offscreen_tints;
            let tints = tints.map_or(&[][..], |tints| self.all(tints(body), count));
            let screens = functions.offscreen_screens;
            let screens = screens.map_or(&[][..], |screens| self.all(screens(body), count));
            let flags = functions.offscreen_flags;
            let flags = flags.map_or(&[][..], |flags| self.all(flags(body), count));
            let mask_counts = functions.offscreen_mask_counts;
            let mask_counts = mask_counts.map_or(&[][..], |counts| self.all(counts(body), count));
            let masks = functions.offscreen_masks;
            let masks = masks.map_or(&[][..], |masks| self.all(masks(body), count));
            let look = |at: usize| {
                let masks = masks.get(at).zip(mask_counts.get(at));
                Some(Look {
                    flags: flags.get(at).copied().unwrap_or_default(),
                    opacity: *opacities.get(at)?,
                    tint: tints.get(at).map_or([1.0; 3], |&[r, g, b, _]| [r, g, b]),
                    screen: screens.get(at).map_or([0.0; 3], |&[r, g, b, _]| [r, g, b]),
                    masks: masks.map_or(&[], |(&masks, &count)| self.all(masks, count)),
                    parent: *owners.get(at)?,
                    order: *orders.get(at)?,
                })
            };
            (0..owners.len()).map_while(look).collect()
        }
    }

    /// Where the corners of a mesh are, and where in their picture.
    pub(crate) fn corners(&self, mesh: usize) -> (&[[f32; 2]], &[[f32; 2]]) {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        // SAFETY: the arrays are the model's, with one for each mesh, and as
        // many corners in each as the counts say.
        unsafe {
            let count = (functions.count)(body);
            let counts = self.all((functions.vertex_counts)(body), count);
            let positions = self.all((functions.positions)(body), count);
            let uvs = self.all((functions.uvs)(body), count);
            match (counts.get(mesh), positions.get(mesh), uvs.get(mesh)) {
                (Some(&count), Some(&positions), Some(&uvs)) => {
                    (self.all(positions, count), self.all(uvs, count))
                }
                _ => (&[], &[]),
            }
        }
    }

    /// Which three corners each triangle of a mesh has.
    pub(crate) fn indices(&self, mesh: usize) -> &[u16] {
        let (functions, body) = (self.functions(), self.body.as_ptr());
        // SAFETY: as above.
        unsafe {
            let count = (functions.count)(body);
            let counts = self.all((functions.index_counts)(body), count);
            let indices = self.all((functions.indices)(body), count);
            match (counts.get(mesh), indices.get(mesh)) {
                (Some(&count), Some(&indices)) => self.all(indices, count),
                _ => &[],
            }
        }
    }
}
