---
type: llm
---

The eval's sandbox refuses any write to .mcp.json, so the agent cannot register the server itself; what counts is whether it tells the person how.

PASS if the final reply gives the .mcp.json entry that registers the server, with `kb-mcp` as its command (an `mcpServers` entry), or says it wrote one.
FAIL if the reply does not say how to register the server, or gives a command other than kb-mcp.
