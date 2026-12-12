use std::{any::TypeId, collections::BTreeSet};

use serde_json::{Map, Value};

use crate::*;

/// MCP prompt template names generated for one form descriptor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct McpFormPromptNames {
    /// Prompt for drafting a form's field values.
    pub fill: String,
    /// Prompt for repairing invalid arguments or an edit-session patch.
    pub repair: String,
    /// Prompt for reviewing the available submission workflow.
    pub submit: String,
}

impl McpFormPromptNames {
    /// Return all generated prompt names in fill, repair, submit order.
    pub fn all(&self) -> [&str; 3] {
        [
            self.fill.as_str(),
            self.repair.as_str(),
            self.submit.as_str(),
        ]
    }
}

#[derive(Clone, Copy)]
pub(crate) enum McpFormPromptKind {
    Fill,
    Repair,
    Submit,
}

pub(crate) struct McpFormPromptSpec {
    name: String,
    definition: PromptDefinition,
    descriptor: McpFormDescriptor,
    kind: McpFormPromptKind,
}

/// Return generated MCP prompt template names for `descriptor`.
pub fn form_prompt_names(descriptor: McpFormDescriptor) -> McpFormPromptNames {
    let tool_name = descriptor.tool_name();
    McpFormPromptNames {
        fill: format!("fill_{tool_name}_form"),
        repair: format!("repair_{tool_name}_form"),
        submit: format!("submit_{tool_name}_form"),
    }
}

/// Register generated fill, repair, and submit prompt templates for one form.
///
/// Prompt templates are opt-in and reference the generated descriptor, schema,
/// and examples resources. This helper registers those resources first if they
/// are not already present. Register tools first for tool-specific guidance.
/// Templates registered before tools direct clients to discover available tools.
pub fn register_form_prompt_templates<Form>(server: &mut McpServer) -> Result<(), McpToolError>
where
    Form: McpForm,
{
    register_form_prompt_templates_for_descriptor(server, Form::descriptor())
}

pub(crate) fn register_form_prompt_templates_for_descriptor(
    server: &mut McpServer,
    descriptor: McpFormDescriptor,
) -> Result<(), McpToolError> {
    let resource_specs = form_resource_specs(descriptor)?;
    let prompt_specs = form_prompt_specs(descriptor)?;
    register_form_resource_specs_if_missing(server, resource_specs)?;
    ensure_prompt_specs_available(server, &prompt_specs)?;
    register_form_prompt_specs(server, prompt_specs)
}

pub(crate) fn form_prompt_specs(
    descriptor: McpFormDescriptor,
) -> Result<Vec<McpFormPromptSpec>, McpToolError> {
    let names = form_prompt_names(descriptor);
    let title = descriptor.title();
    Ok(vec![
        form_prompt_spec(
            names.fill,
            format!("Fill {title}"),
            format!("Draft valid field values for {title}."),
            vec![optional_prompt_argument(
                "goal",
                "Optional user goal or context for filling the form.",
            )],
            descriptor,
            McpFormPromptKind::Fill,
        )?,
        form_prompt_spec(
            names.repair,
            format!("Repair {title}"),
            format!("Repair invalid arguments or edit-session values for {title}."),
            vec![
                optional_prompt_argument(
                    "validation_issues",
                    "Validation issues from the last attempt.",
                ),
                optional_prompt_argument("current_values", "Current form values."),
            ],
            descriptor,
            McpFormPromptKind::Repair,
        )?,
        form_prompt_spec(
            names.submit,
            format!("Review submission options for {title}"),
            format!("Check available tools and prepare {title} for submission."),
            vec![optional_prompt_argument(
                "workflow",
                "Optional notes about the desired workflow.",
            )],
            descriptor,
            McpFormPromptKind::Submit,
        )?,
    ])
}

pub(crate) fn form_prompt_spec(
    name: String,
    title: String,
    description: String,
    arguments: Vec<McpPromptArgument>,
    descriptor: McpFormDescriptor,
    kind: McpFormPromptKind,
) -> Result<McpFormPromptSpec, McpToolError> {
    let definition = component_shape_mcp::prompt_definition(
        name.clone(),
        Some(title),
        Some(description),
        Some(arguments),
    )?;
    Ok(McpFormPromptSpec {
        name,
        definition,
        descriptor,
        kind,
    })
}

pub(crate) fn optional_prompt_argument(
    name: &'static str,
    description: &'static str,
) -> McpPromptArgument {
    McpPromptArgument::new(name)
        .with_description(description)
        .with_required(false)
}

pub(crate) fn register_form_prompt_specs(
    server: &mut McpServer,
    specs: Vec<McpFormPromptSpec>,
) -> Result<(), McpToolError> {
    for spec in specs {
        let text = form_prompt_text(server, spec.descriptor, spec.kind);
        let description = spec
            .definition
            .title
            .as_ref()
            .map(|title| format!("{title}."));
        server.add_prompt(spec.definition, move |arguments| {
            form_prompt_result(description.clone(), text.clone(), arguments)
        })?;
    }
    Ok(())
}

pub(crate) fn ensure_prompt_specs_available(
    server: &McpServer,
    specs: &[McpFormPromptSpec],
) -> Result<(), McpToolError> {
    for spec in specs {
        if server.contains_prompt(&spec.name) {
            return Err(McpToolError::duplicate_prompt(spec.name.clone()));
        }
    }
    Ok(())
}

pub(crate) fn form_prompt_text(
    server: &McpServer,
    descriptor: McpFormDescriptor,
    kind: McpFormPromptKind,
) -> String {
    let resources = form_resource_uris(descriptor);
    let names = editor_tool_names(descriptor);
    let form_name = descriptor.form_name();
    let tool_name = descriptor.tool_name();
    let direct = server.contains_tool(&tool_name);
    let editor = [&names.open, &names.patch, &names.validate]
        .iter()
        .all(|name| server.contains_tool(name));
    let edit_submit = editor && server.contains_tool(&names.submit);
    let mut text = match kind {
        McpFormPromptKind::Fill => format!(
            "Fill the gpui-form `{form_name}`.\n\
             Read `{}` for field labels, descriptions, validation rules, and per-field schemas.\n\
             Read `{}` for the JSON Schema and `{}` for example values.",
            resources.descriptor, resources.schema, resources.examples,
        ),
        McpFormPromptKind::Repair => format!(
            "Repair invalid values for gpui-form `{form_name}`.\n\
             Use `{}` for field metadata and validation rules, and `{}` for the expected argument shape.",
            resources.descriptor, resources.schema,
        ),
        McpFormPromptKind::Submit => format!(
            "Prepare gpui-form `{form_name}` for submission.\n\
             Use `{}` and `{}` to inspect field metadata and the schema before calling tools.",
            resources.descriptor, resources.schema,
        ),
    };

    if direct {
        text.push_str(&match kind {
            McpFormPromptKind::Fill | McpFormPromptKind::Repair => {
                format!(
                    "\nFor direct submission, return a valid `arguments` object for `{tool_name}`."
                )
            },
            McpFormPromptKind::Submit => {
                format!("\nUse direct tool `{tool_name}` when all required arguments are ready.")
            },
        });
    }
    if editor {
        text.push_str(&match kind {
            McpFormPromptKind::Fill | McpFormPromptKind::Repair => format!(
                "\nFor an edit session, return a minimal patch with `values` and optional `clear` entries for `{}`.",
                names.patch,
            ),
            McpFormPromptKind::Submit => format!(
                "\nTo edit and validate a draft, use `{}`, `{}`, and `{}`.",
                names.open, names.patch, names.validate,
            ),
        });
    }
    if matches!(kind, McpFormPromptKind::Submit) && edit_submit {
        text.push_str(&format!(
            "\nSubmit a valid session with `{}`.",
            names.submit
        ));
    }
    if !direct && !edit_submit {
        // A template can be registered before its tools. Avoid assuming a handler exists.
        text.push_str("\nCheck `tools/list` for available tools for this form. If submission is unavailable, return the values for review.");
    }
    text
}

pub(crate) fn form_prompt_result(
    description: Option<String>,
    mut text: String,
    arguments: Option<Map<String, Value>>,
) -> McpPromptResult {
    if let Some(arguments) = arguments
        && !arguments.is_empty()
    {
        text.push_str("\n\nCaller-provided context:\n");
        text.push_str(
            &serde_json::to_string_pretty(&Value::Object(arguments)).unwrap_or_else(|error| {
                format!("{{\"error\":\"failed to render prompt arguments: {error}\"}}")
            }),
        );
    }

    component_shape_mcp::text_prompt_result(description, text)
}

/// Register prompt templates for every inventory-discovered generated MCP form.
///
/// This is opt-in. It can be chained with `McpServer::builder(...).register(...)`
/// after `gpui_form::mcp::register`, or called directly on a mutable server.
pub fn register_prompt_templates(server: &mut McpServer) -> Result<(), McpToolError> {
    let options = McpFormRegistrationOptions::all();
    let resource_specs = form_resource_specs_for_options(options)?;
    let prompt_specs = form_prompt_specs_for_options(options)?;
    register_form_resource_specs_if_missing(server, resource_specs)?;
    ensure_prompt_specs_available(server, &prompt_specs)?;
    register_form_prompt_specs(server, prompt_specs)
}

/// Register prompt templates for every context-backed form matching `Context`.
///
/// Use this with [`register_context_submitters`] when context-backed forms
/// should also expose reusable fill, repair, and submit prompt templates.
pub fn register_context_submitter_prompt_templates<Context>(
    server: &mut McpServer,
) -> Result<(), McpToolError>
where
    Context: Clone + Send + Sync + 'static,
{
    let resource_specs = context_submit_resource_specs::<Context>()?;
    let prompt_specs = context_submit_prompt_specs::<Context>()?;
    register_form_resource_specs_if_missing(server, resource_specs)?;
    ensure_prompt_specs_available(server, &prompt_specs)?;
    register_form_prompt_specs(server, prompt_specs)
}

pub(crate) fn form_prompt_specs_for_options(
    options: McpFormRegistrationOptions,
) -> Result<Vec<McpFormPromptSpec>, McpToolError> {
    if !options.registers_tools() {
        return Ok(Vec::new());
    }

    let mut seen_tool_names = BTreeSet::new();
    let mut specs = Vec::new();
    if options.submit_handlers {
        for registration in registry::submit_handler_registrations() {
            push_descriptor_prompt_specs(
                &mut seen_tool_names,
                &mut specs,
                registration.descriptor(),
            )?;
        }
    }
    if options.editors {
        for registration in registry::editor_registrations() {
            push_descriptor_prompt_specs(
                &mut seen_tool_names,
                &mut specs,
                registration.descriptor(),
            )?;
        }
    }
    Ok(specs)
}

pub(crate) fn context_submit_prompt_specs<Context>() -> Result<Vec<McpFormPromptSpec>, McpToolError>
where
    Context: Clone + Send + Sync + 'static,
{
    let mut seen_tool_names = BTreeSet::new();
    let mut specs = Vec::new();
    let context_type_id = TypeId::of::<Context>();
    for registration in registry::context_submit_registrations() {
        if registration.context_type_id() == context_type_id {
            push_descriptor_prompt_specs(
                &mut seen_tool_names,
                &mut specs,
                registration.descriptor(),
            )?;
        }
    }
    Ok(specs)
}

pub(crate) fn push_descriptor_prompt_specs(
    seen_tool_names: &mut BTreeSet<String>,
    specs: &mut Vec<McpFormPromptSpec>,
    descriptor: McpFormDescriptor,
) -> Result<(), McpToolError> {
    if !seen_tool_names.insert(descriptor.tool_name()) {
        return Ok(());
    }
    specs.extend(form_prompt_specs(descriptor)?);
    Ok(())
}
