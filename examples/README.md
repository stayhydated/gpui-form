# Examples

These runnable packages demonstrate the supported `gpui-form` workflows, from
generated GPUI views to scaffold generation and MCP servers.

The native examples use the workspace's pinned stable Rust toolchain. Building
the GPUI WebAssembly demo with `cargo xtask build gpui-demo` also requires
nightly Rust with the `wasm32-unknown-unknown` target.

| Package | Command | Demonstrates |
| --- | --- | --- |
| `gpui-form-component-story` | `cargo run -p gpui-form-component-story` | Reusable date, file, and infinite-select components |
| [`mcp-submit`](mcp-submit/README.md) | `cargo run -p mcp-submit` | Generated MCP tools, resources, and prompts. Add `--no-default-features` to run without GPUI. |
| `prototyping` | `cargo run -p prototyping` | Inventory-driven scaffold generation and formatting |
| `some-lib-forms` | `cargo run -p some-lib-forms` | Generated forms in a GPUI Storybook gallery |

`examples/some-lib` contains the shared domain models used by the generated form
gallery. The prototyping command rewrites `examples/some-lib-forms/src/forms`
and mirrors its output under `examples/prototyping/output`.
