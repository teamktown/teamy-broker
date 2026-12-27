use rustix::process::geteuid;
use std::env;
use std::fs;
use std::os::unix::fs::MetadataExt;
use std::path::Path;
use std::path::PathBuf;

const ENDPOINT_NAME: &str = "teamy-broker-v1";
const PRIVATE_MODE_MASK: u32 = 0o077;

/// Stable identity of the current effective user, the Linux counterpart of a Windows SID.
/// # Errors
///
/// Never fails on Linux; the signature matches the other platforms.
pub fn sid() -> eyre::Result<String> {
    Ok(format!("uid:{}", geteuid().as_raw()))
}

/// Socket path of the current user's resident broker.
/// # Errors
///
/// Returns an error if the user has no private runtime directory.
pub fn endpoint() -> eyre::Result<String> {
    endpoint_path(ENDPOINT_NAME)
}

/// Endpoint for one isolated test or synthetic fixture, never the resident broker's own endpoint.
/// # Errors
///
/// Returns an error if the platform's private endpoint location is unavailable.
pub fn isolated_endpoint(name: &str) -> eyre::Result<String> {
    eyre::ensure!(
        !name.is_empty()
            && name != ENDPOINT_NAME
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-'),
        "invalid isolated endpoint name"
    );
    endpoint_path(name)
}

fn endpoint_path(name: &str) -> eyre::Result<String> {
    runtime_directory()?
        .join("teamy-broker")
        .join(name)
        .into_os_string()
        .into_string()
        .map_err(|_redacted| eyre::eyre!("private runtime directory unavailable"))
}

/// Per-login directory that only this user can enter. There is no shared `/tmp` fallback.
fn runtime_directory() -> eyre::Result<PathBuf> {
    let path = env::var_os("XDG_RUNTIME_DIR")
        .filter(|value| !value.is_empty())
        .map_or_else(
            || PathBuf::from(format!("/run/user/{}", geteuid().as_raw())),
            PathBuf::from,
        );
    require_private_directory(&path)?;
    Ok(path)
}

/// Reject a directory that another user owns or can enter, and any symbolic link in its place.
pub(crate) fn require_private_directory(path: &Path) -> eyre::Result<()> {
    let private = path.is_absolute()
        && fs::symlink_metadata(path).is_ok_and(|metadata| {
            metadata.is_dir()
                && metadata.uid() == geteuid().as_raw()
                && metadata.mode() & PRIVATE_MODE_MASK == 0
        });
    eyre::ensure!(private, "private runtime directory unavailable");
    Ok(())
}

/// # Errors
///
/// Returns an error if the user's data directory cannot be resolved.
pub fn lease_root() -> eyre::Result<PathBuf> {
    let local = directories_next::BaseDirs::new()
        .ok_or_else(|| eyre::eyre!("user directories unavailable"))?;
    Ok(local.data_local_dir().join("teamy-broker").join("leases"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::fs::symlink;
    use uuid::Uuid;

    #[test]
    fn only_a_private_directory_owned_by_this_user_is_accepted() {
        let root = env::temp_dir().join(format!("teamy-private-dir-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        for (mode, accepted) in [
            (0o700, true),
            (0o750, false),
            (0o701, false),
            (0o777, false),
        ] {
            fs::set_permissions(&root, fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(
                require_private_directory(&root).is_ok(),
                accepted,
                "{mode:o}"
            );
        }
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let link = root.join("link");
        symlink(&root, &link).unwrap();
        let _ = require_private_directory(&link).unwrap_err();
        let _ = require_private_directory(Path::new("relative")).unwrap_err();
        let _ = require_private_directory(&root.join("missing")).unwrap_err();
        fs::remove_file(link).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn isolated_names_cannot_leave_the_directory_or_claim_the_resident_endpoint() {
        for name in ["", "../escape", "a/b", ENDPOINT_NAME] {
            assert_eq!(
                isolated_endpoint(name).unwrap_err().to_string(),
                "invalid isolated endpoint name"
            );
        }
    }
}
