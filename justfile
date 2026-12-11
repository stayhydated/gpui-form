set windows-shell := ["pwsh.exe", "-NoLogo", "-Command"]

default:
    @just --list

fmt:
    cargo sort-derives
    cargo fmt
    taplo fmt
    rumdl fmt .

# Requires cargo-sort-derives, taplo, rumdl, typos, actionlint and shellcheck (versions in .github/workflows/ci.yml).
quality:
    cargo fmt --all --check
    rustfmt --check --edition 2024 .github/feature-smoke.rs
    cargo sort-derives --check
    taplo fmt --check
    rumdl check .
    typos
    actionlint
    git ls-files -z '*.sh' '*.bash' | xargs -0 --no-run-if-empty shellcheck

clippy:
    cargo clippy --workspace --all-features --all-targets --locked --exclude some-lib-forms -- -D warnings

check:
    cargo check --workspace --all-features --locked --exclude some-lib-forms

# Run the full suite. Linux dependencies are listed in .github/actions/install-linux-deps/action.yml.
test:
    cargo test --workspace --all-features --locked

# Test core and MCP, including numeric and session properties, without building GPUI.
test-headless:
    cargo test -p gpui-form-core -p gpui-form-mcp --all-features --locked

cov:
    cargo llvm-cov --workspace --all-features --all-targets \
        --exclude gpui-form-component-story \
        --exclude prototyping \
        --exclude some-lib-forms \
        --exclude xtask \
        --exclude web

test-publish:
    cargo publish --workspace --dry-run --locked --allow-dirty

book:
    mdbook serve book

gpui-demo-build:
    cargo xtask build gpui-demo

web-build: gpui-demo-build
    cargo xtask build book
    cargo xtask build llms-txt
    cargo xtask build web

web: web-build
    dx serve --package web

web-preview: web-build
    cargo xtask preview web
