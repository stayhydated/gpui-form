use super::*;
use crate::{McpForm as _, McpToolInput as _};

#[test]
fn registration_profiles_select_the_intended_tool_families() {
    let all = McpFormRegistrationOptions::default();
    assert_eq!(all, McpFormRegistrationOptions::all());
    assert!(all.registers_tools());

    let submit = McpFormRegistrationOptions::submit_only();
    assert!(submit.submit_handlers);
    assert!(!submit.editors);
    assert!(!submit.edit_submit);
    assert!(submit.registers_tools());

    let editor = McpFormRegistrationOptions::editor_only();
    assert!(!editor.submit_handlers);
    assert!(editor.editors);
    assert!(!editor.edit_submit);
    assert!(editor.registers_tools());

    let metadata = McpFormRegistrationOptions::metadata_only();
    assert!(!metadata.registers_tools());
}

#[test]
fn metadata_only_registration_reports_do_not_mutate_servers() {
    let definitions =
        crate::tool_definitions_with_options(McpFormRegistrationOptions::metadata_only()).unwrap();
    let mut server = McpServer::new("metadata-only".to_owned(), "1.0.0");
    let report =
        crate::register_with_options(&mut server, McpFormRegistrationOptions::metadata_only())
            .unwrap();

    assert_eq!(report.tool_definitions.len(), definitions.len());
    assert!(report.registered_tool_names.is_empty());
    assert_eq!(report.context_registration_count, 0);
    assert_eq!(server.tool_count(), 0);
}

#[test]
fn server_accepts_custom_metadata() {
    let mut server = McpServer::new("example-form-server".to_string(), "9.9.9");
    let descriptor = Booking::descriptor();

    assert_eq!(descriptor.tool_name(), "reserve_booking");
    assert_eq!(descriptor.title(), "Reserve booking");
    assert_eq!(descriptor.description(), "Reserve a booking window.");

    form::<Booking>(&mut server)
        .holder(|holder| {
            Ok::<_, String>(BookingResponse {
                available_on: holder.available_on,
            })
        })
        .expect("tool should register");
    let resource_uris = crate::form_resource_uris(descriptor);
    assert_eq!(server.resource_count(), 3);
    for uri in resource_uris.all() {
        assert!(server.contains_resource(uri));
    }
    let resources = server.list_resources();
    assert!(
        resources
            .iter()
            .any(|resource| resource.uri == resource_uris.descriptor
                && resource.mime_type.as_deref() == Some("application/json"))
    );

    let result = server.call_tool(
        &Booking::descriptor().tool_name(),
        Some(serde_json::json!({ "available_on": "2026-06-10" })),
    );

    assert_eq!(result.is_error, Some(false));
    assert_eq!(
        result.structured_content,
        Some(serde_json::json!({ "available_on": "2026-06-10" }))
    );
}

#[test]
fn form_input_pairs_descriptor_schema_with_generated_decode() {
    let tool = McpFormInput::<Booking>::tool_definition().expect("tool should build");
    fn assert_typed_tool(_tool: &crate::McpTypedTool<crate::McpFormInput<Booking>>) {}
    assert_typed_tool(&tool);
    assert_eq!(
        tool.input_schema["properties"]["available_on"]["type"],
        "string"
    );

    let input = McpFormInput::<Booking>::from_tool_call(
        crate::McpToolCall::from_value(Some(serde_json::json!({
            "available_on": "2026-06-10"
        })))
        .expect("arguments should normalize"),
    )
    .expect("form input should decode");

    assert_eq!(input.into_value_holder().available_on, "2026-06-10");
}

#[test]
fn submit_and_editor_share_one_response_schema_per_registration() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    static BUILDS: AtomicUsize = AtomicUsize::new(0);
    #[derive(serde::Serialize)]
    struct Response {}

    impl crate::McpJsonSchema for Response {
        fn json_schema() -> crate::McpSchema {
            BUILDS.fetch_add(1, Ordering::Relaxed);
            crate::McpSchema::object()
        }
    }

    let mut server = McpServer::new("schema-count", "1");
    form::<Booking>(&mut server)
        .holder_with_editor(|_| Ok::<_, String>(Response {}))
        .unwrap();
    assert_eq!(BUILDS.load(Ordering::Relaxed), 1);
    let tools = server.list_tools();
    let schema = |name: &str| {
        tools
            .iter()
            .find(|tool| tool.name == name)
            .unwrap()
            .output_schema
            .as_deref()
            .unwrap()
    };
    assert_eq!(
        schema("reserve_booking"),
        schema("reserve_booking_edit_submit")
    );
}

#[test]
fn edit_submit_collision_leaves_tools_and_resources_untouched() {
    let mut server = McpServer::new("collision", "1");
    let mut existing = crate::submit_tool_definition::<Booking>().unwrap();
    let name = crate::editor_tool_names(Booking::descriptor()).submit;
    existing.name = name.clone().into();
    server.add_tool(existing, |_| unreachable!()).unwrap();

    let error = form::<Booking>(&mut server)
        .holder_with_editor(|_| Ok::<_, String>(McpObject::empty()))
        .unwrap_err();
    assert_eq!(error, crate::McpToolError::duplicate_tool(name));
    assert_eq!(server.tool_count(), 1);
    assert_eq!(server.resource_count(), 0);
}

#[test]
fn async_submit_factories_keep_their_execution_context() {
    use serde_json::json;
    use std::thread;

    // The blocking server resolves a call here and polls its future on the
    // runtime thread. Only the holder edit-submit factory runs on first poll.
    let caller = thread::current().id();
    let factory = move || {
        let on_caller = thread::current().id() == caller;
        async move { McpObject::from_value(json!({"on_caller": on_caller})) }
    };

    for model in [false, true] {
        let mut server = McpServer::new("async-submit", "1");
        if model {
            form::<Booking>(&mut server)
                .model_async_with_editor(move |_| factory())
                .unwrap();
        } else {
            form::<Booking>(&mut server)
                .holder_async_with_editor(move |_| factory())
                .unwrap();
        }

        let values = json!({"available_on": "2026-06-10"});
        let submitted = server.call_tool("reserve_booking", Some(values.clone()));
        assert_eq!(
            submitted.structured_content,
            Some(json!({"on_caller": true}))
        );

        let opened = server.call_tool("reserve_booking_edit_open", Some(json!({"values": values})));
        let edited = server.call_tool(
            "reserve_booking_edit_submit",
            Some(json!({"session_id": opened.structured_content.unwrap()["session_id"]})),
        );
        assert_eq!(edited.structured_content, Some(json!({"on_caller": model})));
    }
}

impl crate::McpFormModel for Booking {
    fn holder_into_model(_: BookingHolder) -> Result<Self, crate::McpToolError> {
        Ok(Self)
    }
}
