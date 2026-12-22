# Reusability catalog

Everything shared in the repo, one line each. Search here before writing a
helper, a constant, a type or a script (rule 4, reuse before you write). A PR
that adds a shared piece adds its row. Paths are relative to
`src/minter/src/` unless they start with `scripts/`.

## Guards (`guards.rs`)

| Name                      | What it does                                      |
| ------------------------- | ------------------------------------------------- |
| `caller_is_controller`    | Rejects callers that are not canister controllers |
| `caller_is_not_anonymous` | Rejects the anonymous principal                   |

## State (`state.rs`)

| Name                | What it does                                                             |
| ------------------- | ------------------------------------------------------------------------ |
| `State`             | All canister state: ledger id, reserves, policy, idempotency, mint locks |
| `STATE`             | The thread-local `RefCell<State>`; `with_borrow` / `with_borrow_mut`     |
| `save_state`        | Candid-encodes `State` into stable memory (pre_upgrade)                  |
| `try_restore_state` | Decodes `State` from stable memory, `false` if empty or invalid          |

## Endpoints (`api/`)

| Name                 | What it does                                                                                       |
| -------------------- | -------------------------------------------------------------------------------------------------- |
| `from_result`        | Macro: `From<Result<T, MinterError>>` for a result enum (`api/mod.rs`)                             |
| `pending_for`        | Whether an idempotency record is a top-up in flight for this reserve (private, `api/admin/api.rs`) |
| `release_mint_claim` | Releases the mint lock and the key pending for it (private, `api/admin/api.rs`)                    |

## Pure rules (`services/`)

| Name                                      | What it does                                                                               |
| ----------------------------------------- | ------------------------------------------------------------------------------------------ |
| `reserve_config::validate_reserve_config` | Balance invariants plus rate-limit progressivity, new or updated reserve                   |
| `reserve_config::validate_reserve_update` | The lifetime minimum may only rise, then `validate_reserve_config`                         |
| `reserve::compute_rebalance`              | Mint amount from cyclical and lifetime deficits, after every cap                           |
| `reserve::skipped`                        | A `ComputedRebalance` that mints nothing, with its reason (private)                        |
| `reserve::shortfall`                      | How far a value is below an upper bound, zero at or above                                  |
| `reserve::cap_amount`                     | Lowers a mint amount under every cap, or the skip reason (private)                         |
| `rate_windows::WINDOWS`                   | Every rate-limit window: name, length in hours, its cap                                    |
| `rate_windows::NANOS_PER_HOUR`            | The unit window lengths are counted in                                                     |
| `rate_windows::Window::nanos`             | A window's length in nanoseconds, for `usage_in_window` and the prune                      |
| `rate_windows::validate_rate_limits`      | Larger windows must be strictly more restrictive                                           |
| `rate_limit::in_window`                   | Whether a `MintEvent` falls inside a window, for `usage_in_window` and the prune (private) |
| `rate_limit::usage_in_window`             | Sum minted inside one window, for the budget and the hard check (private)                  |
| `rate_limit::available_mint_budget`       | Minimum remaining budget across configured windows, `None` without limits                  |
| `rate_limit::cap_to_budget`               | Lowers an amount to the rate-limit budget, if there is one                                 |
| `rate_limit::check_rate_limits`           | Hard error if minting an amount would breach a window                                      |
| `rate_limit::prune_old_events`            | Drops `MintEvent`s older than the largest window                                           |

## Flows and clients (`services/`)

| Name                           | What it does                                                                                                    |
| ------------------------------ | --------------------------------------------------------------------------------------------------------------- |
| `rebalance::rebalance_one`     | Lock, read balance, compute, rate-cap, mint, commit for one reserve                                             |
| `rebalance::rebalance_all`     | `rebalance_one` for every reserve, sequentially, failures isolated, each paired with its id                     |
| `rebalance::preview_one`       | What `rebalance_one` would do, without the lock or the mint                                                     |
| `rebalance::preview_all`       | `preview_one` for every reserve, sequentially, failures isolated                                                |
| `rebalance::for_each_reserve`  | Runs a flow on every reserve, one failure not stopping the rest (private)                                       |
| `rebalance::not_minted`        | The response of a rebalance that ends before the ledger call: nothing minted, no block (private)                |
| `mint::MintSnapshot`           | What a mint copies from state before the ledger call; `lock` takes the mint lock, `read` (the preview) does not |
| `mint::MintSnapshot::copy`     | Copies a reserve's record, the ledger id and the policy into a snapshot, for `read` and `lock` (private)        |
| `mint::check_manual_topup`     | Whether a manual top-up may mint: flags, per-operation and lifetime caps, rate limits                           |
| `mint::release_mint_lock`      | Releases a reserve's mint lock on an exit without a mint                                                        |
| `mint::commit_mint`            | After a mint: release the lock, add to `lifetime_minted`, record and prune the `MintEvent`                      |
| `ledger::get_balance`          | `icrc1_balance_of` on the ledger, errors mapped to `LedgerError`                                                |
| `ledger::mint_to`              | `icrc1_transfer` from the minting account, memo truncated to `MEMO_MAX_BYTES`, `Duplicate` is success           |
| `ledger::call_ledger`          | One ledger call, failures mapped to `LedgerError`; the way a new ledger method goes in (private)                |
| `timer::start_rebalance_timer` | Arms the serial rebalance timer (every `REBALANCE_INTERVAL`)                                                    |

## Types (`model.rs`)

| Name                                    | What it is                                                              |
| --------------------------------------- | ----------------------------------------------------------------------- |
| `Arg`, `InitArg`                        | Install and upgrade argument (`Init { ledger_id }` or `Upgrade`)        |
| `ReserveConfig`                         | A reserve's account, thresholds, caps, rate limits, flags, label        |
| `ReserveRecord`                         | `ReserveConfig` plus `lifetime_minted` and `mint_events`                |
| `AddReserveArg`                         | Argument of `add_reserve`; `ReserveConfig::from` converts it            |
| `RateLimits`                            | Optional caps per hour, day, week, month, year                          |
| `MintEvent`                             | One mint: `timestamp_ns`, `amount`                                      |
| `GlobalPolicy`                          | `minting_enabled`, `max_mint_per_operation`; default enabled, no cap    |
| `IdempotencyRecord`, `IdempotencyEntry` | Manual top-up key state: `Pending { reserve_id }` or `Completed(entry)` |
| `MinterError`                           | Every error a caller can receive                                        |
| `RebalanceAction`                       | `Minted`, `AlreadyFunded`, `Skipped { reason }`                         |
| `RebalanceResponse`                     | Result of one rebalance, shared by api and services                     |
| `PreviewRebalanceResponse`              | Result of one rebalance preview, shared by api and services             |
| `ComputedRebalance`                     | Internal output of `compute_rebalance` (not in Candid)                  |

Endpoint-only types: `UpdateReserveArg` (merged into a config with
`apply_to`), `ReleaseStuckMintArg`, `ManualTopupArg`
(`api/admin/params.rs`); `ManualTopupResponse` and the `*Result` enums
(`api/admin/results.rs`);
`ReserveInfo` (built from a stored record with `ReserveInfo::new`),
`GetReserveResult` (`api/query/results.rs`).

## Scripts (`scripts/`)

| Script                                        | What it does                                                                              |
| --------------------------------------------- | ----------------------------------------------------------------------------------------- |
| `build.sh`                                    | Release wasm of the minter (`build.wasm.sh`), gzipped, plus `download.ledger.sh`          |
| `did.sh`                                      | Builds the wasm (`build.wasm.sh`) and extracts `minter.did` with candid-extractor         |
| `build.wasm.sh`                               | Release wasm32 build of one crate with `--locked`; prints the wasm path                   |
| `build.minter.args.sh`                        | Writes the minter `Arg` (Init or Upgrade) for `DFX_NETWORK`                               |
| `build.ledger.args.sh`                        | Writes the ledger init or upgrade argument for `DFX_NETWORK`                              |
| `build.index.args.sh`                         | Writes the index-ng init or upgrade argument (`RETRIEVE_BLOCKS_INTERVAL_SECONDS`)         |
| `check.canister.installed.sh`                 | Exit 0 if a canister has a module; picks Init vs Upgrade                                  |
| `download.ledger.sh`                          | Fetches ledger and index wasm and did into `target/ic/` with `download-immutable.sh`      |
| `download-immutable.sh`                       | Downloads a URL to a path; skips it when that URL was already downloaded there            |
| `init.reserves.sh`                            | Registers the six gameplay reserves (`DRY_RUN=1` prints the calls)                        |
| `init.reserves.config.example.sh`             | Template for the gitignored reserve principals                                            |
| `lint.sh`                                     | Runs every `lint.*.sh`                                                                    |
| `lint.rust.sh`                                | Clippy on wasm32, tests, examples and benches                                             |
| `lint.file-size.sh`                           | Line cap per `.rs` file, with a shrink-only baseline                                      |
| `lint.fn-size.sh`                             | Measures each function pinned with `#[expect]` and fails if it grew or shrank             |
| `lint.did.sh`                                 | No `Result` or `Result_N` in a `.did`                                                     |
| `lint.cargo-workspace-dependencies.sh`        | Every crate dependency comes from the workspace                                           |
| `lint.github.sh`                              | zizmor, pedantic, on `.github`                                                            |
| `lint.sh.sh`, `format.sh.sh`                  | shellcheck and shfmt on every shell script; `format.sh.sh --list` is the one list of them |
| `format.sh`                                   | Runs `format.cargo.sh`, then the other `format.*.sh` in parallel                          |
| `format.rust.sh`                              | cargo fmt with the nightly from `dev-tools.json`                                          |
| `format.cargo.sh`                             | cargo sort                                                                                |
| `reinstall.prod.sh`                           | Reinstalls one canister on mainnet with fresh init arguments (`npm run reinstall:*:prod`) |
| `setup`, `setup-rust`, `setup-cargo-binstall` | Install a tool pinned in `dev-tools.json`                                                 |
