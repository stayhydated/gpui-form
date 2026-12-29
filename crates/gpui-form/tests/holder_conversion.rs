use gpui_form_derive::GpuiForm;
use koruma::ValidationError as _;
use koruma::{NewtypeTryFromInner as _, NewtypeValue as _};
use koruma_collection::collection::LenValidation;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct NonDefault(String);

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SourceCode(String);

fn source_code_to_form(value: SourceCode) -> String {
    value.0
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FallibleCode(String);

#[derive(Clone, Copy)]
pub struct FallibleCodeError;

impl fmt::Debug for FallibleCodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("expected at least two characters")
    }
}

fn fallible_code_to_form(value: FallibleCode) -> String {
    value.0
}

fn try_form_to_fallible_code(value: String) -> Result<FallibleCode, FallibleCodeError> {
    if value.len() >= 2 {
        Ok(FallibleCode(value))
    } else {
        Err(FallibleCodeError)
    }
}

#[derive(Clone, Debug, Eq, koruma::Koruma, PartialEq)]
#[koruma(newtype)]
pub struct ValidatedCode(#[koruma(LenValidation::<_>.min(2).max(8))] String);

pub struct State;

impl State {
    fn new(_window: &mut gpui_kit::Window, _cx: &mut gpui_kit::Context<'_, Self>) -> Self {
        Self
    }
}

component_shape_gpui::component_shape! {
    struct RequiredShape {
        state = State;
        values(NonDefault, String);
    }
}

impl gpui_form_runtime::shape::GpuiFormComponentShapePolicy for RequiredShape {
    type ValueStoragePolicy = gpui_form_runtime::shape::RequiredValueStorage;
}

component_shape_gpui::component_shape! {
    struct AllowShape {
        state = State;
        value = String;
    }
}

impl gpui_form_runtime::shape::GpuiFormComponentShapePolicy for AllowShape {
    type ValueStoragePolicy = gpui_form_runtime::shape::DirectValueStorage;
}

#[derive(Clone, Debug, Eq, GpuiForm, PartialEq)]
#[gpui_form(koruma)]
pub struct RequiredDemo {
    #[gpui_form(component(RequiredShape))]
    value: NonDefault,
}

#[derive(Clone, Debug, Eq, GpuiForm, PartialEq)]
pub struct DefaultedDemo {
    #[gpui_form(component(
        RequiredShape,
        default = NonDefault("fallback".to_string())
    ))]
    value: NonDefault,
}

#[derive(Clone, Debug, Eq, GpuiForm, PartialEq)]
pub struct ConvertedDefaultDemo {
    #[gpui_form(component(
        RequiredShape,
        value(
            type = String,
            from_source = source_code_to_form,
            into_source = SourceCode,
        ),
        default = SourceCode("fallback".to_string())
    ))]
    value: SourceCode,
}

#[derive(Clone, Debug, Eq, GpuiForm, PartialEq)]
pub struct DirectStorageDemo {
    #[gpui_form(component(AllowShape))]
    value: String,
}

#[derive(Clone, Debug, Eq, GpuiForm, PartialEq)]
pub struct FallibleConvertedDemo {
    #[gpui_form(hidden(value(
        type = String,
        from_source = fallible_code_to_form,
        try_into_source = try_form_to_fallible_code,
    )))]
    value: FallibleCode,
}

#[derive(Clone, Debug, Eq, GpuiForm, PartialEq)]
pub struct KorumaNewtypeConvertedDemo {
    #[gpui_form(hidden(value(koruma_newtype)))]
    value: ValidatedCode,
}

#[derive(Clone, Debug, Eq, GpuiForm, PartialEq)]
pub struct SixSkippedFields {
    #[gpui_form(hidden)]
    value: String,
    #[gpui_form(skip)]
    first: u64,
    #[gpui_form(skip)]
    second: u64,
    #[gpui_form(skip)]
    third: u64,
    #[gpui_form(skip)]
    fourth: u64,
    #[gpui_form(skip)]
    fifth: u64,
    #[gpui_form(skip)]
    sixth: u64,
}

#[derive(Clone, Debug, Eq, GpuiForm, PartialEq)]
pub struct SevenSkippedFields {
    #[gpui_form(hidden)]
    value: String,
    #[gpui_form(skip)]
    first: u64,
    #[gpui_form(skip)]
    second: u64,
    #[gpui_form(skip)]
    third: u64,
    #[gpui_form(skip)]
    fourth: u64,
    #[gpui_form(skip)]
    fifth: u64,
    #[gpui_form(skip)]
    sixth: u64,
    #[gpui_form(skip)]
    seventh: u64,
}

#[test]
fn skipped_borrows_preserve_the_holder_lifetime_without_storing_the_context() {
    #[derive(GpuiForm)]
    #[gpui_form(no_inventory)]
    struct ContextOnly<'ctx> {
        #[gpui_form(skip)]
        tenant: &'ctx str,
    }

    let tenant = String::from("support");
    let holder: ContextOnlyFormValueHolder<'_> = ContextOnlyFormValueHolder::default();
    assert!(holder.present_fields().is_empty());
    let model = holder.clone().into_original(&tenant).unwrap();
    assert_eq!(model.tenant, "support");
    let restored = ContextOnlyFormValueHolder::from(model);
    assert_eq!(restored.into_original("billing").unwrap().tenant, "billing");
}

#[test]
fn snapshots_only_require_generics_used_by_their_values() {
    #[derive(GpuiForm)]
    #[gpui_form(no_inventory)]
    struct Draft<'ctx, 'value: 'ctx, T: Default + 'ctx, C>
    where
        C: 'ctx,
    {
        #[gpui_form(hidden)]
        label: &'value str,
        #[gpui_form(hidden)]
        value: T,
        #[gpui_form(skip)]
        context: &'ctx C,
    }

    struct Context;
    let context = Context;
    let holder: DraftFormValueHolder<'_, '_, u32, Context> = DraftFormValueHolder::builder()
        .label("qty")
        .value(3)
        .build();
    let fields: Vec<DraftFormValueHolderPresentField<'_, '_, u32>> = holder.present_fields();
    assert_eq!(format!("{fields:?}"), r#"[Label("qty"), Value(3)]"#);
    for field in &fields {
        match field {
            DraftFormValueHolderPresentField::Label(label) => assert_eq!(**label, "qty"),
            DraftFormValueHolderPresentField::Value(value) => assert_eq!(**value, 3),
        }
    }
    let model = holder.clone().into_original(&context).unwrap();
    assert!(std::ptr::eq(model.context, &context));
    assert_eq!((model.label, model.value), ("qty", 3));
}

#[test]
fn snapshots_keep_bounds_needed_for_associated_types() {
    #[derive(GpuiForm)]
    #[gpui_form(no_inventory)]
    struct Projected<'ctx, T>
    where
        T: Iterator<Item: Default + std::fmt::Debug> + 'ctx,
    {
        #[gpui_form(hidden)]
        value: T::Item,
        #[gpui_form(skip)]
        context: &'ctx T,
    }

    let range = 1..5;
    let holder = ProjectedFormValueHolder::<std::ops::Range<u32>>::default();
    assert_eq!(format!("{:?}", holder.present_fields()), "[Value(0)]");
    let model = holder.into_original(&range).unwrap();
    assert_eq!((model.value, model.context), (0, &range));
}

#[test]
fn shared_lifetimes_keep_existing_holder_literals_valid() {
    #[derive(GpuiForm)]
    #[gpui_form(no_inventory)]
    struct Shared<'a> {
        #[gpui_form(hidden)]
        name: &'a str,
        #[gpui_form(skip)]
        tenant: &'a str,
    }

    let holder = SharedFormValueHolder { name: "Ada" };
    let model = holder.into_original("billing").unwrap();
    assert_eq!((model.name, model.tenant), ("Ada", "billing"));
}

#[test]
fn reconstructs_edited_holder_with_six_application_owned_fields() {
    let model = SixSkippedFieldsFormValueHolder {
        value: "edited".to_string(),
    }
    .into_original(1, 2, 3, 4, 5, 6)
    .expect("edited value and supplied source fields must reconstruct");

    assert_eq!(
        model,
        SixSkippedFields {
            value: "edited".to_string(),
            first: 1,
            second: 2,
            third: 3,
            fourth: 4,
            fifth: 5,
            sixth: 6,
        }
    );
}

#[test]
fn reconstructs_edited_holder_with_seven_application_owned_fields() {
    let model = SevenSkippedFieldsFormValueHolder {
        value: "edited".to_string(),
    }
    .into_original(1, 2, 3, 4, 5, 6, 7)
    .expect("edited value and supplied source fields must reconstruct");

    assert_eq!(
        model,
        SevenSkippedFields {
            value: "edited".to_string(),
            first: 1,
            second: 2,
            third: 3,
            fourth: 4,
            fifth: 5,
            sixth: 6,
            seventh: 7,
        }
    );
}

#[test]
fn missing_required_shape_value_reports_field_name() {
    let err = RequiredDemoFormValueHolder { value: None }
        .try_into_original()
        .expect_err("missing required shape value should be fallible");

    assert_eq!(err.field_name, "value");
    assert_eq!(err.to_string(), "Missing required value for field 'value'");
}

#[test]
fn validate_reports_missing_required_shape_value() {
    let err = RequiredDemoFormValueHolder { value: None }
        .validate()
        .expect_err("shape-required missing value should fail Koruma validation");

    assert!(err.has_errors());
    assert!(
        format!("{err:?}").contains("value"),
        "validation error should identify the missing field: {err:?}"
    );
}

#[test]
fn defaulted_required_shape_value_remains_infallible() {
    let model = DefaultedDemoFormValueHolder { value: None }.into_original();

    assert_eq!(
        model,
        DefaultedDemo {
            value: NonDefault("fallback".to_string())
        }
    );
}

#[test]
fn defaulted_converted_required_shape_uses_storage_strategy() {
    let holder = ConvertedDefaultDemoFormValueHolder::default();
    assert_eq!(holder.value, Some("fallback".to_string()));

    let defaulted = ConvertedDefaultDemoFormValueHolder { value: None }.into_original();
    assert_eq!(
        defaulted,
        ConvertedDefaultDemo {
            value: SourceCode("fallback".to_string())
        }
    );

    let converted = ConvertedDefaultDemoFormValueHolder {
        value: Some("custom".to_string()),
    }
    .into_original();
    assert_eq!(
        converted,
        ConvertedDefaultDemo {
            value: SourceCode("custom".to_string())
        }
    );
}

#[test]
fn direct_storage_shape_value_try_into_original_succeeds() {
    let model = DirectStorageDemoFormValueHolder {
        value: "ready".to_string(),
    }
    .try_into_original()
    .expect("direct storage shape always contains a value");

    assert_eq!(
        model,
        DirectStorageDemo {
            value: "ready".to_string()
        }
    );
}

#[test]
fn fallible_value_conversion_uses_try_into_original() {
    let holder = FallibleConvertedDemoFormValueHolder::from(FallibleConvertedDemo {
        value: FallibleCode("AB".to_string()),
    });
    assert_eq!(holder.value, "AB");

    let model = holder
        .try_into_original()
        .expect("valid form value should convert");
    assert_eq!(
        model,
        FallibleConvertedDemo {
            value: FallibleCode("AB".to_string())
        }
    );

    let err = FallibleConvertedDemoFormValueHolder {
        value: "A".to_string(),
    }
    .try_into_original()
    .expect_err("invalid form value should fail conversion");

    assert_eq!(err.field_name, "value");
    assert_eq!(err.validator_name(), "conversion");
    assert_eq!(err.detail(), Some("expected at least two characters"));
    assert_eq!(
        err.to_string(),
        "Invalid value for field 'value': expected at least two characters"
    );
}

#[test]
fn koruma_newtype_value_conversion_uses_inner_value_holder() {
    let source_value =
        ValidatedCode::try_from_inner("ZX-81".to_string()).expect("fixture should validate");
    let holder = KorumaNewtypeConvertedDemoFormValueHolder::from(KorumaNewtypeConvertedDemo {
        value: source_value,
    });
    assert_eq!(holder.value, "ZX-81");

    let model = holder
        .try_into_original()
        .expect("valid inner value should reconstruct newtype");
    assert_eq!(
        model.value.into_inner(),
        "ZX-81",
        "newtype reconstruction should preserve the edited inner value"
    );

    let err = KorumaNewtypeConvertedDemoFormValueHolder {
        value: "Z".to_string(),
    }
    .try_into_original()
    .expect_err("invalid inner value should fail newtype validation");

    assert_eq!(err.field_name, "value");
    assert_eq!(err.validator_name(), "conversion");
    assert!(
        err.detail()
            .is_some_and(|detail| detail.contains("LenValidation"))
    );
}
