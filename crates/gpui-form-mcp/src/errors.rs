use crate::*;

pub(crate) fn ensure_tool_definitions_available<'a>(
    server: &McpServer,
    definitions: impl IntoIterator<Item = &'a ToolDefinition>,
) -> Result<(), McpToolError> {
    for definition in definitions {
        if server.contains_tool(&definition.name) {
            return Err(McpToolError::duplicate_tool(definition.name.to_string()));
        }
    }

    Ok(())
}

pub(crate) fn revision_mismatch_error(
    expected_revision: u64,
    current_revision: u64,
) -> McpToolError {
    McpToolError::validation(format!(
        "edit session revision mismatch: expected {expected_revision}, current {current_revision}"
    ))
}
