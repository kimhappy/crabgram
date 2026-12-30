mod choice;
mod controls;
mod info;
mod problem;

use proc_macro::TokenStream;
use proc_macro_crate::{FoundCrate, crate_name};
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{ToTokens, quote_spanned};
use syn::{
    Attribute, DeriveInput, Error, Expr, Ident, Result, Token, meta::ParseNestedMeta,
    parse_macro_input, punctuated::Punctuated,
};

use crate::problem::Problem;

/// Documented on the trait `crabgram::Controls`.
#[proc_macro_derive(Controls, attributes(control))]
pub fn derive_controls(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    controls::derive(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Documented on the trait `crabgram::Choice`.
#[proc_macro_derive(Choice, attributes(choice))]
pub fn derive_choice(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);

    choice::derive(&input)
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

/// Documented on the type `crabgram::Info`.
#[proc_macro]
pub fn info(input: TokenStream) -> TokenStream {
    let entries =
        parse_macro_input!(input with Punctuated::<info::Entry, Token![,]>::parse_terminated);

    info::expand(entries, &crabgram(Span::call_site()))
        .unwrap_or_else(Error::into_compile_error)
        .into()
}

pub(crate) fn crabgram_name() -> String {
    match crate_name("crabgram") {
        Ok(FoundCrate::Name(name)) => name,
        Ok(FoundCrate::Itself) | Err(_) => "crabgram".to_owned(),
    }
}

pub(crate) fn crabgram_at(name: &str, span: Span) -> TokenStream2 {
    let name = Ident::new(name, span);

    quote_spanned!(span=> ::#name)
}

pub(crate) fn crabgram(span: Span) -> TokenStream2 {
    crabgram_at(&crabgram_name(), span)
}

/// Without the invisible group around an `expr` that a `macro_rules!` macro passes on.
pub(crate) fn ungrouped(value: Expr) -> Expr {
    match value {
        Expr::Group(group) => ungrouped(*group.expr),
        other => other,
    }
}

pub(crate) fn all_or_every_error<T>(
    results: impl IntoIterator<Item = Result<T>>,
) -> Result<Vec<T>> {
    let (taken, refused): (Vec<_>, Vec<_>) = results.into_iter().partition(Result::is_ok);

    refused
        .into_iter()
        .filter_map(Result::err)
        .reduce(|mut errors, error| {
            errors.combine(error);
            errors
        })
        .map_or_else(|| taken.into_iter().collect(), Err)
}

fn reject_generics(input: &DeriveInput, derive: &'static str) -> Result<()> {
    if input.generics.params.is_empty() {
        Ok(())
    } else {
        Err(Problem::Generics { derive }.at(&input.generics))
    }
}

pub(crate) fn reject_attribute(
    attributes: &[Attribute],
    attribute: &'static str,
    place: &'static str,
) -> Result<()> {
    attributes
        .iter()
        .find(|it| it.path().is_ident(attribute))
        .map_or(Ok(()), |it| {
            Err(Problem::MisplacedAttribute { attribute, place }.at(it))
        })
}

pub(crate) fn set_once<T>(
    slot: &mut Option<T>,
    meta: &ParseNestedMeta<'_>,
    value: T,
) -> Result<()> {
    slot.replace(value).map_or(Ok(()), |_| {
        Err(meta.error(Problem::SetTwice {
            option: meta.path.to_token_stream().to_string(),
        }))
    })
}
