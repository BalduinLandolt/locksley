#!/usr/bin/env bash
# Checks commit subjects of a range (and a PR title) against the commit rules of
# CONTRIBUTING.md: Conventional Commits, at most 72 characters, no fixup or wip commits,
# no merge commits.
#
# Usage: scripts/check-commits.sh <base> <head>
#   PR_TITLE  checked like a subject when set
#   SQUASH=1  the PR is squash-merged: only PR_TITLE is checked
#
# In CI, base and head are the PR's base and head SHAs (checkout with fetch-depth 0), not
# origin/main..HEAD, which would include the synthetic merge commit.

set -euo pipefail

if [ "$#" -ne 2 ]; then
    echo "usage: $0 <base> <head>" >&2
    exit 2
fi
base=$1
head=$2

types='feat|fix|docs|refactor|perf|test|build|ci|chore'
pattern="^($types)(\([a-z0-9][a-z0-9._/-]*\))?!?: [^ ].*$"
failures=0

check_subject() {
    local what=$1 subject=$2
    local lower
    lower=$(printf '%s' "$subject" | tr '[:upper:]' '[:lower:]')
    case "$subject" in
        fixup!* | squash!* | amend!*)
            echo "$what: autosquash before merging: $subject"
            failures=$((failures + 1))
            return
            ;;
    esac
    case "$lower" in
        wip | tmp | test | wip[.:!]* | tmp[.:!]*)
            echo "$what: not a finished commit: $subject"
            failures=$((failures + 1))
            return
            ;;
    esac
    if ! printf '%s\n' "$subject" | grep -Eq "$pattern"; then
        echo "$what: not 'type(scope): text' with type one of ${types//|/, }: $subject"
        failures=$((failures + 1))
    fi
    local length=${#subject}
    if [ "$length" -gt 72 ]; then
        echo "$what: subject has $length characters, at most 72: $subject"
        failures=$((failures + 1))
    fi
}

if [ -n "${PR_TITLE:-}" ]; then
    check_subject "PR title" "$PR_TITLE"
fi

if [ "${SQUASH:-0}" != 1 ]; then
    while IFS=$'\t' read -r sha parents subject; do
        if [ "$(printf '%s' "$parents" | wc -w)" -gt 1 ]; then
            echo "commit $sha: merge commit; rebase instead: $subject"
            failures=$((failures + 1))
            continue
        fi
        check_subject "commit $sha" "$subject"
    done < <(git log --reverse --format='%h%x09%p%x09%s' "$base..$head")
fi

if [ "$failures" -gt 0 ]; then
    echo "$failures problem(s); see CONTRIBUTING.md, \"Git workflow\"."
    exit 1
fi
echo "commit subjects ok"
