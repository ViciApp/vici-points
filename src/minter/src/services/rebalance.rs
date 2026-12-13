use candid::Nat;
use ic_cdk::api::time;

use crate::{
    model::{MinterError, RebalanceAction, RebalanceResponse},
    services::{
        ledger,
        mint::{self, release_mint_lock, MintSnapshot},
        rate_limit, reserve,
    },
    state::STATE,
};

/// Rebalances a single reserve: queries its ledger balance, computes the
/// deficit, applies all caps and rate limits, and mints if needed.
///
/// Takes a per-reserve mint lock for the duration of the call.  If another
/// update is already minting to this reserve, returns
/// [`MinterError::ReserveOperationInProgress`].
pub(crate) async fn rebalance_one(id: u64) -> Result<RebalanceResponse, MinterError> {
    let MintSnapshot {
        ledger_id,
        config,
        lifetime_minted,
        mint_events,
        policy,
    } = STATE.with_borrow_mut(|s| MintSnapshot::lock(s, id))?;

    let balance = ledger::get_balance(ledger_id, &config.account)
        .await
        .inspect_err(|_| release_mint_lock(id))?;
    let computed = reserve::compute_rebalance(&config, &balance, &lifetime_minted, &policy)
        .inspect_err(|_| release_mint_lock(id))?;

    if computed.action != RebalanceAction::Minted {
        release_mint_lock(id);
        return Ok(RebalanceResponse {
            reserve_id: id,
            action: computed.action,
            balance_before: balance,
            minted_amount: Nat::from(0_u64),
            ledger_block_index: None,
        });
    }

    let now = time();
    let mut mint_amount = computed.mint_amount;
    if let Some(budget) =
        rate_limit::available_mint_budget(config.rate_limits.as_ref(), &mint_events, now)
    {
        if budget == 0_u64 {
            release_mint_lock(id);
            return Ok(RebalanceResponse {
                reserve_id: id,
                action: RebalanceAction::Skipped {
                    reason: String::from("Rate limit budget exhausted"),
                },
                balance_before: balance,
                minted_amount: Nat::from(0_u64),
                ledger_block_index: None,
            });
        }
        mint_amount = mint_amount.min(budget);
    }

    let memo = format!("rebalance:{id}");
    let block_index = ledger::mint_to(ledger_id, &config.account, mint_amount.clone(), &memo)
        .await
        .inspect_err(|_| release_mint_lock(id))?;

    STATE.with_borrow_mut(|s| mint::commit_mint(s, id, &mint_amount, now))?;

    Ok(RebalanceResponse {
        reserve_id: id,
        action: RebalanceAction::Minted,
        balance_before: balance,
        minted_amount: mint_amount,
        ledger_block_index: Some(block_index),
    })
}

/// Rebalances every registered reserve sequentially.
///
/// Individual failures do not prevent remaining reserves from being
/// processed.
pub(crate) async fn rebalance_all() -> Vec<Result<RebalanceResponse, MinterError>> {
    let ids: Vec<u64> = STATE.with_borrow(|s| s.reserves.keys().copied().collect());
    let mut results = Vec::with_capacity(ids.len());
    for id in ids {
        results.push(rebalance_one(id).await);
    }
    results
}
