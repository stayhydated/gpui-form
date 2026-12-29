use darling::usage::{
    CollectLifetimes as _, CollectTypeParams as _, GenericsExt as _, IdentSet, LifetimeSet,
    Purpose, UsesLifetimes, UsesTypeParams,
};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::{GenericParam, Generics, Ident, Type, WherePredicate};

use super::HolderFieldIr;

struct UnusedParameters {
    types: IdentSet,
    lifetimes: LifetimeSet,
}

impl UnusedParameters {
    fn in_fields<'a>(generics: &Generics, fields: impl Iterator<Item = &'a Type> + Clone) -> Self {
        let options = Purpose::Declare.into();
        let mut types = generics.declared_type_params();
        let mut lifetimes = generics.declared_lifetimes();
        let used_types = fields.clone().collect_type_params_cloned(&options, &types);
        let used_lifetimes = fields.collect_lifetimes_cloned(&options, &lifetimes);
        types.retain(|ty| !used_types.contains(ty));
        lifetimes.retain(|lt| !used_lifetimes.contains(lt));
        Self { types, lifetimes }
    }

    fn referenced_by(&self, item: &(impl UsesLifetimes + UsesTypeParams)) -> bool {
        let options = Purpose::Declare.into();
        !item.uses_lifetimes(&options, &self.lifetimes).is_empty()
            || !item.uses_type_params(&options, &self.types).is_empty()
    }
}

// The holder needs the source parameters for into_original, even when a
// parameter occurs only in a skipped field. Do not own or borrow the context.
pub(super) fn holder_marker(
    generics: &Generics,
    fields: &[&HolderFieldIr],
) -> Option<(Ident, TokenStream)> {
    let unused =
        UnusedParameters::in_fields(generics, fields.iter().map(|field| field.form_type()));
    let args = generics
        .params
        .iter()
        .filter_map(|param| match param {
            GenericParam::Lifetime(param) if unused.lifetimes.contains(&param.lifetime) => {
                let lifetime = &param.lifetime;
                Some(quote! { &#lifetime () })
            },
            GenericParam::Type(param) if unused.types.contains(&param.ident) => {
                let ident = &param.ident;
                Some(quote! { *const #ident })
            },
            _ => None,
        })
        .collect::<Vec<_>>();
    if args.is_empty() {
        return None;
    }
    let mut name = format_ident!("__gpui_form_marker");
    while fields.iter().any(|field| field.field_name() == &name) {
        name = format_ident!("{name}_");
    }
    Some((
        name,
        quote! { ::core::marker::PhantomData<fn() -> (#(#args,)*)> },
    ))
}

// The snapshot enum describes source values, not storage or skipped context.
// A synthetic variant would also change exhaustive matches on references.
pub(super) fn retain_present_parameters(generics: &mut Generics, fields: &[&HolderFieldIr]) {
    let unused = UnusedParameters::in_fields(generics, fields.iter().map(|f| &f.source_value_type));
    if unused.types.is_empty() && unused.lifetimes.is_empty() {
        return;
    }
    generics.params.retain(|param| match param {
        GenericParam::Lifetime(param) => {
            param.bounds.retain(|lt| !unused.lifetimes.contains(lt));
            !unused.lifetimes.contains(&param.lifetime)
        },
        GenericParam::Type(param) => {
            param.bounds.retain(|bound| !unused.referenced_by(bound));
            if let Some((_, default)) = &param.default
                && unused.referenced_by(default)
            {
                param.default = None;
            }
            !unused.types.contains(&param.ident)
        },
        GenericParam::Const(_) => true,
    });
    if let Some(clause) = &mut generics.where_clause {
        // Keep independent bounds, e.g. `T: Iterator` in `T: Iterator + 'ctx`
        // when a snapshot stores `T::Item` but skips the borrowed context.
        clause.predicates.retain(|predicate| match predicate {
            WherePredicate::Type(param) => {
                param.bounds.retain(|bound| !unused.referenced_by(bound));
                !param.bounds.is_empty() && !unused.referenced_by(param)
            },
            WherePredicate::Lifetime(param) => {
                param.bounds.retain(|lt| !unused.lifetimes.contains(lt));
                !param.bounds.is_empty() && !unused.lifetimes.contains(&param.lifetime)
            },
            _ => !unused.referenced_by(predicate),
        });
    }
}
