# kb-mcp — MCP server + CLI for markdown knowledge bases

# Default recipe — show available commands
default:
    @just --list

# =============================================================================
# Build
# =============================================================================

# Build all workspace crates (debug)
build:
    @cargo build --workspace

# Build all workspace crates (release)
release:
    @cargo build --release --workspace

# Check without building
check:
    @cargo check --workspace

# Lint with clippy
clippy:
    @cargo clippy --workspace

# Run tests
test:
    @cargo test --workspace

# Format all crates
fmt:
    @cargo fmt --all

# The CI gate: fmt, clippy, tests, shellcheck, cargo audit, crate age
ci:
    @scripts/ci/check.sh

# Install both binaries to ~/.cargo/bin
install:
    @cargo install --path crates/kb-mcp-server
    @cargo install --path crates/kb-cli

# Install MCP server only
install-server:
    @cargo install --path crates/kb-mcp-server

# Install CLI only
install-cli:
    @cargo install --path crates/kb-cli

# =============================================================================
# Books: the technical book in docs/ (`just docs`, `just docs check`, `just docs setup`)
# and the product book in book/ (`just book`, `just book check`)
# =============================================================================

mod docs
mod book

# =============================================================================
# Plugins
# =============================================================================

# Validate the plugin marketplace and both plugins
plugin-validate:
    claude plugin validate .claude-plugin/marketplace.json
    claude plugin validate ./plugins/kb-mcp
    claude plugin validate ./plugins/kb-mcp-dev

# Run the kb-mcp plugin's evals, spending API tokens (by hand only), e.g. `just eval --case answer-from-kb --runs 1`; `just eval --without-skill` is the baseline
[positional-arguments]
eval *args:
    @scripts/evals/run.sh "$@"

# Write or replace evals/kb-mcp/baseline.tsv's rows from a finished run, at HEAD or the commit it measured: `just eval-baseline target/evals/<time>-<arm> [commit]`
[positional-arguments]
eval-baseline run *commit:
    @scripts/evals/baseline.sh write "$@"

# Print each case's baseline beside a run's counts, flagging rows that may be stale: `just eval-compare target/evals/<time>-<arm> [base]`
[positional-arguments]
eval-compare run *base:
    @scripts/evals/baseline.sh compare "$@"

# Start Claude Code with the kb-mcp-dev plugin loaded, e.g. `just claude --resume`
[positional-arguments]
claude *args:
    claude --plugin-dir ./plugins/kb-mcp-dev "$@"

# =============================================================================
# Dev
# =============================================================================

# Run CLI (e.g., just run list-sections)
run *args:
    @cargo run -p kb-cli -- {{args}}

# Run MCP server
run-server:
    @cargo run -p kb-mcp-server

# Search shorthand (e.g., just search "rate limits")
search query:
    @cargo run -p kb-cli -- search --query "{{query}}"

# =============================================================================
# Agent
# =============================================================================

# Build researcher container image
agent-build:
    @docker compose --profile dev build

# Interactive research session
agent-research:
    @docker compose --profile dev run --rm researcher zeroclaw agent

# Research a specific topic (e.g., just agent-research-topic "HNSW vector search")
agent-research-topic topic:
    @docker compose --profile dev run --rm researcher zeroclaw agent -m "Research the following topic and add relevant findings to the vault: {{topic}}"

# Check what the agent can see in the vault
agent-vault-status:
    @docker compose --profile dev run --rm researcher kb-mcp list-sections

# =============================================================================
# Metrics (requires: brew install tokei)
# =============================================================================

# Line counts by language
loc:
    @tokei crates/

# Largest files by code lines
loc-top:
    @tokei crates/ --files --sort code

# Full project stats (includes docs, config, vault)
loc-all:
    @tokei . --exclude target

# Compare against landscape projects (requires sandbox/ clones)
loc-landscape:
    @bash scripts/loc-landscape.sh

# Landscape docs metrics only
loc-landscape-docs:
    @bash scripts/loc-landscape.sh --docs

# Single project metrics (e.g., just loc-project mengram)
loc-project name:
    @bash scripts/loc-landscape.sh {{name}}
