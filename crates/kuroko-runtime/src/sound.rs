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
    /// Plays the game's `files` on this device; silence without a device.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn native(
        files: std::sync::Arc<kuroko_files::GameFiles>,
        config: AudioBusConfig,
    ) -> Self {
        use kuroko_audio::SoundFile;
        use kuroko_files::Place;

        let source = move |path: &str| match files.place(path) {
            Place::Loose(file) => Ok(SoundFile::Path(file)),
            Place::Packed(..) => Ok(SoundFile::Bytes(files.read(path)?.into())),
        };
        let audio = match kuroko_audio::NativeOutput::new(Box::new(source)) {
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

    /// How far the mouths of those whose voices play here are open.
    pub(crate) fn mouths(&mut self) -> std::collections::BTreeMap<String, f64> {
        match self {
            Self::Host => Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            Self::Native(audio) => audio.mouths().into_iter().collect(),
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
