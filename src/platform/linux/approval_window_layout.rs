//! Pure geometry of the X11 approval window, independent of a display connection.
use super::approval_dialog_model::ApprovalButtonKind;
use super::approval_dialog_model::ApprovalDialogSpec;
use super::approval_dialog_model::BannerTone;
use super::approval_dialog_model::DialogUiState;
use super::approval_text;

const MARGIN: i32 = 24;
const GAP: i32 = 14;
const LINE_GAP: i32 = 4;
const BUTTON_PADDING: i32 = 12;
const PROGRESS_HEIGHT: i32 = 4;
const TEXT_COLUMNS: i32 = 76;
const LABEL_COLUMNS: i32 = 13;

/// Cell size of one fixed-width font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FontMetrics {
    pub width: i32,
    pub ascent: i32,
    pub descent: i32,
}

impl FontMetrics {
    const fn height(self) -> i32 {
        self.ascent + self.descent
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextFont {
    Heading,
    Body,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TextTone {
    Normal,
    Muted,
    Notice,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Area {
    const fn contains(self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.x + self.width && y >= self.y && y < self.y + self.height
    }
}

/// One line of text positioned by its baseline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TextLine {
    pub x: i32,
    pub baseline: i32,
    pub font: TextFont,
    pub tone: TextTone,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ButtonBox {
    pub kind: ApprovalButtonKind,
    pub area: Area,
    pub label: String,
    pub label_x: i32,
    pub baseline: i32,
}

/// Complete frame for one state of the approval window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WindowFrame {
    pub width: i32,
    pub height: i32,
    pub lines: Vec<TextLine>,
    pub progress: Area,
    pub progress_filled: i32,
    pub buttons: Vec<ButtonBox>,
}

struct Flow {
    y: i32,
    lines: Vec<TextLine>,
}

impl Flow {
    fn paragraph(
        &mut self,
        text: &str,
        x: i32,
        columns: i32,
        font: (TextFont, FontMetrics),
        tone: TextTone,
    ) {
        for text in approval_text::wrap(text, usize::try_from(columns).unwrap_or(1)) {
            self.lines.push(TextLine {
                x,
                baseline: self.y + font.1.ascent,
                font: font.0,
                tone,
                text,
            });
            self.y += font.1.height() + LINE_GAP;
        }
    }
}

impl WindowFrame {
    pub fn compute(
        spec: &ApprovalDialogSpec,
        ui: &DialogUiState,
        heading: FontMetrics,
        body: FontMetrics,
    ) -> Self {
        let inner = body.width * TEXT_COLUMNS;
        let width = inner + 2 * MARGIN;
        let heading_font = (TextFont::Heading, heading);
        let body_font = (TextFont::Body, body);
        let mut flow = Flow {
            y: MARGIN,
            lines: Vec::new(),
        };
        if let Some(notice) = &spec.mode_notice {
            let notice = approval_text::label(notice);
            flow.paragraph(&notice, MARGIN, TEXT_COLUMNS, body_font, TextTone::Notice);
            flow.y += GAP;
        }
        let headline = approval_text::visible(&spec.headline);
        let columns = inner / heading.width.max(1);
        flow.paragraph(&headline, MARGIN, columns, heading_font, TextTone::Normal);
        let subtitle = approval_text::label(&spec.subtitle);
        flow.paragraph(&subtitle, MARGIN, TEXT_COLUMNS, body_font, TextTone::Muted);
        flow.y += GAP;
        for row in &spec.rows {
            let top = flow.y;
            let value = approval_text::visible(&row.value);
            let value_x = MARGIN + LABEL_COLUMNS * body.width;
            let columns = TEXT_COLUMNS - LABEL_COLUMNS;
            flow.paragraph(&value, value_x, columns, body_font, TextTone::Normal);
            flow.lines.push(TextLine {
                x: MARGIN,
                baseline: top + body.ascent,
                font: TextFont::Body,
                tone: TextTone::Muted,
                text: approval_text::label(&row.label),
            });
        }
        flow.y += GAP;
        if let Some(banner) = &ui.status_banner {
            let tone = match banner.tone {
                BannerTone::Info => TextTone::Muted,
                BannerTone::Warning => TextTone::Notice,
                BannerTone::Error => TextTone::Error,
            };
            let text = approval_text::label(&banner.text);
            flow.paragraph(&text, MARGIN, TEXT_COLUMNS, body_font, tone);
            flow.y += GAP;
        }
        let countdown = format!("Denies automatically in {} s", ui.countdown_seconds());
        flow.paragraph(&countdown, MARGIN, TEXT_COLUMNS, body_font, TextTone::Muted);
        let progress = Area {
            x: MARGIN,
            y: flow.y,
            width: inner,
            height: PROGRESS_HEIGHT,
        };
        flow.y += PROGRESS_HEIGHT + GAP;
        let buttons = button_row(spec, ui, inner, flow.y, body);
        flow.y += body.height() + 2 * BUTTON_PADDING + GAP;
        let footer = approval_text::label(&spec.footer_note);
        flow.paragraph(&footer, MARGIN, TEXT_COLUMNS, body_font, TextTone::Muted);
        Self {
            width,
            height: flow.y + MARGIN - LINE_GAP,
            lines: flow.lines,
            progress,
            progress_filled: ui.progress_subpixel(inner).0,
            buttons,
        }
    }

    #[must_use]
    pub fn button_at(&self, x: i32, y: i32) -> Option<ApprovalButtonKind> {
        self.buttons
            .iter()
            .find(|button| button.area.contains(x, y))
            .map(|button| button.kind)
    }
}

fn button_row(
    spec: &ApprovalDialogSpec,
    ui: &DialogUiState,
    inner: i32,
    top: i32,
    body: FontMetrics,
) -> Vec<ButtonBox> {
    let width = (inner - GAP) / 2;
    [
        (ApprovalButtonKind::Approve, &spec.approve_label),
        (ApprovalButtonKind::Deny, &spec.deny_label),
    ]
    .into_iter()
    .zip([MARGIN, MARGIN + width + GAP])
    .map(|((kind, name), x)| {
        let mut label = approval_text::label(name);
        let arming = ui.button_arming_seconds(kind);
        if arming > 0 {
            label = format!("{label} ({arming})");
        }
        let label_width = i32::try_from(label.len()).unwrap_or(i32::MAX / 64) * body.width;
        ButtonBox {
            kind,
            area: Area {
                x,
                y: top,
                width,
                height: body.height() + 2 * BUTTON_PADDING,
            },
            label,
            label_x: x + (width - label_width).max(0) / 2,
            baseline: top + BUTTON_PADDING + body.ascent,
        }
    })
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::native_approval::build_credential_spec;
    use crate::protocol::AcquireRequest;
    use crate::protocol::Backend;

    const BODY: FontMetrics = FontMetrics {
        width: 9,
        ascent: 12,
        descent: 3,
    };
    const HEADING: FontMetrics = FontMetrics {
        width: 10,
        ascent: 16,
        descent: 4,
    };

    fn request(purpose: &str) -> AcquireRequest {
        AcquireRequest {
            account: "synthetic-account".into(),
            secret_ref: "op://Synthetic/item/token".into(),
            purpose: purpose.into(),
            requesting_app: "synthetic-consumer".into(),
            destination: "https://example.invalid".into(),
            backend: Backend::Memory,
        }
    }

    fn frame(purpose: &str) -> WindowFrame {
        let spec = build_credential_spec(&request(purpose), 4242, false, false, false);
        let ui = DialogUiState::new(&spec, false);
        WindowFrame::compute(&spec, &ui, HEADING, BODY)
    }

    #[test]
    fn every_decision_field_is_drawn_inside_the_window() {
        let frame = frame("synthetic integration test");
        for expected in [
            "Allow synthetic-consumer to read this secret?",
            "synthetic-consumer (PID 4242)",
            "op://Synthetic/item/token",
            "synthetic-account",
            "https://example.invalid",
            "synthetic integration test",
            "Memory",
            "Denies automatically in 60 s",
        ] {
            assert!(
                frame.lines.iter().any(|line| line.text == expected),
                "missing {expected}"
            );
        }
        for line in &frame.lines {
            let metrics = match line.font {
                TextFont::Heading => HEADING,
                TextFont::Body => BODY,
            };
            let width = i32::try_from(line.text.len()).unwrap() * metrics.width;
            assert!(line.x + width <= frame.width, "{line:?}");
            assert!(line.baseline + metrics.descent <= frame.height, "{line:?}");
        }
    }

    #[test]
    fn long_text_grows_the_window_instead_of_being_cut() {
        let long = "x".repeat(1024);
        let grown = frame(&long);
        assert!(grown.height > frame("short").height);
        let shown: usize = grown
            .lines
            .iter()
            .filter(|line| line.text.starts_with("xx"))
            .map(|line| line.text.len())
            .sum();
        assert_eq!(shown, 1024);
    }

    #[test]
    fn buttons_are_separate_and_show_their_cooldown() {
        let frame = frame("synthetic integration test");
        assert_eq!(frame.buttons[0].label, "Use desktop 1Password (3)");
        assert_eq!(frame.buttons[1].label, "Deny (1)");
        for button in &frame.buttons {
            let center = (
                button.area.x + button.area.width / 2,
                button.area.y + button.area.height / 2,
            );
            assert_eq!(frame.button_at(center.0, center.1), Some(button.kind));
        }
        assert_eq!(frame.button_at(0, 0), None);
        let gap = frame.buttons[0].area.x + frame.buttons[0].area.width;
        assert_eq!(frame.button_at(gap, frame.buttons[0].area.y), None);
    }
}
