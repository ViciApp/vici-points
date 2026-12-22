# PRs and CI

## Scope

One purpose per PR, each opened from `main` and mergeable in any order; stack
only when one PR needs the other's code. These are rules
[2 (scoped)](./code-standard.md#2-scoped)
and
[3 (parallel, not stacked)](./code-standard.md#3-parallel-not-stacked)
of the code standard.

## Title

Conventional commits, as in the history: `type(scope): description`,
lowercase, imperative, no trailing period. The scope is required: the
`pr-checks` title check rejects a title without one.

- Types seen: `feat`, `fix`, `refactor`, `test`, `chore`, `docs`, `ci`.
- Scopes seen: `deps` for security bumps, and Dependabot's own, set by the
  `prefix` and `prefix-development` keys in
  [`.github/dependabot.yml`](../../.github/dependabot.yml).
  Use `minter` for canister code, `scripts` for scripts, `ai` for agent docs,
  `tokenomics` for `TOKENOMICS.md` and `TLDR.md`.
- Examples: `chore(ai): point repo cross-links at the ViciApp org`,
  `fix(deps): bump rustls-webpki, quinn-proto and rand past security advisories`.

## Body

Fill the sections of
[`.github/pull_request_template.md`](../../.github/pull_request_template.md):
Summary, Risk Classification, Checklist, Evidence of Verification.

- Any change under `src/minter/src/` is at least Medium risk; a change to
  minting, locks, idempotency, caps or persisted types is High.
- Evidence lists the commands run and their result (`cargo test`: N passed),
  and for an API change the `minter.did` diff.
- Call out any protected path touched (see [governance.md](./governance.md)).
- No AI attribution lines. Do not start a body line with `Test:` or `Fix:`.

## Local gates

The commands to run before opening a PR, and the tools each needs, are in
[`AGENTS.md`](../../AGENTS.md#2-commands). `npm run format` needs the nightly
rustfmt because `rustfmt.toml` uses unstable options.

## Quality gate

`npm run lint` fails on size and smell, not only on style. The limits for new
code live in one place each; read the number there:

| Check                                         | Limit lives in                                                               |
| --------------------------------------------- | ---------------------------------------------------------------------------- |
| Lines per function                            | `clippy.toml` `too-many-lines-threshold`                                     |
| Cognitive complexity per function             | `clippy.toml` `cognitive-complexity-threshold`                               |
| Arguments per function                        | `clippy.toml` `too-many-arguments-threshold`                                 |
| Block nesting                                 | `clippy.toml` `excessive-nesting-threshold`                                  |
| No `unwrap`, `expect`, `panic!` outside tests | `Cargo.toml` `[workspace.lints.clippy]`, `allow-*-in-tests` in `clippy.toml` |
| Lines per `.rs` file                          | `MAX_LINES` in `scripts/lint.file-size.sh`                                   |
| Size of each pinned function                  | `BASELINE` in `scripts/lint.fn-size.sh`                                      |

Code over a limit when the gate was added is pinned, and the pins only go
down:

- Functions carry `#[expect(clippy::<lint>, reason = "baseline, ...")]`, and
  their measured value is listed in
  `BASELINE` in `scripts/lint.fn-size.sh`. That script measures each pinned
  function with clippy and fails if the value grew (split the function) or
  shrank (lower the pin). When a function gets under the limit, clippy no
  longer fires, the `expect` fails the build: delete it and its `BASELINE`
  rows in the same PR.
- Files over `MAX_LINES` are listed in `BASELINE` in
  `scripts/lint.file-size.sh` with their size rounded up to the next
  `CAP_STEP`. The script fails if a file grows past its cap, and also if a cap
  is `CAP_STEP` or more above the file (lower it) or the file is back under
  `MAX_LINES` (remove it).
- Never raise a limit, add a new `expect` for these lints, or add a baseline
  entry to get a PR green: split the function or the file (rule 11, respect
  CI).

## CI

- `.github/workflows/checks.yml` on every PR, push to `main`, tag and merge
  group:
  - `format`: runs `npm run format`; on a PR where the release bot token is
    available it commits what changed (`🤖 Apply formatting changes`); without
    the token (fork PRs, missing variable or secret) or outside a PR it fails
    if any file changed.
  - `lint`: runs `npm run lint`. It restores `~/.cargo/registry`,
    `~/.cargo/git` and `target` (key: `Cargo.lock`, every `Cargo.toml` and
    `rust-toolchain.toml`) so clippy does not rebuild every dependency, and
    only a push to `main` saves them (`actions/cache/restore` and
    `actions/cache/save`): no pull request, queue or tag run can write a cache
    that a later run restores.
  - `checks-pass`: fails unless both jobs succeeded.
- `.github/workflows/pr-checks.yml` on every PR and merge group: calls the
  org-wide pull request rules in `ViciApp/.github`
  (`.github/workflows/pull-request.yml`, the one copy every ViciApp repository
  runs): a Conventional Commit title with a scope, and no empty change, checked
  again for each merge queue entry; in the queue only, a release PR that
  release-please has not rebuilt since the last merge is held out. The org
  `baseline` ruleset requires its `pr-checks / pass`.
- `main` merges through the merge queue (this repo's `merge-queue`
  ruleset; GitHub has no merge queue rule at org level), so the
  `main` ruleset no longer asks for branches to be up to date. Queuing a PR is
  merging it, so an agent does it only
  [on an explicit ask](./governance.md#never-without-an-explicit-ask).
- Not in CI: `cargo test`, `npm run build`, and a check that `minter.did`
  matches the code. Those are on you.
- `.github/workflows/release.yml` on a `v*` tag or a published release: builds
  the minter wasm, downloads ledger and index, and attaches the wasm and `.did`
  files to the GitHub release that vici-app pins.
- Nothing deploys from CI.
