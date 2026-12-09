---
type: regex
# An mdBook's SUMMARY.md is a table of contents, not a page: indexed, it matches every search for a chapter title.
target: {source: file, path: collections.ron}
pattern: 'exclude\s*:\s*\[[^\]]*SUMMARY\.md'
---
