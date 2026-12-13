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

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use candid::Nat;

    use super::validate_reserve_config;
    use crate::services::reserve::tests::sample_config;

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
        assert!(validate_reserve_config(&c).is_err());
    }

    #[test]
    fn rejects_target_greater_than_max() {
        let mut c = sample_config();
        c.max_balance = Some(Nat::from(500_u64));
        assert!(validate_reserve_config(&c).is_err());
    }

    #[test]
    fn rejects_empty_label() {
        let mut c = sample_config();
        c.label = String::new();
        assert!(validate_reserve_config(&c).is_err());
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
        assert!(validate_reserve_config(&c).is_err());
    }
}
