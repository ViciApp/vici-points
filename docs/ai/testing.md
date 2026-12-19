# Testing

Paths are relative to `src/minter/src/` unless they start with `src/`.

## Where tests live

- **Unit tests** sit in a `#[cfg(test)] mod tests` at the bottom of the file
  they test. Today that is `services/reserve.rs:135` (`compute_rebalance`),
  `services/reserve_config.rs:71` (config validation),
  `services/rate_windows.rs:92` (the windows and their validation),
  `services/rate_limit.rs:91` (budget, cap, checks, pruning),
  `api/admin/params.rs:98` (`UpdateReserveArg::apply_to`),
  `services/mint.rs:144` (the mint lock, the top-up check and the commit, on a
  plain `State`) and
  `api/admin/api.rs:360` (`update_reserve_impl`, `remove_reserve_impl` and
  `release_stuck_mint_state_impl` against `STATE`).
- **No integration tests yet.** `pocket-ic` is a dev-dependency of the minter,
  but no test uses it. Flows that lock, call the ledger and commit
  (`services/rebalance.rs`, the manual top-up in `api/admin/api.rs`) have no
  end-to-end test today; only their sync steps in `services/mint.rs` do.

## How they are written

Copy the style of `services/reserve.rs`:

- One behaviour per `#[test]`, named for the behaviour in snake case with no
  `test_` prefix (`redundant_test_prefix` is denied):
  `caps_at_max_topup_per_rebalance`, `rejects_empty_label`.
- Fixtures are small builder functions in the test module (`sample_config`,
  `sample_policy`, `services/reserve.rs:146-172`); a test mutates the field it
  is about. Another module's tests reuse `sample_config` from
  `services::reserve::tests`, `per_hour` (rate limits with only an hourly cap)
  from `services::rate_windows::tests`, `event` (one `MintEvent`) from
  `services::rate_limit::tests`, `sample_record` (a reserve with one
  mint of 300) from `services::mint::tests` and `no_changes` from
  `api::admin::params::tests` rather than writing a second one.
- Time is a parameter: pass `now_ns`, built from the window constants when
  the window matters (`NANOS_PER_HOUR * 2`, or the `NANOS_PER_DAY` and
  `NANOS_PER_WEEK` of the test module in `services/rate_limit.rs`); never call
  `time()`.
- Assert the outcome a caller sees: the `RebalanceAction` and the
  `mint_amount`, or the error with the fields it carries (the
  `check_rate_limits` tests in `services/rate_limit.rs` pin the window, limit,
  usage and request of `RateLimitExceeded`). A rejected config is asserted
  with `assert_invalid` from the test module of `services/reserve_config.rs`:
  it pins the exact `InvalidConfig` reason. A persisted type has no
  `PartialEq`: compare it whole with `assert_same_fields` from
  `model::tests`, which every layer's tests may import.
- A skipped rebalance is asserted with `assert_skipped` from the test module
  of `services/reserve.rs`: it pins the exact reason and a zero `mint_amount`.
  `assert_minted` and `assert_already_funded` there pin the other two
  outcomes, and `compute` runs `compute_rebalance` on plain numbers. A skip
  that stops before any deficit is computed uses `assert_skipped_early`, which
  compares the whole result, zero deficits included.
- `unwrap()` is fine in tests; keep it out of production code (rule 6).

## Where a new test goes

| What you changed                                  | Test it                                                                                                                                |
| ------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------- |
| A rule in a pure module of `services/`            | a unit test in its `mod tests`                                                                                                         |
| A sync `*_impl` that reads and writes `STATE`     | a test in its file's `mod tests` that seeds `STATE` directly and checks what was stored (no ledger call, no `time()`)                  |
| New logic in a flow                               | extract the decision into a pure function in the module that owns it and unit-test that                                                |
| Locking, idempotency, upgrade or ledger behaviour | a PocketIC integration test under `src/minter/tests/` (ask first: it is the first one, and needs the ledger wasm from `npm run build`) |

## Commands

`cargo test --locked -p minter` runs every unit test on the native target, and
`npm run lint` also runs clippy on the test code (`--tests`). Run it before
every PR that touches `src/minter/`: [what CI does not run](./pr-and-ci.md#ci)
is on you, and the full list is in [`AGENTS.md`](../../AGENTS.md#2-commands).
