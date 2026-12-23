/// The block category the Anagram lists a plugin under.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum Category {
    /// `dg:AmpBlock`, in Amp & Cabs.
    Amp,
    /// `dg:CabBlock`, in Amp & Cabs.
    Cab,
    /// `dg:DelayBlock`, in Delays & Reverbs.
    Delay,
    /// `dg:DistortionBlock`, in Overdrive & Distortion.
    Distortion,
    /// `dg:DynamicBlock`, in EQs, Filters & Dynamics.
    Dynamic,
    /// `dg:EQBlock`, in EQs, Filters & Dynamics.
    Equalizer,
    /// `dg:FilterBlock`, in EQs, Filters & Dynamics.
    Filter,
    /// `dg:FuzzBlock`, in Overdrive & Distortion.
    Fuzz,
    /// `dg:LoaderBlock`, in Loaders & Utilities.
    Loader,
    /// `dg:ModulationBlock`, in Modulation, Synth & Pitch.
    Modulation,
    /// `dg:OverdriveBlock`, in Overdrive & Distortion.
    Overdrive,
    /// `dg:PitchBlock`, in Modulation, Synth & Pitch.
    Pitch,
    /// `dg:ReverbBlock`, in Delays & Reverbs.
    Reverb,
    /// `dg:SynthBlock`, in Modulation, Synth & Pitch.
    Synth,
    /// `dg:UtilityBlock`, in Loaders & Utilities.
    Utility,
}

impl Category {
    /// The class as a Turtle prefixed name.
    ///
    /// ```
    /// assert_eq!(crabgram::Category::Modulation.curie(), "dg:ModulationBlock");
    /// ```
    #[must_use]
    pub const fn curie(self) -> &'static str {
        match self {
            Self::Amp => "dg:AmpBlock",
            Self::Cab => "dg:CabBlock",
            Self::Delay => "dg:DelayBlock",
            Self::Distortion => "dg:DistortionBlock",
            Self::Dynamic => "dg:DynamicBlock",
            Self::Equalizer => "dg:EQBlock",
            Self::Filter => "dg:FilterBlock",
            Self::Fuzz => "dg:FuzzBlock",
            Self::Loader => "dg:LoaderBlock",
            Self::Modulation => "dg:ModulationBlock",
            Self::Overdrive => "dg:OverdriveBlock",
            Self::Pitch => "dg:PitchBlock",
            Self::Reverb => "dg:ReverbBlock",
            Self::Synth => "dg:SynthBlock",
            Self::Utility => "dg:UtilityBlock",
        }
    }
}
