use candid::{CandidType, Nat, Principal};
use ic_cdk::{api::time, call::Call};
use icrc_ledger_types::icrc1::{
    account::Account,
    transfer::{Memo, TransferArg, TransferError},
};
use serde::de::DeserializeOwned;

use crate::model::MinterError;

/// The longest memo an ICRC-1 ledger accepts with its default
/// `max_memo_length`; a longer one fails the transfer.
const MEMO_MAX_BYTES: usize = 32;

/// Calls `method` on the ledger with one argument and decodes its one result.
/// Each failure becomes a [`MinterError::LedgerError`] whose message starts
/// with the caller's own words, so a log line still says which call failed.
async fn call_ledger<A: CandidType, R: CandidType + DeserializeOwned>(
    ledger_id: Principal,
    method: &str,
    arg: A,
    call_failed: &str,
    decode_failed: &str,
) -> Result<R, MinterError> {
    let response = Call::bounded_wait(ledger_id, method)
        .with_arg(arg)
        .await
        .map_err(|e| MinterError::LedgerError {
            message: format!("{call_failed}: {e:?}"),
        })?;
    let (result,) = response
        .candid_tuple()
        .map_err(|e| MinterError::LedgerError {
            message: format!("{decode_failed}: {e:?}"),
        })?;
    Ok(result)
}

/// Queries the ledger for the current balance of `account`.
///
/// Maps any inter-canister call failure into [`MinterError::LedgerError`].
pub(crate) async fn get_balance(
    ledger_id: Principal,
    account: &Account,
) -> Result<Nat, MinterError> {
    call_ledger(
        ledger_id,
        "icrc1_balance_of",
        account,
        "Balance query failed",
        "Balance query response decode failed",
    )
    .await
}

/// Mints `amount` tokens to `to` by calling `icrc1_transfer` on the ledger.
///
/// Because the minter canister *is* the ledger's minting account, this
/// transfer creates new tokens.  A `TransferError::Duplicate` is treated
/// as a success (idempotent replay).
///
/// `memo_text` is truncated to [`MEMO_MAX_BYTES`] and attached to the
/// transaction.
pub(crate) async fn mint_to(
    ledger_id: Principal,
    to: &Account,
    amount: Nat,
    memo_text: &str,
) -> Result<Nat, MinterError> {
    let memo_bytes: Vec<u8> = memo_text
        .as_bytes()
        .iter()
        .copied()
        .take(MEMO_MAX_BYTES)
        .collect();
    let arg = TransferArg {
        from_subaccount: None,
        to: *to,
        amount,
        fee: None,
        memo: Some(Memo(memo_bytes.into())),
        created_at_time: Some(time()),
    };

    let result: Result<Nat, TransferError> = call_ledger(
        ledger_id,
        "icrc1_transfer",
        arg,
        "Transfer call failed",
        "Transfer response decode failed",
    )
    .await?;
    match result {
        Ok(block_index) => Ok(block_index),
        Err(TransferError::Duplicate { duplicate_of }) => Ok(duplicate_of),
        Err(e) => Err(MinterError::LedgerError {
            message: format!("Transfer error: {e:?}"),
        }),
    }
}
