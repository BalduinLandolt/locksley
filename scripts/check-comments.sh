#!/usr/bin/env bash
# Checks the comments of the tracked Rust files for what the comment rules of AGENTS.md
# forbid and a script can see:
#
# - TODO and FIXME in any comment (outside code blocks of doc comments);
# - commented-out code: a `//` line that starts with `let `, `fn ` or `use `, or ends in
#   `;`, `{` or `}` and looks like code (a lone brace, or `(`, `=`, `::` or `->` in it)
#   and quotes nothing in backticks (prose that quotes code ends sentences with `;` too);
# - change history in `//` lines: added, now, previously, no longer, used to, changed.
#
# Skipped: the formatter corpus, trybuild cases, the fixture crate's cases and the ported
# Maud tests (files starting with `// Derived from maud-`), which are inputs, not code we
# comment.
#
# Usage: scripts/check-comments.sh [FILE...]   (default: every tracked *.rs file)

set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

skip='^(fmt/tests/corpus/|[^/]+/tests/compile_fail[^/]*/|[^/]+/tests/pass_[^/]*/|build/fixture-crate/tests/)'

# Exact comment texts (after `// `) that look like code but are prose; keep this short.
allow='^([.][.][.]|[.][.])$'

if [ "$#" -gt 0 ]; then
    files=("$@")
else
    mapfile -t files < <(git ls-files '*.rs' | grep -Ev "$skip" || true)
fi

status=0
for file in "${files[@]}"; do
    [ -f "$file" ] || continue
    if head -n 1 "$file" | grep -q '^// Derived from maud-'; then
        continue
    fi
    awk -v file="$file" -v allow="$allow" '
        function report(kind, text) {
            printf "%s:%d: %s: %s\n", file, FNR, kind, text
            found = 1
        }
        {
            line = $0
            sub(/^[ \t]+/, "", line)
            if (line ~ /^\/\/[\/!]/) {
                # Doc comment: track code blocks, check TODO/FIXME outside them.
                text = line
                sub(/^\/\/[\/!] ?/, "", text)
                if (text ~ /^[ \t]*(```|~~~)/) { in_block = !in_block; next }
                if (!in_block && text ~ /(^|[^A-Za-z_])(TODO|FIXME)([^A-Za-z_]|$)/)
                    report("TODO/FIXME", line)
                next
            }
            in_block = 0
            if (line !~ /^\/\//) next
            text = line
            sub(/^\/\/+[ \t]*/, "", text)
            sub(/[ \t]+$/, "", text)
            if (text ~ /(^|[^A-Za-z_])(TODO|FIXME)([^A-Za-z_]|$)/)
                report("TODO/FIXME", line)
            if (text != "" && text !~ allow &&
                (text ~ /^(let|fn|use) / ||
                 (text ~ /[;{}]$/ && text !~ /`/ &&
                  (text ~ /^[{}]+;?$/ || text ~ /[(=]|::|->/))))
                report("commented-out code", line)
            lower = tolower(text)
            if (lower ~ /(^|[^a-z])(added|now|previously|no longer|used to|changed)([^a-z]|$)/)
                report("change history", line)
        }
        END { exit found }
    ' "$file" || status=1
done

if [ "$status" -ne 0 ]; then
    echo "Comment rules: AGENTS.md, \"Rules\"." >&2
fi
exit "$status"
