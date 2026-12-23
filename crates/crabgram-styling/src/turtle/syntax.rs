//! The syntax of any Turtle file: terms, statements and prefixes.

use core::{
    fmt::{self, Write},
    iter,
};

fn push_formatted(out: &mut String, arguments: fmt::Arguments<'_>) {
    out.write_fmt(arguments).expect("a String takes any text");
}

fn push_quoted(out: &mut String, text: &str) {
    out.push('"');

    for character in text.chars() {
        if let Some(escaped) = escape(character) {
            out.push('\\');
            out.push(escaped);
        } else {
            out.push(character);
        }
    }

    out.push('"');
}

fn push_joined<T>(
    out: &mut String,
    items: impl IntoIterator<Item = T>,
    separator: &str,
    mut push: impl FnMut(&mut String, T),
) {
    for (position, item) in items.into_iter().enumerate() {
        if position > 0 {
            out.push_str(separator);
        }

        push(out, item);
    }
}

/// A namespace prefix the Turtle files use, with the namespace IRI it stands for.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Prefix {
    name: &'static str,
    iri: &'static str,
}

impl Prefix {
    pub(super) const DGCS: Self = Self::new(
        "dgcs",
        "http://www.darkglass.com/lv2/ns/lv2ext/custom-styling#",
    );
    /// `lv2:`.
    pub const LV2: Self = Self::new("lv2", "http://lv2plug.in/ns/lv2core#");

    /// `name:` for `iri`.
    #[must_use]
    pub const fn new(name: &'static str, iri: &'static str) -> Self {
        Self { name, iri }
    }
}

/// Aligned `@prefix` lines for `prefixes`.
#[doc(hidden)]
#[must_use]
pub fn prefixes(prefixes: &[Prefix]) -> String {
    let width = prefixes
        .iter()
        .map(|it| it.name.len() + 1)
        .max()
        .unwrap_or(0);

    prefixes.iter().fold(String::new(), |mut lines, prefix| {
        let label = format!("{}:", prefix.name);

        push_formatted(
            &mut lines,
            format_args!("@prefix {label:<width$} <{}> .\n", prefix.iri),
        );
        lines
    })
}

/// The statement about `subject`, one line per predicate.
#[doc(hidden)]
#[must_use]
pub fn statement(subject: &str, properties: impl IntoIterator<Item = Entry>) -> String {
    let mut text = format!("<{subject}>\n");

    push_joined(
        &mut text,
        properties,
        " ;\n",
        |text, (predicate, object)| {
            text.push_str("    ");
            text.push_str(predicate);
            text.push(' ');
            object.write(text, 1);
        },
    );
    text.push_str(" .\n");
    text
}

fn push_decimal(out: &mut String, value: f32) {
    assert!(value.is_finite(), "Turtle has no decimal for {value}");

    let text = value.to_string();

    out.push_str(&text);

    if !text.contains('.') {
        out.push_str(".0");
    }
}

const fn escape(character: char) -> Option<char> {
    match character {
        '"' => Some('"'),
        '\\' => Some('\\'),
        '\n' => Some('n'),
        '\r' => Some('r'),
        '\t' => Some('t'),
        _ => None,
    }
}

/// A Turtle object.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum Term {
    /// A prefixed name, such as `lv2:Plugin`.
    Name(&'static str),
    /// An IRI, written in angle brackets.
    Iri(String),
    /// A string, quoted and escaped.
    Literal(String),
    /// An integer.
    Integer(i64),
    /// A finite decimal, written with a fractional part and no exponent, so Turtle reads it as
    /// a decimal.
    Decimal(f32),
    /// A blank node of these properties, one line each.
    Node(Vec<Entry>),
    /// Objects of one predicate, comma-separated, at least one: [`entry`] leaves out a predicate
    /// without objects.
    List(Vec<Self>),
}

impl Term {
    /// A blank node of `classes`, its `a`, then `properties`.
    #[must_use]
    pub fn node(classes: &[&'static str], properties: impl IntoIterator<Item = Entry>) -> Self {
        Self::Node(
            iter::once(("a", Self::names(classes)))
                .chain(properties)
                .collect(),
        )
    }

    /// The prefixed `names`, comma-separated.
    #[must_use]
    pub fn names(names: &[&'static str]) -> Self {
        Self::List(names.iter().copied().map(Self::Name).collect())
    }

    fn write(&self, out: &mut String, depth: usize) {
        match self {
            Self::Name(name) => out.push_str(name),
            Self::Iri(iri) => {
                out.push('<');
                out.push_str(iri);
                out.push('>');
            }
            Self::Literal(text) => push_quoted(out, text),
            Self::Integer(value) => push_formatted(out, format_args!("{value}")),
            Self::Decimal(value) => push_decimal(out, *value),
            Self::List(terms) => {
                assert!(!terms.is_empty(), "a Turtle list holds at least one object");
                push_joined(out, terms, " , ", |out, term| term.write(out, depth));
            }
            Self::Node(properties) => {
                let indent = "    ".repeat(depth);

                out.push_str("[\n");
                push_joined(out, properties, "\n", |out, (predicate, object)| {
                    push_formatted(out, format_args!("{indent}    {predicate} "));
                    object.write(out, depth + 1);
                    out.push_str(" ;");
                });
                push_formatted(out, format_args!("\n{indent}]"));
            }
        }
    }
}

/// A predicate and its object.
#[doc(hidden)]
pub type Entry = (&'static str, Term);

/// `predicate` with the object `term` makes of `value`, or nothing without a value: the one way
/// to leave a property out.
#[doc(hidden)]
pub fn entry<T>(
    predicate: &'static str,
    value: Option<T>,
    term: impl FnOnce(T) -> Term,
) -> Option<Entry> {
    Some((predicate, term(value?)))
}

/// `items`, unless there are none.
#[doc(hidden)]
#[must_use]
pub fn nonempty<T>(items: Vec<T>) -> Option<Vec<T>> {
    (!items.is_empty()).then_some(items)
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::{Term, entry, nonempty, push_decimal, push_quoted, statement};

    #[rstest]
    fn a_literal_escapes_quotes_backslashes_and_line_breaks() {
        let mut quoted = String::new();

        push_quoted(&mut quoted, "say \"hi\"\\\n");

        assert_eq!(quoted, r#""say \"hi\"\\\n""#);
    }

    #[rstest]
    #[case(1.0, "1.0")]
    #[case(-0.25, "-0.25")]
    #[case(1e-7, "0.0000001")]
    #[case(1e20, "100000000000000000000.0")]
    fn a_decimal_has_a_fractional_part_and_no_exponent(#[case] value: f32, #[case] written: &str) {
        let mut text = String::new();

        push_decimal(&mut text, value);

        assert_eq!(text, written);
    }

    #[rstest]
    #[should_panic(expected = "Turtle has no decimal for NaN")]
    fn a_decimal_that_is_not_a_number_is_refused() {
        push_decimal(&mut String::new(), f32::NAN);
    }

    #[rstest]
    fn a_property_without_a_value_is_left_out() {
        let written = statement(
            "urn:example:x",
            entry("doap:license", nonempty(Vec::new()), Term::List)
                .into_iter()
                .chain([("doap:name", Term::Literal("X".to_owned()))]),
        );

        assert_eq!(written, "<urn:example:x>\n    doap:name \"X\" .\n");
    }

    #[rstest]
    #[should_panic(expected = "a Turtle list holds at least one object")]
    fn an_empty_list_is_refused() {
        let _ = statement("urn:example:x", [("doap:license", Term::List(Vec::new()))]);
    }
}
