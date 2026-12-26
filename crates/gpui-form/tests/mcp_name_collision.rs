#![cfg(all(feature = "mcp", feature = "derive"))]

// Keep this deliberately conflicting inventory out of the other MCP tests.
use gpui_form::{
    GpuiForm,
    mcp::{self, McpFormRegistrationOptions, McpObject, McpServer, McpToolError},
};

#[derive(GpuiForm)]
#[gpui_form(mcp(name = "request"))]
pub struct SubmittedRequest {
    #[gpui_form(hidden)]
    title: String,
}

#[gpui_form::mcp_submit]
fn submit_request(_: SubmittedRequest) -> Result<McpObject, String> {
    Ok(McpObject::empty())
}

#[derive(GpuiForm)]
#[gpui_form(mcp(name = "request"))]
pub struct EditorOnlyRequest {
    #[gpui_form(hidden)]
    body: String,
}

#[test]
fn tool_definitions_reject_an_editor_name_shared_with_a_submit_handler() {
    assert_eq!(
        mcp::tool_definitions().err(),
        Some(McpToolError::duplicate_tool("request_edit_open"))
    );
}

#[test]
fn editor_collision_fails_before_registration_and_allows_submit_only() {
    let mut server = McpServer::new("collision", "1");
    assert_eq!(
        mcp::register(&mut server),
        Err(McpToolError::duplicate_tool("request_edit_open"))
    );
    assert_eq!(server.tool_count(), 0);
    assert_eq!(server.resource_count(), 0);

    let report =
        mcp::register_with_options(&mut server, McpFormRegistrationOptions::submit_only()).unwrap();
    assert_eq!(report.registered_tool_names, ["request"]);
    assert!(server.contains_tool("request"));
    assert!(
        report
            .skipped_tools
            .iter()
            .any(|skipped| skipped.name == "request_edit_open"
                && skipped.reason == "editors_disabled")
    );
}
