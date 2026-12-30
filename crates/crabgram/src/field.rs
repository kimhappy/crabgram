use core::{fmt, marker::PhantomData};

use crate::{Control, Controls};

pub mod access {
    pub trait Access: crate::sealed::SealedAccess + 'static {}

    #[diagnostic::on_unimplemented(
        message = "`request_change` moves an input, and this field is an output",
        note = "only the plugin writes an output: use `Context::write`"
    )]
    pub trait Requestable: Access {}

    #[diagnostic::on_unimplemented(
        message = "`set_state` takes an input, and this field is an output"
    )]
    pub trait Stateful: Access {
        type State: Copy + Into<crate::ControlState>;

        #[doc(hidden)]
        fn state_of(state: crate::ControlState) -> Self::State;
    }

    #[diagnostic::on_unimplemented(
        message = "`write` sets an output, and this field is an input",
        note = "ask the host to move an input with `Context::request_change`"
    )]
    pub trait Writable: Access {}

    #[derive(Clone, Copy, Debug)]
    pub struct Input;

    #[derive(Clone, Copy, Debug)]
    pub struct Blockable;

    #[derive(Clone, Copy, Debug)]
    pub struct Output;

    impl crate::sealed::SealedAccess for Input {}
    impl crate::sealed::SealedAccess for Blockable {}
    impl crate::sealed::SealedAccess for Output {}

    impl Access for Input {}
    impl Access for Blockable {}
    impl Access for Output {}

    impl Writable for Output {}

    impl Requestable for Input {}
    impl Requestable for Blockable {}

    impl Stateful for Input {
        type State = crate::Activity;

        fn state_of(state: crate::ControlState) -> crate::Activity {
            match state {
                crate::ControlState::Inactive => crate::Activity::Inactive,
                crate::ControlState::Normal | crate::ControlState::Blocked => {
                    crate::Activity::Active
                }
            }
        }
    }

    impl Stateful for Blockable {
        type State = crate::ControlState;

        fn state_of(state: crate::ControlState) -> crate::ControlState {
            state
        }
    }
}

type Marker<C, A, V> = fn() -> (C, A, V);

/// [`#[derive(Controls)]`](derive@crate::Controls) writes one per field, as `Params::GAIN`.
pub struct Field<C, A, V> {
    position: usize,
    marker: PhantomData<Marker<C, A, V>>,
}

impl<C: Controls, A: access::Access, V> Field<C, A, V> {
    pub(crate) const fn control(self) -> &'static Control {
        &C::CONTROLS[self.position]
    }
}

impl<C, A, V> Field<C, A, V> {
    pub(crate) const fn position(self) -> usize {
        self.position
    }
}

#[doc(hidden)]
#[must_use]
pub const fn make<C, A: access::Access, V>(position: usize) -> Field<C, A, V> {
    Field {
        position,
        marker: PhantomData,
    }
}

impl<C, A, V> Clone for Field<C, A, V> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C, A, V> Copy for Field<C, A, V> {}

impl<C, A, V> PartialEq for Field<C, A, V> {
    fn eq(&self, other: &Self) -> bool {
        self.position == other.position
    }
}

impl<C, A, V> Eq for Field<C, A, V> {}

impl<C: Controls, A: access::Access, V> AsRef<Control> for Field<C, A, V> {
    fn as_ref(&self) -> &Control {
        self.control()
    }
}

impl<C: Controls, A: access::Access, V> fmt::Debug for Field<C, A, V> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Field")
            .field("control", self.control())
            .field("position", &self.position)
            .finish()
    }
}
