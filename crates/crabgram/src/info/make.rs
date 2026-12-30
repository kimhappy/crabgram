use core::ffi::CStr;

use super::{Category, Info, Instrument, Licensing};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Fields {
    pub uri: &'static CStr,
    pub name: &'static str,
    pub description: &'static str,
    pub abbreviation: &'static str,
    pub category: Category,
    pub instrument: Option<Instrument>,
    pub channels: u32,
    pub licensing: Licensing,
    pub license_document: Option<&'static str>,
    pub package: &'static str,
    pub authors: &'static str,
    pub repository: &'static str,
    pub license: &'static str,
    pub version: &'static str,
}

#[must_use]
pub const fn checked(fields: Fields) -> Info {
    let info = Info(fields);

    match info.problem() {
        None => info,
        Some(problem) => problem.fail(),
    }
}
