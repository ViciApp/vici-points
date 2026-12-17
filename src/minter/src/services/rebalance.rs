use candid::Nat;
use ic_cdk::api::time;

use crate::{
    model::{MinterError, PreviewRebalanceResponse, RebalanceAction, RebalanceResponse},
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
        return Ok(not_minted(id, computed.action, balance));
    }

    let now = time();
    let budget = rate_limit::available_mint_budget(config.rate_limits.as_ref(), &mint_events, now);
    if budget.as_ref().is_some_and(|b| *b == 0_u64) {
        release_mint_lock(id);
        let reason = String::from("Rate limit budget exhausted");
        return Ok(not_minted(id, RebalanceAction::Skipped { reason }, balance));
    }
    let mint_amount = rate_limit::cap_to_budget(computed.mint_amount, budget);

    let block_index = ledger::mint_to(
        ledger_id,
        &config.account,
        mint_amount.clone(),
        &format!("rebalance:{id}"),
    )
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

/// The response for a rebalance that ends before the ledger call, so it
/// reports nothing minted and no block.
fn not_minted(id: u64, action: RebalanceAction, balance: Nat) -> RebalanceResponse {
    RebalanceResponse {
        reserve_id: id,
        action,
        balance_before: balance,
        minted_amount: Nat::from(0_u64),
        ledger_block_index: None,
    }
}

/// Rebalances every registered reserve sequentially, each result paired with
/// its reserve id, because an error such as `LedgerError` does not name it.
///
/// Individual failures do not prevent remaining reserves from being
/// processed.
pub(crate) async fn rebalance_all() -> Vec<(u64, Result<RebalanceResponse, MinterError>)> {
    for_each_reserve(async |id| (id, rebalance_one(id).await)).await
}

/// Computes what a rebalance would do for a single reserve, without taking
/// its lock or minting.
pub(crate) async fn preview_one(id: u64) -> Result<PreviewRebalanceResponse, MinterError> {
    let MintSnapshot {
        ledger_id,
        config,
        lifetime_minted,
        mint_events,
        policy,
    } = STATE.with_borrow(|s| MintSnapshot::read(s, id))?;

    let balance = ledger::get_balance(ledger_id, &config.account).await?;
    let computed = reserve::compute_rebalance(&config, &balance, &lifetime_minted, &policy)?;
    let now = time();
    let budget = rate_limit::available_mint_budget(config.rate_limits.as_ref(), &mint_events, now);

    Ok(PreviewRebalanceResponse {
        reserve_id: id,
        action: computed.action,
        current_balance: balance,
        target_balance: config.target_balance,
        cyclical_deficit: computed.cyclical_deficit,
        lifetime_deficit: computed.lifetime_deficit,
        would_mint: rate_limit::cap_to_budget(computed.mint_amount, budget.clone()),
        rate_limit_budget: budget,
    })
}

/// Previews the rebalance of every registered reserve.
pub(crate) async fn preview_all() -> Vec<Result<PreviewRebalanceResponse, MinterError>> {
    for_each_reserve(preview_one).await
}

/// Runs `f` on every registered reserve, one after the other, so a reserve's
/// failure does not stop the rest.
async fn for_each_reserve<T>(f: impl AsyncFn(u64) -> T) -> Vec<T> {
    let ids: Vec<u64> = STATE.with_borrow(|s| s.reserves.keys().copied().collect());
    let mut results = Vec::with_capacity(ids.len());
    for id in ids {
        results.push(f(id).await);
    }
    results
}
