//! The settings (MVP design §2.14): the audio output, MIDI keyboards, the computer-keyboard
//! piano, the assist level (beta design §6.6), the look, the update check (beta design
//! §5.3) and crash reports (§5.2), in File → Settings…. Changes apply at once. eframe keeps
//! them between sessions; egui keeps the theme and the UI scale itself.

use eframe::egui::{self, ComboBox, Context, FontId, RichText, ThemePreference, Ui};
use egui_material_icons::icons::ICON_CIRCLE;
use serde::{Deserialize, Serialize};

use crate::actions::{self, Availability, RECORDING};
use crate::assist::Assist;
use crate::audio::{self, Audio, Offers, Output, OutputDevice};
use crate::midi::{Midi, MidiInput};
use crate::theme::{self, Accent, Look};
use crate::update::Store;

/// The settings' key in eframe's storage.
pub const STORAGE_KEY: &str = "settings";
/// The UI scales the settings offer. View → Zoom in and Zoom out move in 10% steps, so
/// they also reach sizes between these.
const SCALES: [f32; 8] = [0.75, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub output: Output,
    /// The MIDI keyboards to play from.
    pub midi_input: MidiInput,
    /// Whether the computer keyboard plays notes.
    pub keyboard_piano: bool,
    /// Whether the metronome clicks while the song plays.
    pub metronome: bool,
    /// Whether recording starts after a bar of clicks.
    pub count_in: bool,
    /// Whether recorded notes start on the snap.
    pub quantize_recording: bool,
    pub accent: Accent,
    pub reduce_motion: bool,
    /// How much the helpers do; none until the first launch's question is answered.
    pub assist: Option<Assist>,
    /// Whether the app asks the site for a newer version at launch.
    pub check_updates: bool,
    /// When the last update check started, in seconds since 1970; none before the first.
    pub last_update_check: Option<u64>,
    /// Whether crash reports go without asking: off until the user says yes to one.
    pub send_crash_reports: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            output: Output::default(),
            midi_input: MidiInput::default(),
            keyboard_piano: true,
            metronome: false,
            count_in: true,
            quantize_recording: false,
            accent: Accent::default(),
            reduce_motion: false,
            assist: None,
            check_updates: true,
            last_update_check: None,
            send_crash_reports: false,
        }
    }
}

impl Settings {
    pub fn look(&self) -> Look {
        Look {
            accent: self.accent,
            reduce_motion: self.reduce_motion,
        }
    }
}

/// The Settings window.
pub struct SettingsWindow {
    pub open: bool,
    /// The output devices there were when the window opened.
    devices: Vec<OutputDevice>,
    /// The device last asked what it offers (none: the system's default), and its answer.
    offers: Option<(Option<OutputDevice>, Offers)>,
    /// Lists the devices, and asks one what it offers; tests answer instead.
    list: fn() -> Vec<OutputDevice>,
    ask: fn(Option<&OutputDevice>) -> Offers,
}

impl Default for SettingsWindow {
    fn default() -> Self {
        Self {
            open: false,
            devices: Vec::new(),
            offers: None,
            list: audio::devices,
            ask: audio::offers,
        }
    }
}

impl SettingsWindow {
    /// A window whose devices and their offers come from `list` and `ask`.
    #[cfg(test)]
    pub fn answered_by(
        list: fn() -> Vec<OutputDevice>,
        ask: fn(Option<&OutputDevice>) -> Offers,
    ) -> Self {
        Self {
            list,
            ask,
            ..Self::default()
        }
    }

    /// Opens the window, with the devices there are now.
    pub fn open(&mut self) {
        self.open = true;
        self.devices = (self.list)();
        self.offers = None;
    }

    /// Shows the window while it is open, changing `settings` as the user does. Returns
    /// whether the audio output changed, so the stream must start again; `audio` is the
    /// one playing now, and `midi` the MIDI devices there are. While `recording`, the
    /// output waits: a new stream would drop the notes still held. A build from a `store`
    /// offers no update check.
    pub fn show(
        &mut self,
        ctx: &Context,
        settings: &mut Settings,
        audio: &Result<Audio, String>,
        midi: &Midi,
        recording: bool,
        store: Option<Store>,
    ) -> bool {
        let mut open = self.open;
        let mut output_changed = false;
        let available = if recording { Err(RECORDING) } else { Ok(()) };
        let window = egui::Id::unique("settings window");
        egui::Window::new("Settings")
            .id(window)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center())
            .show(ctx, |ui| {
                output_changed = ui
                    .add_enabled_ui(available.is_ok(), |ui| {
                        self.audio(ui, &mut settings.output, audio, available)
                    })
                    .inner;
                ui.add_space(theme::GRID * 3.0);
                heading(ui, "Keyboards");
                midi_input(ui, &mut settings.midi_input, midi);
                let label = "Play notes from the computer keyboard";
                let piano = ui.checkbox(&mut settings.keyboard_piano, label);
                let help = "A to K play an octave, Z and X move it. Off, those keys do nothing.";
                actions::describe(piano, label, help, Ok(()));
                ui.add_space(theme::GRID * 3.0);
                assist(ui, &mut settings.assist);
                ui.add_space(theme::GRID * 3.0);
                look(ui, settings);
                ui.add_space(theme::GRID * 3.0);
                heading(ui, "Updates");
                if let Some(store) = store {
                    ui.label(match store {
                        Store::MicrosoftStore => "The Microsoft Store keeps the app up to date.",
                        Store::Flathub => "Flathub keeps the app up to date.",
                    });
                } else {
                    let label = "Check for updates";
                    let check = ui.checkbox(&mut settings.check_updates, label);
                    let help = format!(
                        "At launch, once a day, asks {} for the newest version. The request \
                         carries the app's version ({}), and no cookie, account, machine ID \
                         or song. The site sees your IP address, as any website does. Off, \
                         nothing is sent.",
                        crate::update::SITE,
                        crate::net::USER_AGENT
                    );
                    actions::describe(check, label, &help, Ok(()));
                }
                ui.add_space(theme::GRID * 3.0);
                heading(ui, "Crash reports");
                let label = "Send crash reports";
                let send = ui.checkbox(&mut settings.send_crash_reports, label);
                let help = "When the app closes unexpectedly, the next launch sends the report \
                            of where in its code it stopped: the version, the system, the error \
                            and the backtrace. In file paths, your home folder becomes ~ and a \
                            folder named just as your user name becomes <user>; your name \
                            inside a longer folder name, such as alice-project, stays. No song \
                            is in it. Off, the next launch asks first.";
                actions::describe(send, label, help, Ok(()));
            });
        crate::widgets::name_title_bar(ctx, window, "Settings");
        self.open = open;
        output_changed
    }

    /// The output device, its sample rate and buffer size, and what plays now. Returns
    /// whether the output changed. `available` says why the controls wait, if they do.
    fn audio(
        &mut self,
        ui: &mut Ui,
        output: &mut Output,
        audio: &Result<Audio, String>,
        available: Availability,
    ) -> bool {
        heading(ui, "Audio");
        let before = output.clone();
        let devices = &self.devices;
        let shown = match &output.device {
            None => "System default".to_owned(),
            // Under the name it has now.
            Some(device) => match devices.iter().find(|listed| *listed == device) {
                Some(listed) => device_label(listed, devices),
                None => format!("{} (missing)", device.name),
            },
        };
        let combo = ComboBox::new("output device", "Output device")
            .selected_text(shown)
            .width(260.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut output.device, None, "System default");
                for device in devices {
                    let label = device_label(device, devices);
                    ui.selectable_value(&mut output.device, Some(device.clone()), label);
                }
            });
        let help = "Where the sound goes. System default follows the system's sound settings.";
        actions::describe(combo.response, "Output device", help, available);
        // The rate and buffer size chosen for one device may not suit another.
        if output.device != before.device {
            output.sample_rate = None;
            output.buffer = None;
        }

        if self
            .offers
            .as_ref()
            .is_none_or(|(asked, _)| *asked != output.device)
        {
            let offers = match audio {
                // It may refuse to be opened again to be asked.
                Ok(audio) if audio.plays(output.device.as_ref()) => audio.offers.clone(),
                _ => (self.ask)(output.device.as_ref()),
            };
            self.offers = Some((output.device.clone(), offers));
        }
        let offers = &self.offers.as_ref().expect("asked just now").1;
        let shown = output
            .sample_rate
            .map_or_else(|| "Device default".to_owned(), |rate| format!("{rate} Hz"));
        let combo = ComboBox::new("sample rate", "Sample rate")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut output.sample_rate, None, "Device default");
                for &rate in &offers.sample_rates {
                    ui.selectable_value(&mut output.sample_rate, Some(rate), format!("{rate} Hz"));
                }
            });
        let help = "Samples per second. Higher rates cost more processing.";
        actions::describe(combo.response, "Sample rate", help, available);

        // Buffer lengths in milliseconds, at the rate chosen or playing now.
        let rate = output
            .sample_rate
            .or(audio.as_ref().ok().map(|audio| audio.sample_rate))
            .unwrap_or(48_000);
        let frames = |frames: u32| {
            let ms = f64::from(frames) * 1000.0 / f64::from(rate);
            format!("{frames} frames ({ms:.1} ms)")
        };
        let shown = output
            .buffer
            .map_or_else(|| "Device default".to_owned(), frames);
        let combo = ComboBox::new("buffer size", "Buffer size")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut output.buffer, None, "Device default");
                for &size in &offers.buffers {
                    ui.selectable_value(&mut output.buffer, Some(size), frames(size));
                }
            });
        let help = "Frames the device asks for at a time. Smaller buffers answer keys sooner; \
                    larger ones are safer from dropouts.";
        actions::describe(combo.response, "Buffer size", help, available);

        match audio {
            Ok(audio) => {
                let buffer = audio
                    .buffer
                    .map_or_else(String::new, |frames| format!(", {frames}-frame buffers"));
                ui.weak(format!(
                    "Playing through {} on {} at {} Hz{buffer}",
                    audio.device, audio.host, audio.sample_rate
                ));
                if let Some(notice) = &audio.notice {
                    ui.colored_label(ui.visuals().warn_fg_color, notice);
                }
            }
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, format!("No audio: {e}"));
            }
        }
        *output != before
    }
}

/// A device's name, with its ID where another device has the same name.
fn device_label(device: &OutputDevice, devices: &[OutputDevice]) -> String {
    if devices.iter().filter(|d| d.name == device.name).count() > 1 {
        format!("{} ({})", device.name, device.id)
    } else {
        device.name.clone()
    }
}

/// The MIDI keyboards to play from (all, none or one), and those playing now.
fn midi_input(ui: &mut Ui, input: &mut MidiInput, midi: &Midi) {
    let devices = midi.devices();
    let shown = match &*input {
        MidiInput::All => "All devices".to_owned(),
        MidiInput::Off => "None".to_owned(),
        MidiInput::Device(name) if devices.contains(name) => name.clone(),
        MidiInput::Device(name) => format!("{name} (missing)"),
    };
    let combo = ComboBox::new("midi input", "MIDI input")
        .selected_text(shown)
        .width(260.0)
        .show_ui(ui, |ui| {
            ui.selectable_value(input, MidiInput::All, "All devices");
            ui.selectable_value(input, MidiInput::Off, "None");
            for name in devices {
                ui.selectable_value(input, MidiInput::Device(name.clone()), name);
            }
        });
    let help = "The MIDI keyboards that play the selected track. With All devices, each one \
                plays as soon as it is plugged in.";
    actions::describe(combo.response, "MIDI input", help, Ok(()));
    let open: Vec<&str> = midi.open().collect();
    if open.is_empty() {
        ui.weak("No MIDI keyboard plays");
    } else {
        ui.weak(format!("Playing from {}", open.join(", ")));
    }
}

/// The assist level: how much the Piano roll's helpers and the demo songs' explanations do.
/// Choosing one switches them at once.
fn assist(ui: &mut Ui, assist: &mut Option<Assist>) {
    heading(ui, "Assist");
    let mut level = assist.unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Level");
        for choice in Assist::ALL {
            let radio = ui.radio_value(&mut level, choice, choice.name());
            if actions::describe(radio, choice.name(), choice.help(), Ok(())).clicked() {
                *assist = Some(level);
            }
        }
    });
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(theme::heading_font()));
}

/// The theme, the accent, the UI scale and Reduce motion. egui keeps the theme and the
/// scale; the app applies the accent and Reduce motion from `settings`.
fn look(ui: &mut Ui, settings: &mut Settings) {
    heading(ui, "Look");
    let ctx = ui.ctx().clone();
    let mut theme = ctx.options(|o| o.theme_preference);
    let before = theme;
    ui.horizontal(|ui| {
        ui.label("Theme");
        for (choice, name, help) in [
            (
                ThemePreference::System,
                "System",
                "Light or dark, as the system is set.",
            ),
            (ThemePreference::Dark, "Dark", "Light text on dark panels."),
            (
                ThemePreference::Light,
                "Light",
                "Dark text on light panels.",
            ),
        ] {
            let radio = ui.radio_value(&mut theme, choice, name);
            actions::describe(radio, name, help, Ok(()));
        }
    });
    if theme != before {
        ctx.set_theme(theme);
    }

    ui.horizontal(|ui| {
        ui.label("Accent");
        let dark = ui.visuals().dark_mode;
        for accent in Accent::ALL {
            let radio = ui.radio_value(&mut settings.accent, accent, accent.name());
            let help = "The colour of what is active: the current tab, a toggle that is on, \
                        the playhead and Play.";
            actions::describe(radio, accent.name(), help, Ok(()));
            let (on_dark, on_light) = accent.colours();
            let swatch = RichText::new(ICON_CIRCLE.codepoint)
                .font(FontId::new(
                    theme::INLINE_ICON_SIZE,
                    ICON_CIRCLE.font_family(),
                ))
                .color(if dark { on_dark } else { on_light });
            ui.label(swatch);
        }
    });

    let zoom = ctx.zoom_factor();
    let percent = |scale: f32| format!("{:.0}%", scale * 100.0);
    let combo = ComboBox::new("ui scale", "UI scale")
        .selected_text(percent(zoom))
        .show_ui(ui, |ui| {
            for scale in SCALES {
                let chosen = (zoom - scale).abs() < 0.005;
                if ui.selectable_label(chosen, percent(scale)).clicked() {
                    ctx.set_zoom_factor(scale);
                }
            }
        });
    let help = "The size of everything in the window. View → Zoom in and Zoom out change it too.";
    actions::describe(combo.response, "UI scale", help, Ok(()));

    let label = "Reduce motion";
    let motion = ui.checkbox(&mut settings.reduce_motion, label);
    let help = "Hover, tab and panel changes and scrolling happen at once instead of easing.";
    actions::describe(motion, label, help, Ok(()));
}
