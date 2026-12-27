//! Approval window for a local X11 or `XWayland` display.
//!
//! Consent rules (deny by default, cooldowns, the 60-second limit) come from the shared dialog
//! model. Without a usable display the request is reported unavailable, never approved.
use super::approval_dialog_model::APPROVE;
use super::approval_dialog_model::ApprovalButtonKind;
use super::approval_dialog_model::ApprovalDialogSpec;
use super::approval_dialog_model::CLOSED;
use super::approval_dialog_model::DENY;
use super::approval_dialog_model::DialogUiState;
use super::approval_dialog_model::FocusTarget;
use super::approval_dialog_model::TOTAL_TIMEOUT_MS;
use super::approval_dialog_model::TOTAL_TIMEOUT_US;
use super::approval_dialog_model::disposition;
use super::approval_dialog_state::ApprovalDialogState;
use super::approval_window::ApprovalWindow;
use super::approval_window::Input;
use crate::broker::preferences::APPROVAL_DIALOG_TIMEOUT_SECONDS;
use crate::broker::shared_preview::SharedPreview;
use crate::broker::work_guard::WorkGuard;
use crate::protocol::ApprovalPreviewDisposition;
use crate::protocol::ApprovalPreviewResult;
use crate::protocol::FailureKind;
use crate::protocol::wire;
use std::process;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::thread;
use std::time::Duration;
use std::time::Instant;

const POLL_INTERVAL: Duration = Duration::from_millis(25);
const UNAVAILABLE: i32 = -1;

#[expect(
    clippy::needless_pass_by_value,
    reason = "Shared callers hand over the same values as the Windows dialog takes"
)]
pub(crate) fn show_shared(
    spec: &ApprovalDialogSpec,
    pid: u32,
    cancel: &Arc<AtomicBool>,
    work: Option<WorkGuard>,
    preview: bool,
    shared: Option<Arc<SharedPreview>>,
) -> eyre::Result<ApprovalPreviewResult> {
    let started_unix_ms = wire::unix_ms()?;
    let started = Instant::now();
    let state = ApprovalDialogState {
        work,
        dialog: Mutex::new(None),
        cancel: Arc::clone(cancel),
        timed_out: AtomicBool::new(false),
        deadline: started + Duration::from_secs(APPROVAL_DIALOG_TIMEOUT_SECONDS),
    };
    let mut dialog = Dialog {
        spec,
        state: &state,
        shared: shared.as_deref(),
        // Desktop credential entry belongs to the phone flow, which Linux does not support.
        ui: DialogUiState::new(spec, false),
        started,
        started_unix_ms,
        shown_at: None,
    };
    let (selected, status) = match dialog.run() {
        Ok(selected) => (selected, 0),
        Err(_redacted) => {
            tracing::warn!("Approval window unavailable; the request is not approved");
            (DENY, UNAVAILABLE)
        }
    };
    state.destroyed();
    let validation = state.result(selected == APPROVE);
    let cancelled = validation.as_ref().is_err_and(|error| {
        error.downcast_ref::<FailureKind>() == Some(&FailureKind::RequestCancelled)
    });
    let (broker_executable, broker_sha256) = if preview {
        super::approval_preview_identity::executable()
    } else {
        (String::new(), None)
    };
    Ok(ApprovalPreviewResult {
        disposition: disposition(
            cancelled,
            validation.is_err() && !cancelled,
            status,
            selected,
        ),
        started_unix_ms,
        finished_unix_ms: wire::unix_ms()?,
        broker_pid: process::id(),
        connected_client_pid: pid,
        broker_executable,
        broker_sha256,
        task_dialog_hresult: status,
        selected_button: selected,
        startup_flags: 0,
        startup_show_window: 0,
        presentation: None,
        attention: None,
        events: Vec::new(),
    })
}

struct Dialog<'a> {
    spec: &'a ApprovalDialogSpec,
    state: &'a ApprovalDialogState,
    shared: Option<&'a SharedPreview>,
    ui: DialogUiState,
    started: Instant,
    started_unix_ms: u64,
    shown_at: Option<Instant>,
}

impl Dialog<'_> {
    fn run(&mut self) -> eyre::Result<i32> {
        let mut window = ApprovalWindow::open(self.spec, &self.ui)?;
        self.state.created();
        loop {
            // Cancellation and the deadline always precede any input queued meanwhile.
            if self.finished()? {
                return Ok(DENY);
            }
            self.advance_clock();
            while let Some(input) = window.next_input()? {
                if let Some(selected) = self.handle(input) {
                    return Ok(selected);
                }
            }
            window.draw(self.spec, &self.ui)?;
            thread::sleep(POLL_INTERVAL);
        }
    }

    fn finished(&self) -> eyre::Result<bool> {
        if self.shared.is_some_and(|shared| shared.outcome().is_some()) {
            return Ok(true);
        }
        // The monotonic clock stops while a Linux machine sleeps, so the wall clock also limits.
        let wall_ms = wire::unix_ms()?.saturating_sub(self.started_unix_ms);
        let monotonic_ms = u64::try_from(self.started.elapsed().as_millis())?;
        let elapsed = usize::try_from(wall_ms.max(monotonic_ms).min(TOTAL_TIMEOUT_MS))?;
        Ok(self.state.should_close(elapsed))
    }

    fn advance_clock(&mut self) {
        let micros =
            |since: Instant| u64::try_from(since.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.ui.remaining_us = TOTAL_TIMEOUT_US.saturating_sub(micros(self.started));
        self.ui
            .update_visible_elapsed_us(self.shown_at.map_or(0, micros));
        if let Some(shared) = self.shared {
            self.ui.sync_shared_feedback(shared);
        }
    }

    /// Apply one input and return the final selection once the window should close.
    fn handle(&mut self, input: Input) -> Option<i32> {
        match input {
            Input::Shown => {
                self.shown_at.get_or_insert_with(Instant::now);
            }
            Input::Close => return Some(CLOSED),
            Input::MoveFocus { reverse } => {
                self.ui.advance_focus(reverse);
            }
            Input::ActivateFocused => {
                if let FocusTarget::Button(kind) = self.ui.focused {
                    return self.activate(kind);
                }
            }
            Input::Hover(button) => self.ui.hovered = button,
            Input::Press(button) => {
                self.ui.pressed = button.filter(|kind| self.ui.is_button_enabled(*kind));
            }
            Input::Release(button) => {
                let pressed = self.ui.pressed.take();
                if let Some(kind) = pressed.filter(|kind| button == Some(*kind)) {
                    return self.activate(kind);
                }
            }
        }
        None
    }

    fn activate(&mut self, kind: ApprovalButtonKind) -> Option<i32> {
        if !self.ui.is_button_enabled(kind) {
            return None;
        }
        if let Some(shared) = self.shared {
            match kind {
                ApprovalButtonKind::Approve if shared.is_credential() => {
                    shared.request_provider();
                    self.ui.set_button_enabled(kind, false);
                    self.ui.sync_shared_feedback(shared);
                    return None;
                }
                ApprovalButtonKind::Approve => {
                    shared.resolve(ApprovalPreviewDisposition::ApprovedTest);
                }
                ApprovalButtonKind::Supply => return None,
                ApprovalButtonKind::Deny => {
                    shared.resolve(ApprovalPreviewDisposition::DeniedTest);
                }
            }
        }
        Some(kind.id())
    }
}

#[cfg(test)]
#[path = "approval_dialog_tests.rs"]
mod tests;
