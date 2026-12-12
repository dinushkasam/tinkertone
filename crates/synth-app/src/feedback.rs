//! Help → Send feedback… (beta design §5.2): a sheet with a message and an optional email
//! address, sent to the site with the app's version and the OS. Feedback is kept in the
//! outbox first, so one that can't be sent now goes at the next launch.

use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui::{Button, Context, Id, Modal, RichText, TextEdit, vec2};
use egui_material_icons::icons::ICON_FEEDBACK;

use crate::actions::{self, Availability};
use crate::report::{self, MAX_BYTES, Outbox, Outcome, Parcel, Report};
use crate::{start, theme};

/// The sheet's widest.
const SHEET_WIDTH: f32 = 560.0;
/// The longest message and email address taken, in characters.
const MESSAGE_LIMIT: usize = 10_000;
const EMAIL_LIMIT: usize = 254;

/// The sheet, and the feedback written so far: a draft stays until it is sent.
#[derive(Default)]
pub struct FeedbackSheet {
    open: bool,
    message: String,
    email: String,
    state: State,
    /// The message field takes the focus once the sheet opens.
    focus: bool,
    /// How many of the oldest messages waiting in the outbox the last Send deleted to
    /// make room.
    dropped: usize,
}

#[derive(Default)]
enum State {
    /// Writing, with what became of the last try if the site refused it.
    #[default]
    Writing,
    Refused(Outcome),
    Sending(Receiver<Outcome>),
    Done(Outcome),
}

impl FeedbackSheet {
    pub fn open(&mut self) {
        self.open = true;
        self.focus = true;
    }

    pub fn is_open(&self) -> bool {
        self.open
    }

    /// Whether the feedback can be sent, and if not, why.
    fn sendable(&self) -> Availability {
        if self.message.trim().is_empty() {
            return Err("Write a message first");
        }
        let email = self.email.trim();
        let mut parts = email.split('@');
        let valid = |part: Option<&str>| {
            part.is_some_and(|p| !p.is_empty() && !p.contains(char::is_whitespace))
        };
        if !email.is_empty()
            && !(valid(parts.next()) && valid(parts.next()) && parts.next().is_none())
        {
            return Err("That isn't an email address");
        }
        if Report::feedback(&self.message, &self.email).json().len() > MAX_BYTES {
            return Err("The message is too long to send. Make it shorter.");
        }
        Ok(())
    }

    /// Shows the sheet while it is open. Send keeps the feedback in `outbox` and sends it
    /// to `endpoint` on a thread of its own.
    pub fn show(&mut self, ctx: &Context, outbox: &Outbox, endpoint: Option<&str>) {
        if let State::Sending(outcome) = &self.state {
            let outcome = match outcome.try_recv() {
                Ok(outcome) => Some(outcome),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Outcome::Kept),
            };
            match outcome {
                Some(refused @ Outcome::Refused { .. }) => self.state = State::Refused(refused),
                Some(outcome) => {
                    self.message.clear();
                    self.email.clear();
                    self.state = State::Done(outcome);
                }
                None => {}
            }
        }
        if !self.open {
            return;
        }
        let visuals = ctx.global_style().visuals.clone();
        let p = theme::palette(&visuals);
        let width =
            (ctx.content_rect().width() - 2.0 * (start::MARGIN + start::PAD)).min(SHEET_WIDTH);
        let sendable = self.sendable();
        let mut send = false;
        let mut close = false;
        let modal = Modal::new(Id::unique("feedback sheet"))
            .backdrop_color(start::scrim(&p, visuals.dark_mode))
            .frame(start::sheet_frame(&p, &visuals))
            .show(ctx, |ui| {
                ui.set_width(width);
                let line = "What works, what doesn't, what you'd like: it goes to the app's \
                            developers.";
                let help = "Closes this without sending. What you wrote stays until you send \
                            it, while the app runs.";
                close = start::header(ui, &p, ICON_FEEDBACK, "Send feedback", line, help);
                ui.add_space(16.0);
                let size = vec2(112.0, theme::CONTROL_HEIGHT + 4.0);
                if let State::Done(outcome) = &self.state {
                    ui.label(outcome.text());
                    if self.dropped > 0 {
                        ui.add_space(8.0);
                        let dropped = format!(
                            "{} messages were already waiting to be sent, the most kept, so \
                             the oldest was deleted to make room.",
                            report::LIMIT
                        );
                        ui.colored_label(ui.visuals().warn_fg_color, dropped);
                    }
                    ui.add_space(16.0);
                    let button = ui.add(Button::new("Done").min_size(size));
                    close |= actions::describe(button, "Done", "Closes this.", Ok(())).clicked();
                    return;
                }
                let writing = !matches!(self.state, State::Sending(_));
                ui.add_enabled_ui(writing, |ui| {
                    let label = ui.label("Message");
                    let field = TextEdit::multiline(&mut self.message)
                        .char_limit(MESSAGE_LIMIT)
                        .desired_rows(8)
                        .desired_width(f32::INFINITY);
                    let field = ui.add(field).labelled_by(label.id);
                    if std::mem::take(&mut self.focus) {
                        field.request_focus();
                    }
                    let help = "What you'd like to tell the developers.";
                    actions::describe(field, "Message", help, Ok(()));
                    ui.add_space(8.0);
                    let label = ui.label("Email address");
                    let field = TextEdit::singleline(&mut self.email)
                        .char_limit(EMAIL_LIMIT)
                        .hint_text("Only if you'd like an answer")
                        .desired_width(f32::INFINITY);
                    let field = ui.add(field).labelled_by(label.id);
                    let help = "Optional. Only for an answer; it's sent with the message.";
                    actions::describe(field, "Email address", help, Ok(()));
                });
                ui.add_space(8.0);
                let besides = format!(
                    "Sent with it: the app's version, {}, and your system, {}. Nothing else, \
                     no song and no file.",
                    env!("CARGO_PKG_VERSION"),
                    report::os()
                );
                ui.label(RichText::new(besides).color(p.muted));
                if let State::Refused(outcome) = &self.state {
                    ui.add_space(8.0);
                    ui.colored_label(ui.visuals().warn_fg_color, outcome.text());
                }
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if writing {
                        let button =
                            ui.add_enabled(sendable.is_ok(), Button::new("Send").min_size(size));
                        let help = "Sends the message, and your email address if you gave one.";
                        send = actions::describe(button, "Send", help, sendable).clicked();
                    } else {
                        ui.spinner();
                        ui.label("Sending…");
                    }
                    let button = ui.add(Button::new("Cancel").min_size(size));
                    let help = "Closes this without sending. What you wrote stays until you \
                                send it, while the app runs.";
                    close |= actions::describe(button, "Cancel", help, Ok(())).clicked();
                });
            });
        if send && sendable.is_ok() {
            let report = Report::feedback(&self.message, &self.email);
            // Kept first, so it goes at the next launch if not now; with nowhere to keep
            // it, it is sent as it is.
            let parcel = match outbox.keep(&report) {
                Ok((path, dropped)) => {
                    self.dropped = dropped;
                    Parcel::File(path)
                }
                Err(_) => {
                    self.dropped = 0;
                    Parcel::Json(report.json())
                }
            };
            let endpoint = endpoint.map(str::to_owned);
            self.state = State::Sending(report::spawn(ctx, endpoint, vec![parcel]));
        } else if close || modal.should_close() {
            self.open = false;
            if !matches!(self.state, State::Sending(_)) {
                self.state = State::Writing;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sendable(message: &str, email: &str) -> Availability {
        FeedbackSheet {
            message: message.to_owned(),
            email: email.to_owned(),
            ..FeedbackSheet::default()
        }
        .sendable()
    }

    #[test]
    fn feedback_needs_a_message_and_takes_only_an_email_address_the_site_takes() {
        assert_eq!(sendable(" \n ", ""), Err("Write a message first"));
        assert_eq!(sendable("Hi", ""), Ok(()));
        assert_eq!(sendable("Hi", " me@example.com "), Ok(()));
        for email in ["me", "me@", "@example.com", "me at@example.com", "a@b@c"] {
            assert_eq!(
                sendable("Hi", email),
                Err("That isn't an email address"),
                "{email}"
            );
        }
        // Past what the site takes, though the field takes no more than 10,000 characters.
        let long = "\u{1}".repeat(MAX_BYTES / 6 + 1);
        assert!(sendable(&long, "").is_err());
    }
}
