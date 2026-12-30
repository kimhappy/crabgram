use core::{ffi::CStr, iter};

use super::{
    Category, InfoProblem, Instrument, Licensing, Version,
    make::Fields,
    text::{is_unlisted, maintainer_of, minor, names_unlisted_license, next_license},
};
use crate::text::{fits_iri, is_blank, is_iri};

/// Everything about a plugin but its controls, written with [`info!`](macro@crate::info).
///
/// | Field | Holds |
/// | - | - |
/// | `uri` | a C string with a scheme; never change it after a release |
/// | `name` | the display name |
/// | `description` | one sentence |
/// | `abbreviation` | two or three uppercase letters or digits |
/// | `category` | a [`Category`] variant |
/// | `channels` | 1 or 2, processed in place |
/// | `instrument` | optional: the [`Instrument`] the plugin suits better |
/// | `licensing` | optional: a [`Licensing`] variant, `Off` by default |
/// | `license_document` | the IRI of the license text; required for a license outside the SPDX list |
///
/// `Cargo.toml` gives the rest: the package name, the first of `authors` as `"Name <email>"`,
/// `repository`, `license` and `version`. An [`InfoProblem`] fails to compile.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Info(pub(super) Fields);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Maintainer {
    name: &'static str,
    email: &'static str,
}

impl Maintainer {
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    #[must_use]
    pub const fn email(self) -> &'static str {
        self.email
    }
}

impl Info {
    #[must_use]
    pub const fn uri(&self) -> &'static str {
        match self.0.uri.to_str() {
            Ok(uri) => uri,
            Err(_) => unreachable!(),
        }
    }

    pub(crate) const fn c_uri(&self) -> &'static CStr {
        self.0.uri
    }

    #[must_use]
    pub const fn name(&self) -> &'static str {
        self.0.name
    }

    #[must_use]
    pub const fn description(&self) -> &'static str {
        self.0.description
    }

    #[must_use]
    pub const fn abbreviation(&self) -> &'static str {
        self.0.abbreviation
    }

    #[must_use]
    pub const fn category(&self) -> Category {
        self.0.category
    }

    #[must_use]
    pub const fn instrument(&self) -> Option<Instrument> {
        self.0.instrument
    }

    #[must_use]
    pub const fn channels(&self) -> u32 {
        self.0.channels
    }

    #[must_use]
    pub const fn licensing(&self) -> Licensing {
        self.0.licensing
    }

    #[must_use]
    pub const fn license_document(&self) -> Option<&'static str> {
        self.0.license_document
    }

    #[must_use]
    pub const fn package(&self) -> &'static str {
        self.0.package
    }

    #[must_use]
    pub const fn repository(&self) -> &'static str {
        self.0.repository
    }

    pub(super) const fn problem(&self) -> Option<InfoProblem> {
        let Fields {
            uri,
            name,
            channels,
            abbreviation,
            license_document,
            license,
            authors,
            repository,
            version,
            ..
        } = self.0;

        let document = match license_document {
            Some(document) => InfoProblem::of_license_document(document),
            None => None,
        };
        let field = InfoProblem::first([
            InfoProblem::of_uri(uri),
            if is_blank(name) {
                Some(InfoProblem::BlankName)
            } else {
                None
            },
            InfoProblem::of_channels(channels),
            InfoProblem::of_abbreviation(abbreviation),
            document,
        ]);

        let email = match maintainer_of(authors) {
            Some((_, email)) => email,
            None => "",
        };

        if field.is_some() {
            field
        } else if license_document.is_none() && names_unlisted_license(license) {
            Some(InfoProblem::UnlistedLicenseWithoutDocument)
        } else if email.is_empty() {
            Some(InfoProblem::MaintainerWithoutEmail)
        } else if !fits_iri(email.as_bytes()) {
            Some(InfoProblem::MaintainerEmailNotIri)
        } else if !is_iri(repository.as_bytes()) {
            Some(InfoProblem::RepositoryNotIri)
        } else if license.is_empty() {
            Some(InfoProblem::NoLicense)
        } else if minor(version).len() > 3 {
            Some(InfoProblem::MinorVersionPastLimit)
        } else {
            None
        }
    }

    #[must_use]
    pub fn bundle(&self) -> String {
        format!("{}.lv2", self.0.package)
    }

    #[must_use]
    pub fn binary(&self) -> String {
        format!("{}.so", self.0.package)
    }

    #[must_use]
    pub fn turtle(&self) -> String {
        format!("{}.ttl", self.0.package)
    }

    #[must_use]
    pub const fn maintainer(&self) -> Maintainer {
        let Some((name, email)) = maintainer_of(self.0.authors) else {
            unreachable!()
        };

        Maintainer { name, email }
    }

    #[must_use]
    pub const fn version(&self) -> &'static str {
        self.0.version
    }

    /// `(1000 × major + minor).patch`: `1.2.0` is `1002.0`.
    #[must_use]
    pub fn lv2_version(&self) -> Version {
        let mut parts = self
            .0
            .version
            .split(['.', '-', '+'])
            .map(str::parse::<u32>)
            .map(Result::unwrap_or_default);
        let mut next = || parts.next().unwrap_or_default();
        let (major, minor, patch) = (next(), next(), next());

        Version {
            minor: major.saturating_mul(1000).saturating_add(minor),
            micro: patch,
        }
    }

    fn license_ids(&self) -> impl Iterator<Item = &'static str> {
        iter::successors(next_license(self.0.license), |(_, rest)| next_license(rest))
            .map(|(id, _)| id)
    }

    /// One per license on the SPDX list; a `WITH` exception gets none.
    pub fn license_iris(&self) -> impl Iterator<Item = String> {
        self.license_ids()
            .filter(|it| !is_unlisted(it.as_bytes()))
            .map(|it| format!("http://spdx.org/licenses/{it}.html"))
    }
}
