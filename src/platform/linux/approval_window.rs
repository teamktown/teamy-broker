//! X11 window that draws one approval frame and reports the user's input.
use super::approval_dialog_model::ApprovalButtonKind;
use super::approval_dialog_model::ApprovalDialogSpec;
use super::approval_dialog_model::DialogUiState;
use super::approval_dialog_model::FocusTarget;
use super::approval_text;
use super::approval_window_layout::Area;
use super::approval_window_layout::ButtonBox;
use super::approval_window_layout::FontMetrics;
use super::approval_window_layout::TextFont;
use super::approval_window_layout::TextTone;
use super::approval_window_layout::WindowFrame;
use super::interactive_desktop;
use x11rb::COPY_DEPTH_FROM_PARENT;
use x11rb::COPY_FROM_PARENT;
use x11rb::connection::Connection;
use x11rb::properties::WmHints;
use x11rb::properties::WmSizeHints;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::AtomEnum;
use x11rb::protocol::xproto::ChangeGCAux;
use x11rb::protocol::xproto::ConfigureWindowAux;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::protocol::xproto::CreateGCAux;
use x11rb::protocol::xproto::CreateWindowAux;
use x11rb::protocol::xproto::EventMask;
use x11rb::protocol::xproto::Font;
use x11rb::protocol::xproto::Gcontext;
use x11rb::protocol::xproto::Pixmap;
use x11rb::protocol::xproto::PropMode;
use x11rb::protocol::xproto::Rectangle;
use x11rb::protocol::xproto::Screen;
use x11rb::protocol::xproto::Window;
use x11rb::protocol::xproto::WindowClass;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        WM_PROTOCOLS,
        WM_DELETE_WINDOW,
        _NET_WM_NAME,
        _NET_WM_STATE,
        _NET_WM_STATE_ABOVE,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DIALOG,
        UTF8_STRING,
    }
}

/// Fixed-width core fonts, best first. Every X server has the last one built in.
const HEADING_FONTS: [&[u8]; 4] = [b"10x20", b"9x15bold", b"9x15", b"fixed"];
const BODY_FONTS: [&[u8]; 3] = [b"9x15", b"8x13", b"fixed"];

const KEY_TAB: u32 = 0xff09;
const KEY_BACK_TAB: u32 = 0xfe20;
const KEY_RETURN: u32 = 0xff0d;
const KEY_KEYPAD_ENTER: u32 = 0xff8d;
const KEY_ESCAPE: u32 = 0xff1b;
const KEY_LEFT: u32 = 0xff51;
const KEY_RIGHT: u32 = 0xff53;
const KEY_SPACE: u32 = 0x20;
const SHIFT_MASK: u16 = 1;
const PRIMARY_BUTTON: u8 = 1;

/// User input after display coordinates and key codes are resolved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Input {
    Shown,
    Close,
    MoveFocus { reverse: bool },
    ActivateFocused,
    Hover(Option<ApprovalButtonKind>),
    Press(Option<ApprovalButtonKind>),
    Release(Option<ApprovalButtonKind>),
}

#[derive(Debug, Clone, Copy)]
struct Palette {
    background: u32,
    text: u32,
    muted: u32,
    notice: u32,
    error: u32,
    track: u32,
    accent: u32,
    button: u32,
    button_active: u32,
}

/// Key state needed to tell a fresh press from the server's automatic repeat.
#[derive(Debug, Default)]
struct KeyRepeat {
    released: Option<(u8, u32)>,
}

impl KeyRepeat {
    fn release(&mut self, keycode: u8, time: u32) {
        self.released = Some((keycode, time));
    }

    /// Automatic repeat reports a release and a press of the same key at the same instant.
    fn is_repeat(&mut self, keycode: u8, time: u32) -> bool {
        self.released.take() == Some((keycode, time))
    }
}

pub(super) struct ApprovalWindow {
    connection: RustConnection,
    atoms: Atoms,
    window: Window,
    buffer: Pixmap,
    context: Gcontext,
    fonts: [(Font, FontMetrics); 2],
    palette: Palette,
    keysyms: Vec<u32>,
    keysyms_per_code: usize,
    first_keycode: u8,
    repeat: KeyRepeat,
    frame: WindowFrame,
    screen_height: i32,
    drawn: Option<(WindowFrame, UiMarks)>,
}

/// Parts of the state that change colors without changing the frame's geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UiMarks {
    focused: FocusTarget,
    hovered: Option<ApprovalButtonKind>,
    pressed: Option<ApprovalButtonKind>,
    enabled: [bool; 2],
}

impl UiMarks {
    const fn new(ui: &DialogUiState) -> Self {
        Self {
            focused: ui.focused,
            hovered: ui.hovered,
            pressed: ui.pressed,
            enabled: [
                ui.is_button_enabled(ApprovalButtonKind::Approve),
                ui.is_button_enabled(ApprovalButtonKind::Deny),
            ],
        }
    }
}

impl ApprovalWindow {
    /// Show the window on this machine's display.
    ///
    /// Fails if no local display accepts it or if the whole request does not fit on the screen.
    pub fn open(spec: &ApprovalDialogSpec, ui: &DialogUiState) -> eyre::Result<Self> {
        interactive_desktop::ensure_interactive_desktop()?;
        let (connection, screen_index) = x11rb::connect(None)?;
        let screen = connection
            .setup()
            .roots
            .get(screen_index)
            .cloned()
            .ok_or_else(|| eyre::eyre!("display has no screen"))?;
        let atoms = Atoms::new(&connection)?.reply()?;
        let fonts = [
            open_font(&connection, &HEADING_FONTS)?,
            open_font(&connection, &BODY_FONTS)?,
        ];
        let frame = WindowFrame::compute(spec, ui, fonts[0].1, fonts[1].1);
        require_fit(&frame, &screen)?;
        let palette = allocate_palette(&connection, &screen)?;
        let window = create_window(&connection, &screen, &atoms, spec, &frame, palette)?;
        let buffer = connection.generate_id()?;
        connection
            .create_pixmap(
                screen.root_depth,
                buffer,
                window,
                pixels(frame.width),
                screen.height_in_pixels,
            )?
            .check()?;
        let context = connection.generate_id()?;
        connection
            .create_gc(context, window, &CreateGCAux::new().graphics_exposures(0))?
            .check()?;
        let setup = connection.setup();
        let first_keycode = setup.min_keycode;
        let count = setup.max_keycode - setup.min_keycode + 1;
        let mapping = connection
            .get_keyboard_mapping(first_keycode, count)?
            .reply()?;
        connection.map_window(window)?.check()?;
        connection.bell(0)?.check()?;
        Ok(Self {
            atoms,
            window,
            buffer,
            context,
            fonts,
            palette,
            keysyms_per_code: usize::from(mapping.keysyms_per_keycode),
            keysyms: mapping.keysyms,
            first_keycode,
            repeat: KeyRepeat::default(),
            frame,
            screen_height: i32::from(screen.height_in_pixels),
            drawn: None,
            connection,
        })
    }

    /// Return the next queued input without waiting.
    pub fn next_input(&mut self) -> eyre::Result<Option<Input>> {
        while let Some(event) = self.connection.poll_for_event()? {
            // Another client can send forged input events. Only a close request arrives that way.
            if event.sent_event() && !matches!(event, Event::ClientMessage(_)) {
                continue;
            }
            if let Some(input) = self.translate(&event)? {
                return Ok(Some(input));
            }
        }
        Ok(None)
    }

    fn translate(&mut self, event: &Event) -> eyre::Result<Option<Input>> {
        Ok(match event {
            Event::Expose(_) => {
                self.drawn = None;
                Some(Input::Shown)
            }
            Event::ClientMessage(message)
                if message.window == self.window
                    && message.type_ == self.atoms.WM_PROTOCOLS
                    && message.data.as_data32()[0] == self.atoms.WM_DELETE_WINDOW =>
            {
                Some(Input::Close)
            }
            Event::DestroyNotify(_) => return Err(eyre::eyre!("approval window destroyed")),
            Event::Error(_) => {
                return Err(eyre::eyre!("display rejected the approval window"));
            }
            Event::MotionNotify(motion) => {
                Some(Input::Hover(self.button_at(motion.event_x, motion.event_y)))
            }
            Event::ButtonPress(press) if press.detail == PRIMARY_BUTTON => {
                Some(Input::Press(self.button_at(press.event_x, press.event_y)))
            }
            Event::ButtonRelease(release) if release.detail == PRIMARY_BUTTON => Some(
                Input::Release(self.button_at(release.event_x, release.event_y)),
            ),
            Event::KeyRelease(key) => {
                self.repeat.release(key.detail, key.time);
                None
            }
            Event::KeyPress(key) => {
                let repeat = self.repeat.is_repeat(key.detail, key.time);
                key_input(
                    self.keysym(key.detail),
                    u16::from(key.state) & SHIFT_MASK != 0,
                    repeat,
                )
            }
            _ => None,
        })
    }

    fn button_at(&self, x: i16, y: i16) -> Option<ApprovalButtonKind> {
        self.frame.button_at(i32::from(x), i32::from(y))
    }

    fn keysym(&self, keycode: u8) -> u32 {
        usize::from(keycode)
            .checked_sub(usize::from(self.first_keycode))
            .and_then(|index| self.keysyms.get(index * self.keysyms_per_code))
            .copied()
            .unwrap_or(0)
    }

    /// Redraw only when something visible changed.
    pub fn draw(&mut self, spec: &ApprovalDialogSpec, ui: &DialogUiState) -> eyre::Result<()> {
        let frame = WindowFrame::compute(spec, ui, self.fonts[0].1, self.fonts[1].1);
        let marks = UiMarks::new(ui);
        if self
            .drawn
            .as_ref()
            .is_some_and(|drawn| drawn.0 == frame && drawn.1 == marks)
        {
            return Ok(());
        }
        if frame.height != self.frame.height {
            eyre::ensure!(
                frame.height <= self.screen_height,
                "approval request does not fit on the screen"
            );
            size_hints(&frame).set_normal_hints(&self.connection, self.window)?;
            self.connection.configure_window(
                self.window,
                &ConfigureWindowAux::new().height(u32::from(pixels(frame.height))),
            )?;
        }
        let whole = Area {
            x: 0,
            y: 0,
            width: frame.width,
            height: frame.height,
        };
        self.fill(whole, self.palette.background)?;
        for line in &frame.lines {
            let color = match line.tone {
                TextTone::Normal => self.palette.text,
                TextTone::Muted => self.palette.muted,
                TextTone::Notice => self.palette.notice,
                TextTone::Error => self.palette.error,
            };
            let background = self.palette.background;
            self.text(
                line.x,
                line.baseline,
                line.font,
                &line.text,
                color,
                background,
            )?;
        }
        self.fill(frame.progress, self.palette.track)?;
        let filled = Area {
            width: frame.progress_filled,
            ..frame.progress
        };
        self.fill(filled, self.palette.accent)?;
        for button in &frame.buttons {
            self.button(button, ui)?;
        }
        self.connection.copy_area(
            self.buffer,
            self.window,
            self.context,
            0,
            0,
            0,
            0,
            pixels(frame.width),
            pixels(frame.height),
        )?;
        self.connection.flush()?;
        self.frame.clone_from(&frame);
        self.drawn = Some((frame, marks));
        Ok(())
    }

    fn button(&self, button: &ButtonBox, ui: &DialogUiState) -> eyre::Result<()> {
        let enabled = ui.is_button_enabled(button.kind);
        let active =
            enabled && (ui.hovered == Some(button.kind) || ui.pressed == Some(button.kind));
        let background = if active {
            self.palette.button_active
        } else {
            self.palette.button
        };
        let focused = ui.focused == FocusTarget::Button(button.kind);
        let border = if focused { 3 } else { 1 };
        let outline = if focused {
            self.palette.accent
        } else {
            self.palette.track
        };
        self.fill(button.area, outline)?;
        let inside = Area {
            x: button.area.x + border,
            y: button.area.y + border,
            width: button.area.width - 2 * border,
            height: button.area.height - 2 * border,
        };
        self.fill(inside, background)?;
        let color = if enabled {
            self.palette.text
        } else {
            self.palette.muted
        };
        self.text(
            button.label_x,
            button.baseline,
            TextFont::Body,
            &button.label,
            color,
            background,
        )
    }

    fn fill(&self, area: Area, color: u32) -> eyre::Result<()> {
        if area.width <= 0 || area.height <= 0 {
            return Ok(());
        }
        self.connection
            .change_gc(self.context, &ChangeGCAux::new().foreground(color))?;
        self.connection.poly_fill_rectangle(
            self.buffer,
            self.context,
            &[Rectangle {
                x: coordinate(area.x),
                y: coordinate(area.y),
                width: pixels(area.width),
                height: pixels(area.height),
            }],
        )?;
        Ok(())
    }

    fn text(
        &self,
        x: i32,
        baseline: i32,
        font: TextFont,
        text: &str,
        color: u32,
        background: u32,
    ) -> eyre::Result<()> {
        let (font, metrics) = match font {
            TextFont::Heading => self.fonts[0],
            TextFont::Body => self.fonts[1],
        };
        self.connection.change_gc(
            self.context,
            &ChangeGCAux::new()
                .foreground(color)
                .background(background)
                .font(font),
        )?;
        // One request carries at most 255 characters.
        let mut x = x;
        for part in text.as_bytes().chunks(255) {
            self.connection.image_text8(
                self.buffer,
                self.context,
                coordinate(x),
                coordinate(baseline),
                part,
            )?;
            x += i32::try_from(part.len())? * metrics.width;
        }
        Ok(())
    }
}

fn key_input(keysym: u32, shift: bool, repeat: bool) -> Option<Input> {
    match keysym {
        KEY_ESCAPE => Some(Input::Close),
        KEY_TAB => Some(Input::MoveFocus { reverse: shift }),
        KEY_BACK_TAB | KEY_LEFT => Some(Input::MoveFocus { reverse: true }),
        KEY_RIGHT => Some(Input::MoveFocus { reverse: false }),
        KEY_RETURN | KEY_KEYPAD_ENTER | KEY_SPACE if !repeat => Some(Input::ActivateFocused),
        _ => None,
    }
}

fn require_fit(frame: &WindowFrame, screen: &Screen) -> eyre::Result<()> {
    eyre::ensure!(
        frame.width <= i32::from(screen.width_in_pixels)
            && frame.height <= i32::from(screen.height_in_pixels),
        "approval request does not fit on the screen"
    );
    Ok(())
}

fn open_font(connection: &RustConnection, names: &[&[u8]]) -> eyre::Result<(Font, FontMetrics)> {
    for name in names {
        let font = connection.generate_id()?;
        if connection.open_font(font, name)?.check().is_err() {
            continue;
        }
        let info = connection.query_font(font)?.reply()?;
        // Wrapping counts characters, so a proportional font could overflow the window.
        if info.min_bounds.character_width == info.max_bounds.character_width
            && info.max_bounds.character_width > 0
        {
            let metrics = FontMetrics {
                width: i32::from(info.max_bounds.character_width),
                ascent: i32::from(info.font_ascent),
                descent: i32::from(info.font_descent),
            };
            return Ok((font, metrics));
        }
        connection.close_font(font)?;
    }
    Err(eyre::eyre!("display has no fixed-width font"))
}

fn allocate_palette(connection: &RustConnection, screen: &Screen) -> eyre::Result<Palette> {
    let color = |red: u8, green: u8, blue: u8| -> eyre::Result<u32> {
        let wide = |channel: u8| u16::from(channel) * 257;
        Ok(connection
            .alloc_color(screen.default_colormap, wide(red), wide(green), wide(blue))?
            .reply()?
            .pixel)
    };
    Ok(Palette {
        background: color(0xfa, 0xfa, 0xfa)?,
        text: color(0x1a, 0x1a, 0x1a)?,
        muted: color(0x5c, 0x5c, 0x5c)?,
        notice: color(0x8a, 0x4b, 0x00)?,
        error: color(0xb0, 0x1e, 0x1e)?,
        track: color(0xb8, 0xb8, 0xb8)?,
        accent: color(0x1f, 0x5f, 0xbf)?,
        button: color(0xec, 0xec, 0xec)?,
        button_active: color(0xd4, 0xe3, 0xf7)?,
    })
}

fn size_hints(frame: &WindowFrame) -> WmSizeHints {
    WmSizeHints {
        min_size: Some((frame.width, frame.height)),
        max_size: Some((frame.width, frame.height)),
        ..WmSizeHints::new()
    }
}

fn create_window(
    connection: &RustConnection,
    screen: &Screen,
    atoms: &Atoms,
    spec: &ApprovalDialogSpec,
    frame: &WindowFrame,
    palette: Palette,
) -> eyre::Result<Window> {
    let window = connection.generate_id()?;
    let centered = |outer: u16, inner: i32| coordinate((i32::from(outer) - inner) / 2);
    connection
        .create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            screen.root,
            centered(screen.width_in_pixels, frame.width),
            centered(screen.height_in_pixels, frame.height),
            pixels(frame.width),
            pixels(frame.height),
            0,
            WindowClass::INPUT_OUTPUT,
            COPY_FROM_PARENT,
            &CreateWindowAux::new()
                .background_pixel(palette.background)
                .event_mask(
                    EventMask::EXPOSURE
                        | EventMask::STRUCTURE_NOTIFY
                        | EventMask::KEY_PRESS
                        | EventMask::KEY_RELEASE
                        | EventMask::BUTTON_PRESS
                        | EventMask::BUTTON_RELEASE
                        | EventMask::POINTER_MOTION,
                ),
        )?
        .check()?;
    let title = approval_text::label(&spec.window_title);
    for (property, kind) in [
        (u32::from(AtomEnum::WM_NAME), u32::from(AtomEnum::STRING)),
        (atoms._NET_WM_NAME, atoms.UTF8_STRING),
    ] {
        connection.change_property8(PropMode::REPLACE, window, property, kind, title.as_bytes())?;
    }
    connection.change_property8(
        PropMode::REPLACE,
        window,
        AtomEnum::WM_CLASS,
        AtomEnum::STRING,
        b"teamy-broker\0teamy-broker\0",
    )?;
    for (property, value) in [
        (atoms.WM_PROTOCOLS, atoms.WM_DELETE_WINDOW),
        (atoms._NET_WM_WINDOW_TYPE, atoms._NET_WM_WINDOW_TYPE_DIALOG),
        (atoms._NET_WM_STATE, atoms._NET_WM_STATE_ABOVE),
    ] {
        connection.change_property32(
            PropMode::REPLACE,
            window,
            property,
            AtomEnum::ATOM,
            &[value],
        )?;
    }
    size_hints(frame).set_normal_hints(connection, window)?;
    let hints = WmHints {
        input: Some(true),
        urgent: true,
        ..WmHints::new()
    };
    hints.set(connection, window)?;
    Ok(window)
}

/// Frame sizes are bounded by the 16-bit screen size before they reach the display.
fn pixels(value: i32) -> u16 {
    u16::try_from(value.max(0)).unwrap_or(u16::MAX)
}

fn coordinate(value: i32) -> i16 {
    i16::try_from(value).unwrap_or(i16::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_key_cannot_approve_and_escape_always_closes() {
        let mut keys = KeyRepeat::default();
        assert!(!keys.is_repeat(36, 100));
        keys.release(36, 140);
        assert!(keys.is_repeat(36, 140), "same instant is automatic repeat");
        keys.release(36, 170);
        assert!(!keys.is_repeat(36, 260), "a later press is deliberate");
        assert_eq!(key_input(KEY_RETURN, false, true), None);
        assert_eq!(key_input(KEY_SPACE, false, true), None);
        assert_eq!(
            key_input(KEY_RETURN, false, false),
            Some(Input::ActivateFocused)
        );
        assert_eq!(key_input(KEY_ESCAPE, false, true), Some(Input::Close));
        assert_eq!(key_input(u32::from(b'y'), false, false), None);
    }
}
