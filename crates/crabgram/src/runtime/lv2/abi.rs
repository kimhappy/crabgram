use core::{
    ffi::{CStr, c_char, c_void},
    ptr,
};

pub const STATE_UPDATE_URI: &CStr =
    c"http://www.darkglass.com/lv2/ns/lv2ext/control-port-state-update";

pub const CHANGE_REQUEST_URI: &CStr =
    c"http://kx.studio/ns/lv2ext/control-input-port-change-request";

pub const LICENSE_INTERFACE_URI: &CStr =
    c"http://www.darkglass.com/lv2/ns/lv2ext/license#interface";

pub const FREE_LICENSE_URI: &CStr = c"urn:darkglass:pablito";

pub type Handle = *mut c_void;

#[repr(C)]
#[derive(Debug)]
pub struct Feature {
    pub uri: *const c_char,
    pub data: *mut c_void,
}

pub type InstantiateFn = unsafe extern "C" fn(
    descriptor: *const Descriptor,
    sample_rate: f64,
    bundle_path: *const c_char,
    features: *const *const Feature,
) -> Handle;

pub type ConnectPortFn = unsafe extern "C" fn(instance: Handle, port: u32, data: *mut c_void);

pub type HandleFn = unsafe extern "C" fn(instance: Handle);

pub type RunFn = unsafe extern "C" fn(instance: Handle, sample_count: u32);

pub const NO_FEATURES: &[*const Feature] = &[ptr::null()];

#[repr(C)]
#[derive(Debug)]
pub struct Descriptor {
    pub uri: *const c_char,
    pub instantiate: Option<InstantiateFn>,
    pub connect_port: Option<ConnectPortFn>,
    pub activate: Option<HandleFn>,
    pub run: Option<RunFn>,
    pub deactivate: Option<HandleFn>,
    pub cleanup: Option<HandleFn>,
    pub extension_data: Option<unsafe extern "C" fn(uri: *const c_char) -> *const c_void>,
}

// SAFETY: safe code cannot follow its pointers.
unsafe impl Sync for Descriptor {}
