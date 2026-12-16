use crate::{
    model::{MinterError, ReserveConfig},
    services::rate_windows,
};

// ---------------------------------------------------------------------------
// Reserve configuration validation (pure, no IO)
// ---------------------------------------------------------------------------

/// Validates a complete [`ReserveConfig`], for a new reserve or after a
/// partial update.
///
/// * `label` must not be empty.
/// * `min_balance` must be ≤ `target_balance`.
/// * `target_balance` must be ≤ `max_balance` (when set).
/// * `lifetime_received_minimum` must be ≤ `lifetime_received_maximum` (when both are set).
/// * Rate limits must be progressively more restrictive.
pub(crate) fn validate_reserve_config(config: &ReserveConfig) -> Result<(), MinterError> {
    if config.label.is_empty() {
        return Err(MinterError::InvalidConfig {
            reason: String::from("Label cannot be empty"),
        });
    }
    if config.min_balance > config.target_balance {
        return Err(MinterError::InvalidConfig {
            reason: String::from("min_balance must be <= target_balance"),
        });
    }
    if let Some(max) = &config.max_balance {
        if &config.target_balance > max {
            return Err(MinterError::InvalidConfig {
                reason: String::from("target_balance must be <= max_balance"),
            });
        }
    }
    if let (Some(lo), Some(hi)) = (
        &config.lifetime_received_minimum,
        &config.lifetime_received_maximum,
    ) {
        if lo > hi {
            return Err(MinterError::InvalidConfig {
                reason: String::from(
                    "lifetime_received_maximum must be >= lifetime_received_minimum",
                ),
            });
        }
    }
    if let Some(limits) = &config.rate_limits {
        rate_windows::validate_rate_limits(limits)?;
    }
    Ok(())
}

/// Validates the config a partial update produces from `current`: the
/// lifetime minimum may only rise, then every check of a full config.
pub(crate) fn validate_reserve_update(
    current: &ReserveConfig,
    updated: &ReserveConfig,
) -> Result<(), MinterError> {
    if let (Some(old), Some(new)) = (
        &current.lifetime_received_minimum,
        &updated.lifetime_received_minimum,
    ) {
        if new < old {
            return Err(MinterError::InvalidConfig {
                reason: String::from("lifetime_received_minimum can only increase, not decrease"),
            });
        }
    }
    validate_reserve_config(updated)
}

#[cfg(test)]
pub(crate) mod tests {
    use candid::Nat;

    use super::{validate_reserve_config, validate_reserve_update};
    use crate::{model::MinterError, services::reserve::tests::sample_config};

    /// Several rules reject with the same variant, so only the reason says
    /// which rule fired.
    pub(crate) fn assert_invalid(r: Result<(), MinterError>, reason: &str) {
        match r {
            Err(MinterError::InvalidConfig { reason: got }) => assert_eq!(got, reason),
            other => panic!("expected InvalidConfig, got {other:?}"),
        }
    }

    #[test]
    fn valid_invariants_accepted() {
        let mut c = sample_config();
        c.max_balance = Some(Nat::from(5000_u64));
        assert!(validate_reserve_config(&c).is_ok());
    }

    #[test]
    fn rejects_min_greater_than_target() {
        let mut c = sample_config();
        c.min_balance = Nat::from(2000_u64);
        assert_invalid(
            validate_reserve_config(&c),
            "min_balance must be <= target_balance",
        );
    }

    #[test]
    fn rejects_target_greater_than_max() {
        let mut c = sample_config();
        c.max_balance = Some(Nat::from(500_u64));
        assert_invalid(
            validate_reserve_config(&c),
            "target_balance must be <= max_balance",
        );
    }

    #[test]
    fn rejects_empty_label() {
        let mut c = sample_config();
        c.label = String::new();
        assert_invalid(validate_reserve_config(&c), "Label cannot be empty");
    }

    #[test]
    fn valid_lifetime_min_max_pair() {
        let mut c = sample_config();
        c.lifetime_received_minimum = Some(Nat::from(500_u64));
        c.lifetime_received_maximum = Some(Nat::from(5000_u64));
        assert!(validate_reserve_config(&c).is_ok());
    }

    #[test]
    fn rejects_lifetime_max_below_min() {
        let mut c = sample_config();
        c.lifetime_received_minimum = Some(Nat::from(5000_u64));
        c.lifetime_received_maximum = Some(Nat::from(1000_u64));
        assert_invalid(
            validate_reserve_config(&c),
            "lifetime_received_maximum must be >= lifetime_received_minimum",
        );
    }

    #[test]
    fn update_raises_lifetime_minimum() {
        let mut current = sample_config();
        current.lifetime_received_minimum = Some(Nat::from(500_u64));
        let mut updated = current.clone();
        updated.lifetime_received_minimum = Some(Nat::from(600_u64));
        assert!(validate_reserve_update(&current, &updated).is_ok());
    }

    #[test]
    fn update_rejects_lower_lifetime_minimum() {
        let mut current = sample_config();
        current.lifetime_received_minimum = Some(Nat::from(500_u64));
        let mut updated = current.clone();
        updated.lifetime_received_minimum = Some(Nat::from(400_u64));
        assert_invalid(
            validate_reserve_update(&current, &updated),
            "lifetime_received_minimum can only increase, not decrease",
        );
    }

    #[test]
    fn update_sets_a_first_lifetime_minimum() {
        let current = sample_config();
        let mut updated = current.clone();
        updated.lifetime_received_minimum = Some(Nat::from(400_u64));
        assert!(validate_reserve_update(&current, &updated).is_ok());
    }

    #[test]
    fn update_rejects_an_invalid_config() {
        let current = sample_config();
        let mut updated = current.clone();
        updated.label = String::new();
        assert_invalid(
            validate_reserve_update(&current, &updated),
            "Label cannot be empty",
        );
    }
}
