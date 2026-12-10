#!/usr/bin/env bash
# Runs the kb-mcp plugin's eval suite (evals/kb-mcp/) with claude plugin eval. Spends API tokens: by hand only, never in CI.
# Usage: scripts/evals/run.sh [--without-skill] [claude plugin eval options...]
#
# An eval run loads only the MCP servers its plugin declares, and the kb-mcp plugin declares none, so each run evaluates a
# copy of the plugin with a server added. The usual with/without ablation would drop that server from the baseline too, so
# the baseline is a second run, --without-skill: the same copy with the skill removed and the server kept.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
arm=with-skill
if [[ "${1:-}" == --without-skill ]]; then
    arm=without-skill
    shift
fi

cargo build --quiet --locked --manifest-path "$root/Cargo.toml" -p kb-cli -p kb-mcp-server
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin"
cp "${CARGO_TARGET_DIR:-$root/target}/debug/kb" "${CARGO_TARGET_DIR:-$root/target}/debug/kb-mcp" "$tmp/bin/"
# The server reads the case workspace's collections.ron. It must not fall back to the user's own config, which kb-mcp
# would otherwise find in ~/.config, since an eval's servers run as the user outside the sandbox.
cat >"$tmp/bin/kb-mcp-eval" <<'SH'
#!/bin/sh
[ -f "$PWD/collections.ron" ] || { echo "kb-mcp-eval: no collections.ron in $PWD" >&2; exit 1; }
KB_MCP_CONFIG="$PWD/collections.ron" exec "$(dirname "$0")/kb-mcp"
SH
chmod +x "$tmp/bin/kb-mcp-eval"

plugin="$tmp/kb-mcp"
cp -R "$root/plugins/kb-mcp" "$plugin"
# The server's search skill is not loaded in headless runs, so the with-skill arm ships the same file as a plugin skill.
if [[ "$arm" == without-skill ]]; then
    rm -rf "$plugin/skills"
else
    mkdir "$plugin/skills/search"
    cp "$root/crates/kb-core/skills/search/SKILL.md" "$plugin/skills/search/SKILL.md"
fi
manifest="$plugin/.claude-plugin/plugin.json"
jq --arg cmd "$tmp/bin/kb-mcp-eval" '.mcpServers = {kb: {command: $cmd}}' "$manifest" >"$manifest.new"
mv "$manifest.new" "$manifest"

# Each case gets its own copy of the shared fixture, since a scaffold may not reach outside its case folder.
mkdir "$plugin/evals"
for case in "$root"/evals/kb-mcp/*/; do
    name="$(basename "$case")"
    [[ "$name" == _* ]] && continue
    cp -R "$case" "$plugin/evals/$name"
    cp "$root/evals/kb-mcp/_fixture/fixture.sh" "$plugin/evals/$name/fixture.sh"
done

out="$root/target/evals/$(date -u +%Y%m%dT%H%M%SZ)-$arm"
mkdir -p "$out"
echo "$arm" >"$out/arm"
PATH="$tmp/bin:$PATH" claude plugin eval "$plugin" --trust-plugin --scaffold --mocks off --ablation none \
    --allow-tools Write Bash 'mcp__plugin_kb-mcp_kb__*' \
    --model claude-sonnet-5-5 --judge-model claude-haiku-5-5 --no-publish --max-cost-usd 10 --threshold 0 \
    --output-dir "$out" --report "$out/report.html" "$@"
echo "$arm: $out/report.html"
