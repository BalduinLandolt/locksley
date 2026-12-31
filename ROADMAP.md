# Roadmap

Direction only. Concrete work is in
[GitHub issues](https://github.com/BalduinLandolt/locksley/issues), grouped in
milestones; a piece of work gets a plan in `docs/changes/` when it starts.

## What 0.1 means

Locksley 0.1 is the first release meant for use:

- the syntax is stable enough to publish (0.x still allows breaking changes, with a
  changelog);
- attribute values are checked (markup, URLs, event handlers, `srcdoc`);
- the `locksley` CLI checks templates and reports lints with levels;
- one web framework feature with typed routes;
- `locksley migrate` converts Maud templates, best effort;
- the book covers every rule, and each crate has docs.rs docs.

## Order

1. **Value checks** (done): attribute values are text, checked names, URL attributes at
   render time, `srcdoc` as a body.
   Decision: [docs/decisions/0011-value-checks.md](docs/decisions/0011-value-checks.md).
2. **CLI and lints** (done): `locksley check` with lint levels, `locksley.toml`, suppressions and
   `--fix`, and the book's lint reference; `locksley list`; `--strict-html`.
   Decisions: [docs/decisions/0021-cli-check.md](docs/decisions/0021-cli-check.md),
   [docs/decisions/0026-cli-list-and-strict-html.md](docs/decisions/0026-cli-list-and-strict-html.md).
3. **`script` and `style`** (done): a value there is a number, a `bool`, `json(..)`,
   `Trusted(..)` or HTML, never a string.
   Decision: [docs/decisions/0015-raw-text.md](docs/decisions/0015-raw-text.md).
4. **Framework features** (done): `axum` with typed routes. Others follow after 0.1.
   Decision: [docs/decisions/0020-framework-features.md](docs/decisions/0020-framework-features.md).
5. **`locksley migrate`** (done): Maud to Locksley, template by template.
   Decision: [docs/decisions/0028-migrate.md](docs/decisions/0028-migrate.md).
6. **Security review** of escaping, `js!` codegen, the render-time checks and the
   `js_stubs!` scan, before the release.
7. **Release 0.1**: metadata, MSRV policy, Datastar version policy, docs.rs, example
   apps (done, [docs/decisions/0023-example-apps.md](docs/decisions/0023-example-apps.md)),
   release automation.

All of this is milestone `0.1` ([milestones](https://github.com/BalduinLandolt/locksley/milestones)).

## After 0.1

- **Components** (optional): a capitalised name in element position as sugar for a
  struct and a trait call. Dropped if it needs workarounds or gives confusing errors.
  Milestone `components`.
- **htmx**: a second attribute feature built like `datastar`. Milestone `htmx`.
- **More frameworks and servers**: framework features beyond `axum`, `actix-web` first, then
  others such as Rocket
  ([#109](https://github.com/BalduinLandolt/locksley/issues/109)). Milestone
  `more frameworks`.

Ideas without a decision carry the `idea` label and no milestone.
