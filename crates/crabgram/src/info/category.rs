#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
#[non_exhaustive]
pub enum Category {
    Amp,
    Cab,
    Delay,
    Distortion,
    Dynamic,
    Equalizer,
    Filter,
    Fuzz,
    Loader,
    Modulation,
    Overdrive,
    Pitch,
    Reverb,
    Synth,
    Utility,
}

impl Category {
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
