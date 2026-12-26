use super::*;
use crate::McpForm as _;
use crate::prompts::{McpFormPromptKind, form_prompt_result, form_prompt_text};

#[test]
fn form_resources_describe_generated_form() {
    let descriptor = Booking::descriptor();
    let resource_uris = crate::form_resource_uris(descriptor);

    assert_eq!(
        resource_uris.descriptor,
        "gpui-form://forms/reserve_booking/descriptor"
    );
    assert_eq!(
        resource_uris.schema,
        "gpui-form://forms/reserve_booking/schema"
    );
    assert_eq!(
        resource_uris.examples,
        "gpui-form://forms/reserve_booking/examples"
    );

    let descriptor_value = crate::form_descriptor_resource_value(descriptor);
    assert_eq!(descriptor_value["form_name"], "Booking");
    assert_eq!(descriptor_value["tool_name"], "reserve_booking");
    assert_eq!(
        descriptor_value["resources"]["schema"],
        "gpui-form://forms/reserve_booking/schema"
    );
    assert_eq!(descriptor_value["fields"][0]["name"], "available_on");
    assert_eq!(descriptor_value["fields"][0]["label"], "Available on");
    assert_eq!(
        descriptor_value["fields"][0]["examples"],
        serde_json::json!(["2026-06-10"])
    );
    assert_eq!(
        descriptor_value["fields"][0]["schema"]["examples"],
        serde_json::json!(["2026-06-10"])
    );

    let schema_value = crate::form_schema_resource_value(descriptor);
    assert_eq!(schema_value["properties"]["available_on"]["type"], "string");

    let examples_value = crate::form_examples_resource_value(descriptor);
    assert_eq!(
        examples_value["examples"]["available_on"],
        serde_json::json!(["2026-06-10"])
    );
}

#[test]
fn form_prompt_templates_describe_generated_form_workflows() {
    let descriptor = Booking::descriptor();
    let prompt_names = crate::form_prompt_names(descriptor);

    assert_eq!(prompt_names.fill, "fill_reserve_booking_form");
    assert_eq!(prompt_names.repair, "repair_reserve_booking_form");
    assert_eq!(prompt_names.submit, "submit_reserve_booking_form");
    assert_eq!(
        prompt_names.all(),
        [
            "fill_reserve_booking_form",
            "repair_reserve_booking_form",
            "submit_reserve_booking_form",
        ]
    );

    let mut server = McpServer::new("example-form-server".to_string(), "9.9.9");
    form::<Booking>(&mut server)
        .holder_with_editor(|_| Ok::<_, String>(crate::McpObject::empty()))
        .unwrap();
    crate::register_form_prompt_templates::<Booking>(&mut server)
        .expect("prompt templates should register");

    assert_eq!(server.resource_count(), 3);
    assert_eq!(server.prompt_count(), 3);
    for prompt_name in prompt_names.all() {
        assert!(server.contains_prompt(prompt_name));
    }

    let prompts = server.list_prompts();
    let fill = prompts
        .iter()
        .find(|prompt| prompt.name == "fill_reserve_booking_form")
        .expect("fill prompt should be listed");
    assert_eq!(fill.title.as_deref(), Some("Fill Reserve booking"));
    assert_eq!(
        fill.description.as_deref(),
        Some("Draft valid field values for Reserve booking.")
    );
    assert_eq!(
        fill.arguments
            .as_ref()
            .expect("fill prompt should expose arguments")[0]
            .name,
        "goal"
    );

    let submit = form_prompt_text(&server, descriptor, McpFormPromptKind::Submit);
    assert!(submit.contains("`reserve_booking`"));
    assert!(submit.contains("reserve_booking_edit_submit"));
    let repair = form_prompt_result(
        None,
        form_prompt_text(&server, descriptor, McpFormPromptKind::Repair),
        Some(serde_json::Map::from_iter([(
            "validation_issues".to_string(),
            serde_json::json!([{ "field": "available_on", "message": "required" }]),
        )])),
    );
    let crate::ContentBlock::Text(content) = &repair.messages[0].content else {
        panic!("expected text prompt");
    };
    let repair_text = &content.text;
    assert!(repair_text.contains("gpui-form://forms/reserve_booking/descriptor"));
    assert!(repair_text.contains("reserve_booking_edit_patch"));
    assert!(repair_text.contains("Caller-provided context"));
}

#[test]
fn prompt_collision_leaves_resources_and_prompts_untouched() {
    let mut server = McpServer::new("collision", "1");
    let name = crate::form_prompt_names(Booking::descriptor()).submit;
    let existing = component_shape_mcp::prompt_definition(&name, None, None, None).unwrap();
    server.add_prompt(existing, |_| unreachable!()).unwrap();

    let error = crate::register_form_prompt_templates::<Booking>(&mut server).unwrap_err();
    assert_eq!(error, crate::McpToolError::duplicate_prompt(name));
    assert_eq!(server.prompt_count(), 1);
    assert_eq!(server.resource_count(), 0);
}

#[test]
fn prompt_first_registration_reuses_form_resources_for_tools() {
    let mut server = McpServer::new("example-form-server".to_string(), "9.9.9");

    crate::register_form_prompt_templates::<Booking>(&mut server)
        .expect("prompt templates should register");
    let text = form_prompt_text(&server, Booking::descriptor(), McpFormPromptKind::Submit);
    assert!(text.contains("tools/list"));
    assert!(!text.contains("`reserve_booking`"));
    assert!(!text.contains("reserve_booking_edit_"));
    form::<Booking>(&mut server)
        .holder(|holder| {
            Ok::<_, String>(BookingResponse {
                available_on: holder.available_on,
            })
        })
        .expect("tool should register after prompt resources");

    assert_eq!(server.resource_count(), 3);
    assert_eq!(server.prompt_count(), 3);
    assert!(server.contains_tool("reserve_booking"));
}

#[test]
fn editor_only_prompts_guide_validation_without_submission() {
    let mut server = McpServer::new("editor-only", "1.0.0");
    crate::register_editor::<Booking>(&mut server).unwrap();
    crate::register_form_prompt_templates::<Booking>(&mut server).unwrap();
    assert!(!server.contains_tool("reserve_booking"));
    assert!(!server.contains_tool("reserve_booking_edit_submit"));
    for prompt in server.list_prompts() {
        let description = prompt.description.unwrap();
        assert!(!description.contains("direct"));
        assert!(!description.contains("edit-session submit"));
    }

    let descriptor = Booking::descriptor();
    for kind in [
        McpFormPromptKind::Fill,
        McpFormPromptKind::Repair,
        McpFormPromptKind::Submit,
    ] {
        let text = form_prompt_text(&server, descriptor, kind);
        assert!(!text.contains("`reserve_booking`"), "{text}");
        assert!(!text.contains("reserve_booking_edit_submit"), "{text}");
        assert!(text.contains("reserve_booking_edit_patch"), "{text}");
    }
    let submit = form_prompt_text(&server, descriptor, McpFormPromptKind::Submit);
    assert!(submit.contains("reserve_booking_edit_validate"));
    assert!(submit.contains("return the values for review"));
}

#[test]
fn direct_submission_does_not_imply_edit_or_edit_submit_tools() {
    let mut server = McpServer::new("direct", "1.0.0");
    form::<Booking>(&mut server)
        .holder(|_| Ok::<_, String>(crate::McpObject::empty()))
        .unwrap();
    let descriptor = Booking::descriptor();
    for kind in [
        McpFormPromptKind::Fill,
        McpFormPromptKind::Repair,
        McpFormPromptKind::Submit,
    ] {
        let text = form_prompt_text(&server, descriptor, kind);
        assert!(text.contains("`reserve_booking`"));
        assert!(!text.contains("reserve_booking_edit_"));
    }
    crate::register_editor::<Booking>(&mut server).unwrap();
    let text = form_prompt_text(&server, descriptor, McpFormPromptKind::Submit);
    assert!(text.contains("`reserve_booking`"));
    assert!(text.contains("reserve_booking_edit_validate"));
    assert!(!text.contains("reserve_booking_edit_submit"));
}
