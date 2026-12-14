# Workflow: change a persisted type

For a field on `State` or on any type reachable from it; the list is in
[the stable-state pattern](../patterns.md#stable-state). These types are
Candid-encoded into stable memory by `pre_upgrade` and decoded by
`post_upgrade` (`src/minter/src/state.rs:58`, `:90`); if the old bytes do not
decode into the new type, `post_upgrade` traps and the upgrade fails. This is a
protected change: ask first.

1. **Add, do not change.** A new field is `Option<T>`: Candid decodes a missing
   `opt` field as `null`, so state written by the old wasm still loads. A
   non-optional field, a renamed field, a changed type or a removed enum
   variant that may be stored needs a migration; stop and propose one.
2. **Default.** Decide what `None` means and handle it where the field is
   read, so state stored before the change (a reserve, the policy, an
   idempotency key) behaves as before.
3. **Arguments.** For a reserve field that callers set, add it to
   `AddReserveArg` (and copy it in `From<AddReserveArg> for ReserveConfig`,
   `model.rs`) and to `UpdateReserveArg` as `Option<T>`, or
   `Option<Option<T>>` when it can be cleared, applied in
   `UpdateReserveArg::apply_to`. A `GlobalPolicy` field needs nothing more:
   `set_global_policy` takes the whole policy. Fields the minter writes itself
   (`MintEvent`, `IdempotencyEntry`, `State`) have no argument.
4. **Validation.** An invariant on a reserve field goes in
   `validate_reserve_config` in `services/reserve_config.rs`; on another type,
   in the pure module that owns its rule. Either way, with a unit test for the
   accept and the reject case.
5. **Candid and docs.** `npm run did`; describe the field in
   `src/minter/README.md`; add it to [reusability.md](../reusability.md) if it
   is a new type.
6. **Prove the upgrade.** Deploy the current `main` wasm to a local replica
   (`npm run deploy`) and store a value of the changed type: a reserve, a
   policy, or a manual top-up with an idempotency key. Then deploy your
   branch and check it reads back unchanged: `list_reserves`,
   `get_global_policy`, or the same top-up replayed with its key. Put the
   commands and output in the PR's Evidence section.
7. **Gates.** `npm run format`, `npm run lint`, `cargo test --locked -p minter`.
   Mark the PR High risk.
