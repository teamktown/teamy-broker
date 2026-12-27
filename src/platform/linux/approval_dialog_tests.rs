use super::*;
use crate::platform::native_approval::build_credential_spec;
use crate::platform::native_approval::build_preview_spec;
use crate::protocol::AcquireRequest;
use crate::protocol::Backend;

fn spec() -> ApprovalDialogSpec {
    build_credential_spec(
        &AcquireRequest {
            account: "synthetic-account".into(),
            secret_ref: "op://Synthetic/item/token".into(),
            purpose: "synthetic dialog test".into(),
            requesting_app: "synthetic-consumer".into(),
            destination: "https://example.invalid".into(),
            backend: Backend::Memory,
        },
        1,
        false,
        false,
        false,
    )
}

fn state(cancel: bool) -> ApprovalDialogState {
    ApprovalDialogState {
        work: None,
        dialog: Mutex::new(None),
        cancel: Arc::new(AtomicBool::new(cancel)),
        timed_out: AtomicBool::new(false),
        deadline: Instant::now() + Duration::from_mins(1),
    }
}

fn dialog<'a>(spec: &'a ApprovalDialogSpec, state: &'a ApprovalDialogState) -> Dialog<'a> {
    Dialog {
        spec,
        state,
        shared: None,
        ui: DialogUiState::new(spec, false),
        started: Instant::now(),
        started_unix_ms: wire::unix_ms().unwrap(),
        shown_at: None,
    }
}

#[test]
fn enter_denies_by_default_and_nothing_approves_before_the_cooldown() {
    let spec = spec();
    let state = state(false);
    let mut dialog = dialog(&spec, &state);
    let approve = Some(ApprovalButtonKind::Approve);
    for input in [
        Input::ActivateFocused,
        Input::Press(approve),
        Input::Release(approve),
    ] {
        assert_eq!(dialog.handle(input), None);
    }
    dialog.ui.update_visible_elapsed_us(3_000_000);
    assert_eq!(dialog.handle(Input::ActivateFocused), Some(DENY));
}

#[test]
fn approval_needs_a_press_and_release_on_the_same_armed_button() {
    let spec = spec();
    let state = state(false);
    let mut dialog = dialog(&spec, &state);
    dialog.ui.update_visible_elapsed_us(3_000_000);
    let approve = Some(ApprovalButtonKind::Approve);
    assert_eq!(dialog.handle(Input::Release(approve)), None);
    dialog.handle(Input::Press(approve));
    assert_eq!(dialog.handle(Input::Release(None)), None);
    dialog.handle(Input::Press(Some(ApprovalButtonKind::Deny)));
    assert_eq!(dialog.handle(Input::Release(approve)), None);
    dialog.handle(Input::Press(approve));
    assert_eq!(dialog.handle(Input::Release(approve)), Some(APPROVE));
    assert_eq!(dialog.handle(Input::Close), Some(CLOSED));
}

#[test]
fn cooldown_starts_only_when_the_window_is_shown() {
    let spec = spec();
    let state = state(false);
    let mut dialog = dialog(&spec, &state);
    dialog.started = Instant::now().checked_sub(Duration::from_secs(10)).unwrap();
    dialog.advance_clock();
    assert!(!dialog.ui.is_button_enabled(ApprovalButtonKind::Approve));
    dialog.handle(Input::Shown);
    dialog.shown_at = Instant::now().checked_sub(Duration::from_secs(4));
    dialog.handle(Input::Shown);
    dialog.advance_clock();
    assert!(dialog.ui.is_button_enabled(ApprovalButtonKind::Approve));
}

#[test]
fn wall_clock_limits_a_request_that_slept_past_its_deadline() {
    let spec = spec();
    let state = state(false);
    let mut dialog = dialog(&spec, &state);
    assert!(!dialog.finished().unwrap());
    dialog.started_unix_ms -= 60_000;
    assert!(dialog.finished().unwrap());
    assert_eq!(
        state
            .result(true)
            .unwrap_err()
            .downcast_ref::<FailureKind>(),
        Some(&FailureKind::ApprovalTimedOut)
    );
}

#[test]
fn cancelled_request_closes_without_reading_input() {
    let spec = build_preview_spec(1);
    let state = state(true);
    assert!(dialog(&spec, &state).finished().unwrap());
}
