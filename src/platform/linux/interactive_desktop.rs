use super::user_setup::SetupError;
use std::env;
use std::os::unix::net::UnixStream;

/// Number of the X11 display on this machine that `DISPLAY` selects.
///
/// A display reached over the network, including SSH forwarding, is not the user's own desktop.
#[must_use]
pub fn local_display_number(display: &str) -> Option<u32> {
    let number = display
        .strip_prefix("unix:")
        .or_else(|| display.strip_prefix(':'))?;
    number
        .split_once('.')
        .map_or(number, |(number, _screen)| number)
        .parse()
        .ok()
}

/// Return true when an X11 or `XWayland` server on this machine accepts a connection.
#[must_use]
pub fn is_current_interactive_default() -> bool {
    env::var("DISPLAY")
        .ok()
        .and_then(|display| local_display_number(&display))
        .is_some_and(|number| UnixStream::connect(format!("/tmp/.X11-unix/X{number}")).is_ok())
}

/// Verify that approval dialogs can reach a desktop on this machine.
///
/// # Errors
/// Returns [`SetupError::NonInteractiveDesktop`] without a local graphical session.
pub fn ensure_interactive_desktop() -> eyre::Result<()> {
    eyre::ensure!(
        is_current_interactive_default(),
        SetupError::NonInteractiveDesktop
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_displays_on_this_machine_count_as_interactive() {
        for (display, expected) in [
            (":0", Some(0)),
            (":10.1", Some(10)),
            ("unix:3", Some(3)),
            ("localhost:10.0", None),
            ("desktop.example.invalid:0", None),
            ("", None),
            (":", None),
            (":../0", None),
        ] {
            assert_eq!(local_display_number(display), expected, "{display}");
        }
    }
}
