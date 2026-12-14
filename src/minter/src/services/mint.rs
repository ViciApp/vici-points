//! The steps every mint shares, automatic (`services::rebalance`) or manual
//! (the top-up in `api::admin`): lock and snapshot, release, commit.

use candid::{Nat, Principal};

use crate::{
    model::{GlobalPolicy, MintEvent, MinterError, ReserveConfig},
    services::rate_limit,
    state::{State, STATE},
};

/// What a mint reads from state before it awaits the ledger, copied so that no
/// borrow is held across the call.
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
        Ok(Self {
            ledger_id: s.ledger_id,
            config: record.config.clone(),
            lifetime_minted: record.lifetime_minted.clone(),
            mint_events: record.mint_events.clone(),
            policy: s.global_policy.clone(),
        })
    }

    /// Takes the mint lock of reserve `id`, then copies what the mint needs.
    /// The lock keeps two updates from minting to one reserve across an
    /// `await`; release it on every exit. The lock is taken before the copy so
    /// a refused call does not clone the reserve's mint history.
    pub(crate) fn lock(s: &mut State, id: u64) -> Result<Self, MinterError> {
        if !s.reserves.contains_key(&id) {
            return Err(MinterError::ReserveNotFound { id });
        }
        if !s.reserve_mint_inflight.insert(id) {
            return Err(MinterError::ReserveOperationInProgress { id });
        }
        Self::read(s, id)
    }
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
mod tests {
    use candid::Nat;

    use super::{commit_mint, MintSnapshot};
    use crate::{
        model::{MintEvent, MinterError, ReserveRecord},
        services::reserve::tests::sample_config,
        state::State,
    };

    fn state_with_reserve() -> State {
        let mut s = State::default();
        let record = ReserveRecord {
            config: sample_config(),
            lifetime_minted: Nat::from(300_u64),
            mint_events: vec![MintEvent {
                timestamp_ns: 1,
                amount: Nat::from(300_u64),
            }],
        };
        s.reserves.insert(0, record);
        s
    }

    #[test]
    fn lock_takes_the_lock_and_copies_the_reserve() {
        let mut s = state_with_reserve();
        let snapshot = MintSnapshot::lock(&mut s, 0).unwrap();
        assert!(s.reserve_mint_inflight.contains(&0));
        assert_eq!(snapshot.lifetime_minted, Nat::from(300_u64));
        assert_eq!(snapshot.mint_events.len(), 1);
    }

    #[test]
    fn lock_refuses_a_reserve_already_minting() {
        let mut s = state_with_reserve();
        MintSnapshot::lock(&mut s, 0).unwrap();
        assert!(matches!(
            MintSnapshot::lock(&mut s, 0),
            Err(MinterError::ReserveOperationInProgress { id: 0 })
        ));
    }

    #[test]
    fn lock_on_a_missing_reserve_takes_no_lock() {
        let mut s = State::default();
        assert!(matches!(
            MintSnapshot::lock(&mut s, 7),
            Err(MinterError::ReserveNotFound { id: 7 })
        ));
        assert!(s.reserve_mint_inflight.is_empty());
    }

    #[test]
    fn commit_releases_the_lock_and_counts_the_mint() {
        let mut s = state_with_reserve();
        MintSnapshot::lock(&mut s, 0).unwrap();
        commit_mint(&mut s, 0, &Nat::from(200_u64), 2).unwrap();
        assert!(s.reserve_mint_inflight.is_empty());
        let record = s.reserves.get(&0).unwrap();
        assert_eq!(record.lifetime_minted, Nat::from(500_u64));
        assert_eq!(record.mint_events.len(), 2);
    }

    #[test]
    fn commit_on_a_missing_reserve_still_releases_the_lock() {
        let mut s = State::default();
        s.reserve_mint_inflight.insert(7);
        assert!(matches!(
            commit_mint(&mut s, 7, &Nat::from(1_u64), 2),
            Err(MinterError::InternalInvariantViolated { .. })
        ));
        assert!(s.reserve_mint_inflight.is_empty());
    }
}
