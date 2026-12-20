# Run inside the dev shell (`nix develop`) or with the toolchain of rust-toolchain.toml.

# The features of `locksley`; `lint-features` runs clippy on the library once per feature.
locksley_features := "axum datastar typed-routing strict-values maud"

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

# The `locksley` library without features and once per single feature.
lint-features:
    cargo check -p locksley --lib --no-default-features
    for feature in {{ locksley_features }}; do \
        cargo clippy -p locksley --lib --no-default-features --features "$feature" -- -D warnings || exit 1; \
    done

# Tests and doctests, without and with all features.
test:
    cargo nextest run --workspace
    cargo nextest run --workspace --all-features
    cargo test --doc --workspace --all-features

# Licenses, sources and advisories of the dependencies.
deny:
    cargo deny check

# Everything the commit checks.
check-all: fmt-check lint test deny
