//! The kinds of models this program was built to show.

use kuroko_model::Readers;

/// What opens the models of characters: always those of Inochi2D, and those of
/// Live2D and Spine where the features `live2d` and `spine` are on.
pub fn readers() -> Readers {
    let readers = Readers::default();
    #[cfg(feature = "spine")]
    let readers = readers.with(std::sync::Arc::new(kuroko_spine::Spine));
    #[cfg(all(feature = "live2d", not(target_arch = "wasm32")))]
    let readers = match live2d() {
        Some(live2d) => readers.with(live2d),
        None => readers,
    };
    readers
}

/// Live2D's library is looked for once: it stays loaded for good.
#[cfg(all(feature = "live2d", not(target_arch = "wasm32")))]
fn live2d() -> Option<std::sync::Arc<kuroko_live2d::Live2d>> {
    use std::sync::{Arc, OnceLock};

    static FOUND: OnceLock<Option<Arc<kuroko_live2d::Live2d>>> = OnceLock::new();
    let found = FOUND.get_or_init(|| match kuroko_live2d::Live2d::find() {
        Ok(live2d) => Some(Arc::new(live2d)),
        Err(error) => {
            log::warn!("characters are drawn from pictures, not from Live2D models: {error}");
            None
        }
    });
    found.clone()
}
