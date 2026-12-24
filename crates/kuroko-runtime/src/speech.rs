//! The voice of the system, for TSX.

#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;

use nsh_core::{JsonValue, prelude::*};

/// Reads texts aloud with the voice of a desktop. A browser has its own, and
/// on phones there is none yet.
#[class]
#[derive(Default)]
pub struct KurokoSpeech {
    #[cfg(not(target_arch = "wasm32"))]
    speaker: Option<Arc<kuroko_speech::Speaker>>,
}

#[class]
impl KurokoSpeech {
    /// A voice that is not opened yet.
    pub fn make() -> KurokoSpeech {
        Self::default()
    }

    /// Opens the voice. Gives the [`Voice`](kuroko_speech::Voice)s there are,
    /// or `null` where nothing can speak.
    pub async fn open(this: Instance<Self>) -> JsonValue {
        open(this).await
    }

    /// Says a text at once and cuts what is being said. It ends as the text
    /// does, or as it is cut. `manner` is a
    /// [`Manner`](kuroko_speech::Manner).
    pub async fn say(this: Instance<Self>, text: String, manner: JsonValue) -> Result<(), String> {
        say(this, text, manner).await
    }

    /// Cuts what is being said.
    pub fn stop(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(speaker) = &self.speaker {
            speaker.stop();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
async fn open(this: Instance<KurokoSpeech>) -> JsonValue {
    let opened = blocking(kuroko_speech::Speaker::open).await;
    let speaker = match opened {
        Ok(Ok(speaker)) => Arc::new(speaker),
        Ok(Err(error)) => {
            log::warn!("{error}");
            return JsonValue::Null;
        }
        Err(_) => return JsonValue::Null,
    };
    let voices = serde_json::to_value(speaker.voices()).unwrap_or_default();
    this.with_mut(|speech| speech.speaker = Some(speaker));
    voices
}

#[cfg(not(target_arch = "wasm32"))]
async fn say(this: Instance<KurokoSpeech>, text: String, manner: JsonValue) -> Result<(), String> {
    let manner = serde_json::from_value(manner).map_err(|error| error.to_string())?;
    let Some(speaker) = this.with(|speech| speech.speaker.clone()) else {
        return Ok(());
    };
    drop(this);
    let said = speaker.say(&text, manner);
    // The thread that speaks lets go of it, whatever happens.
    let _ = blocking(move || said.wait()).await;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn open(_: Instance<KurokoSpeech>) -> JsonValue {
    JsonValue::Null
}

#[cfg(target_arch = "wasm32")]
async fn say(_: Instance<KurokoSpeech>, _: String, _: JsonValue) -> Result<(), String> {
    Ok(())
}
