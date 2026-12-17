# Patterns

The patterns the minter really uses, each with an example to copy, and the
anti-patterns already in the code, named so nobody copies them. Paths are
relative to `src/minter/src/` unless they start with `scripts/` or a file at
the root.

## Endpoints

- **`*_impl` plus a thin endpoint.** The logic is a private function returning
  `Result<T, MinterError>`, so it can use `?`; the `#[update]` / `#[query]`
  function only converts it with `.into()`: `api/admin/api.rs:30` and
  `api/admin/api.rs:67-70`.
- **One named result enum per fallible endpoint**, `Ok(T)` /
  `Err(MinterError)`, and `from_result!(<Enum>, T)` next to it for its
  `From<Result<T, MinterError>>` (`api/admin/results.rs:26-33`, the macro at
  `api/mod.rs:7`). Endpoints that cannot fail return the payload
  directly (`list_reserves`, `get_global_policy`, `get_ledger_id`,
  `api/query/api.rs:14`, `:43`, `:50`).
  Large payloads go in a `Box` (`api/query/results.rs:35`).
  `scripts/lint.did.sh` fails the build if `Result` or `Result_N` shows up in
  the `.did`.
- **A guard on every endpoint**, in the attribute:
  `#[update(guard = "caller_is_controller")]` for anything that writes or
  mints, `caller_is_not_anonymous` for reads and previews (`guards.rs:13`,
  `guards.rs:5`). Authorization failures are guard rejections, not
  `MinterError` values (`model.rs:243-244`).
- **Previews are `#[update]`**, not queries, because they call the ledger:
  `api/admin/api.rs:340-358`. The preview itself is a flow, next to the
  rebalance it previews (`services/rebalance.rs:89`).
- **Partial updates use `Option<Option<T>>`**: omit keeps, `null` clears, a
  value sets. The struct carries `#[expect(clippy::option_option)]` with the
  reason: `api/admin/params.rs:12`. `UpdateReserveArg::apply_to` merges it
  into the current config in one place (`api/admin/params.rs:44`), and the
  endpoint checks the result with `reserve_config::validate_reserve_update`
  (the lifetime minimum may only rise, then every full-config check) before
  storing it.

## Errors

- Every failure a caller can act on is a `MinterError` variant with the data
  needed to act (`model.rs:246`). Add a variant rather than a free-text
  `InvalidConfig` when callers need to branch on it.
- Ledger call failures are mapped once, in the client, to
  `MinterError::LedgerError` with the context in the message:
  `services/ledger.rs:18-37`.
- `TransferError::Duplicate` is a success that returns the original block:
  `services/ledger.rs:93-99`.
- After a successful mint, a missing reserve is
  `InternalInvariantViolated`, never a panic: `services/mint.rs:117-134`.
- An error with no caller to return it to, as in the rebalance timer, goes to
  the canister log with `ic_cdk::println!`, never dropped:
  `services/timer.rs:20-26`.

## State

- One `State`, in one `thread_local!` `RefCell`, reached only with
  `STATE.with_borrow` / `with_borrow_mut`: `state.rs:45-48`.
- **No `await` inside a borrow.** Read a snapshot (clone what the flow needs),
  drop the borrow, await, then commit in a new borrow. `services/mint.rs`
  holds the snapshot (`MintSnapshot`, `services/mint.rs:13-14` says why it is
  a copy) and the commit (`commit_mint`) every mint uses.

### Stable state

- `pre_upgrade` writes the Candid-encoded `State` with a 4-byte length prefix;
  `post_upgrade` restores it and traps if it cannot: `state.rs:58`,
  `state.rs:90`, `lib.rs:55`.
- So every type reachable from `State` (`ReserveRecord`, `ReserveConfig`,
  `RateLimits`, `MintEvent`, `GlobalPolicy`, `IdempotencyRecord`,
  `IdempotencyEntry`) is a stored format. Changing one follows
  [change-persisted-type](./workflows/change-persisted-type.md), which says
  what a new field must be and what needs a migration.
- Timers do not survive an upgrade: `init` and `post_upgrade` both call
  `start_rebalance_timer` (`services/timer.rs:18`).

## Mint

Every mint, automatic or manual, follows the same five steps:

1. **Lock and snapshot** in one `with_borrow_mut` with `MintSnapshot::lock`:
   insert the id into `reserve_mint_inflight`, fail with
   `ReserveOperationInProgress` if it was there, clone config, counters,
   events and policy (`services/mint.rs:38`). A read without the lock, as the
   preview does, is `MintSnapshot::read` (`services/mint.rs:26`).
2. **Check** with the pure functions of `services/reserve.rs`
   (`compute_rebalance`) and `services/rate_limit.rs`
   (`available_mint_budget`, `check_rate_limits`); a manual top-up checks
   its snapshot with `check_manual_topup` (`services/mint.rs:63`).
3. **Mint** through `ledger::mint_to` with a memo naming the operation
   (`rebalance:{id}`, `topup:{id}:{key}`).
4. **Commit** in a new borrow with `commit_mint`: release the lock, add to
   `lifetime_minted`, push a `MintEvent`, `prune_old_events`
   (`services/mint.rs:119`).
5. **Release the lock on every early exit**: `release_mint_lock`
   (`services/mint.rs:108`) or, with an idempotency key, `release_mint_claim`
   (`api/admin/api.rs:184`), chained on the fallible step as
   `.inspect_err(|_| release_mint_lock(id))?` (`services/rebalance.rs:31`). A
   lock left behind blocks the reserve until a controller calls
   `release_stuck_mint_state`.

Manual top-ups add **idempotency**: a key is reserved as `Pending` in the same
borrow as the lock, replayed from `Completed`, and rejected while pending
(`api/admin/api.rs:243-274`).

## Pure rules

- Validation and amount computation take plain values and return
  `Result<_, MinterError>` or a value: `services/rate_windows.rs:66`
  (`validate_rate_limits`), `services/rate_limit.rs:32`
  (`available_mint_budget`), `services/reserve.rs:19`
  (`compute_rebalance`). `now_ns` is a parameter, never `time()` inside.
- A rebalance a check stops is built by `skipped`, with its reason and the
  deficits found so far (`services/reserve.rs:125`); one with no deficit is
  `AlreadyFunded`.
- Amounts are `candid::Nat` end to end, and a bounded difference goes
  through `shortfall` (`services/reserve.rs:76`), which compares before it
  subtracts, so it never underflows: the deficits, the room under each cap
  and the rate-limit budget all use it.
- `compute_rebalance` takes the larger deficit and hands it to `cap_amount`
  (`services/reserve.rs:93`), which applies every cap in a fixed order and
  returns the skip reason when the balance or the lifetime cap leaves no
  room.
- Larger rate-limit windows must be strictly more restrictive; compared by
  cross-multiplying, never dividing `Nat` (`services/rate_windows.rs:50-90`).
- Every rate-limit window (its name, length and cap) is one row of `WINDOWS`
  (`services/rate_windows.rs:37-44`); validation, budget and checks iterate it,
  and pruning reads its last (largest) row.

## Lints

- A lint that must stay off at one site gets `#[expect(clippy::lint)]` plus a
  comment saying why (`model.rs:37`, `api/admin/api.rs:228`, `state.rs:68`).
  `#[allow]` is denied by `allow_attributes`.
- Imports go through `use`, never absolute paths (`absolute_paths`), and from
  `core` before `std` (`std_instead_of_core`).
- `ic_cdk::println!`, never `std::println!` (`clippy.toml` `disallowed-macros`).
- A function over a size limit today carries
  `#[expect(clippy::too_many_lines, reason = "baseline, ...")]` and the like,
  with its size pinned in `scripts/lint.fn-size.sh`
  (`api/admin/api.rs:234-237`). Those pins only shrink; never add one to
  new code. See [the quality gate](./pr-and-ci.md#quality-gate).

## Anti-patterns in the code today

Do not copy these. Each is a follow-up of its own; fix one only in a PR whose
purpose it is (rule 2, scoped).

- **A flow in the API layer.** The manual top-up flow, with its own
  idempotency, lock, ledger call and commit, lives in `api/admin/api.rs:228-320`
  while the rebalance flow lives in `services/rebalance.rs`. New flows go in
  `services/`.
- **Twin structs.** `AddReserveArg` and `ReserveConfig` hold the same fields,
  kept apart for the Candid interface; the one copy between them is
  `From<AddReserveArg> for ReserveConfig` (`model.rs:162`).
- **`expect` outside tests and a magic page size.** `state.rs:67` and `:79`
  call `expect` (pinned by the quality gate), and the 64 KiB page size is
  the literal `65536` twice (`state.rs:72`, `:106`).
- **Variants nothing returns.** `NotAuthorized`, `AutoRebalanceNotAllowed` and
  `IdempotencyKeyAlreadyUsed` are kept only for the Candid interface. Do not
  add more reserved variants.
- **Scripts.** `build.ledger.args.sh` and `build.index.args.sh` call `ECHO`
  without defining it (only `build.minter.args.sh` does), which works only on
  a case-insensitive file system; the logo paths point at an `assets/` folder
  that does not exist; the ledger-suite release tag is written in five places
  (`dfx.json`, `download.ledger.sh`) and `DECIMALS=4` in two
  (`build.ledger.args.sh`, `init.reserves.sh`).
