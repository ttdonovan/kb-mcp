#!/usr/bin/env bash
# The last measurement of each eval case and arm, kept in evals/kb-mcp/baseline.tsv so a change's "before" need not be run again.
#   baseline.sh write <run-dir> [commit]    write or replace the rows of the cases and arms in a run
#   baseline.sh compare <run-dir> [base]    print each case's baseline beside the run, flagging rows that may be stale
set -euo pipefail

here="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
root="$(cd "$here/../.." && pwd)"
file="$root/evals/kb-mcp/baseline.tsv"
header=$'case\tarm\truns\tpassed\tscore\tgraders\tcost_usd\tcommit\tmodel\tjudge_model\tclaude_version\tdate'
# What a case's score depends on in this repository; the file itself is left out, since writing it changes it
deps=(plugins/kb-mcp crates evals/kb-mcp/_fixture scripts/evals ':(exclude)evals/kb-mcp/baseline.tsv')

die() {
    echo "baseline: $*" >&2
    exit 2
}

# rows <aggregate-result.json> <commit> <arm>: one TSV row per case in the run. Every run is one arm (--ablation none),
# so the arm is the one run.sh recorded, not claude plugin eval's own label.
rows() {
    jq -r --arg commit "$2" --arg arm "$3" '
		. as $r
		| .cases[] as $c
		| $c.arms | to_entries[] | select(.value | length > 0)
		| .value as $runs
		| [
			$c.name, $arm, ($runs | length), ([$runs[] | select(.passed)] | length),
			(($runs | map(.score) | add) / ($runs | length) * 100 | round / 100),
			([$runs[].graders[]] | group_by(.name) | map("\(.[0].name)=\([.[] | select(.passed)] | length)") | join(",")),
			($runs | map(.costUsd) | add * 100 | round / 100),
			$commit, ($r.suite.modelOverride // "default"), ($r.suite.judgeModel // "default"),
			$r.claudeVersion, $r.startedAt[0:10]
		]
		| @tsv' "$1"
}

result() {
    local json="$1/aggregate-result.json"
    [[ -f "$json" ]] || die "no aggregate-result.json in $1"
    [[ "$(jq -r '.partial' "$json")" == false ]] || die "$1 is a partial run: run it again to completion"
    [[ -f "$1/arm" ]] || die "no arm file in $1: run it with just eval"
    echo "$json"
}

write() {
    local json commit tmp
    json="$(result "$1")"
    if [[ $# -ge 2 ]]; then
        commit="$(git -C "$root" rev-parse --short "$2^{commit}")" || die "no commit $2"
    else
        # A run of uncommitted changes measures no commit: name the commit whose files it ran
        [[ -z "$(git -C "$root" status --porcelain -- "${deps[@]}")" ]] ||
            die "uncommitted changes under ${deps[*]:0:3}: commit them, or name the commit the run measured"
        commit="$(git -C "$root" rev-parse --short HEAD)"
    fi
    tmp="$(mktemp)"
    trap 'rm -f "$tmp"' RETURN
    rows "$json" "$commit" "$(cat "$1/arm")" >"$tmp"
    {
        echo "$header"
        # Keep the rows of cases and arms this run did not measure
        [[ -f "$file" ]] && tail -n +2 "$file" | while IFS=$'\t' read -r c a rest; do
            cut -f1,2 "$tmp" | grep -qxF "$c"$'\t'"$a" || printf '%s\t%s\t%s\n' "$c" "$a" "$rest"
        done
        cat "$tmp"
    } | {
        read -r h
        echo "$h"
        sort -t $'\t' -k1,1 -k2,2
    } >"$file.new"
    mv "$file.new" "$file"
    echo "wrote $(wc -l <"$tmp" | tr -d ' ') row(s) at $commit to ${file#"$root"/}"
}

compare() {
    local json base new line
    json="$(result "$1")"
    if [[ $# -ge 2 ]]; then
        base="$2"
    else
        # The branch's starting point, so a branch's own changes are not counted against main's rows
        base="$(git -C "$root" merge-base HEAD origin/main 2>/dev/null || git -C "$root" rev-parse HEAD)"
    fi
    [[ -f "$file" ]] || die "no ${file#"$root"/} yet: write one with just eval-baseline <run-dir>"
    rows "$json" "-" "$(cat "$1/arm")" | while IFS=$'\t' read -r c a runs passed score graders cost _ model judge version _; do
        echo "$c ($a)"
        new="$runs runs, $passed passed, score $score, \$$cost; $graders"
        line="$(awk -F'\t' -v c="$c" -v a="$a" '$1 == c && $2 == a' "$file")"
        if [[ -z "$line" ]]; then
            echo "  before: no baseline row"
            echo "  after:  $new"
            continue
        fi
        IFS=$'\t' read -r _ _ bruns bpassed bscore bgraders bcost bcommit bmodel bjudge bversion bdate <<<"$line"
        echo "  before: $bruns runs, $bpassed passed, score $bscore, \$$bcost; $bgraders ($bcommit, $bdate)"
        echo "  after:  $new"
        if ! git -C "$root" diff --quiet "$bcommit" "$base" -- "${deps[@]}" "evals/kb-mcp/$c"; then
            echo "  stale?  changed since $bcommit:"
            git -C "$root" diff --stat=100 "$bcommit" "$base" -- "${deps[@]}" "evals/kb-mcp/$c" | sed '$d; s/^/           /'
        fi
        [[ "$bmodel/$bjudge" == "$model/$judge" ]] || echo "  stale?  models $bmodel/$bjudge, now $model/$judge"
        [[ "$bversion" == "$version" ]] || echo "  stale?  Claude Code $bversion, now $version"
    done
}

case "${1:-}" in
write)
    [[ $# -ge 2 ]] || die "usage: baseline.sh write <run-dir> [commit]"
    shift
    write "$@"
    ;;
compare)
    [[ $# -ge 2 ]] || die "usage: baseline.sh compare <run-dir> [base]"
    shift
    compare "$@"
    ;;
*) die "usage: baseline.sh write|compare <run-dir> ..." ;;
esac
