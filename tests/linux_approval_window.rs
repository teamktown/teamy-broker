//! Drives the real approval window on a disposable X server, with synthetic requests only.
//!
//! `xvfb-run -a -s "-noreset" cargo test --test linux_approval_window -- --ignored --test-threads=1`
#![cfg(target_os = "linux")]
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::thread;
use std::thread::JoinHandle;
use std::time::Duration;
use std::time::Instant;
use teamy_broker::platform::native_approval;
use teamy_broker::protocol::AcquireRequest;
use teamy_broker::protocol::Backend;
use teamy_broker::protocol::FailureKind;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::AtomEnum;
use x11rb::protocol::xproto::BUTTON_PRESS_EVENT;
use x11rb::protocol::xproto::BUTTON_RELEASE_EVENT;
use x11rb::protocol::xproto::ButtonPressEvent;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::xproto::EventMask;
use x11rb::protocol::xproto::InputFocus;
use x11rb::protocol::xproto::KEY_PRESS_EVENT;
use x11rb::protocol::xproto::KEY_RELEASE_EVENT;
use x11rb::protocol::xproto::MOTION_NOTIFY_EVENT;
use x11rb::protocol::xproto::Window;
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

const TITLE: &[u8] = b"teamy-broker item approval";
const KEY_RETURN: u32 = 0xff0d;
const KEY_TAB: u32 = 0xff09;
const KEY_ESCAPE: u32 = 0xff1b;
const APPROVE_COOLDOWN: Duration = Duration::from_millis(3300);

struct Request {
    cancel: Arc<AtomicBool>,
    result: JoinHandle<eyre::Result<bool>>,
}

impl Request {
    fn start(purpose: &str) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let request = AcquireRequest {
            account: "synthetic-account".into(),
            secret_ref: "op://Synthetic/item/token".into(),
            purpose: purpose.into(),
            requesting_app: "synthetic-consumer".into(),
            destination: "https://example.invalid".into(),
            backend: Backend::Memory,
        };
        let owned = Arc::clone(&cancel);
        let result = thread::spawn(move || native_approval::approve(&request, 4242, &owned));
        Self { cancel, result }
    }

    fn failure(self) -> FailureKind {
        *self
            .result
            .join()
            .unwrap()
            .unwrap_err()
            .downcast_ref()
            .unwrap()
    }
}

/// A second client that acts like the user's keyboard and mouse.
struct Desktop {
    connection: RustConnection,
    root: Window,
}

impl Desktop {
    fn open() -> Self {
        let (connection, screen) = x11rb::connect(None).expect("run this test with xvfb-run");
        let root = connection.setup().roots[screen].root;
        Self { connection, root }
    }

    fn approval_window(&self) -> Window {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let tree = self.connection.query_tree(self.root).unwrap();
            for window in tree.reply().unwrap().children {
                let title = self
                    .connection
                    .get_property(false, window, AtomEnum::WM_NAME, AtomEnum::STRING, 0, 64)
                    .unwrap()
                    .reply();
                if title.is_ok_and(|title| title.value == TITLE) {
                    // Without a window manager nothing else assigns the keyboard focus.
                    thread::sleep(Duration::from_millis(100));
                    self.connection
                        .set_input_focus(InputFocus::PARENT, window, x11rb::CURRENT_TIME)
                        .unwrap()
                        .check()
                        .unwrap();
                    return window;
                }
            }
            assert!(Instant::now() < deadline, "approval window did not appear");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn input(&self, kind: u8, detail: u8, x: i16, y: i16) {
        self.connection
            .xtest_fake_input(kind, detail, x11rb::CURRENT_TIME, self.root, x, y, 0)
            .unwrap()
            .check()
            .unwrap();
    }

    fn press(&self, keysym: u32) {
        let setup = self.connection.setup();
        let first = setup.min_keycode;
        let map = self
            .connection
            .get_keyboard_mapping(first, setup.max_keycode - first + 1)
            .unwrap()
            .reply()
            .unwrap();
        let index = map
            .keysyms
            .chunks(usize::from(map.keysyms_per_keycode))
            .position(|codes| codes[0] == keysym)
            .unwrap();
        let code = first + u8::try_from(index).unwrap();
        self.input(KEY_PRESS_EVENT, code, 0, 0);
        self.input(KEY_RELEASE_EVENT, code, 0, 0);
        thread::sleep(Duration::from_millis(80));
    }

    /// Click inside the button row, at a horizontal fraction of the window.
    fn click(&self, window: Window, numerator: i16, denominator: i16) {
        let area = self.geometry(window);
        let x = area.0 + area.2 / denominator * numerator;
        // The button row sits above the one-line footer.
        let y = area.1 + area.3 - 75;
        self.input(MOTION_NOTIFY_EVENT, 0, x, y);
        self.input(BUTTON_PRESS_EVENT, 1, x, y);
        self.input(BUTTON_RELEASE_EVENT, 1, x, y);
        thread::sleep(Duration::from_millis(80));
    }

    fn geometry(&self, window: Window) -> (i16, i16, i16, i16) {
        let area = self.connection.get_geometry(window).unwrap();
        let area = area.reply().unwrap();
        (
            area.x,
            area.y,
            i16::try_from(area.width).unwrap(),
            i16::try_from(area.height).unwrap(),
        )
    }

    /// Input that another program forges by sending events straight to the window.
    fn send_forged_click(&self, window: Window) {
        let area = self.geometry(window);
        let (x, y) = (area.2 / 4, area.3 - 75);
        for response_type in [BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT] {
            let event = ButtonPressEvent {
                response_type,
                detail: 1,
                sequence: 0,
                time: x11rb::CURRENT_TIME,
                root: self.root,
                event: window,
                child: x11rb::NONE,
                root_x: area.0 + x,
                root_y: area.1 + y,
                event_x: x,
                event_y: y,
                state: 0_u16.into(),
                same_screen: true,
            };
            self.connection
                .send_event(false, window, EventMask::NO_EVENT, event)
                .unwrap()
                .check()
                .unwrap();
        }
        thread::sleep(Duration::from_millis(80));
    }
}

#[test]
#[ignore = "opens the native approval window; run it with xvfb-run"]
fn a_deliberate_click_on_approve_approves_and_an_early_one_does_not() {
    let desktop = Desktop::open();
    let request = Request::start("synthetic approve click");
    let window = desktop.approval_window();
    desktop.click(window, 1, 4);
    assert!(
        !request.result.is_finished(),
        "cooldown must block approval"
    );
    thread::sleep(APPROVE_COOLDOWN);
    desktop.click(window, 1, 4);
    assert!(request.result.join().unwrap().unwrap());
}

#[test]
#[ignore = "opens the native approval window; run it with xvfb-run"]
fn deny_is_the_default_and_keyboard_approval_needs_a_deliberate_focus_change() {
    let desktop = Desktop::open();
    let request = Request::start("synthetic default key");
    desktop.approval_window();
    thread::sleep(APPROVE_COOLDOWN);
    desktop.press(KEY_RETURN);
    assert!(!request.result.join().unwrap().unwrap());

    let request = Request::start("synthetic keyboard approval");
    desktop.approval_window();
    thread::sleep(APPROVE_COOLDOWN);
    desktop.press(KEY_TAB);
    desktop.press(KEY_RETURN);
    assert!(request.result.join().unwrap().unwrap());
}

#[test]
#[ignore = "opens the native approval window; run it with xvfb-run"]
fn deny_click_and_escape_both_deny() {
    let desktop = Desktop::open();
    let request = Request::start("synthetic deny click");
    let window = desktop.approval_window();
    thread::sleep(Duration::from_millis(1300));
    desktop.click(window, 3, 4);
    assert!(!request.result.join().unwrap().unwrap());

    let request = Request::start("synthetic escape");
    desktop.approval_window();
    desktop.press(KEY_ESCAPE);
    assert!(!request.result.join().unwrap().unwrap());
}

#[test]
#[ignore = "opens the native approval window; run it with xvfb-run"]
fn forged_events_are_ignored_and_cancellation_closes_the_window() {
    let desktop = Desktop::open();
    let request = Request::start("synthetic forged click");
    let window = desktop.approval_window();
    thread::sleep(APPROVE_COOLDOWN);
    desktop.send_forged_click(window);
    assert!(
        !request.result.is_finished(),
        "forged input must not decide"
    );
    request.cancel.store(true, Ordering::SeqCst);
    assert_eq!(request.failure(), FailureKind::RequestCancelled);
}

#[test]
#[ignore = "opens the native approval window; run it with xvfb-run"]
fn a_destroyed_window_or_a_request_that_does_not_fit_is_unavailable_never_approved() {
    let desktop = Desktop::open();
    let request = Request::start("synthetic destroyed window");
    let window = desktop.approval_window();
    desktop
        .connection
        .destroy_window(window)
        .unwrap()
        .check()
        .unwrap();
    assert_eq!(request.failure(), FailureKind::ApprovalUnavailable);

    // Every escaped character takes several columns, so this does not fit on the default screen.
    let request = Request::start(&"\u{202e}".repeat(341));
    assert_eq!(request.failure(), FailureKind::ApprovalUnavailable);
}

#[test]
#[ignore = "waits for the full 60-second approval limit; run it with xvfb-run"]
fn an_unanswered_window_times_out() {
    let desktop = Desktop::open();
    let request = Request::start("synthetic timeout");
    desktop.approval_window();
    let started = Instant::now();
    assert_eq!(request.failure(), FailureKind::ApprovalTimedOut);
    assert!(started.elapsed() < Duration::from_secs(62));
}
