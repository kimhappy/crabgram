use core::fmt;

use crate::{
    Plugin,
    anagram::{FRAMES, MIN_BPM},
};

/// By default silent, enabled and at `MIN_BPM`.
pub struct Block<P: Plugin>
where
    [(); P::CHANNELS]:,
{
    /// The input before the block, the output after it.
    pub audio: [[f32; FRAMES]; P::CHANNELS],
    /// After the block: the inputs with requested changes, and the outputs as written.
    pub controls: P::Controls,
    pub enabled: bool,
    pub reset: bool,
    pub bpm: f32,
}

impl<P: Plugin> Default for Block<P>
where
    [(); P::CHANNELS]:,
{
    fn default() -> Self {
        Self {
            audio: [[0.0; FRAMES]; P::CHANNELS],
            controls: P::Controls::default(),
            enabled: true,
            reset: false,
            bpm: MIN_BPM,
        }
    }
}

impl<P: Plugin> Clone for Block<P>
where
    [(); P::CHANNELS]:,
    P::Controls: Clone,
{
    fn clone(&self) -> Self {
        Self {
            audio: self.audio,
            controls: self.controls.clone(),
            enabled: self.enabled,
            reset: self.reset,
            bpm: self.bpm,
        }
    }
}

impl<P: Plugin> fmt::Debug for Block<P>
where
    [(); P::CHANNELS]:,
    P::Controls: fmt::Debug,
{
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Block")
            .field("audio", &self.audio)
            .field("controls", &self.controls)
            .field("enabled", &self.enabled)
            .field("reset", &self.reset)
            .field("bpm", &self.bpm)
            .finish()
    }
}

impl<P: Plugin> PartialEq for Block<P>
where
    [(); P::CHANNELS]:,
    P::Controls: PartialEq,
{
    fn eq(&self, other: &Self) -> bool {
        self.audio == other.audio
            && self.controls == other.controls
            && self.enabled == other.enabled
            && self.reset == other.reset
            && self.bpm == other.bpm
    }
}
