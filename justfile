# Run inside the dev shell (`nix develop`) or with the toolchain of rust-toolchain.toml.
# CI (.github/workflows/ci.yml) runs the same commands without Nix.

# The features of `locksley`; `lint` runs clippy on the library once per feature.
locksley_features := "axum json datastar strict-values maud"

default:
    @just --list

# Format the workspace.
fmt:
    cargo fmt --all

# Check formatting.
fmt-check:
    cargo fmt --all --check

# Clippy, warnings as errors (workspace without and with all features, then lint-features).
lint: && lint-features
    cargo clippy --workspace --all-targets -- -D warnings
    cargo clippy --workspace --all-targets --all-features -- -D warnings

# The self dev-dependency turns `axum`, `datastar` and `maud` on in every
# workspace test build, so the library without them is only built here.

# The `locksley` library without features and once per single feature.
lint-features:
    cargo check -p locksley --lib --no-default-features
    for feature in {{ locksley_features }}; do \
        cargo clippy -p locksley --lib --no-default-features --features "$feature" -- -D warnings || exit 1; \
    done

# The permissive default and all features (`strict-values`); then the doctests: the
# crates with all features, the README and the book without (they show the permissive
# defaults), and the book's `strict-values` chapter with that feature.

# Tests and doctests.
test:
    cargo nextest run --workspace
    cargo nextest run --workspace --all-features
    cargo test --doc --workspace --exclude locksley-book-tests --all-features
    cargo test --doc -p locksley-book-tests
    cargo test --doc -p locksley-book-tests --features strict-values

# A failure's minimal input becomes an ordinary test (CONTRIBUTING.md, "Generated tests").

# The property tests with more cases and a new seed; pass the printed seed to repeat a run.
test-generated cases="2000" seed=`date +%s`:
    PROPTEST_CASES={{ cases }} PROPTEST_RNG_SEED={{ seed }} \
        cargo nextest run -p locksley-generated-tests

# `cargo install locksley-cli` ignores Cargo.lock, so its users get these versions. Only the
# crates of the tools: trybuild's output may change with any dependency. bash, because other
# shells skip the trap on Ctrl-C.

# The tests of the parser, formatter and CLI with the newest dependencies (network).
test-newest-deps:
    #!/usr/bin/env bash
    set -eu
    lock=$(mktemp)
    cp Cargo.lock "$lock"
    trap 'cp "$lock" Cargo.lock; rm "$lock"' EXIT
    cargo update
    cargo nextest run --no-fail-fast -p locksley-syntax -p locksley-fmt -p locksley-cli \
        -p locksley-generated-tests

# The undated W3C addresses serve the current SVG 2 and the newest Recommendation of WAI-ARIA.
# A page that is missing or cannot be read fails too: it must not look like a page without news.

# Compare the names of `--strict-html` (cli/src/html/) with the current standards (network).
check-html-names:
    #!/usr/bin/env sh
    set -eu
    dir=$(mktemp -d)
    trap 'rm -r "$dir"' EXIT
    curl -fsSL --retry 3 -o "$dir/html.html" https://html.spec.whatwg.org/multipage/indices.html
    curl -fsSL --retry 3 -o "$dir/svg-elements.html" https://www.w3.org/TR/SVG/eltindex.html
    curl -fsSL --retry 3 -o "$dir/svg-attributes.html" https://www.w3.org/TR/SVG/attindex.html
    curl -fsSL --retry 3 -o "$dir/svg-styling.html" https://www.w3.org/TR/SVG/styling.html
    curl -fsSL --retry 3 -o "$dir/aria.html" https://www.w3.org/TR/wai-aria/
    HTML_STANDARDS="$dir" cargo nextest run --no-fail-fast -p locksley-cli --run-ignored only \
        -E 'test(/^html::standards::/)'

# `locksley` is built with exactly the features of `[package.metadata.docs.rs]` in
# locksley/Cargo.toml (a list on one line; without one the recipe fails), the other
# published crates with their defaults. Plain feature names with `-p locksley`: because of
# the self dev-dependency, `--features locksley/<name>` does not reach the crate itself.

# API docs with the features docs.rs uses, warnings as errors.
doc:
    #!/usr/bin/env sh
    set -eu
    features=$(sed -n '/^\[package\.metadata\.docs\.rs\]$/,/^\[/s/^features = \[\(.*\)\]$/\1/p' \
        locksley/Cargo.toml | tr -d '" ')
    if [ -z "$features" ]; then
        echo "just doc: no docs.rs features found in locksley/Cargo.toml" >&2
        exit 1
    fi
    echo "docs.rs features of locksley: $features"
    export RUSTDOCFLAGS="-D warnings"
    cargo doc -p locksley --no-deps --features "$features"
    cargo doc --workspace --no-deps --exclude locksley --exclude locksley-book-tests \
        --exclude locksley-generated-tests --exclude 'locksley-example-*'

# The version checks are here because CI runs this recipe: an mdbook other than the one
# CI pins (a nixpkgs update) warns, a flake.nix out of step on mdbook-llms fails.

# Build the book and llms.txt into book/book/html (mdbook 0.5, mdbook-llms).
book:
    @command -v mdbook-llms >/dev/null || { echo "just book needs mdbook-llms: cargo install --locked mdbook-llms@0.4.1" >&2; exit 1; }
    mdbook build book
    test -f book/book/html/llms.txt
    test -f book/book/html/llms-full.txt
    @for pin in $(grep -ho 'mdbook@[0-9.]*' .github/workflows/*.yml | sort -u); do \
        [ "$(mdbook --version)" = "mdbook v${pin#mdbook@}" ] \
            || echo "warning: CI pins $pin, this is $(mdbook --version)" >&2; \
    done
    @flake=$(sed -n '/pname = "mdbook-llms";/{n;s/.*version = "\(.*\)";/mdbook-llms@\1/p;}' flake.nix); \
        ci=$(grep -ho 'mdbook-llms@[0-9.]*' .github/workflows/*.yml | sort -u); \
        [ "$flake" = "$ci" ] || { echo "just book: flake.nix has $flake, CI pins $ci" >&2; exit 1; }

# Licenses, sources and advisories of the dependencies.
deny:
    cargo deny check

# Rewrite snapshots, the book's list of lints and trybuild .stderr files; review the diff.
bless:
    LOCKSLEY_BLESS=1 cargo nextest run -p locksley-fmt
    LOCKSLEY_BLESS=1 cargo nextest run -p locksley-cli --test migrate
    LOCKSLEY_BLESS=1 cargo nextest run -p locksley-book-tests lint_reference
    TRYBUILD=overwrite cargo nextest run --workspace
    TRYBUILD=overwrite cargo nextest run --workspace --all-features

# Download the Datastar release bundle of <version> (network) and regenerate
# syntax/tests/data/datastar.facts from it; the bundle is not kept.
datastar-extract version:
    #!/usr/bin/env sh
    set -eu
    dir=$(mktemp -d)
    trap 'rm -r "$dir"' EXIT
    curl -fsSL -o "$dir/datastar.js" \
        "https://cdn.jsdelivr.net/gh/starfederation/datastar@v{{ version }}/bundles/datastar.js"
    DATASTAR_BUNDLE="$dir/datastar.js" cargo test -p locksley-syntax --test datastar_table \
        -- --ignored --exact extract_facts

# The commit of the tag `v<version>`, where <version> is `DATASTAR.version` in
# syntax/src/datastar.rs. A tag can be moved, a commit cannot.
datastar_commit := "fb03989a5fbb5584d15198e1a4bac151a848ef08"

# The directory is ignored by git; `library/src/` is the TypeScript source.

# Fetch the pinned Datastar release into .datastar/ (network).
datastar-source:
    #!/usr/bin/env sh
    set -eu
    version=$(sed -n 's/^    version: "\(.*\)",$/\1/p' syntax/src/datastar.rs)
    if [ -z "$version" ]; then
        echo "just datastar-source: no version found in syntax/src/datastar.rs" >&2
        exit 1
    fi
    # The tag too: after a bump of `version` alone, HEAD is still `datastar_commit`.
    if [ "$(git -C .datastar rev-parse HEAD 2>/dev/null)" = "{{ datastar_commit }}" ] \
        && [ "$(git -C .datastar rev-parse --show-toplevel)" = "$PWD/.datastar" ] \
        && [ "$(git -C .datastar rev-parse -q --verify "refs/tags/v$version^{commit}")" = "{{ datastar_commit }}" ]; then
        echo ".datastar/ holds Datastar $version ({{ datastar_commit }})"
        exit 0
    fi
    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    git clone --quiet --depth 1 --branch "v$version" --filter=blob:none --sparse \
        -c advice.detachedHead=false https://github.com/starfederation/datastar "$dir/datastar"
    commit=$(git -C "$dir/datastar" rev-parse HEAD)
    if [ "$commit" != "{{ datastar_commit }}" ]; then
        echo "just datastar-source: tag v$version is $commit, expected {{ datastar_commit }} (datastar_commit); .datastar/ is unchanged" >&2
        exit 1
    fi
    git -C "$dir/datastar" sparse-checkout set library bundles
    rm -rf .datastar
    mv "$dir/datastar" .datastar
    echo ".datastar/ holds Datastar $version ({{ datastar_commit }})"

# TODO/FIXME, commented-out code and change history in comments.
check-comments:
    scripts/check-comments.sh

# Conventional Commits on a range (CI passes the PR's base and head).
check-commits base="origin/main" head="HEAD":
    scripts/check-commits.sh {{ base }} {{ head }}

# Everything CI's check and test jobs run.
check-all: fmt-check lint test doc deny check-comments
