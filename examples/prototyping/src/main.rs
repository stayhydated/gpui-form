use gpui_form::schema::registry::{GpuiFormShape, HolderConversionShape};
use gpui_form_prototyping_core::{FormLayout, FormParts, FormShapeAdapter};
use heck::ToSnakeCase as _;
use quote::quote;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

// import targeted lib to get inventory registrations
extern crate some_lib;

struct StorybookLayout;

impl FormLayout for StorybookLayout {
    fn generate_file(&self, parts: &FormParts) -> syn::File {
        let FormParts {
            struct_name_ident,
            form_ident,
            form_fields_ident,
            form_value_holder_ident,
            context_str,
            form_id_literal,
            is_empty,
            has_koruma,
            has_skipped_fields,
            holder_conversion_shape,
            imports,
            component_creations,
            event_handlers,
            subscription_calls,
            post_subscription_init,
            validation_binding,
            subscriptions_field,
            subscriptions_init,
            current_data_field,
            current_data_let,
            current_data_init,
            fields_init,
            debug_child,
            render_children,
            ..
        } = parts;

        let submit_payload_type = if *is_empty {
            quote! { () }
        } else if *has_skipped_fields {
            if *has_koruma {
                quote! { Result<#form_value_holder_ident, String> }
            } else {
                quote! { #form_value_holder_ident }
            }
        } else if *has_koruma {
            quote! { Result<Option<#struct_name_ident>, String> }
        } else if matches!(
            holder_conversion_shape,
            HolderConversionShape::FallibleRequired
        ) {
            quote! { Option<#struct_name_ident> }
        } else {
            quote! { #struct_name_ident }
        };

        let fallible_submit_payload = if matches!(
            holder_conversion_shape,
            HolderConversionShape::FallibleRequired
        ) {
            quote! { self.current_data.clone().try_into_original().ok() }
        } else {
            quote! { Some(self.current_data.clone().into_original()) }
        };

        let submit_payload_expr = if *is_empty {
            quote! { () }
        } else if *has_skipped_fields {
            if *has_koruma {
                quote! {
                    match self.current_data.validate() {
                        Ok(_) => Ok(self.current_data.clone()),
                        Err(error) => Err(format!("{error:?}")),
                    }
                }
            } else {
                quote! { self.current_data.clone() }
            }
        } else if *has_koruma {
            quote! {
                match self.current_data.validate() {
                    Ok(_) => Ok(#fallible_submit_payload),
                    Err(error) => Err(format!("{error:?}")),
                }
            }
        } else if matches!(
            holder_conversion_shape,
            HolderConversionShape::FallibleRequired
        ) {
            fallible_submit_payload
        } else {
            quote! { self.current_data.clone().into_original() }
        };

        let submit_disabled = if *has_koruma {
            quote! { self.current_data.validate().is_err() }
        } else {
            quote! { false }
        };

        let form_action_helpers = if *is_empty {
            quote! {}
        } else {
            quote! {
                fn reset_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
                    *self = Self::new(window, cx);
                    cx.notify();
                }

                fn submit_payload(&self) -> #submit_payload_type {
                    #submit_payload_expr
                }

                fn submit_button(
                    &self,
                    cx: &mut Context<Self>,
                    label: impl Into<gpui_kit::SharedString>,
                    on_submit: impl Fn(#submit_payload_type, &mut Window, &mut Context<Self>) + 'static,
                ) -> gpui_kit::component::button::Button {
                    gpui_kit::component::button::Button::new(format!("{}-submit-button", #form_id_literal))
                        .label(label)
                        .disabled(#submit_disabled)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            on_submit(this.submit_payload(), window, cx);
                        }))
                }

                fn reset_button(
                    &self,
                    cx: &mut Context<Self>,
                    label: impl Into<gpui_kit::SharedString>,
                ) -> gpui_kit::component::button::Button {
                    gpui_kit::component::button::Button::new(format!("{}-reset-button", #form_id_literal))
                        .label(label)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.reset_form(window, cx);
                        }))
                }

                fn action_buttons(
                    &self,
                    cx: &mut Context<Self>,
                    on_submit: impl Fn(#submit_payload_type, &mut Window, &mut Context<Self>) + 'static,
                ) -> impl IntoElement {
                    div()
                        .flex()
                        .gap_2()
                        .child(self.submit_button(cx, gpui_es_fluent::localize_message(cx, &FormAction::Submit), on_submit))
                        .child(self.reset_button(cx, gpui_es_fluent::localize_message(cx, &FormAction::Reset)))
                }
            }
        };

        let action_buttons_child = if *is_empty {
            quote! {}
        } else {
            quote! {
                .child(
                    field()
                        .label_indent(false)
                        .child(self.action_buttons(cx, |payload, _, _| {
                            // User-defined submit handler goes here.
                            let _ = payload;
                        })),
                )
            }
        };

        let (preview_field, preview_init, model_preview) = if *is_empty {
            (quote! {}, quote! {}, quote! {})
        } else {
            (
                quote! { preview_open: bool, },
                quote! { preview_open: false, },
                quote! {
                    .child(
                        gpui_kit::component::button::Button::new(concat!(#form_id_literal, "-model-preview"))
                            .label(gpui_es_fluent::localize_message(cx, &if self.preview_open {
                                FormAction::HideModelPreview
                            } else {
                                FormAction::ShowModelPreview
                            }))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.preview_open = !this.preview_open;
                                cx.notify();
                            }))
                    )
                    .when(self.preview_open, |form| {
                        use gpui_kit::TestSupportExt as _;
                        form.child(
                            v_flex().id(concat!(#form_id_literal, "-model-preview-content")).test_support()
                                #debug_child
                        )
                    })
                },
            )
        };
        // Hidden fields keep the actions and preview, but generate no widget imports.
        let has_widgets = !component_creations.is_empty();
        let action_imports = (!*is_empty).then(|| {
            let helpers = (!has_widgets).then(|| {
                quote! {
                    use gpui_kit::div;
                    use gpui_kit::component::form::field;
                    use gpui_kit::prelude::FluentBuilder as _;
                }
            });
            quote! {
                #helpers
                use gpui_kit::component::Disableable as _;
                use some_lib::structs::form_action::FormAction;
            }
        });

        let (form_fields_struct_field, fields_init, new_window_arg) = if has_widgets {
            (
                quote! { fields: #form_fields_ident, },
                fields_init.to_token_stream(),
                quote! { window },
            )
        } else {
            (
                quote! { _fields: #form_fields_ident, },
                quote! { _fields: #form_fields_ident {}, },
                quote! { _window },
            )
        };

        let render_cx_arg = if *is_empty {
            quote! { _cx }
        } else {
            quote! { cx }
        };

        syn::parse2(quote! {
            #imports
            use gpui_kit::{App, AppContext as _, Context, Entity, FocusHandle, Focusable, IntoElement, Render, Window};
            #action_imports
            use gpui_kit::component::separator::Separator;
            use gpui_kit::component::form::v_form;
            use gpui_kit::component::v_flex;

            const CONTEXT: &str = #context_str;

            #[gpui_storybook::story_init]
            pub fn init(_cx: &mut App) {}

            #[gpui_storybook::story]
            #[derive(gpui_storybook::StoryControls)]
            pub struct #form_ident {
                #current_data_field
                #preview_field
                #form_fields_struct_field
                focus_handle: FocusHandle,
                #subscriptions_field
            }

            impl Focusable for #form_ident {
                fn focus_handle(&self, _cx: &App) -> FocusHandle {
                    self.focus_handle.clone()
                }
            }

            impl gpui_storybook::Story for #form_ident {
                fn title(cx: &gpui_kit::App) -> String {
                    gpui_es_fluent::localize_label::<#struct_name_ident>(cx)
                }

                fn new_view(window: &mut Window, cx: &mut App) -> Entity<Self> {
                    cx.new(|cx| Self::new(window, cx))
                }
            }

            impl #form_ident {
                #event_handlers

                fn new(#new_window_arg: &mut Window, cx: &mut Context<Self>) -> Self {
                    #current_data_let

                    #component_creations

                    #subscription_calls

                    #post_subscription_init

                    Self {
                        #current_data_init
                        #preview_init
                        #fields_init
                        focus_handle: cx.focus_handle(),
                        #subscriptions_init
                    }
                }

                #form_action_helpers
            }

            impl Render for #form_ident {
                fn render(&mut self, _: &mut Window, #render_cx_arg: &mut Context<Self>) -> impl IntoElement {
#validation_binding
                    v_flex()
                        .key_context(CONTEXT)
                        .id(#form_id_literal)
                        .w_full()
                        .p_4()
                        .justify_start()
                        .gap_3()
                        .child(Separator::horizontal())
                        .child(
                            v_form()
                                #render_children
                                #action_buttons_child
                        )
                        .child(Separator::horizontal())
                        #model_preview
                }
            }
        })
        .expect("Failed to parse generated tokens into syn::File for form scaffold")
    }
}

fn rustfmt_generated_files(paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }

    let output = Command::new("rustfmt")
        .arg("--edition")
        .arg("2024")
        .args(paths)
        .output()
        .expect("failed to run rustfmt; install the rustfmt component to generate form scaffolds");

    if !output.status.success() {
        panic!(
            "rustfmt failed for generated form scaffolds\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        );
    }
}

fn generate_forms(output_dir: &Path) {
    fs::create_dir_all(output_dir).expect("Failed to create output directory");
    for entry in fs::read_dir(output_dir).expect("Failed to read output directory") {
        let entry = entry.expect("Failed to inspect output entry");
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "rs")
            && path.file_name().is_none_or(|name| name != "mod.rs")
        {
            fs::remove_file(&path)
                .unwrap_or_else(|_| panic!("Failed to remove stale file: {}", path.display()));
        }
    }
    println!("Generating forms in: {}", output_dir.display());

    let mut modules: BTreeSet<String> = BTreeSet::new();
    let mut generated_files = Vec::new();

    for shape in inventory::iter::<GpuiFormShape>() {
        println!("Shape: {:?}", shape);

        let syn_file = FormShapeAdapter::new(shape)
            .generate_file(&StorybookLayout)
            .unwrap_or_else(|err| {
                panic!(
                    "Failed to generate prototyping scaffold for {}: {err}",
                    shape.struct_name
                )
            });
        let file_stem = shape.struct_name.to_snake_case();
        let file_path = output_dir.join(format!("{file_stem}.rs"));

        fs::write(&file_path, prettyplease::unparse(&syn_file))
            .unwrap_or_else(|_| panic!("Failed to write file: {}", file_path.display()));

        generated_files.push(file_path.clone());
        modules.insert(file_stem);
        println!("Generated: {}", file_path.display());
    }

    let mod_rs_path = output_dir.join("mod.rs");
    let mod_rs = modules
        .iter()
        .map(|m| format!("pub mod {m};\n"))
        .collect::<String>();

    fs::write(&mod_rs_path, mod_rs)
        .unwrap_or_else(|_| panic!("Failed to write file: {}", mod_rs_path.display()));
    generated_files.push(mod_rs_path.clone());

    println!("Generated module index: {}", mod_rs_path.display());
    rustfmt_generated_files(&generated_files);
    println!("Formatted generated files with rustfmt.");
    println!("Form generation complete.");
}

fn main() {
    let examples_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("prototyping example manifest should live under examples/");

    for output_dir in [
        examples_dir.join("some-lib-forms/src/forms"),
        examples_dir.join("prototyping/output"),
    ] {
        generate_forms(&output_dir);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(gpui_form::GpuiForm)]
    pub struct HiddenDraft {
        #[gpui_form(hidden)]
        pub label: String,
        #[gpui_form(skip)]
        pub tenant_id: u64,
    }

    #[test]
    fn hidden_forms_still_import_the_action_row_and_preview_helpers() {
        let draft = HiddenDraftFormValueHolder::default()
            .into_original(42)
            .unwrap();
        assert_eq!(draft.tenant_id, 42);
        let shape = inventory::iter::<GpuiFormShape>()
            .find(|shape| shape.struct_name == "HiddenDraft")
            .unwrap();
        let file = FormShapeAdapter::new(shape)
            .generate_file(&StorybookLayout)
            .unwrap();
        let source = prettyplease::unparse(&file);

        assert!(source.contains("fn action_buttons("));
        assert!(source.contains(".when("));
        assert!(source.contains("use gpui_kit::div;"));
        assert!(source.contains("use gpui_kit::component::form::field;"));
        assert!(source.contains("use gpui_kit::prelude::FluentBuilder as _;"));
        assert!(source.contains("fn new(_window:"));
        assert!(source.contains("_fields: HiddenDraftFormFields"));
    }
}
