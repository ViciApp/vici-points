//! The steps of a mint, automatic (`services::rebalance`) or manual (the
//! top-up in `api::admin`): lock and snapshot, the top-up check, release,
//! commit.

use candid::{Nat, Principal};

use crate::{
    model::{GlobalPolicy, MintEvent, MinterError, ReserveConfig, ReserveRecord},
    services::rate_limit,
    state::{State, STATE},
};

/// What a mint reads from state before it awaits the ledger, copied so that no
/// borrow is held across the call.
#[derive(Debug)]
pub(crate) struct MintSnapshot {
    pub(crate) ledger_id: Principal,
    pub(crate) config: ReserveConfig,
    pub(crate) lifetime_minted: Nat,
    pub(crate) mint_events: Vec<MintEvent>,
    pub(crate) policy: GlobalPolicy,
}

impl MintSnapshot {
    /// Copies what a mint to reserve `id` needs, without taking its lock.
    pub(crate) fn read(s: &State, id: u64) -> Result<Self, MinterError> {
        let record = s
            .reserves
            .get(&id)
            .ok_or(MinterError::ReserveNotFound { id })?;
        Ok(Self::copy(s, record))
    }

    /// Takes the mint lock of reserve `id` before copying what the mint needs,
    /// so a refused call does not clone the reserve's mint history. The lock
    /// keeps two updates from minting to one reserve across an `await`;
    /// release it on every exit.
    pub(crate) fn lock(s: &mut State, id: u64) -> Result<Self, MinterError> {
        let record = s
            .reserves
            .get(&id)
            .ok_or(MinterError::ReserveNotFound { id })?;
        if !s.reserve_mint_inflight.insert(id) {
            return Err(MinterError::ReserveOperationInProgress { id });
        }
        Ok(Self::copy(s, record))
    }

    fn copy(s: &State, record: &ReserveRecord) -> Self {
        Self {
            ledger_id: s.ledger_id,
            config: record.config.clone(),
            lifetime_minted: record.lifetime_minted.clone(),
            mint_events: record.mint_events.clone(),
            policy: s.global_policy.clone(),
        }
    }
}

/// Checks that a manual top-up of `amount` to reserve `id` may mint: minting
/// on, the reserve enabled and open to top-ups, under the per-operation and
/// lifetime caps and the rate limits.
pub(crate) fn check_manual_topup(
    snapshot: &MintSnapshot,
    id: u64,
    amount: &Nat,
    now_ns: u64,
) -> Result<(), MinterError> {
    let MintSnapshot {
        config,
        lifetime_minted,
        mint_events,
        policy,
        ..
    } = snapshot;
    if !policy.minting_enabled {
        return Err(MinterError::MintingDisabled);
    }
    if !config.enabled {
        return Err(MinterError::ReserveDisabled { id });
    }
    if !config.allow_manual_topup {
        return Err(MinterError::ManualTopupNotAllowed { id });
    }
    if let Some(max) = &policy.max_mint_per_operation {
        if amount > max {
            return Err(MinterError::AmountExceedsLimit {
                requested: amount.clone(),
                limit: max.clone(),
            });
        }
    }
    if let Some(max_lifetime) = &config.lifetime_received_maximum {
        if &(lifetime_minted.clone() + amount.clone()) > max_lifetime {
            return Err(MinterError::AmountExceedsLimit {
                requested: amount.clone(),
                limit: max_lifetime.clone(),
            });
        }
    }
    if let Some(limits) = &config.rate_limits {
        rate_limit::check_rate_limits(limits, mint_events, amount, now_ns)?;
    }
    Ok(())
}

/// Releases the mint lock of a reserve whose mint did not happen.
pub(crate) fn release_mint_lock(reserve_id: u64) {
    STATE.with_borrow_mut(|s| {
        s.reserve_mint_inflight.remove(&reserve_id);
    });
}

/// Records a mint the ledger accepted: releases the lock and adds the amount to
/// the lifetime counter and the rate-limit events.
///
/// The reserve cannot be removed while its lock is held, so a missing reserve
/// here is an invariant violation, reported rather than a panic.
pub(crate) fn commit_mint(
    s: &mut State,
    id: u64,
    amount: &Nat,
    now_ns: u64,
) -> Result<(), MinterError> {
    s.reserve_mint_inflight.remove(&id);
    let record = s
        .reserves
        .get_mut(&id)
        .ok_or_else(|| MinterError::InternalInvariantViolated {
            reason: String::from(
                "reserve missing after successful ledger mint; \
                 call release_stuck_mint_state if needed",
            ),
        })?;
    record.lifetime_minted += amount.clone();
    record.mint_events.push(MintEvent {
        timestamp_ns: now_ns,
        amount: amount.clone(),
    });
    rate_limit::prune_old_events(&mut record.mint_events, now_ns);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use candid::{Nat, Principal};

    use super::{check_manual_topup, commit_mint, MintSnapshot};
    use crate::{
        api::admin::params::tests::assert_same_fields,
        model::{GlobalPolicy, MinterError, ReserveRecord},
        services::{
            rate_limit::tests::event, rate_windows::tests::per_hour, reserve::tests::sample_config,
        },
        state::State,
    };

    /// A reserve that has received one mint of 300.
    pub(crate) fn sample_record() -> ReserveRecord {
        ReserveRecord {
            config: sample_config(),
            lifetime_minted: Nat::from(300_u64),
            mint_events: vec![event(1, 300)],
        }
    }

    fn state_with_reserve() -> State {
        let mut s = State::default();
        s.reserves.insert(0, sample_record());
        s
    }

    fn snapshot() -> MintSnapshot {
        MintSnapshot::read(&state_with_reserve(), 0).unwrap()
    }

    fn top_up(snapshot: &MintSnapshot, amount: u64) -> Result<(), MinterError> {
        check_manual_topup(snapshot, 0, &Nat::from(amount), 2)
    }

    #[test]
    fn lock_takes_the_lock_and_copies_the_reserve() {
        let mut s = state_with_reserve();
        let snapshot = MintSnapshot::lock(&mut s, 0).unwrap();
        let mut locked = state_with_reserve();
        locked.reserve_mint_inflight.insert(0);
        assert_same_fields(&s, &locked);
        let record = sample_record();
        let want = MintSnapshot {
            ledger_id: Principal::anonymous(),
            config: record.config,
            lifetime_minted: record.lifetime_minted,
            mint_events: record.mint_events,
            policy: GlobalPolicy::default(),
        };
        assert_same_fields(&snapshot, &want);
    }

    #[test]
    fn lock_refuses_a_reserve_already_minting() {
        let mut s = state_with_reserve();
        MintSnapshot::lock(&mut s, 0).unwrap();
        let before = s.clone();
        assert!(matches!(
            MintSnapshot::lock(&mut s, 0),
            Err(MinterError::ReserveOperationInProgress { id: 0 })
        ));
        assert_same_fields(&s, &before);
    }

    #[test]
    fn lock_on_a_missing_reserve_takes_no_lock() {
        let mut s = State::default();
        assert!(matches!(
            MintSnapshot::lock(&mut s, 7),
            Err(MinterError::ReserveNotFound { id: 7 })
        ));
        assert_same_fields(&s, &State::default());
    }

    #[test]
    fn commit_releases_the_lock_and_counts_the_mint() {
        let mut s = state_with_reserve();
        MintSnapshot::lock(&mut s, 0).unwrap();
        commit_mint(&mut s, 0, &Nat::from(200_u64), 2).unwrap();
        let mut want = state_with_reserve();
        want.reserves.insert(
            0,
            ReserveRecord {
                lifetime_minted: Nat::from(500_u64),
                mint_events: vec![event(1, 300), event(2, 200)],
                ..sample_record()
            },
        );
        assert_same_fields(&s, &want);
    }

    #[test]
    fn commit_on_a_missing_reserve_still_releases_the_lock() {
        let mut s = State::default();
        s.reserve_mint_inflight.insert(7);
        assert!(matches!(
            commit_mint(&mut s, 7, &Nat::from(1_u64), 2),
            Err(MinterError::InternalInvariantViolated { reason })
                if reason == "reserve missing after successful ledger mint; \
                              call release_stuck_mint_state if needed"
        ));
        assert_same_fields(&s, &State::default());
    }

    #[test]
    fn top_up_within_every_cap_passes() {
        assert!(top_up(&snapshot(), 200).is_ok());
    }

    #[test]
    fn top_up_refused_while_minting_is_off() {
        let mut snapshot = snapshot();
        snapshot.policy.minting_enabled = false;
        assert!(matches!(
            top_up(&snapshot, 200),
            Err(MinterError::MintingDisabled)
        ));
    }

    #[test]
    fn top_up_refused_on_a_disabled_reserve() {
        let mut snapshot = snapshot();
        snapshot.config.enabled = false;
        assert!(matches!(
            top_up(&snapshot, 200),
            Err(MinterError::ReserveDisabled { id: 0 })
        ));
    }

    #[test]
    fn top_up_refused_when_the_reserve_does_not_allow_it() {
        let mut snapshot = snapshot();
        snapshot.config.allow_manual_topup = false;
        assert!(matches!(
            top_up(&snapshot, 200),
            Err(MinterError::ManualTopupNotAllowed { id: 0 })
        ));
    }

    #[test]
    fn top_up_above_the_per_operation_cap_is_refused() {
        let mut snapshot = snapshot();
        snapshot.policy.max_mint_per_operation = Some(Nat::from(100_u64));
        assert!(matches!(
            top_up(&snapshot, 101),
            Err(MinterError::AmountExceedsLimit { requested, limit })
                if requested == 101_u64 && limit == 100_u64
        ));
        assert!(top_up(&snapshot, 100).is_ok());
    }

    #[test]
    fn top_up_past_the_lifetime_maximum_is_refused() {
        let mut snapshot = snapshot();
        snapshot.config.lifetime_received_maximum = Some(Nat::from(500_u64));
        assert!(matches!(
            top_up(&snapshot, 201),
            Err(MinterError::AmountExceedsLimit { requested, limit })
                if requested == 201_u64 && limit == 500_u64
        ));
        assert!(top_up(&snapshot, 200).is_ok());
    }

    #[test]
    fn top_up_over_a_rate_limit_is_refused() {
        let mut snapshot = snapshot();
        snapshot.config.rate_limits = Some(per_hour(400));
        assert!(matches!(
            top_up(&snapshot, 101),
            Err(MinterError::RateLimitExceeded { window, limit, current_usage, requested })
                if window == "hour" && limit == 400_u64 && current_usage == 300_u64 && requested == 101_u64
        ));
        assert!(top_up(&snapshot, 100).is_ok());
    }
}
