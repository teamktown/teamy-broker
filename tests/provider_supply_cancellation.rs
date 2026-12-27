use std::env;
use std::env::consts::EXE_SUFFIX;
use std::fs;
use std::path::Path;
#[cfg(target_os = "linux")]
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
#[cfg(target_os = "linux")]
use std::thread;
use std::time::Duration;
use teamy_broker::broker::adapter::Adapter;
use teamy_broker::broker::credential_approvals;
use teamy_broker::broker::one_password::OnePassword;
use teamy_broker::broker::shared_preview::SharedPreviewHub;
use teamy_broker::protocol::AcquireRequest;
use teamy_broker::protocol::Backend;
use teamy_broker::protocol::credential_context::CredentialContext;
use tokio::time;
#[cfg(windows)]
use windows_sys::Win32::Foundation::CloseHandle;
#[cfg(windows)]
use windows_sys::Win32::Foundation::HANDLE;
#[cfg(windows)]
use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::OpenProcess;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::PROCESS_SYNCHRONIZE;
#[cfg(windows)]
use windows_sys::Win32::System::Threading::WaitForSingleObject;

/// Observes termination only for the PID emitted by our own synthetic child.
#[cfg(windows)]
struct OwnedChild(HANDLE);
#[cfg(windows)]
impl OwnedChild {
    fn observe(pid: u32) -> eyre::Result<Self> {
        // SAFETY: requests a wait-only handle and passes no pointers.
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        eyre::ensure!(
            !process.is_null(),
            "synthetic process observation unavailable"
        );
        Ok(Self(process))
    }

    fn has_ended_within_three_seconds(self) -> bool {
        // SAFETY: valid owned process observation handle, bounded wait for kill_on_drop.
        let wait = unsafe { WaitForSingleObject(self.0, 3000) };
        // SAFETY: closes only the observation handle opened above.
        unsafe { CloseHandle(self.0) };
        wait == WAIT_OBJECT_0
    }
}

/// Observes termination only for the PID emitted by our own synthetic child.
#[cfg(target_os = "linux")]
struct OwnedChild(PathBuf);
#[cfg(target_os = "linux")]
impl OwnedChild {
    fn observe(pid: u32) -> eyre::Result<Self> {
        let status = PathBuf::from(format!("/proc/{pid}/status"));
        eyre::ensure!(status.exists(), "synthetic process observation unavailable");
        Ok(Self(status))
    }

    fn has_ended_within_three_seconds(self) -> bool {
        (0..150).any(|_| {
            thread::sleep(Duration::from_millis(20));
            // A killed child stays listed as a zombie until the runtime collects it.
            fs::read_to_string(&self.0).map_or(true, |status| status.contains("State:\tZ"))
        })
    }
}

#[tokio::test]
async fn explicit_supply_terminates_the_owned_synthetic_op_child() -> eyre::Result<()> {
    let dir = env::temp_dir().join(format!("teamy-synthetic-provider-{}", uuid::Uuid::new_v4()));
    fs::create_dir(&dir)?;
    let marker = dir.join("synthetic-provider.pid");
    let exe = Path::new(env!("CARGO_BIN_EXE_teamy-broker"))
        .parent()
        .ok_or_else(|| eyre::eyre!("test path"))?
        .join(format!("examples/synthetic_op_wait{EXE_SUFFIX}"));
    eyre::ensure!(
        exe.is_file(),
        "build the offline synthetic_op_wait example before this test"
    );
    let request = AcquireRequest {
        account: marker.to_string_lossy().into_owned(),
        secret_ref: "op://Synthetic/Example/token".into(),
        requesting_app: "synthetic-discord".into(),
        purpose: "dummy-only process cancellation".into(),
        destination: "https://discord.invalid/dummy".into(),
        backend: Backend::Memory,
    };
    let hub = SharedPreviewHub::default();
    let shared = hub.begin_credential(
        Arc::new(AtomicBool::new(false)),
        CredentialContext {
            request: request.clone(),
            supply: true,
            connected_process_id: 1,
            provider_state: "idle".into(),
            synthetic_fixture: false,
        },
    )?;
    assert!(shared.request_provider());
    let running = Arc::clone(&shared);
    let task = tokio::spawn(async move {
        let adapter = OnePassword { executable: exe };
        credential_approvals::resolve(running, adapter.read(&request)).await
    });
    time::timeout(Duration::from_secs(3), async {
        while !marker.exists() {
            time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await?;
    let pid: u32 = fs::read_to_string(&marker)?.parse()?;
    let child = OwnedChild::observe(pid)?;
    assert!(shared.supply(zeroize::Zeroizing::new(
        b"synthetic-phone-fallback".to_vec()
    )));
    let bytes = time::timeout(Duration::from_secs(3), task).await???;
    assert_eq!(&*bytes, b"synthetic-phone-fallback");
    assert!(child.has_ended_within_three_seconds());
    fs::remove_file(marker)?;
    fs::remove_dir(dir)?;
    Ok(())
}
