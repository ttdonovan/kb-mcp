#!/usr/bin/env bash
# No collections.ron: the eval's kb server finds none and does not start, as in a project not yet set up.
set -euo pipefail
mkdir -p docs/src notes
printf '[book]\ntitle = "Widget"\n' > docs/book.toml
printf '# Summary\n\n- [Introduction](intro.md)\n- [Usage](usage.md)\n' > docs/src/SUMMARY.md
printf '# Introduction\n\nWidget turns CSV files into charts.\n' > docs/src/intro.md
# shellcheck disable=SC2016 # the backticks are Markdown, not a command
printf '# Usage\n\nRun `widget plot data.csv`.\n' > docs/src/usage.md
printf '# Meeting 2026-11-02\n\nDecided to drop Excel input.\n' > notes/2026-11-02.md
printf '# Ideas\n\nA dark theme for charts.\n' > notes/ideas.md
