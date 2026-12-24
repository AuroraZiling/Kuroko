//! The functions of Live2D's core library, by the names and with the arguments
//! that its reference gives them.
#![allow(unsafe_code)]

use std::ffi::{c_char, c_void};

/// The memory of a file, once the library has read it.
pub(crate) type Moc = c_void;
/// The memory of a model.
pub(crate) type Body = c_void;
type Pair = [f32; 2];

macro_rules! functions {
    (always { $($field:ident = $name:literal: fn($($arg:ty),*) $(-> $out:ty)?;)* }
     maybe { $($(#[$doc:meta])* $maybe:ident = $maybe_name:literal:
        fn($($maybe_arg:ty),*) $(-> $maybe_out:ty)?;)* }) => {
        /// The functions this crate calls.
        #[derive(Clone, Copy)]
        pub(crate) struct Functions {
            $(pub(crate) $field: unsafe extern "system" fn($($arg),*) $(-> $out)?,)*
            $($(#[$doc])* pub(crate) $maybe:
                Option<unsafe extern "system" fn($($maybe_arg),*) $(-> $maybe_out)?>,)*
        }

        #[cfg(not(target_arch = "wasm32"))]
        impl Functions {
            fn of(library: &libloading::Library) -> Result<Self, String> {
                // SAFETY: the types are those of the library's reference.
                unsafe {
                    Ok(Self {
                        $($field: *library
                            .get(concat!($name, "\0").as_bytes())
                            .map_err(|_| concat!("it has no `", $name, "`"))?,)*
                        $($maybe: library
                            .get(concat!($maybe_name, "\0").as_bytes())
                            .ok()
                            .map(|function| *function),)*
                    })
                }
            }
        }
    };
}

functions! {
    always {
    version = "csmGetVersion": fn() -> u32;
    revive = "csmReviveMocInPlace": fn(*mut c_void, u32) -> *mut Moc;
    size_of_model = "csmGetSizeofModel": fn(*const Moc) -> u32;
    initialize = "csmInitializeModelInPlace": fn(*const Moc, *mut c_void, u32) -> *mut Body;
    update = "csmUpdateModel": fn(*mut Body);
    canvas = "csmReadCanvasInfo": fn(*const Body, *mut Pair, *mut Pair, *mut f32);
    parameter_count = "csmGetParameterCount": fn(*const Body) -> i32;
    parameter_ids = "csmGetParameterIds": fn(*const Body) -> *const *const c_char;
    parameter_least = "csmGetParameterMinimumValues": fn(*const Body) -> *const f32;
    parameter_most = "csmGetParameterMaximumValues": fn(*const Body) -> *const f32;
    parameter_usual = "csmGetParameterDefaultValues": fn(*const Body) -> *const f32;
    parameter_values = "csmGetParameterValues": fn(*mut Body) -> *mut f32;
    part_count = "csmGetPartCount": fn(*const Body) -> i32;
    part_ids = "csmGetPartIds": fn(*const Body) -> *const *const c_char;
    part_opacities = "csmGetPartOpacities": fn(*mut Body) -> *mut f32;
    count = "csmGetDrawableCount": fn(*const Body) -> i32;
    constant_flags = "csmGetDrawableConstantFlags": fn(*const Body) -> *const u8;
    dynamic_flags = "csmGetDrawableDynamicFlags": fn(*const Body) -> *const u8;
    textures = "csmGetDrawableTextureIndices": fn(*const Body) -> *const i32;
    opacities = "csmGetDrawableOpacities": fn(*const Body) -> *const f32;
    mask_counts = "csmGetDrawableMaskCounts": fn(*const Body) -> *const i32;
    masks = "csmGetDrawableMasks": fn(*const Body) -> *const *const i32;
    vertex_counts = "csmGetDrawableVertexCounts": fn(*const Body) -> *const i32;
    positions = "csmGetDrawableVertexPositions": fn(*const Body) -> *const *const Pair;
    uvs = "csmGetDrawableVertexUvs": fn(*const Body) -> *const *const Pair;
    index_counts = "csmGetDrawableIndexCounts": fn(*const Body) -> *const i32;
    indices = "csmGetDrawableIndices": fn(*const Body) -> *const *const u16;
    }
    maybe {
    /// Since 4.2.
    consistent = "csmHasMocConsistency": fn(*mut c_void, u32) -> i32;
    /// The drawables' order until 5.2.
    drawable_orders = "csmGetDrawableRenderOrders": fn(*const Body) -> *const i32;
    /// Since 5.3 that of the offscreens after them, too.
    orders = "csmGetRenderOrders": fn(*const Body) -> *const i32;
    /// Since 4.2.
    tints = "csmGetDrawableMultiplyColors": fn(*const Body) -> *const [f32; 4];
    /// Since 4.2.
    screens = "csmGetDrawableScreenColors": fn(*const Body) -> *const [f32; 4];
    /// Since 3.3.
    part_parents = "csmGetPartParentPartIndices": fn(*const Body) -> *const i32;
    /// Since 4.2.
    parents = "csmGetDrawableParentPartIndices": fn(*const Body) -> *const i32;
    /// Since 5.3, as all that follow: parts that are drawn by themselves first.
    offscreen_count = "csmGetOffscreenCount": fn(*const Body) -> i32;
    offscreen_owners = "csmGetOffscreenOwnerIndices": fn(*const Body) -> *const i32;
    offscreen_opacities = "csmGetOffscreenOpacities": fn(*const Body) -> *const f32;
    offscreen_tints = "csmGetOffscreenMultiplyColors": fn(*const Body) -> *const [f32; 4];
    offscreen_screens = "csmGetOffscreenScreenColors": fn(*const Body) -> *const [f32; 4];
    offscreen_mask_counts = "csmGetOffscreenMaskCounts": fn(*const Body) -> *const i32;
    offscreen_masks = "csmGetOffscreenMasks": fn(*const Body) -> *const *const i32;
    offscreen_flags = "csmGetOffscreenConstantFlags": fn(*const Body) -> *const u8;
    }
}

/// The library, for as long as a model needs it.
pub(crate) struct Core {
    pub(crate) functions: Functions,
    #[cfg(not(target_arch = "wasm32"))]
    _library: Option<libloading::Library>,
}

impl Core {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn load(file: &std::path::Path) -> Result<Self, String> {
        // SAFETY: the file is the one that whoever set up this computer or this
        // program put there, never one of a game that is opened.
        let library = unsafe { libloading::Library::new(file) };
        let library = library.map_err(|error| error.to_string())?;
        Ok(Self {
            functions: Functions::of(&library)?,
            _library: Some(library),
        })
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn load(_file: &std::path::Path) -> Result<Self, String> {
        Err("a browser cannot load it".to_owned())
    }

    /// With functions that are not in a library.
    #[cfg(test)]
    pub(crate) fn of(functions: Functions) -> Self {
        Self {
            functions,
            _library: None,
        }
    }

    pub(crate) fn version(&self) -> u32 {
        // SAFETY: it takes nothing.
        unsafe { (self.functions.version)() }
    }
}
