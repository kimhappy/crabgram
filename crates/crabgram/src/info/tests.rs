use core::ffi::CStr;

use rstest::rstest;

use super::{
    Category, Info, InfoProblem, Licensing,
    make::{Fields, checked},
    text::{first_author, minor, names_unlisted_license},
};

fn fields(license: &'static str, version: &'static str) -> Fields {
    Fields {
        uri: c"urn:crabgram:test",
        name: "Test",
        description: "",
        abbreviation: "TST",
        category: Category::Utility,
        instrument: None,
        channels: 1,
        licensing: Licensing::Off,
        license_document: None,
        package: "test",
        authors: "Ada <ada@example.com>",
        repository: "https://example.com",
        license,
        version,
    }
}

const fn unchecked(fields: Fields) -> Info {
    Info(fields)
}

fn version_of(info: Info) -> (u32, u32) {
    let version = info.lv2_version();

    (version.minor(), version.micro())
}

fn info(license: &'static str, version: &'static str) -> Info {
    unchecked(fields(license, version))
}

#[rstest]
#[case::several(b"Ada <a@b>:Bob:Cy", b"Ada <a@b>")]
#[case::one(b"Ada <a@b>", b"Ada <a@b>")]
#[case::none(b"", b"")]
fn the_first_author_ends_at_the_first_colon(#[case] authors: &[u8], #[case] first: &[u8]) {
    assert_eq!(first_author(authors), first);
}

#[rstest]
#[case("1.2.3", b"2")]
#[case("0.1000.0-rc.1", b"1000")]
#[case("1", b"")]
#[case("1.", b"")]
fn the_minor_part_is_the_second_number(#[case] version: &str, #[case] part: &[u8]) {
    assert_eq!(minor(version), part);
}

fn problem_of(fields: Fields) -> Option<InfoProblem> {
    unchecked(fields).problem()
}

fn maintainer_problem(authors: &'static str) -> Option<InfoProblem> {
    problem_of(Fields {
        authors,
        ..fields("MIT", "0.1.0")
    })
}

#[rstest]
fn a_first_author_with_an_email_passes_whatever_follows() {
    assert_eq!(maintainer_problem("Ada <ada@example.com>:Bob"), None);
}

#[rstest]
fn an_email_on_a_later_author_does_not_count() {
    assert_eq!(
        maintainer_problem("Ada:Bob <bob@example.com>"),
        Some(InfoProblem::MaintainerWithoutEmail)
    );
}

#[rstest]
#[case::no_text(c"urn:\xff", InfoProblem::UriNotUtf8)]
#[case::empty(c"", InfoProblem::UriWithoutScheme)]
#[case::word(c"gain", InfoProblem::UriWithoutScheme)]
#[case::path(c"plugins/gain", InfoProblem::UriWithoutScheme)]
#[case::space(c"urn:a gain", InfoProblem::UriNotIri)]
#[case::delimiter(c"urn:a<b", InfoProblem::UriNotIri)]
fn a_uri_that_is_no_absolute_iri_is_a_problem(
    #[case] uri: &'static CStr,
    #[case] problem: InfoProblem,
) {
    assert_eq!(
        problem_of(Fields {
            uri,
            ..fields("MIT", "0.1.0")
        }),
        Some(problem)
    );
}

#[rstest]
#[case::empty("", Some(InfoProblem::LicenseDocumentNotIri))]
#[case::path("license.html", Some(InfoProblem::LicenseDocumentNotIri))]
#[case::space(
    "https://example.com/a license",
    Some(InfoProblem::LicenseDocumentNotIri)
)]
#[case::iri("https://example.com/l", None)]
fn a_license_document_is_an_iri_with_a_scheme(
    #[case] document: &'static str,
    #[case] problem: Option<InfoProblem>,
) {
    assert_eq!(
        problem_of(Fields {
            license_document: Some(document),
            ..fields("MIT", "0.1.0")
        }),
        problem
    );
}

#[rstest]
fn a_maintainer_email_with_a_forbidden_character_is_a_problem() {
    assert_eq!(
        problem_of(Fields {
            authors: "Someone <some one@example.com>",
            ..fields("MIT", "0.1.0")
        }),
        Some(InfoProblem::MaintainerEmailNotIri)
    );
}

#[rstest]
fn a_blank_name_is_a_problem() {
    assert_eq!(
        problem_of(Fields {
            name: " \t",
            ..fields("MIT", "0.1.0")
        }),
        Some(InfoProblem::BlankName)
    );
}

#[rstest]
#[case::missing("")]
#[case::no_scheme("github.com/x")]
#[case::space("https://example.com/a b")]
fn a_package_without_an_absolute_repository_is_a_problem(#[case] repository: &'static str) {
    assert_eq!(
        problem_of(Fields {
            repository,
            ..fields("MIT", "0.1.0")
        }),
        Some(InfoProblem::RepositoryNotIri)
    );
}

#[rstest]
fn a_package_without_a_license_is_a_problem() {
    assert_eq!(
        problem_of(fields("", "0.1.0")),
        Some(InfoProblem::NoLicense)
    );
}

#[rstest]
fn a_long_first_author_passes_in_a_const() {
    const AUTHORS: &str = "Ada Augusta King, Countess of Lovelace, Augusta King, Countess of Lovelace, Augusta King, Countess of Lovelace, Augusta King, Countess of Lovelace, Augusta King, Countess of Lovelace, <ada@example.com>:Bob";
    const MAINTAINER: &[u8] = first_author(AUTHORS.as_bytes());
    const INFO: Info = checked(Fields {
        uri: c"urn:crabgram:test",
        name: "Test",
        description: "",
        abbreviation: "TST",
        category: Category::Utility,
        instrument: None,
        channels: 1,
        licensing: Licensing::Off,
        license_document: None,
        package: "test",
        authors: AUTHORS,
        repository: "https://example.com",
        license: "MIT",
        version: "0.1.0",
    });

    assert_eq!(MAINTAINER.len(), AUTHORS.len() - ":Bob".len());
    assert_eq!(INFO.maintainer().email(), "ada@example.com");
}

#[rstest]
#[case::empty("Ada <>")]
#[case::blank("Ada < >")]
#[case::reversed("Ada >a<")]
#[case::open("Ada <a")]
fn an_email_without_text_between_its_brackets_does_not_count(#[case] authors: &'static str) {
    assert_eq!(
        maintainer_problem(authors),
        Some(InfoProblem::MaintainerWithoutEmail)
    );
}

#[rstest]
fn a_license_exception_names_no_license() {
    assert_eq!(
        info("(Apache-2.0 WITH LLVM-exception) OR MIT", "0.1.0")
            .license_iris()
            .collect::<Vec<_>>(),
        [
            "http://spdx.org/licenses/Apache-2.0.html",
            "http://spdx.org/licenses/MIT.html"
        ]
    );
}

#[rstest]
fn a_license_outside_the_spdx_list_has_no_spdx_iri() {
    let proprietary = info("LicenseRef-Proprietary", "0.1.0");
    let either = info("MIT OR DocumentRef-terms:LicenseRef-Custom", "0.1.0");

    assert_eq!(proprietary.license_iris().count(), 0);
    assert!(
        either
            .license_iris()
            .eq(["http://spdx.org/licenses/MIT.html".to_owned()])
    );
}

#[rstest]
#[case("MIT", false)]
#[case("LicenseRef-Proprietary", true)]
#[case("(MIT OR LicenseRef-Own)", true)]
#[case("Apache-2.0/DocumentRef-terms:LicenseRef-Custom", true)]
#[case("GPL-2.0-only WITH LicenseRef-Exception", false)]
#[case(
    "MIT AND (GPL-2.0-only WITH Classpath-exception-2.0) OR LicenseRef-X",
    true
)]
#[case("LicenseRefX", false)]
#[case("", false)]
fn an_unlisted_license_is_found_anywhere_but_in_an_exception(
    #[case] license: &str,
    #[case] unlisted: bool,
) {
    assert_eq!(names_unlisted_license(license), unlisted);
}

#[rstest]
fn a_license_outside_the_spdx_list_takes_a_document() {
    let document = Some("https://example.com/license");
    let documented = Fields {
        license_document: document,
        ..fields("MIT OR LicenseRef-Proprietary", "0.1.0")
    };

    assert_eq!(checked(documented).license_document(), document);
}

#[rstest]
fn a_license_outside_the_spdx_list_needs_a_document() {
    assert_eq!(
        problem_of(fields("MIT OR LicenseRef-Proprietary", "0.1.0")),
        Some(InfoProblem::UnlistedLicenseWithoutDocument)
    );
}

#[rstest]
#[case::prerelease("0.2.3-rc.1", (2, 3))]
#[case::no_patch("0.2", (2, 0))]
#[case::first_major("1.0.0", (1000, 0))]
#[case::build("1.2.3+build.7", (1002, 3))]
fn a_major_version_counts_a_thousand_minor_versions(
    #[case] cargo: &'static str,
    #[case] lv2: (u32, u32),
) {
    assert_eq!(version_of(info("MIT", cargo)), lv2);
}

#[rstest]
fn a_new_major_version_compares_as_newer() {
    assert!(version_of(info("MIT", "2.0.0")) > version_of(info("MIT", "1.999.999")));
}

#[rstest]
#[case::last("1.999.0", None)]
#[case::past_the_last("1.1000.0", Some(InfoProblem::MinorVersionPastLimit))]
fn a_minor_version_stays_below_a_thousand(
    #[case] cargo: &'static str,
    #[case] problem: Option<InfoProblem>,
) {
    assert_eq!(problem_of(fields("MIT", cargo)), problem);
}

#[rstest]
fn the_maintainer_is_the_trimmed_name_and_email_of_the_first_author() {
    let info = unchecked(Fields {
        authors: " Ada Lovelace < ada@example.com >:Bob <bob@example.com>",
        ..fields("MIT", "0.1.0")
    });

    assert_eq!(
        (info.maintainer().name(), info.maintainer().email()),
        ("Ada Lovelace", "ada@example.com")
    );
}

#[rstest]
#[case::two("GN", true)]
#[case::three("TRM", true)]
#[case::digit("4X4", true)]
#[case::empty("", false)]
#[case::one("G", false)]
#[case::four("TREM", false)]
#[case::blank(" \t", false)]
#[case::space("G N", false)]
#[case::lowercase_of_two_first("gN", false)]
#[case::lowercase_of_two_second("Gn", false)]
#[case::lowercase_of_three_first("tRM", false)]
#[case::lowercase_of_three_second("TrM", false)]
#[case::lowercase_of_three_third("TRm", false)]
#[case::past_ascii("Ä", false)]
fn an_abbreviation_is_two_or_three_uppercase_characters(
    #[case] abbreviation: &'static str,
    #[case] fits: bool,
) {
    assert_eq!(
        problem_of(Fields {
            abbreviation,
            ..fields("MIT", "0.1.0")
        }),
        (!fits).then_some(InfoProblem::Abbreviation)
    );
}

#[rstest]
#[case(0, false)]
#[case(1, true)]
#[case(2, true)]
#[case(3, false)]
fn a_plugin_is_mono_or_stereo(#[case] channels: u32, #[case] fits: bool) {
    assert_eq!(
        problem_of(Fields {
            channels,
            ..fields("MIT", "0.1.0")
        }),
        (!fits).then_some(InfoProblem::ChannelCount)
    );
}

#[rstest]
fn a_problem_displays_its_message() {
    assert_eq!(
        InfoProblem::BlankName.to_string(),
        InfoProblem::BlankName.message()
    );
}
