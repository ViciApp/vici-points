use candid::{CandidType, Nat};
use serde::{Deserialize, Serialize};

use crate::model::{RateLimits, ReserveConfig};

/// Arguments for partially updating an existing reserve's configuration.
///
/// Every field except `id` is optional.  Omitted fields (`None`) are left
/// unchanged.  Fields wrapped in `Option<Option<T>>` support three states:
/// `None` = keep current, `Some(None)` = clear, `Some(Some(v))` = set to v.
#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
#[expect(clippy::option_option)] // triple-state fields per Candid / admin API contract
pub struct UpdateReserveArg {
    /// Numeric identifier of the reserve to update.
    pub id: u64,
    /// New balance threshold, if changing.
    pub min_balance: Option<Nat>,
    /// New target balance, if changing.
    pub target_balance: Option<Nat>,
    /// New max balance cap (triple-option: keep / clear / set).
    pub max_balance: Option<Option<Nat>>,
    /// New max topup per rebalance (triple-option: keep / clear / set).
    pub max_topup_per_rebalance: Option<Option<Nat>>,
    /// New lifetime minimum guarantee.  Can only increase, never decrease.
    pub lifetime_received_minimum: Option<Nat>,
    /// New lifetime maximum cap (triple-option: keep / clear / set).
    pub lifetime_received_maximum: Option<Option<Nat>>,
    /// New rate limits (triple-option: keep / clear / set).
    pub rate_limits: Option<Option<RateLimits>>,
    /// Enable or disable the reserve.
    pub enabled: Option<bool>,
    /// Allow or disallow manual top-ups.
    pub allow_manual_topup: Option<bool>,
    /// Allow or disallow minting by a rebalance (the timer or a `rebalance_*`
    /// call).
    pub allow_auto_rebalance: Option<bool>,
    /// New purpose description.
    pub purpose: Option<String>,
    /// New label.
    pub label: Option<String>,
}

impl UpdateReserveArg {
    /// `config` with every field this update sets; omitted fields keep their value.
    pub(crate) fn apply_to(self, config: ReserveConfig) -> ReserveConfig {
        ReserveConfig {
            account: config.account,
            min_balance: self.min_balance.unwrap_or(config.min_balance),
            target_balance: self.target_balance.unwrap_or(config.target_balance),
            max_balance: self.max_balance.unwrap_or(config.max_balance),
            max_topup_per_rebalance: self
                .max_topup_per_rebalance
                .unwrap_or(config.max_topup_per_rebalance),
            lifetime_received_minimum: self
                .lifetime_received_minimum
                .or(config.lifetime_received_minimum),
            lifetime_received_maximum: self
                .lifetime_received_maximum
                .unwrap_or(config.lifetime_received_maximum),
            rate_limits: self.rate_limits.unwrap_or(config.rate_limits),
            enabled: self.enabled.unwrap_or(config.enabled),
            allow_manual_topup: self.allow_manual_topup.unwrap_or(config.allow_manual_topup),
            allow_auto_rebalance: self
                .allow_auto_rebalance
                .unwrap_or(config.allow_auto_rebalance),
            purpose: self.purpose.unwrap_or(config.purpose),
            label: self.label.unwrap_or(config.label),
        }
    }
}

/// Clears a stuck per-reserve mint lock and optionally drops a pending
/// idempotency entry (controller-only recovery).
#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct ReleaseStuckMintArg {
    /// Reserve id to remove from the in-flight mint lock set.
    pub reserve_id: u64,
    /// When set, removes this key only if it is still pending for `reserve_id`.
    pub idempotency_key: Option<String>,
}

/// Arguments for issuing an ad-hoc manual top-up to a reserve.
#[derive(CandidType, Serialize, Deserialize, Clone, Debug)]
pub struct ManualTopupArg {
    /// Which reserve to top up.
    pub reserve_id: u64,
    /// Exact amount to mint to the reserve's account.
    pub amount: Nat,
    /// Optional caller-provided key for idempotent delivery.
    ///
    /// If the key already has a **completed** mint, the original response is returned.  If a
    /// mint with this key is **in progress**, the call fails with
    /// `MinterError::IdempotencyOperationInProgress`.  Concurrent mints to the same reserve
    /// fail with `MinterError::ReserveOperationInProgress` (whether or not a key is used).
    pub idempotency_key: Option<String>,
}

#[cfg(test)]
pub(crate) mod tests {
    use core::fmt::Debug;

    use candid::Nat;

    use super::UpdateReserveArg;
    use crate::{
        model::ReserveConfig,
        services::{rate_windows::tests::per_hour, reserve::tests::sample_config},
    };

    pub(crate) fn no_changes() -> UpdateReserveArg {
        UpdateReserveArg {
            id: 0,
            min_balance: None,
            target_balance: None,
            max_balance: None,
            max_topup_per_rebalance: None,
            lifetime_received_minimum: None,
            lifetime_received_maximum: None,
            rate_limits: None,
            enabled: None,
            allow_manual_topup: None,
            allow_auto_rebalance: None,
            purpose: None,
            label: None,
        }
    }

    /// Persisted types such as `ReserveConfig` have no `PartialEq`; their
    /// Debug output holds every field, so comparing it compares them all.
    pub(crate) fn assert_same_fields<T: Debug>(got: &T, want: &T) {
        assert_eq!(format!("{got:?}"), format!("{want:?}"));
    }

    #[test]
    fn omitted_fields_keep_their_value() {
        let mut config = sample_config();
        config.max_balance = Some(Nat::from(5000_u64));
        assert_same_fields(&no_changes().apply_to(config.clone()), &config);
    }

    #[test]
    fn a_value_sets_the_field() {
        let mut arg = no_changes();
        arg.target_balance = Some(Nat::from(2000_u64));
        arg.max_balance = Some(Some(Nat::from(9000_u64)));
        arg.lifetime_received_minimum = Some(Nat::from(700_u64));
        arg.enabled = Some(false);
        let want = ReserveConfig {
            target_balance: Nat::from(2000_u64),
            max_balance: Some(Nat::from(9000_u64)),
            lifetime_received_minimum: Some(Nat::from(700_u64)),
            enabled: false,
            ..sample_config()
        };
        assert_same_fields(&arg.apply_to(sample_config()), &want);
    }

    #[test]
    fn null_clears_an_optional_field() {
        let mut config = sample_config();
        config.max_balance = Some(Nat::from(5000_u64));
        config.rate_limits = Some(per_hour(10));
        let mut arg = no_changes();
        arg.max_balance = Some(None);
        arg.rate_limits = Some(None);
        assert_same_fields(&arg.apply_to(config), &sample_config());
    }
}
