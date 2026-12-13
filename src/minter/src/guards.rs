use candid::Principal;
use ic_cdk::api::{is_controller, msg_caller};

/// Guard function to ensure the caller is not anonymous.
pub(crate) fn caller_is_not_anonymous() -> Result<(), String> {
    if msg_caller() == Principal::anonymous() {
        return Err(String::from("anonymous callers are not allowed"));
    }
    Ok(())
}

/// Guard function to ensure the caller is one of the canister controllers.
pub(crate) fn caller_is_controller() -> Result<(), String> {
    if !is_controller(&msg_caller()) {
        return Err(String::from("caller is not a controller"));
    }
    Ok(())
}
