//! Where the story's sound goes.

use kuroko_audio::AudioBusConfig;
use kuroko_vm::AudioCommand;

/// Where a game's sounds are.
#[cfg(not(target_arch = "wasm32"))]
const SOUNDS: &str = "assets/audio/";

/// The sound of one playthrough: played here, or handed to the host, which
/// plays it with the Web Audio API.
pub(crate) enum Sound {
    /// Commands are handed back to the host.
    Host,
    /// Commands are run at once.
    #[cfg(not(target_arch = "wasm32"))]
    Native(Box<kuroko_audio::Audio>),
}

impl Sound {
    /// Plays the files in `root` on this device; silence without a device.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn native(root: &std::path::Path, config: AudioBusConfig) -> Self {
        let output = kuroko_audio::NativeOutput::new(kuroko_audio::folder(root));
        let audio = match output {
            Ok(output) => kuroko_audio::Audio::new(output, config),
            Err(error) => {
                log::warn!("the game plays without sound: {error}");
                kuroko_audio::Audio::new(kuroko_audio::SilentOutput, config)
            }
        };
        Self::Native(Box::new(audio))
    }

    /// Runs `commands` and returns those left for the host.
    pub(crate) fn run(&mut self, commands: Vec<AudioCommand>) -> Vec<AudioCommand> {
        match self {
            Self::Host => commands,
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(audio) => {
                audio.run(&commands);
                Vec::new()
            }
        }
    }

    /// Makes the files of the next beats ready where they are played here.
    pub(crate) fn preload(&mut self, paths: &[String]) {
        match self {
            Self::Host => _ = paths,
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(audio) => {
                let sounds = paths.iter().filter(|path| path.starts_with(SOUNDS));
                audio.preload(&sounds.cloned().collect::<Vec<_>>());
            }
        }
    }

    /// Changes the settings; the host asks for them itself.
    pub(crate) fn configure(&mut self, config: AudioBusConfig) {
        match self {
            Self::Host => drop(config),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(audio) => audio.configure(config),
        }
    }

    /// Whether a voice line plays here. Music ducks until this has been asked
    /// after its end.
    pub(crate) fn voice_playing(&mut self) -> bool {
        match self {
            Self::Host => false,
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(audio) => {
                audio.poll();
                audio.voice_playing()
            }
        }
    }
}
