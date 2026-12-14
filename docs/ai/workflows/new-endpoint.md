# Workflow: add or change a minter endpoint

For a new Candid method on the minter, or a change to the arguments or result
of an existing one. Removing or renaming a method, field or `MinterError`
variant is an ask first: vici-app and vici-maker call the minter.

1. **Pick the area.** Writes, anything that mints and any read that calls the
   ledger (an `#[update]`, like the previews) go in `src/minter/src/api/admin/`;
   other reads in `api/query/`.
2. **Types.** The argument goes in that area's `params.rs`, unless it is a
   domain type already in `model.rs` (check
   [reusability.md](../reusability.md)). The success payload goes in
   `results.rs`, or in `model.rs` when a flow in `services/` builds it.
3. **Result enum, if it can fail.** Add
   `<Method>Result { Ok(T), Err(MinterError) }` followed by
   `from_result!(<Method>Result, T);`, next to the others in `results.rs`,
   and box a large `Ok` payload. A method that
   cannot fail returns its payload directly, like `list_reserves`.
4. **Logic.** Write `fn <method>_impl(...) -> Result<T, MinterError>`. If it
   mints, it is a flow: put it in `services/` and follow
   [the mint pattern](../patterns.md#mint). Rules on plain values go in
   the pure module that owns them (marked _pure rules_ in
   [the taxonomy](../structure.md#folder-taxonomy)) with unit tests.
5. **Endpoint.** A thin `#[update(guard = "caller_is_controller")]` or
   `#[query(guard = "caller_is_not_anonymous")]` function with a `///` doc
   comment that returns `<method>_impl(arg).into()`, or the flow's
   `<flow>(arg).await.into()` for an async flow in `services/`
   (`rebalance_reserve`, `api/admin/api.rs:207-209`).
6. **Errors.** Reuse a `MinterError` variant if one fits; a new variant goes
   at the end of the enum, with a doc comment.
7. **Candid.** Run `npm run did` and commit `src/minter/minter.did`. The diff
   must show only your method and types; `lint.did.sh` rejects `Result` names.
8. **Docs.** Add the method to the API reference in
   `src/minter/README.md`, and new shared types to
   [reusability.md](../reusability.md).
9. **Gates.** The commands in [`AGENTS.md`](../../../AGENTS.md#2-commands).
   PR title `feat(minter): ...`.
