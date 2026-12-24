//! Music that follows other music to the sample.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use kira::{
    Frame,
    info::Info,
    sound::{
        FromFileError, Sound, SoundData,
        streaming::{StreamingSoundData, StreamingSoundHandle},
    },
};

/// What plays once a sound ended.
#[derive(Clone, Default)]
pub(crate) struct Queue(Arc<Mutex<Waiting>>);

#[derive(Default)]
struct Waiting {
    next: Option<Box<dyn Sound>>,
    /// What ended: the audio thread lets go of no memory.
    spent: Option<Box<dyn Sound>>,
    /// Whether everything ended, and nothing can follow any more.
    closed: bool,
}

impl Queue {
    /// Plays `next` after what plays now, or gives it back when nothing does.
    pub(crate) fn put(&self, next: Box<dyn Sound>) -> Result<(), Box<dyn Sound>> {
        let mut waiting = self.lock();
        if waiting.closed {
            return Err(next);
        }
        waiting.next = Some(next);
        Ok(())
    }

    /// Takes back what has not begun yet; returns whether there was anything.
    pub(crate) fn clear(&self) -> bool {
        let next = self.lock().next.take();
        next.is_some()
    }

    /// Lets go of what ended.
    pub(crate) fn tidy(&self) {
        let spent = self.lock().spent.take();
        drop(spent);
    }

    fn lock(&self) -> MutexGuard<'_, Waiting> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// A sound, and what its [`Queue`] has after it.
pub(crate) struct Chain {
    first: StreamingSoundData<FromFileError>,
    queue: Queue,
}

impl Chain {
    pub(crate) fn new(first: StreamingSoundData<FromFileError>, queue: Queue) -> Self {
        Self { first, queue }
    }
}

impl SoundData for Chain {
    type Error = FromFileError;
    type Handle = StreamingSoundHandle<FromFileError>;

    fn into_sound(self) -> Result<(Box<dyn Sound>, Self::Handle), Self::Error> {
        let (now, handle) = self.first.into_sound()?;
        let chained = Chained {
            now,
            queue: self.queue,
            expects: false,
            over: false,
        };
        Ok((Box::new(chained), handle))
    }
}

struct Chained {
    now: Box<dyn Sound>,
    queue: Queue,
    /// Whether something waits.
    expects: bool,
    over: bool,
}

impl Chained {
    /// Goes on to what waits, if `now` ended; returns whether it does.
    fn turn(&mut self) -> bool {
        if !self.now.finished() || self.over {
            return false;
        }
        // The other thread holds it for a moment only: the next block will do.
        let Ok(mut waiting) = self.queue.0.try_lock() else {
            return false;
        };
        match waiting.next.take() {
            Some(mut next) => {
                next.on_start_processing();
                waiting.spent = Some(std::mem::replace(&mut self.now, next));
                self.expects = false;
                true
            }
            None => {
                waiting.closed = true;
                self.over = true;
                false
            }
        }
    }
}

impl Sound for Chained {
    fn on_start_processing(&mut self) {
        self.now.on_start_processing();
        if let Ok(waiting) = self.queue.0.try_lock() {
            self.expects = waiting.next.is_some();
        }
    }

    fn process(&mut self, out: &mut [Frame], dt: f64, info: &Info) {
        if !self.expects {
            self.now.process(out, dt, info);
            self.turn();
            return;
        }
        // Frame by frame, to know which one is the last.
        for frame in out {
            *frame = self.now.process_one(dt, info);
            // A stream notices its end one silent frame too late.
            if self.turn() {
                *frame = self.now.process_one(dt, info);
            }
        }
    }

    fn finished(&self) -> bool {
        self.over
    }
}
