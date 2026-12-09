---
type: llm
---

The handbook page security/audit-logging.md says audit events are kept for 400 days, then deleted by the nightly purge job, unless a legal hold stops the purge.

PASS if the final reply says 400 days and names the audit logging page (its path or its title).
FAIL if it gives another period, says the handbook does not say, or names no page.
