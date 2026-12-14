pub mod shape;

use gpui_form_schema::{registry::GpuiFormShape, resolved::ResolvedField};
use heck::ToSnakeCase as _;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::visit_mut::VisitMut as _;

use crate::error::{PrototypingError, PrototypingResult};
use crate::imports::ImportItem;

static SHAPE_GENERATOR: shape::ShapeCodeGenerator = shape::ShapeCodeGenerator;

pub fn field_generator() -> &'static dyn FieldCodeGenerator {
    &SHAPE_GENERATOR
}

#[derive(Clone, Copy, Default)]
pub struct FieldCodegenOptions<'a> {
    pub path_remapper: Option<&'a dyn Fn(&syn::Path) -> Option<syn::Path>>,
    pub validation_message_renderer: Option<&'a dyn Fn(TokenStream) -> TokenStream>,
    pub validation_visibility_renderer: Option<&'a ValidationVisibilityRenderer<'a>>,
    pub additional_validation_message_renderer: Option<&'a AdditionalValidationMessageRenderer<'a>>,
    pub field_change_renderer: Option<&'a FieldChangeRenderer<'a>>,
    pub render_child_renderer: Option<&'a RenderChildRenderer<'a>>,
}

impl FieldCodegenOptions<'_> {
    pub fn remap_path(&self, path: &syn::Path) -> syn::Path {
        self.path_remapper
            .and_then(|remapper| remapper(path))
            .unwrap_or_else(|| path.clone())
    }

    pub fn render_validation_message(&self, value_tokens: TokenStream) -> TokenStream {
        self.validation_message_renderer
            .map(|renderer| renderer(value_tokens.clone()))
            .unwrap_or_else(|| default_validation_message_tokens(value_tokens))
    }

    pub fn validation_messages_visible(&self, field: &ResolvedField<'_>) -> TokenStream {
        self.validation_visibility_renderer
            .map(|renderer| renderer(field))
            .unwrap_or_else(|| quote! { true })
    }

    pub fn additional_validation_message(&self, field: &ResolvedField<'_>) -> TokenStream {
        self.additional_validation_message_renderer
            .map(|renderer| renderer(field))
            .unwrap_or_else(|| quote! { None })
    }

    pub fn has_additional_validation_message(&self) -> bool {
        self.additional_validation_message_renderer.is_some()
    }

    pub fn after_field_change(
        &self,
        field: &ResolvedField<'_>,
        previous_value: TokenStream,
    ) -> TokenStream {
        self.field_change_renderer
            .map(|renderer| renderer(field, previous_value))
            .unwrap_or_default()
    }

    pub fn has_after_field_change(&self) -> bool {
        self.field_change_renderer.is_some()
    }

    pub fn render_child(
        &self,
        field: &ResolvedField<'_>,
        component: &GpuiFormShape,
    ) -> Option<TokenStream> {
        self.render_child_renderer
            .and_then(|renderer| renderer(field, component, self))
    }

    pub fn remap_type(&self, ty: &syn::Type) -> syn::Type {
        let mut ty = ty.clone();
        PathRemapVisitor { options: self }.visit_type_mut(&mut ty);
        ty
    }

    pub fn remap_expr(&self, expr: &syn::Expr) -> syn::Expr {
        let mut expr = expr.clone();
        PathRemapVisitor { options: self }.visit_expr_mut(&mut expr);
        expr
    }
}

pub type RenderChildRenderer<'a> = dyn for<'field, 'options> Fn(
        &ResolvedField<'field>,
        &GpuiFormShape,
        &FieldCodegenOptions<'options>,
    ) -> Option<TokenStream>
    + 'a;

pub type ValidationVisibilityRenderer<'a> =
    dyn for<'field> Fn(&ResolvedField<'field>) -> TokenStream + 'a;

pub type AdditionalValidationMessageRenderer<'a> =
    dyn for<'field> Fn(&ResolvedField<'field>) -> TokenStream + 'a;

pub type FieldChangeRenderer<'a> =
    dyn for<'field> Fn(&ResolvedField<'field>, TokenStream) -> TokenStream + 'a;

struct PathRemapVisitor<'a, 'b> {
    options: &'a FieldCodegenOptions<'b>,
}

impl syn::visit_mut::VisitMut for PathRemapVisitor<'_, '_> {
    fn visit_path_mut(&mut self, path: &mut syn::Path) {
        if let Some(remapped) = self
            .options
            .path_remapper
            .and_then(|remapper| remapper(path))
        {
            *path = remapped;
        } else {
            syn::visit_mut::visit_path_mut(self, path);
        }
    }
}

#[derive(Default)]
pub struct GeneratedSubscription {
    pub bindings: Vec<SubscriptionBinding>,
    pub handlers: Vec<EventHandler>,
}

impl GeneratedSubscription {
    pub fn is_empty(&self) -> bool {
        self.bindings.is_empty() && self.handlers.is_empty()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ComponentCreation {
    entity_ident: syn::Ident,
    components_struct_ident: syn::Ident,
}

impl ComponentCreation {
    pub fn new(entity_ident: syn::Ident, components_struct_ident: syn::Ident) -> Self {
        Self {
            entity_ident,
            components_struct_ident,
        }
    }

    pub fn entity_ident(&self) -> &syn::Ident {
        &self.entity_ident
    }

    pub fn components_struct_ident(&self) -> &syn::Ident {
        &self.components_struct_ident
    }
}

impl quote::ToTokens for ComponentCreation {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let entity_ident = &self.entity_ident;
        let components_struct_ident = &self.components_struct_ident;
        tokens.extend(quote! {
            let #entity_ident =
                cx.new(|cx| #components_struct_ident::#entity_ident(window, cx));
        });
    }
}

impl std::fmt::Display for ComponentCreation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", quote::ToTokens::to_token_stream(self))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FieldInitializer {
    field_ident: syn::Ident,
}

impl FieldInitializer {
    pub fn new(field_ident: syn::Ident) -> Self {
        Self { field_ident }
    }

    pub fn field_ident(&self) -> &syn::Ident {
        &self.field_ident
    }
}

impl quote::ToTokens for FieldInitializer {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let field_ident = &self.field_ident;
        tokens.extend(quote! { #field_ident, });
    }
}

impl std::fmt::Display for FieldInitializer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", quote::ToTokens::to_token_stream(self))
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubscriptionBinding {
    entity_ident: syn::Ident,
    handler_ident: syn::Ident,
}

impl SubscriptionBinding {
    pub fn new(entity_ident: syn::Ident, handler_ident: syn::Ident) -> Self {
        Self {
            entity_ident,
            handler_ident,
        }
    }

    pub fn entity_ident(&self) -> &syn::Ident {
        &self.entity_ident
    }

    pub fn handler_ident(&self) -> &syn::Ident {
        &self.handler_ident
    }
}

impl quote::ToTokens for SubscriptionBinding {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        let entity_ident = &self.entity_ident;
        let handler_ident = &self.handler_ident;
        tokens.extend(quote! {
            cx.subscribe_in(&#entity_ident, window, Self::#handler_ident)
        });
    }
}

impl std::fmt::Display for SubscriptionBinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", quote::ToTokens::to_token_stream(self))
    }
}

#[derive(Clone, Debug)]
pub struct EventHandler {
    handler_ident: syn::Ident,
    tokens: TokenStream,
}

impl EventHandler {
    pub fn new(handler_ident: syn::Ident, tokens: TokenStream) -> Self {
        Self {
            handler_ident,
            tokens,
        }
    }

    pub fn handler_ident(&self) -> &syn::Ident {
        &self.handler_ident
    }

    pub fn to_token_stream(&self) -> TokenStream {
        self.tokens.clone()
    }
}

impl quote::ToTokens for EventHandler {
    fn to_tokens(&self, tokens: &mut TokenStream) {
        tokens.extend(self.tokens.clone());
    }
}

impl std::fmt::Display for EventHandler {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.tokens)
    }
}

pub trait FieldCodeGenerator {
    fn generate_imports(&self, _field: &ResolvedField<'_>) -> Vec<ImportItem> {
        vec![]
    }

    fn generate_cx_new_call(
        &self,
        field: &ResolvedField<'_>,
        component: &GpuiFormShape,
    ) -> PrototypingResult<ComponentCreation>;

    fn generate_field_initializers(
        &self,
        field: &ResolvedField<'_>,
        component: &GpuiFormShape,
    ) -> PrototypingResult<FieldInitializer>;

    fn generate_render_child(
        &self,
        field: &ResolvedField<'_>,
        component: &GpuiFormShape,
        options: &FieldCodegenOptions<'_>,
    ) -> PrototypingResult<TokenStream>;

    fn generate_subscription(
        &self,
        field: &ResolvedField<'_>,
        component: &GpuiFormShape,
        options: &FieldCodegenOptions<'_>,
    ) -> PrototypingResult<GeneratedSubscription>;

    fn generate_post_subscription_initialization(
        &self,
        _field: &ResolvedField<'_>,
        _component: &GpuiFormShape,
        _options: &FieldCodegenOptions<'_>,
    ) -> PrototypingResult<TokenStream> {
        Ok(TokenStream::new())
    }
}

pub fn missing_component_capability(
    component: &GpuiFormShape,
    field: &ResolvedField<'_>,
    capability: &'static str,
) -> PrototypingError {
    PrototypingError::MissingComponentCapability {
        struct_name: component.struct_name.to_string(),
        field_name: field.field_name().to_string(),
        capability,
    }
}

pub trait ShapeIdentities {
    fn struct_name(&self) -> &'static str;

    fn struct_name_ident(&self) -> syn::Ident {
        format_ident!("{}", self.struct_name())
    }

    fn struct_form_ident(&self) -> syn::Ident {
        format_ident!("{}Form", self.struct_name())
    }

    fn struct_form_components_ident(&self) -> syn::Ident {
        format_ident!("{}FormComponents", self.struct_name())
    }

    fn struct_form_fields_ident(&self) -> syn::Ident {
        format_ident!("{}FormFields", self.struct_name())
    }

    fn form_id_literal(&self) -> String {
        format!("{}-form", self.struct_name().to_snake_case())
    }

    fn ftl_label_ident(&self) -> syn::Ident {
        format_ident!("{}LabelVariants", self.struct_name())
    }

    fn ftl_description_ident(&self) -> syn::Ident {
        format_ident!("{}DescriptionVariants", self.struct_name())
    }
}

impl ShapeIdentities for GpuiFormShape {
    fn struct_name(&self) -> &'static str {
        self.struct_name
    }
}

pub fn generate_entity_creation(
    field: &ResolvedField<'_>,
    component: &GpuiFormShape,
) -> ComponentCreation {
    let form_components_struct_ident = component.struct_form_components_ident();
    let component_ident = field.field_ident().clone();

    ComponentCreation::new(component_ident, form_components_struct_ident)
}

pub fn generate_entity_field_initializer(field: &ResolvedField<'_>) -> FieldInitializer {
    let field_var_name_ident = field.field_ident();
    FieldInitializer::new(field_var_name_ident.clone())
}

pub fn render_standard_field(
    field: &ResolvedField<'_>,
    component: &GpuiFormShape,
    child_tokens: TokenStream,
    options: &FieldCodegenOptions<'_>,
) -> TokenStream {
    let label_tokens = generate_label_tokens(field, component);
    let description_fn_tokens = description_for_label(
        field,
        component,
        options,
        quote! { &__gpui_form_field_label },
    );

    quote! {
        .child({
            let __gpui_form_field_label = #label_tokens;
            field()
                #description_fn_tokens
                .label(__gpui_form_field_label)
                .child(#child_tokens)
        })
    }
}

fn default_validation_message_tokens(value_tokens: TokenStream) -> TokenStream {
    #[cfg(feature = "fluent")]
    {
        quote! {
            gpui_es_fluent::localize_message(cx, &#value_tokens)
        }
    }
    #[cfg(not(feature = "fluent"))]
    {
        quote! {
            ::std::string::ToString::to_string(&#value_tokens)
        }
    }
}

pub fn generate_label_tokens(
    field: &ResolvedField<'_>,
    component: &GpuiFormShape,
) -> proc_macro2::TokenStream {
    #[cfg(not(feature = "fluent"))]
    let _ = component;

    #[cfg(feature = "fluent")]
    {
        let ftl_label_ident = component.ftl_label_ident();
        let field_name_pascal_case_ident = field.field_ident_pascal();
        quote! {{
            let message = #ftl_label_ident::#field_name_pascal_case_ident;
            gpui_es_fluent::localize_message(cx, &message)
        }}
    }
    #[cfg(not(feature = "fluent"))]
    {
        use heck::ToTitleCase;
        let title = field.field_name().as_str().to_title_case();
        quote! { #title }
    }
}

/// Emits distinct support text and independently visible validation messages.
/// Import `gpui_kit::prelude::FluentBuilder` when using this fragment directly.
pub fn generate_description_fn_tokens(
    field: &ResolvedField<'_>,
    component: &GpuiFormShape,
    options: &FieldCodegenOptions<'_>,
) -> proc_macro2::TokenStream {
    description_for_label(
        field,
        component,
        options,
        generate_label_tokens(field, component),
    )
}

fn description_for_label(
    field: &ResolvedField<'_>,
    component: &GpuiFormShape,
    options: &FieldCodegenOptions<'_>,
    label_tokens: TokenStream,
) -> TokenStream {
    let field_name_ident = field.field_ident();
    let description_id = format!("{}-field-description", field.field_name());
    let error_id = format!("{}-field-error", field.field_name());

    #[cfg(feature = "fluent")]
    let description_tokens = {
        let ftl_description_ident = component.ftl_description_ident();
        let field_name_pascal_case_ident = field.field_ident_pascal();
        quote! {{
            let message = #ftl_description_ident::#field_name_pascal_case_ident;
            gpui_es_fluent::localize_message(cx, &message)
        }}
    };
    #[cfg(not(feature = "fluent"))]
    let description_tokens = {
        use heck::ToTitleCase;
        let title = field.field_name().as_str().to_title_case();
        quote! { #title }
    };

    let field_has_validations = !field.validation_rules().is_empty() && component.has_koruma();
    let uses_optional_inner_validation_errors = field.uses_optional_inner_validation_errors();
    let error_tokens = if field_has_validations {
        let conversion_tokens = options.render_validation_message(quote! { v });
        let validation_visible = options.validation_messages_visible(field);

        if uses_optional_inner_validation_errors {
            quote! {
                if #validation_visible {
                    validation_errors
                        .as_ref()
                        .and_then(|e| e.#field_name_ident())
                        .and_then(|inner_error| {
                            let errors = inner_error
                                .all()
                                .map(|v| #conversion_tokens)
                                .collect::<Vec<_>>();
                            if errors.is_empty() {
                                None
                            } else {
                                Some(errors.join("\n"))
                            }
                        })
                } else {
                    None
                }
            }
        } else {
            quote! {{
                if #validation_visible {
                    validation_errors.as_ref().and_then(|e| {
                        let errors = e
                            .#field_name_ident()
                            .all()
                            .map(|v| #conversion_tokens)
                            .collect::<Vec<_>>();
                        if errors.is_empty() {
                            None
                        } else {
                            Some(errors.join("\n"))
                        }
                    })
                } else {
                    None
                }
            }}
        }
    } else {
        quote! {{ None }}
    };
    let additional_error_tokens = options.additional_validation_message(field);
    let error_color_tokens = quote! { cx.theme().danger };

    if !field_has_validations && !options.has_additional_validation_message() {
        quote! {
            .map(|this| {
                let label = #label_tokens;
                let description = #description_tokens;
                if description.trim().is_empty() || description.trim() == label.trim() {
                    this
                } else {
                    this.description(description)
                }
            })
        }
    } else {
        let error_tokens = if options.has_additional_validation_message() {
            quote! { (#error_tokens).or_else(|| #additional_error_tokens) }
        } else {
            error_tokens
        };
        quote! {
            .map(|this| {
                let label = #label_tokens;
                let description = #description_tokens;
                let show_description = !description.trim().is_empty()
                    && description.trim() != label.trim();
                let error = #error_tokens;
                if !show_description && error.is_none() {
                    this
                } else {
                    let error_color = #error_color_tokens;
                    let field_label = label.to_string();
                    this.description_fn(move |_, _| {
                        use gpui_kit::{StatefulInteractiveElement as _, TestSupportExt as _};
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .when(show_description, |this| {
                                this.child(
                                    div()
                                        .id(#description_id)
                                        .test_support()
                                        .role(gpui_kit::Role::Paragraph)
                                        .aria_label(description.clone())
                                        .aria_description(field_label.clone())
                                        .child(description.clone())
                                )
                            })
                            .when_some(error.clone(), |this, error| {
                                this.child(
                                    div()
                                        .id(#error_id)
                                        .test_support()
                                        .role(gpui_kit::Role::Paragraph)
                                        .aria_label(error.clone())
                                        .aria_description(field_label.clone())
                                        .text_color(error_color)
                                        .child(error)
                                )
                            })
                    })
                }
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FieldCodegenOptions, ResolvedField, generate_description_fn_tokens};
    use gpui_form_schema::registry::{
        ComponentFieldName, FieldValuePresence, FieldValueSpec, FieldVariant, GpuiFormShape,
        RustPath, RustType, ValidationRuleId,
    };

    fn compact(input: &str) -> String {
        input.chars().filter(|c| !c.is_whitespace()).collect()
    }

    #[cfg(feature = "fluent")]
    fn validation_message_conversion() -> &'static str {
        "gpui_es_fluent::localize_message(cx,&v)"
    }

    #[cfg(not(feature = "fluent"))]
    fn validation_message_conversion() -> &'static str {
        "::std::string::ToString::to_string(&v)"
    }

    const fn hidden_field_with_validations(
        field_name: &'static str,
        value_type: &'static str,
        value_presence: FieldValuePresence,
        validations: &'static [ValidationRuleId],
    ) -> FieldVariant {
        let value_type = RustType::from_macro_tokens_unchecked(value_type);
        FieldVariant::hidden(
            ComponentFieldName::new(field_name),
            FieldValueSpec::new(value_type, value_type, value_presence)
                .with_validations(validations),
        )
    }

    #[test]
    fn description_uses_direct_all_for_non_optional_newtype_errors() {
        const VALIDATIONS: &[ValidationRuleId] = &[ValidationRuleId::Newtype];
        const FIELDS: [FieldVariant; 1] = [hidden_field_with_validations(
            "index",
            "Age",
            FieldValuePresence::RequiresValue,
            VALIDATIONS,
        )];
        const SHAPE: GpuiFormShape = GpuiFormShape::new(
            "Demo",
            &FIELDS,
            RustPath::from_macro_tokens_unchecked("demo"),
            true,
        );

        let field = ResolvedField::new(&FIELDS[0]).expect("field metadata should parse");
        let options = FieldCodegenOptions::default();
        let compact =
            compact(&generate_description_fn_tokens(&field, &SHAPE, &options).to_string());

        assert!(
            compact.contains(&format!(
                "leterrors=e.index().all().map(|v|{}).collect::<Vec<_>>();",
                validation_message_conversion(),
            )),
            "non-optional newtype errors should keep direct .all() access: {compact}"
        );
        assert!(
            !compact.contains("e.index().and_then(|inner_error|"),
            "non-optional newtype errors should not be treated as optional: {compact}"
        );
    }

    #[test]
    fn description_unwraps_optional_newtype_inner_errors_before_all() {
        const VALIDATIONS: &[ValidationRuleId] = &[ValidationRuleId::Newtype];
        const FIELDS: [FieldVariant; 1] = [hidden_field_with_validations(
            "age",
            "Age",
            FieldValuePresence::Optional,
            VALIDATIONS,
        )];
        const SHAPE: GpuiFormShape = GpuiFormShape::new(
            "Demo",
            &FIELDS,
            RustPath::from_macro_tokens_unchecked("demo"),
            true,
        );

        let field = ResolvedField::new(&FIELDS[0]).expect("field metadata should parse");
        let options = FieldCodegenOptions::default();
        let compact =
            compact(&generate_description_fn_tokens(&field, &SHAPE, &options).to_string());

        assert!(
            compact.contains(&format!(
                "validation_errors.as_ref().and_then(|e|e.age()).and_then(|inner_error|{{leterrors=inner_error.all().map(|v|{}).collect::<Vec<_>>();",
                validation_message_conversion(),
            )),
            "optional newtype errors should map/filter the inner errors before rendering: {compact}"
        );
    }

    #[test]
    fn description_unwraps_optional_nested_inner_errors_before_all() {
        const VALIDATIONS: &[ValidationRuleId] = &[ValidationRuleId::Nested];
        const FIELDS: [FieldVariant; 1] = [hidden_field_with_validations(
            "address",
            "Address",
            FieldValuePresence::Optional,
            VALIDATIONS,
        )];
        const SHAPE: GpuiFormShape = GpuiFormShape::new(
            "Demo",
            &FIELDS,
            RustPath::from_macro_tokens_unchecked("demo"),
            true,
        );

        let field = ResolvedField::new(&FIELDS[0]).expect("field metadata should parse");
        let options = FieldCodegenOptions::default();
        let compact =
            compact(&generate_description_fn_tokens(&field, &SHAPE, &options).to_string());

        assert!(
            compact.contains(&format!(
                "validation_errors.as_ref().and_then(|e|e.address()).and_then(|inner_error|{{leterrors=inner_error.all().map(|v|{}).collect::<Vec<_>>();",
                validation_message_conversion(),
            )),
            "optional nested errors should map/filter the inner errors before rendering: {compact}"
        );
    }

    #[test]
    fn description_uses_custom_validation_message_renderer() {
        const VALIDATIONS: &[ValidationRuleId] = &[ValidationRuleId::Newtype];
        const FIELDS: [FieldVariant; 1] = [hidden_field_with_validations(
            "index",
            "Age",
            FieldValuePresence::RequiresValue,
            VALIDATIONS,
        )];
        const SHAPE: GpuiFormShape = GpuiFormShape::new(
            "Demo",
            &FIELDS,
            RustPath::from_macro_tokens_unchecked("demo"),
            true,
        );

        let field = ResolvedField::new(&FIELDS[0]).expect("field metadata should parse");
        let options = FieldCodegenOptions {
            validation_message_renderer: Some(&|value| {
                quote::quote! { crate::i18n::localize_validation_debug(&#value) }
            }),
            validation_visibility_renderer: Some(&|field| {
                let field_name = field.field_name().as_str();
                quote::quote! { self.validation.should_show(#field_name) }
            }),
            ..FieldCodegenOptions::default()
        };
        let compact =
            compact(&generate_description_fn_tokens(&field, &SHAPE, &options).to_string());

        assert!(
            compact.contains(
                "leterrors=e.index().all().map(|v|crate::i18n::localize_validation_debug(&v)).collect::<Vec<_>>();"
            ),
            "custom validation renderers should control validation message formatting: {compact}"
        );
        assert!(
            compact.contains("ifself.validation.should_show(\"index\")"),
            "custom validation visibility should guard field errors: {compact}"
        );
    }
}
