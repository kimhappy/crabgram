use crate::{Context, Controls, Info};

pub trait Plugin: Counts + Send + Sized + 'static {
    type Controls: Controls;

    const INFO: Info;

    /// Allocate everything here.
    #[must_use]
    fn new() -> Self;

    /// Real-time: no allocation, locks, I/O or panics.
    ///
    /// `controls` holds the inputs as set and the outputs as last written, all clamped to range.
    fn run(&mut self, controls: &Self::Controls, context: &mut Context<'_, Self>);
}

mod seal {
    #[diagnostic::on_unimplemented(
        message = "`Counts` comes with `Plugin`: implement `Plugin` for `{Self}` instead"
    )]
    pub trait Seal {}

    impl<P: super::Plugin> Seal for P {}
}

pub trait Counts: seal::Seal {
    const CHANNELS: usize;

    const PORTS: usize;
}

impl<P: Plugin> Counts for P {
    const CHANNELS: usize = P::INFO.channels() as usize;
    const PORTS: usize = crate::port::Layout::of::<P>().count() as usize;
}
