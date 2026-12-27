use super::pairing_prompt_state::PairingPromptState;
use crate::protocol::phone_status::PhoneFailureCategory;

/// Phone pairing has no Linux comparison window yet, so every attempt is refused.
pub(super) fn show_persistent(state: &PairingPromptState) -> eyre::Result<bool> {
    if let Some(attempt) = &state.confirmation {
        attempt.failure(PhoneFailureCategory::PairingUiUnavailable);
    }
    Err(eyre::eyre!("pairing UI unavailable"))
}
