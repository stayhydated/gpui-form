# MCP submit example

`mcp-submit` is a stdio MCP server that demonstrates generated `gpui-form`
submit and editor tools for application developers building headless form
workflows.

## Overview

The example covers:

- an async model submit handler with a typed response
- Koruma validation and component-backed field decoding
- holder submission for a form with skipped application context
- generated editor sessions, resources, and prompt templates

## Example

Run the server from the workspace root. The default `component` feature uses
the GPUI input component for the ticket title.

```sh
cargo run -p mcp-submit --locked
```

To run without GPUI Kit, the form runtime, or the component collection, use
the headless build.

```sh
cargo run -p mcp-submit --no-default-features --locked
```

Both builds expose the same submit and `*_edit_*` tools, resources, and prompts
over stdio. The headless build uses a hidden field for `title`, so its metadata
omits the component marker. MCP clients still supply a nonempty title.
