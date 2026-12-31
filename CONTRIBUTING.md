# Contributing

Locksley is pre-release; the syntax still changes. Issues and PRs are welcome. For
anything larger than a fix, open an issue first.

## Setup

- Rust: rustup reads `rust-toolchain.toml` (the exact version matters: trybuild's
  `.stderr` files depend on it). With Nix, `nix develop` gives the same toolchain and
  the tools; with direnv, `direnv allow` once loads that shell on `cd` (`.envrc`).
- Tools: `just`, `cargo-nextest`, `cargo-deny`; for the book `mdbook` 0.5 and
  `mdbook-llms`. The dev shell has them all; outside it, install `mdbook-llms` with
  `cargo install --locked mdbook-llms@0.4.1`.
- `just check-all` runs CI's check and test jobs (CI also builds the book, checks the
  MSRV and packages the crates). [AGENTS.md](AGENTS.md) lists the other commands.

## Snapshots

- Formatter corpus: `just bless` (or `LOCKSLEY_BLESS=1 cargo nextest run -p locksley-fmt`).
- trybuild `.stderr` files: `just bless` (it runs `TRYBUILD=overwrite` over the workspace,
  also with `--all-features` for the `strict-values` cases).

Review the diff of every rewritten file before committing it. The corpus inputs are
hand-written; never run `locksley fmt` over them.

## Generated tests

`generated-tests/` holds property tests: 256 generated cases each, from a fixed seed, so
`just test` and CI give the same result every time. `just test-generated` runs 2000 cases with
a new seed; so does the monthly workflow. When one fails:

1. The output has the minimal failing input, and the first line the seed:
   `just test-generated 2000 <seed>` repeats the run.
2. Fix the bug and copy the input into an ordinary `#[test]` next to the property. No seed is
   stored: it means another input once a generator changes.
3. If the fix has to wait, open an issue and let the generator leave out that shape, with a
   comment that links the issue. The fix removes the exclusion.

## Newest dependencies

`cargo install locksley-cli` ignores `Cargo.lock`, so the monthly workflow runs
`just test-newest-deps`: the parser, formatter and CLI tests after a `cargo update`. When it
fails, bump the dependency in `Cargo.lock` and adapt.

## HTML, SVG and ARIA names

`--strict-html` knows the names in `cli/src/html/*.txt`. The monthly workflow runs
`just check-html-names`, which downloads the indexes of the HTML Standard, SVG 2 and WAI-ARIA and
lists the names that the tables lack. When it fails:

- For a missing name, add it where the message says. In a table it goes at the end, below a
  comment with the address of its source.
- A reported word that is no name (prose in a cell, an `aria-` word that is no state or property)
  goes in the exceptions in `cli/src/html/standards.rs`, never in a table.
- When a page cannot be read or has fewer names or another number of tables than expected, look at
  the page for names in a new place or form, then adapt `standards.rs`.

A name that a standard drops stays in its table: an obsolete name is no misspelling.

## Bumping Datastar

The `datastar` feature checks against one Datastar release. The repository holds no
Datastar code, only facts read from the release bundle in
`syntax/tests/data/datastar.facts`. `just datastar-source` fetches the source and the
bundles of that release into `.datastar/` (ignored by git) for reading. To move to a new
release:

1. `just datastar-extract <version>` downloads the bundle (jsDelivr, tag `v<version>`)
   and rewrites the facts file.
2. Set `version` in `syntax/src/datastar.rs` and `datastar_commit` in the `justfile` (the
   commit of the new tag), and run `just datastar-source`.
3. Update the rows of `DATASTAR` in `syntax/src/datastar.rs` until
   `cargo nextest run -p locksley-syntax --test datastar_table` passes. Modifiers are
   not in the facts; check them against the bundle by hand.
4. Update the URL and the hash in the import map of the example apps (`examples/`; the hash
   is the line `integrity` of the facts file) and the book's version mentions. Then re-bless
   (`just bless`) if messages changed.
5. The commit type sets the release (the policy is in the book, "Datastar versions"). If
   the table changed other than in `version` (a name, key, value or modifier that compiled
   is rejected, or the reverse), it is breaking: `feat(datastar)!: ..` with a
   `BREAKING CHANGE:` footer. If not, it is a patch: `fix(datastar): ..`. release-plz
   turns a breaking commit into a minor version from 0.1.0 until 1.0; in 0.0.x it bumps
   only the patch number and marks the change as breaking in the changelog.

## Raising the MSRV

The policy is in the book
([Crates and features](book/src/reference/crates-and-features.md#minimum-supported-rust-version)),
its reasons in [0014](docs/decisions/0014-msrv.md). When CI's `msrv` job fails, first look
for a way to stay: an older dependency version, or code without the new feature. If
neither is reasonable:

1. Set `rust-version` in the workspace `Cargo.toml` to the lowest version on which
   `cargo +<version> check --workspace --exclude 'locksley-example-*' --all-features` passes.
   The CI job reads it there.
2. Commit it with the change that needs it, or just before it as
   `build: raise the MSRV to <version>`; the body says what requires it. It is not a
   breaking change (no `!`).
3. Before merging the next release PR, the maintainer checks that its changelog names the
   raise and adds a line if not: release-plz does not list every commit.

## Git workflow

- One branch per issue or change; no direct pushes to `main`.
- Rebase merge, linear history: every commit lands on `main`, so each one builds and
  passes the tests. A PR has a few polished commits; fix review findings with
  `git commit --fixup=<sha>` and autosquash before merge
  (`git rebase -i --autosquash main`).
- [Conventional Commits](https://www.conventionalcommits.org/) are required: release-plz
  derives the changelog and the version bump from them. A subject is
  `type(scope): text`, scope optional, at most 72 characters; types `feat`, `fix`,
  `docs`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`. `scripts/check-commits.sh`
  checks every commit of a PR and the PR title; `fixup!`, `squash!` and `amend!`
  commits and bare `wip` subjects fail it.
- A breaking change is marked, also before 1.0: `!` after the type or scope and a
  `BREAKING CHANGE:` footer that says what stops working and what to write instead.
  Breaking is anything that makes code or a template that compiled stop compiling or
  render differently, in any published crate: a new compile error, a removed or changed
  public item, a trait that can no longer be implemented. Two cases have their own
  rule: a Datastar bump ("Bumping Datastar") and an MSRV raise ("Raising the MSRV").
- Outside contributions with messy commits may be squash-merged instead (the maintainer
  adds the `squash` label); the PR title then becomes the commit and must be a
  Conventional Commit subject.
- CI must be green before merge.
- GitHub Actions are pinned to a full commit SHA with the release as a comment
  (`uses: owner/action@<sha> # v1.2.3`). Bump them deliberately, in a `ci:` commit, and
  resolve the SHA from the release tag.

## Changes and plans

Larger work follows three layers:

1. [ROADMAP.md](ROADMAP.md) gives the direction.
2. GitHub issues hold the concrete work, in milestones.
3. When work starts, the issue gets a plan in `docs/changes/<name>.md`, the first commit
   of the change's branch. One PR per change links and closes the issue; its last
   commit moves the plan's decisions to `docs/decisions/`, updates the book and
   ARCHITECTURE.md, and deletes the plan.

Before a milestone closes, the maintainer starts a sweep over the existing features for what
no longer pays for its complexity; findings become issues
([0019](docs/decisions/0019-complexity.md)).

Finding an old plan:

```sh
git log --diff-filter=D --oneline -- docs/changes/   # commits that deleted a plan
git show <commit>^:docs/changes/<name>.md            # the plan as it was
```

## Comments and docs

- No `TODO`/`FIXME`, commented-out code or change history in comments
  (`just check-comments`). A comment states what the code cannot: an external
  constraint with its link, an invariant, a keep-in-sync note.
- API docs: one summary sentence plus what callers need (`# Errors`, `# Panics`, an
  example). Explanations belong in the book.
- No em-dashes; English, short, factual.

## Releases

release-plz keeps a release PR open; merging it tags `<crate>-vX.Y.Z` and publishes all
five crates together. Only the maintainer merges release PRs.

Publishing uses crates.io trusted publishing: each crate trusts this repository and the
workflow `.github/workflows/release-plz.yml`, which gets a short-lived token through
`rust-lang/crates-io-auth-action`. No crates.io token is stored anywhere. Renaming the
workflow file, or adding a crate, needs the trusted publisher updated on crates.io.

GitHub access for release-plz comes from a GitHub App installed on this repository only
(permissions: contents and pull requests, read and write). Its client ID is the
repository variable `RELEASE_APP_CLIENT_ID`, its private key the secret
`RELEASE_APP_PRIVATE_KEY`; each job mints a token valid for one hour
(`actions/create-github-app-token`). A PR opened with `GITHUB_TOKEN` would run no CI,
which is why the app is needed. Without the app configured the release workflow does
nothing.

## AI use

Locksley is developed with AI coding agents, under review. If you used one for a PR,
say so in the PR description; you remain responsible for every line.
