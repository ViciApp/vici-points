# Workflow: change canister init or upgrade arguments

For the ledger (token name, symbol, decimals, fee, minting account, archive),
the index, or the minter `Arg`. History: `feat: Use 4 decimals`,
`fix: Correct ledger init args`. These scripts decide what mainnet runs: ask
first ([governance](../governance.md#protected-and-generated-paths)).

1. **Find the owner.** `dfx.json` names, per canister, the `pre_install`
   script and the `init_arg_file` it writes (`out/build.<canister>.args.did`):
   - ledger: `scripts/build.ledger.args.sh`
   - index: `scripts/build.index.args.sh`
   - minter: `scripts/build.minter.args.sh` (the Candid type is `Arg` in
     `src/minter/src/model.rs`)
2. **Both variants.** Each script writes `Init` or `Upgrade`, chosen by
   `scripts/check.canister.installed.sh` or forced with `init` / `upgrade`. A
   value that must change on a live ledger goes in the `Upgrade` variant too;
   a value that only `Init` accepts cannot change without a reinstall, which
   loses the ledger history. Say which one applies in the PR.
3. **Per network.** Values that differ between `ic`, `staging` and `local`
   live in the script's `DFX_NETWORK` `case`; canister ids come from
   `canister_ids.json`, never a literal.
4. **One value, one place (rule 5).** Some of these values have copies in
   other files, listed under Scripts in
   [the anti-patterns](../patterns.md#anti-patterns-in-the-code-today): change
   every copy in the same PR, or better, make them read one source.
5. **Check the output.** Run the script with `DFX_NETWORK=local` and each mode,
   and read the generated `.did` argument; then `npm run deploy` on a local
   replica. Paste the generated argument in the PR.
6. **Gates.** The commands in [`AGENTS.md`](../../../AGENTS.md#2-commands).
   Running a script against `ic` is
   [never without an explicit ask](../governance.md#never-without-an-explicit-ask).
