use core::ffi::CStr;

use crate::text::{fits_iri, has_scheme, is_iri};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, thiserror::Error)]
#[error("{}", self.message())]
#[non_exhaustive]
pub enum InfoProblem {
    UriNotUtf8,
    UriWithoutScheme,
    UriNotIri,
    BlankName,
    ChannelCount,
    Abbreviation,
    LicenseDocumentNotIri,
    UnlistedLicenseWithoutDocument,
    MaintainerWithoutEmail,
    MaintainerEmailNotIri,
    RepositoryNotIri,
    NoLicense,
    MinorVersionPastLimit,
}

impl InfoProblem {
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::UriNotUtf8 => "the URI must be UTF-8",
            Self::UriWithoutScheme => "the URI needs a scheme, as `urn:` or `https:`",
            Self::UriNotIri => "the URI cannot hold whitespace, control characters or <>\"{}|^`\\",
            Self::BlankName => "the name cannot be blank",
            Self::ChannelCount => "a plugin has 1 channel, for mono, or 2, for stereo",
            Self::Abbreviation => {
                "the abbreviation must be two or three uppercase letters or digits"
            }
            Self::LicenseDocumentNotIri => {
                "`license_document` is an IRI with a scheme, as `https:`, and without whitespace"
            }
            Self::UnlistedLicenseWithoutDocument => {
                "a license outside the SPDX list needs `license_document`, the IRI of its text"
            }
            Self::MaintainerWithoutEmail => {
                "Cargo.toml needs `authors = [\"Name <email>\"]`: the first author is the maintainer"
            }
            Self::MaintainerEmailNotIri => {
                "the e-mail of the first author cannot hold whitespace, control characters or <>\"{}|^`\\"
            }
            Self::RepositoryNotIri => {
                "Cargo.toml needs `repository`, an IRI with a scheme, as `https:`"
            }
            Self::NoLicense => "Cargo.toml needs `license`",
            Self::MinorVersionPastLimit => {
                "the minor version must stay below 1000: the LV2 version is 1000 × major + minor"
            }
        }
    }

    pub(super) const fn first<const N: usize>(problems: [Option<Self>; N]) -> Option<Self> {
        let mut index = 0;

        while index < N {
            if problems[index].is_some() {
                return problems[index];
            }

            index += 1;
        }

        None
    }

    pub(super) const fn of_uri(uri: &CStr) -> Option<Self> {
        if uri.to_str().is_err() {
            Some(Self::UriNotUtf8)
        } else if !has_scheme(uri.to_bytes()) {
            Some(Self::UriWithoutScheme)
        } else if !fits_iri(uri.to_bytes()) {
            Some(Self::UriNotIri)
        } else {
            None
        }
    }

    pub(super) const fn of_abbreviation(abbreviation: &str) -> Option<Self> {
        const fn fits(byte: u8) -> bool {
            byte.is_ascii_uppercase() || byte.is_ascii_digit()
        }

        match *abbreviation.as_bytes() {
            [first, second] if fits(first) && fits(second) => None,
            [first, second, third] if fits(first) && fits(second) && fits(third) => None,
            _ => Some(Self::Abbreviation),
        }
    }

    pub(super) const fn of_channels(channels: u32) -> Option<Self> {
        match channels {
            1 | 2 => None,
            _ => Some(Self::ChannelCount),
        }
    }

    pub(super) const fn of_license_document(document: &str) -> Option<Self> {
        if is_iri(document.as_bytes()) {
            None
        } else {
            Some(Self::LicenseDocumentNotIri)
        }
    }

    pub(super) const fn fail(self) -> ! {
        panic!("{}", self.message());
    }
}
