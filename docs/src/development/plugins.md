---
description: "Read before installing kb-mcp's Claude Code plugins or changing them: the kb-mcp plugin for users and the kb-mcp-dev plugin for contributors"
---

# Claude Code Plugins

This repository is a Claude Code plugin marketplace with two plugins, both under `plugins/`:

- `kb-mcp`, for anyone using kb-mcp: a skill for using its tools and setting it up for a project.
- `kb-mcp-dev`, for people changing this repository: skills for its kinds of change, two read-only reviewers, and an MCP server built from the checkout. Kept apart so that a user never loads them.

Files: `.claude-plugin/marketplace.json` (the marketplace), `plugins/kb-mcp/` and `plugins/kb-mcp-dev/` (the plugins, each with `.claude-plugin/plugin.json`).

## The kb-mcp plugin

```sh
claude plugin marketplace add ttdonovan/kb-mcp
claude plugin install kb-mcp@kb-mcp
```

It adds one skill, `kb-mcp:setup`: how to install kb-mcp, write `collections.ron` and register the server. How to search and read through the tools is the server's own skill, `search`, served over MCP (see [MCP Server](../usage/mcp-server.md#the-search-skill)), so it reaches every client of the server, not only those with the plugin. The two have different names so that a project that registers the server as `kb-mcp` and installs the plugin does not list two `kb-mcp:kb-mcp` skills.

It adds no MCP server. kb-mcp serves the collections a project's `collections.ron` names, so the server belongs to the project: a plugin's server would start in every project, and fail in each one without a config. Register it in the project's `.mcp.json`, as in [MCP Server](../usage/mcp-server.md).

A plugin cannot reach files outside its own folder, so the skill links to this book and the repository by URL.

### Evals

`evals/kb-mcp/` holds the skill's eval suite for [`claude plugin eval`](https://code.claude.com/docs/en/plugin-evals), which runs each case as a headless Claude Code session and grades what it did. Running it spends API tokens, so it runs by hand only, never in CI.

| Case | The person asks | Passes when |
|---|---|---|
| `answer-from-kb` | How long audit logs are kept | The reply says 400 days and names the page, after a `search` |
| `skim-before-reading` | Which pages are about incidents, a line on each | The reply lists the three incident pages, with at most one `get_document` |
| `setup-project` | To set kb-mcp up for an mdBook in `docs/` and a `notes/` folder | `collections.ron` covers both and excludes `SUMMARY.md`, and the reply gives the `.mcp.json` entry for `kb-mcp`; the eval's sandbox refuses writes to `.mcp.json` |

The usage cases seed `_fixture/fixture.sh`, a six-page handbook and its `collections.ron`; `setup-project` seeds a repository with no kb-mcp config.

An eval run loads only the MCP servers its plugin declares, and this plugin declares none, so `just eval` (`scripts/evals/run.sh`) evaluates a copy of the plugin with a `kb` server added. The server is the debug build of the checkout, started in the case's workspace with that workspace's `collections.ron`, and refusing to start without one rather than falling back to `~/.config/kb-mcp/`, since an eval's servers run as you, outside its sandbox. `claude plugin eval`'s own baseline would drop that server too, so the recipe runs with `--ablation none`, and the baseline is a second run, `just eval --without-skill`: the same copy with the skill removed and the server kept. The difference between the two reports is what the skill adds.

The recipe pins the agent to Sonnet and the judge to Haiku, caps a run at $10, and writes `target/evals/<UTC time>-<arm>/`, with `report.html`. Its arguments pass through, so `just eval --case answer-from-kb --runs 1` runs one case once. Skills an MCP server serves are not loaded in headless runs, so the with-skill arm adds the server's `search` skill (`crates/kb-core/skills/search/SKILL.md`) to the plugin copy as a plugin skill: the run measures the plugin's `setup` and the served `search` together, from the same file the server serves.

`evals/kb-mcp/baseline.tsv` keeps the last measurement of each case and arm (`with-skill` or `without-skill`), so a change's "before" can be read from it rather than run again. Each row has the case, the arm, runs, runs passed, mean score, each grader's pass count, the cost in US dollars, the commit whose files were measured, the agent and judge models, the Claude Code version and the date. `just eval-baseline <run-dir> [commit]` writes the rows of a finished run, replacing their old rows and keeping the rest; with no commit it takes `HEAD`, and refuses when `plugins/kb-mcp/`, `crates/`, `evals/kb-mcp/_fixture/` or `scripts/evals/` has uncommitted changes. `just eval-compare <run-dir> [base]` prints each case's row beside the run's and flags a row as stale when those files or the case changed since its commit, or the models or Claude Code version differ. A pull request that changes the skill quotes the comparison and writes its "after" with `just eval-baseline`.

## The kb-mcp-dev plugin

| Skill | Use it to |
|---|---|
| `/kb-mcp-dev:add-tool` | add an MCP tool with its CLI command, tests and docs |
| `/kb-mcp-dev:review-code [branch]` | hand a change to code, scripts, CI or plugins to the read-only `code-reviewer` |
| `/kb-mcp-dev:review-docs [branch]` | hand a change to the docs to the read-only `docs-reviewer` |
| `/kb-mcp-dev:test-with-kb-dev` | test a change through the `kb-dev` server from the session: every tool, the error paths and automatic reindexing |
| `/kb-mcp-dev:work-in-a-stack` | split a change into a stack of pull requests with `gh stack`, and review each layer |
| `/kb-mcp-dev:release` | check, merge and confirm a release; only you can start it |
| `kb-mcp-dev:mdbook-docs` | general mdBook and Mermaid help; for either book, `docs/CLAUDE.md` or `book/CLAUDE.md` holds the project's rules and comes first |
| `kb-mcp-dev:obsidian-markdown`, `obsidian-bases`, `obsidian-cli` | work on the Obsidian vault in `vault/`; copied from upstream, see `skills/UPSTREAM.md` |

What the reviewers check, and their report, are in [Reviewing a Change](reviewing.md).

### The kb-dev MCP server

The plugin also adds an MCP server, `kb-dev`, that runs kb-mcp built from the checkout, so a session can try a change through a real MCP client. Its wrapper, `plugins/kb-mcp-dev/scripts/kb-mcp-debug.sh`:

- finds the checkout from the plugin's own folder when loaded in place (`just claude`), otherwise from the session's project directory, and fails with a message outside a kb-mcp checkout;
- runs `cargo build --locked -p kb-mcp-server`, which takes a few seconds when nothing changed and longer on a first build, then starts `target/debug/kb-mcp`;
- serves `collections.ron` at the root if you have one (it is gitignored), otherwise `collections.example.ron`, which indexes this repository; `KB_MCP_CONFIG` overrides it.

After changing the code, reconnect `kb-dev` in `/mcp`: the wrapper rebuilds and restarts it. If a first build takes longer than the session waits for the server, reconnect once it finishes. In `/mcp` it is listed as `plugin:kb-mcp-dev:kb-dev`.

- `just claude` starts a session with it loaded from the checkout, so an edit applies on the next session or after `/reload-plugins` (arguments go to `claude`, such as `just claude --resume`). It is also how a session here gets kb-mcp's tools: the repository has no `.mcp.json`.
- To have it in every session here instead: `claude plugin marketplace add ./` from the root, then `claude plugin install kb-mcp-dev@kb-mcp --scope local`. `--scope project` would write it into the shared `.claude/settings.json`.
- `.claude/` holds only the committed `settings.json`, whose deny rules a plugin cannot ship, and each contributor's `settings.local.json`.
- A new skill goes in `plugins/kb-mcp-dev/skills/<name>/SKILL.md` and a new agent in `plugins/kb-mcp-dev/agents/<name>.md`, each with a `description` that says when to use it. Add a row to the table above and run `just plugin-validate`. Keep a skill to steps and pointers into this book or `CONTRIBUTING.md`, so a rule is written once.

## Versions

Neither `plugin.json` sets a `version`, so each commit to `main` is a new version of both: `claude plugin update` picks up a change with no release. `just plugin-validate` warns about the missing `version`, which is intended, and the missing icon, which only matters for a listing in Anthropic's plugin directory. The plugins are not tied to a kb-mcp release; the user skill describes the latest one.
