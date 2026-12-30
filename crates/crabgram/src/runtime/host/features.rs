use core::{ffi::c_void, marker::PhantomPinned, pin::Pin, ptr};
use std::sync::Arc;

use super::ControlState;
use crate::runtime::lv2::{CHANGE_REQUEST_URI, Feature, STATE_UPDATE_URI};

pub type UpdateStateFn = unsafe extern "C" fn(handle: *mut c_void, index: u32, state: u32) -> u32;

pub type RequestChangeFn = unsafe extern "C" fn(handle: *mut c_void, index: u32, value: f32) -> u32;

#[repr(C)]
pub struct StateUpdate {
    pub handle: *mut c_void,
    pub update_state: Option<UpdateStateFn>,
}

#[repr(C)]
pub struct ChangeRequest {
    pub handle: *mut c_void,
    pub request_change: Option<RequestChangeFn>,
}

pub const SUCCESS: u32 = 0;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Refusal {
    Unknown,
    InvalidIndex,
    Unsupported,
}

impl Refusal {
    pub(super) const fn of_status(status: u32) -> Result<(), Self> {
        match status {
            SUCCESS => Ok(()),
            2 => Err(Self::InvalidIndex),
            _ => Err(Self::Unknown),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum HostRefusal {
    Unknown,
    InvalidIndex,
}

impl HostRefusal {
    pub(super) const fn status(self) -> u32 {
        match self {
            Self::Unknown => 1,
            Self::InvalidIndex => 2,
        }
    }
}

pub trait HostCalls {
    /// # Errors
    ///
    /// When the host refuses the state.
    fn update_state(&self, index: u32, state: ControlState) -> Result<(), HostRefusal>;

    /// # Errors
    ///
    /// When the host refuses the change.
    fn request_change(&self, index: u32, value: f32) -> Result<(), HostRefusal>;
}

fn status(result: Result<(), HostRefusal>) -> u32 {
    result.map_or_else(HostRefusal::status, |()| SUCCESS)
}

/// # Safety
///
/// `handle` must point to a live `H` that this thread may use.
unsafe extern "C" fn update_state<H: HostCalls>(
    handle: *mut c_void,
    index: u32,
    state: u32,
) -> u32 {
    // SAFETY: as this function requires.
    let host = unsafe { &*handle.cast::<H>() };

    status(
        ControlState::from_number(state).map_or(Err(HostRefusal::Unknown), |state| {
            host.update_state(index, state)
        }),
    )
}

/// # Safety
///
/// As for [`update_state`].
unsafe extern "C" fn request_change<H: HostCalls>(
    handle: *mut c_void,
    index: u32,
    value: f32,
) -> u32 {
    // SAFETY: as this function requires.
    let host = unsafe { &*handle.cast::<H>() };

    status(host.request_change(index, value))
}

pub struct HostFeatures<H>(Pin<Box<Inner<H>>>);

#[expect(
    clippy::non_send_fields_in_send_ty,
    reason = "the raw pointers of `Inner` are what this impl vouches for"
)]
// SAFETY: the pointers lead into the box, which moves along, and to the host, which the `Arc` keeps
// alive and any thread may use.
unsafe impl<H: Send + Sync> Send for HostFeatures<H> {}

struct Inner<H> {
    host: Arc<H>,
    state_update: StateUpdate,
    change_request: ChangeRequest,
    entries: [Feature; 2],
    list: [*const Feature; 3],
    _pinned: PhantomPinned,
}

impl<H: HostCalls> HostFeatures<H> {
    #[must_use]
    pub fn new(host: Arc<H>) -> Self {
        let handle = Arc::as_ptr(&host).cast_mut().cast();
        let mut inner = Box::new(Inner {
            state_update: StateUpdate {
                handle,
                update_state: Some(update_state::<H>),
            },
            change_request: ChangeRequest {
                handle,
                request_change: Some(request_change::<H>),
            },
            host,
            entries: [
                Feature {
                    uri: STATE_UPDATE_URI.as_ptr(),
                    data: ptr::null_mut(),
                },
                Feature {
                    uri: CHANGE_REQUEST_URI.as_ptr(),
                    data: ptr::null_mut(),
                },
            ],
            list: [ptr::null(); 3],
            _pinned: PhantomPinned,
        });

        inner.entries[0].data = ptr::from_mut(&mut inner.state_update).cast();
        inner.entries[1].data = ptr::from_mut(&mut inner.change_request).cast();
        inner.list = [
            ptr::from_ref(&inner.entries[0]),
            ptr::from_ref(&inner.entries[1]),
            ptr::null(),
        ];

        Self(Box::into_pin(inner))
    }
}

impl<H> HostFeatures<H> {
    /// Null-terminated, valid while `self` lives.
    #[must_use]
    pub fn list(&self) -> *const *const Feature {
        self.0.list.as_ptr()
    }

    #[must_use]
    pub fn host(&self) -> &H {
        &self.0.host
    }

    #[cfg(test)]
    pub(crate) fn state_update(&self) -> &StateUpdate {
        &self.0.state_update
    }

    #[cfg(test)]
    pub(crate) fn change_request(&self) -> &ChangeRequest {
        &self.0.change_request
    }
}
