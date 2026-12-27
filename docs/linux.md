# Linux support

Linux covers one path so far: a **memory-only** broker with a local approval window and the 1Password CLI read. Everything else is refused with an error. There is no fallback to a weaker alternative.

```text
your app (SDK)                teamy-broker (your user)                     1Password
  acquire  ── Unix socket ──▶  approval window ── Approve ──▶  op read  ──▶  item field
           ◀── secret bytes ──  15-minute lease in memory   ◀── value ──
```

| Capability | Linux |
| --- | --- |
| `setup`, `start`, `serve`, `status`, `purge`, `stop`, `preview`, `config`, SDK autostart | Supported |
| `Backend::Memory` | Supported |
| `Backend::WindowsCredentialManager`, `Backend::WellKnownFile`, scheduled cleanup | Refused before anyone is asked to approve |
| System tray, start at sign-in | Not implemented; `serve` and `start` run without a tray |
| Phone pairing and phone approval | Not implemented; pairing fails |

## Build and run

Use a stable Rust toolchain and a C compiler. Run the broker from a terminal on your own desktop session.

```sh
cargo build --workspace --release
./target/release/teamy-broker setup
./target/release/teamy-broker start --no-tray
./target/release/teamy-broker preview --show-test-dialog   # a harmless test of the approval window
./target/release/teamy-broker status
./target/release/teamy-broker stop
```

`setup` runs `op --version` and `op account list` and reads no item. Pass `--op-executable FULL_PATH` to avoid resolving `op` through `PATH`.

## How each boundary is kept

| Property | Windows | Linux |
| --- | --- | --- |
| Only this user connects | Named pipe with a current-user DACL, remote clients rejected | Unix socket with mode 0600 in a 0700 directory under `XDG_RUNTIME_DIR`. The kernel's peer credentials must also match, on both ends |
| Client PID | Named pipe API | `SO_PEERCRED` |
| One broker per user | First pipe instance | Lock file held for the broker's lifetime. A socket left by a killed broker is replaced only under that lock |
| Approval | Win32 window | X11 window using the same dialog model: Deny has the focus, the cooldowns apply, and 60 seconds without an answer denies |
| No usable display | Request fails as unavailable | Same. `DISPLAY` must name a server on this machine, so forwarded SSH displays are refused |
| No inherited handles | `CreateProcessW` without inheritance | New session, null standard streams, and every other descriptor is closed when the daemon starts |

A missing `XDG_RUNTIME_DIR` falls back to `/run/user/UID`, never to `/tmp`. A directory that another user owns or can enter is refused.

The window draws request text as printable ASCII and escapes everything else, so bidirectional controls and lookalike letters are visible. Text is wrapped, never shortened. A request that does not fit on the screen is refused.

`serve` marks the broker process non-dumpable. That keeps leases out of core dumps and blocks debuggers run by the same user without extra privileges.

## Limits specific to Linux

- **Other programs on your X11 desktop:** any program connected to the same display can read the window and simulate real mouse and keyboard input. The broker ignores events that are marked as sent by another program, but it cannot recognize input injected through the XTEST extension. This is the same cooperative same-user boundary as on Windows.
- **Wayland:** the window needs XWayland. There is no native Wayland window.
- **Sleep:** the Linux monotonic clock stops while the machine sleeps. Expiry then depends on the wall clock, which every lease and approval check also uses. Setting the clock back during sleep could extend a lease.
- **Swap:** broker memory is not locked, so it can reach swap or a hibernation image.
- **Attention:** the window rings the display bell and sets the urgency hint. Whether it takes focus is up to the window manager.
- **Large displays:** the window uses the X server's bitmap fonts and does not scale.

## Tests

The suite needs a private runtime directory. The window tests need a disposable X server and are ignored by default.

```sh
cargo build --workspace --bins --examples --features extended_observability
cargo test --workspace --features extended_observability
xvfb-run -a -s "-noreset" cargo test --test linux_approval_window -- --ignored --test-threads=1
```

They use synthetic values only. Not yet exercised: a real 1Password account, a real desktop session with a window manager, and a physical high-density display.
