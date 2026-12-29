//! The transport bar: play/stop, record with its options, the metronome, tempo, time
//! signature, swing, the loop with its start and end, the song's length, and snap (design
//! §9; MVP design §2.4, §2.8).

use eframe::egui::{
    Button, ComboBox, DragValue, FontId, Popup, PopupCloseBehavior, Response, RichText, Role, Ui,
    WidgetInfo, vec2,
};
use egui_material_icons::icons::{ICON_AIRWAVE, ICON_EXPAND_MORE, ICON_STOP};
use synth_core::meter::{Meter, SignatureChange};
use synth_core::song::{BPM_RANGE, PPQ, Project, TimeSignature};
use synth_core::swing::{AMOUNT_RANGE, Swing, SwingUnit};
use synth_core::tempo::TempoChange;

use crate::actions::{self, Action, Availability, IconButton, RECORDING};
use crate::theme;
use crate::tours::{self, Spot};
use crate::widgets::keep_together;
use crate::widgets::timeline::{snap_down, snap_nearest};

/// The longest song the length field allows, in bars.
const MAX_BARS: u32 = 999;
/// Positions off the beat show the 16th note within it, then the tick within that.
const SIXTEENTH: u32 = PPQ / 4;
/// The bars looping covers when it is first switched on.
const FIRST_LOOP_BARS: u32 = 4;
/// A menu height that shows every choice, where egui's default would scroll past 6 or so.
const ALL_IN_VIEW: f32 = f32::INFINITY;
/// The swing a song gets when it is switched on.
const FIRST_SWING: f32 = 0.6;

/// The piano roll's snap (MVP design §2.4): a bar or a beat of the time signature in
/// effect, a note value, a triplet, or none. Its steps count from where that signature
/// starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Snap {
    Bar,
    Beat,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
    Off,
}

impl Snap {
    /// In the order the snap menu lists them.
    pub const ALL: [Snap; 8] = [
        Snap::Bar,
        Snap::Beat,
        Snap::Eighth,
        Snap::Sixteenth,
        Snap::ThirtySecond,
        Snap::EighthTriplet,
        Snap::SixteenthTriplet,
        Snap::Off,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Snap::Bar => "Bar",
            Snap::Beat => "Beat",
            Snap::Eighth => "1/8",
            Snap::Sixteenth => "1/16",
            Snap::ThirtySecond => "1/32",
            Snap::EighthTriplet => "1/8T",
            Snap::SixteenthTriplet => "1/16T",
            Snap::Off => "Off",
        }
    }

    /// The step in ticks, in `sig`; 1 for no snap. Triplets fit three notes in the time of
    /// two: three 1/8T to a quarter note.
    pub fn step(self, sig: TimeSignature) -> u32 {
        match self {
            Snap::Bar => sig.bar(),
            Snap::Beat => sig.beat(),
            Snap::Eighth => PPQ / 2,
            Snap::Sixteenth => PPQ / 4,
            Snap::ThirtySecond => PPQ / 8,
            Snap::EighthTriplet => PPQ / 3,
            Snap::SixteenthTriplet => PPQ / 6,
            Snap::Off => 1,
        }
    }

    /// The step at `tick`, in the time signature in effect there.
    pub fn step_at(self, meter: &Meter, tick: u32) -> u32 {
        self.step(meter.at(tick).signature)
    }

    /// `tick` on the grid, rounded down: steps of the time signature in effect there,
    /// counted from where it starts.
    pub fn down(self, meter: &Meter, tick: f64) -> u32 {
        let change = meter.at(tick.max(0.0) as u32);
        let into = tick - f64::from(change.tick);
        change.tick + snap_down(into, self.step(change.signature))
    }

    /// `tick` on the nearest step of the grid; past the next signature change, which is
    /// on the grid too, that change or the step before it, whichever is nearer.
    pub fn nearest(self, meter: &Meter, tick: f64) -> u32 {
        let change = meter.at(tick.max(0.0) as u32);
        let into = tick - f64::from(change.tick);
        let near = change.tick + snap_nearest(into, self.step(change.signature));
        match meter.changes().find(|c| c.tick > change.tick) {
            Some(next) if near > next.tick => {
                let down = self.down(meter, tick);
                if f64::from(next.tick) - tick <= tick - f64::from(down) {
                    next.tick
                } else {
                    down
                }
            }
            _ => near,
        }
    }
}

/// The transport's own state.
pub struct Transport {
    /// The piano roll's snap.
    pub snap: Snap,
    /// The tempo a drag on the tempo field has reached; it applies when the drag ends.
    dragged_bpm: Option<f64>,
    /// While the tempo field is dragged or typed in, the tick of the change it edits: the
    /// one at the playhead when the gesture began, though the playhead moves on.
    editing: Option<u32>,
    /// While the time signature menu is open, the tick of the change it edits, kept as
    /// the tempo field's is.
    editing_signature: Option<u32>,
}

impl Default for Transport {
    /// Snap to 16th notes; looping, once switched on, covers the first 4 bars.
    fn default() -> Self {
        Self {
            snap: Snap::Sixteenth,
            dragged_bpm: None,
            editing: None,
            editing_signature: None,
        }
    }
}

/// What the playback buttons show, and where the playhead is.
#[derive(Clone, Copy, Debug)]
pub struct Playback {
    pub playing: bool,
    /// A recording, or its count-in, is under way.
    pub recording: bool,
    /// Whether Play / Stop and Record can run.
    pub available: Availability,
    pub metronome: bool,
    pub count_in: bool,
    pub quantize: bool,
    /// The tempo change in effect at the playhead, which the tempo field edits.
    pub tempo: TempoChange,
    /// The time signature change in effect at the playhead, which the time signature
    /// menu edits.
    pub signature: SignatureChange,
}

/// What the user asked of the transport this frame.
#[derive(Debug, Default, PartialEq)]
pub struct TransportOutput {
    /// A playback button's command: Play / Stop, Record, Metronome, or one of Record's
    /// options.
    pub run: Option<Action>,
    /// The tempo changed.
    pub tempo_changed: bool,
    /// Looping was switched on or off, or the loop moved.
    pub loop_changed: bool,
    /// The song's length, a time signature or the swing changed: the engine needs the song
    /// again.
    pub song_changed: bool,
}

impl Transport {
    /// Shows the transport for `project`, with its playback buttons as `playback` says.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        project: &mut Project,
        playback: Playback,
    ) -> TransportOutput {
        let mut out = TransportOutput {
            run: playback_buttons(ui, playback),
            ..TransportOutput::default()
        };

        keep_together(ui, "tempo", |ui| {
            let label = ui.label("Tempo");
            let change = self
                .editing
                .map_or(playback.tempo, |tick| project.tempo().at(tick));
            let help = "The tempo at the playhead, in beats per minute, 20 to 300: drag, or \
                        click to type.";
            let field = |ui: &mut Ui, field: DragValue| {
                ui.add_enabled(!playback.recording, field)
                    .labelled_by(label.id)
            };
            let (tempo, set) = tempo_field(ui, field, &mut self.dragged_bpm, change.bpm);
            let available = if playback.recording {
                Err(RECORDING)
            } else {
                Ok(())
            };
            let editing = tempo.dragged() || tempo.has_focus();
            self.editing = editing.then_some(change.tick);
            tours::spot(ui, Spot::Tempo, tempo.rect);
            actions::describe(tempo, "Tempo", help, available);
            if let Some(bpm) = set {
                out.tempo_changed = project.set_tempo(change.tick, bpm);
            }
        });

        // The swing beside the time signature, closer than the bar's other controls: with
        // the snap menu's narrowing, the bar is no wider than before swing.
        keep_together(ui, "time signature and swing", |ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let change = self
                .editing_signature
                .map_or(playback.signature, |tick| project.meter().at(tick));
            let mut chosen = change.signature;
            let menu = ui.name_inputs("Time signature", |ui| {
                ComboBox::from_id_salt("time signature")
                    .selected_text(chosen.to_string())
                    .width(56.0)
                    .height(ALL_IN_VIEW)
                    .show_ui(ui, |ui| {
                        for choice in TimeSignature::CHOICES {
                            ui.selectable_value(&mut chosen, choice, choice.to_string());
                        }
                    })
            });
            self.editing_signature = menu.inner.is_some().then_some(change.tick);
            let help = "The time signature at the playhead: beats in a bar, and the note value \
                        of a beat. The bar lines move over the same notes, and the song keeps \
                        its number of bars.";
            tours::spot(ui, Spot::TimeSignature, menu.response.rect);
            actions::describe(menu.response, "Time signature", help, Ok(()));
            if chosen != change.signature && project.set_time_signature(change.tick, chosen) {
                out.song_changed = true;
            }
            out.song_changed |= swing_controls(ui, project, playback.recording);
        });

        keep_together(ui, "loop", |ui| {
            let looping = project.loop_range().is_some();
            if IconButton::new(Action::Loop)
                .toggle(looping)
                .show(ui, Ok(()))
            {
                self.toggle_loop(project);
                out.loop_changed = true;
            }
            // The loop's start and end: the loop's, or while looping is off, the one it
            // comes back with. Changing either switches looping on.
            let (start, end) = shown_loop(project);
            let help = "Where the loop starts, as bar.beat: drag, or click to type.";
            if let Some(at) = self.position_field(ui, "Loop start", help, start, project.meter()) {
                out.loop_changed |= self.set_loop_start(project, at);
            }
            ui.label("–");
            let help = "Where the loop ends, as bar.beat: drag, or click to type.";
            if let Some(at) = self.position_field(ui, "Loop end", help, end, project.meter()) {
                out.loop_changed |= self.set_loop_end(project, at);
            }
        });

        keep_together(ui, "length", |ui| {
            let label = ui.label("Length");
            let meter = project.meter();
            let mut bars = meter.bar(project.length());
            let unit = if bars == 1 { " bar" } else { " bars" };
            let shortest = meter.bar(project.min_length());
            let length = DragValue::new(&mut bars)
                .range(shortest..=MAX_BARS.max(shortest))
                .speed(0.05)
                .suffix(unit);
            let length = ui.add(length).labelled_by(label.id);
            let help = "The song's length in bars: playback stops at its end, and export \
                        renders up to it. It reaches at least the last note's bar.";
            actions::describe(length, "Length", help, Ok(()));
            if let Some(length) = meter.bar_tick(bars)
                && length != project.length()
            {
                out.song_changed |= project.set_length(length);
            }
        });

        keep_together(ui, "snap", |ui| {
            // As narrow as the time signature menu, which pays for the Swing button.
            let snap = ComboBox::new("snap", "snap")
                .selected_text(self.snap.label())
                .width(56.0)
                .height(ALL_IN_VIEW)
                .show_ui(ui, |ui| {
                    for snap in Snap::ALL {
                        ui.selectable_value(&mut self.snap, snap, snap.label());
                    }
                });
            actions::describe(
                snap.response,
                "Snap",
                "The grid notes snap to in the Piano roll; hold Alt while dragging to ignore it.",
                Ok(()),
            );
        });
        out
    }

    /// Switches looping on, over the range it last had (the first 4 bars at first), or off.
    pub fn toggle_loop(&mut self, project: &mut Project) {
        let on = project.loop_range().is_none().then(|| shown_loop(project));
        project.set_loop_range(on);
    }

    /// Starts the loop at tick `at`, keeping its end (the loop's, or the one it would come
    /// back with); at or past that end, the loop runs a bar from `at`. Looping goes on.
    /// Returns whether the loop changed.
    pub fn set_loop_start(&mut self, project: &mut Project, at: u32) -> bool {
        let (_, end) = shown_loop(project);
        let bar = project.meter().at(at).signature.bar();
        let range = if at < end {
            (at, end)
        } else {
            (at, at.saturating_add(bar))
        };
        self.set_loop(project, range)
    }

    /// Ends the loop at tick `at`, keeping its start; at or before that start, the loop
    /// runs the bar up to `at`. Looping goes on. A loop can't end at 0. Returns whether the
    /// loop changed.
    pub fn set_loop_end(&mut self, project: &mut Project, at: u32) -> bool {
        let (start, _) = shown_loop(project);
        let bar = project.meter().at(at.saturating_sub(1)).signature.bar();
        let range = if at > start {
            (start, at)
        } else {
            (at.saturating_sub(bar), at)
        };
        self.set_loop(project, range)
    }

    fn set_loop(&mut self, project: &mut Project, range: (u32, u32)) -> bool {
        let changed = project.loop_range() != Some(range);
        changed && project.set_loop_range(Some(range))
    }

    /// A field showing tick `tick` as a position in `meter`'s bars (bar.beat), dragged on
    /// the snap or typed; the position it was changed to, if it was. `name` names it.
    fn position_field(
        &self,
        ui: &mut Ui,
        name: &str,
        help: &str,
        tick: u32,
        meter: &Meter,
    ) -> Option<u32> {
        let mut value = f64::from(tick);
        let last = meter.bar_tick(MAX_BARS).unwrap_or(meter.max_length());
        let field = DragValue::new(&mut value)
            .range(0.0..=f64::from(last))
            .speed(f64::from(meter.at(tick).signature.beat()) / 16.0)
            .custom_formatter(|ticks, _| position_text(ticks.round() as u32, meter))
            .custom_parser(|text| parse_position(text, meter).map(f64::from));
        // Named while shown, and while typed into, when it becomes a text field.
        let response = ui.name_inputs(name, |ui| ui.add(field));
        let response = actions::describe(response, name, help, Ok(()));
        let mut at = value.round() as u32;
        if response.dragged() {
            at = self.snap.nearest(meter, value);
        }
        (response.changed() && at != tick).then_some(at)
    }
}

/// The loop's range, or while looping is off, the one it comes back with: the one the
/// project keeps, or the first [`FIRST_LOOP_BARS`] bars.
fn shown_loop(project: &Project) -> (u32, u32) {
    let first = || {
        let end = project.meter().bar_tick(FIRST_LOOP_BARS);
        (0, end.unwrap_or(project.meter().max_length()))
    };
    project
        .loop_range()
        .or(project.kept_loop_range())
        .unwrap_or_else(first)
}

/// The Swing button, an icon taking the accent softly while the song swings, and its menu:
/// off, 8ths or 16ths and, while on, the amount. Whether the song's swing changed. While
/// `recording` both are disabled, as the tempo is: a take keeps the samples played, and
/// writes them as notes through the swing at its end.
fn swing_controls(ui: &mut Ui, project: &mut Project, recording: bool) -> bool {
    let before = project.swing();
    let palette = theme::palette(ui.visuals());
    let glyph = RichText::new(ICON_AIRWAVE.codepoint).font(FontId::new(
        theme::TOOLBAR_ICON_SIZE,
        ICON_AIRWAVE.font_family(),
    ));
    // As a toggle's `IconButton` looks: the accent, softly, while on.
    let colour = if before.is_some() {
        palette.accent
    } else {
        palette.text
    };
    let mut button = Button::new(glyph.color(colour))
        .min_size(vec2(30.0, theme::CONTROL_HEIGHT + 4.0))
        .corner_radius(theme::CONTROL_RADIUS);
    if before.is_some() {
        button = button.fill(theme::mix(palette.panel, palette.accent, theme::ON_ACCENT));
    }
    // Narrower than the other icon buttons, at their least width, so the bar is no wider
    // than before swing.
    let response = ui
        .scope(|ui| {
            ui.spacing_mut().button_padding.x = 5.0;
            ui.add_enabled(!recording, button)
        })
        .inner;
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, before.is_some(), "Swing"));
    tours::spot(ui, Spot::Swing, response.rect);
    let shown = match before {
        None => "Off.".to_owned(),
        Some(s) => format!("{} at {:.0} %.", unit_name(Some(s.unit)), s.amount * 100.0),
    };
    let help = format!(
        "{shown} Plays each pair of 8ths or 16ths long, then short, as a swing feel. The \
         notes stay where they're written; export and MIDI export swing them as you hear \
         them."
    );
    let available = if recording { Err(RECORDING) } else { Ok(()) };
    let response = actions::describe(response, "Swing", &help, available);
    let mut swing = before;
    // A menu, so screen readers hear one and the arrow keys move through its choices; it
    // stays open until a click outside, so the amount can follow the choice. One left open
    // as a take starts is disabled with the button.
    Popup::menu(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| ui.add_enabled_ui(!recording, |ui| swing_menu(ui, &mut swing)));
    swing != before && project.set_swing(swing)
}

/// The Swing menu's choices for `swing`: off, 8ths or 16ths, and while on, its amount.
fn swing_menu(ui: &mut Ui, swing: &mut Option<Swing>) {
    let mut unit = swing.map(|s| s.unit);
    for choice in [None, Some(SwingUnit::Eighths), Some(SwingUnit::Sixteenths)] {
        ui.selectable_value(&mut unit, choice, unit_name(choice));
    }
    let amount = swing.map_or(FIRST_SWING, |s| s.amount);
    *swing = unit.map(|unit| Swing { unit, amount });
    let Some(swing) = swing else {
        return;
    };
    ui.separator();
    ui.horizontal(|ui| {
        ui.label("Amount");
        let mut percent = (swing.amount * 100.0).round();
        // Formatted rather than given a suffix, which would name the field "%".
        let field = DragValue::new(&mut percent)
            .range(AMOUNT_RANGE.start() * 100.0..=AMOUNT_RANGE.end() * 100.0)
            .speed(0.1)
            .custom_formatter(|percent, _| format!("{percent:.0} %"))
            .custom_parser(|text| text.trim().trim_end_matches('%').trim().parse().ok());
        let field = ui.name_inputs("Swing amount", |ui| ui.add(field));
        let help = "The first note's share of each pair: 50 % is straight, 66 % a triplet \
                    feel, 75 % hard. Drag, or click to type.";
        if actions::describe(field, "Swing amount", help, Ok(())).changed() {
            swing.amount = percent.round() / 100.0;
        }
    });
}

/// What the Swing menu calls `unit`: none is off.
fn unit_name(unit: Option<SwingUnit>) -> &'static str {
    match unit {
        None => "Off",
        Some(SwingUnit::Eighths) => "8ths",
        Some(SwingUnit::Sixteenths) => "16ths",
    }
}

/// Play / Stop, Record with a menu of its options, and the metronome (MVP design §2.4):
/// the command of the one clicked.
fn playback_buttons(ui: &mut Ui, playback: Playback) -> Option<Action> {
    let mut run = None;
    // A count-in hasn't started the song yet, but Stop ends it.
    let stoppable = playback.playing || playback.recording;
    let mut play_stop = IconButton::new(Action::PlayStop).main().toggle(stoppable);
    if stoppable {
        play_stop = play_stop.icon(ICON_STOP);
    }
    if play_stop.show(ui, playback.available) {
        run = Some(Action::PlayStop);
    }
    let record = IconButton::new(Action::Record)
        .colour(ui.visuals().error_fg_color)
        .toggle(playback.recording);
    if record.show(ui, playback.available) {
        run = Some(Action::Record);
    }
    let chevron = RichText::new(ICON_EXPAND_MORE.codepoint).font(FontId::new(
        theme::TOOLBAR_ICON_SIZE,
        ICON_EXPAND_MORE.font_family(),
    ));
    let options = ui.menu_button(chevron, |ui| {
        let mut chosen = None;
        for (action, on) in [
            (Action::CountIn, playback.count_in),
            (Action::QuantizeRecording, playback.quantize),
        ] {
            if actions::check_item(ui, action, on) {
                chosen = Some(action);
            }
        }
        chosen
    });
    let label = "Recording options";
    options
        .response
        .widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let help = "Whether Record counts in a bar first, and quantizes the notes it records.";
    actions::describe(options.response, label, help, Ok(()));
    if let Some(Some(action)) = options.inner {
        run = Some(action);
    }
    let metronome = IconButton::new(Action::Metronome).toggle(playback.metronome);
    if metronome.show(ui, Ok(())) {
        run = Some(Action::Metronome);
    }
    run
}

/// A tempo's field, added by `add` (which can label and enable it) and showing `bpm`, or
/// while a drag on it lasts, the tempo it has reached (`dragged`); and the tempo to set,
/// if any. A tempo change moves the playhead and releases the notes sounding, so a drag
/// applies once, when it ends; a typed tempo applies at once.
pub fn tempo_field(
    ui: &mut Ui,
    add: impl FnOnce(&mut Ui, DragValue) -> Response,
    dragged: &mut Option<f64>,
    bpm: f64,
) -> (Response, Option<f64>) {
    let mut value = dragged.unwrap_or(bpm);
    let field = DragValue::new(&mut value)
        .range(BPM_RANGE)
        .speed(0.5)
        .max_decimals(1)
        .suffix(" BPM");
    let response = add(ui, field);
    if response.dragged() {
        *dragged = Some(value);
        return (response, None);
    }
    let value = dragged.take().unwrap_or(value);
    (response, (value != bpm).then_some(value))
}

/// Tick `tick` as a position in `meter`'s bars, counted from 1: bar.beat, then the 16th
/// note within the beat and the tick within that, for positions off the beat (3.2.3.120).
pub fn position_text(tick: u32, meter: &Meter) -> String {
    let change = meter.at(tick);
    let (bar, beat) = (change.signature.bar(), change.signature.beat());
    let into = tick - change.tick;
    let in_bar = into % bar;
    let bar_number = u64::from(change.bar) + u64::from(into / bar) + 1;
    let mut text = format!("{bar_number}.{}", in_bar / beat + 1);
    let in_beat = in_bar % beat;
    if in_beat > 0 {
        text += &format!(".{}", in_beat / SIXTEENTH + 1);
        if !in_beat.is_multiple_of(SIXTEENTH) {
            text += &format!(".{}", in_beat % SIXTEENTH);
        }
    }
    text
}

/// The tick at a position typed as [`position_text`] writes it, with as many parts as
/// wanted ("3", "3.2", "3.2.3", "3.2.3.120"); none if a part is out of its range.
pub fn parse_position(text: &str, meter: &Meter) -> Option<u32> {
    let parts: Vec<u32> = text
        .trim()
        .split('.')
        .map(|part| part.trim().parse().ok())
        .collect::<Option<_>>()?;
    let (&bar, rest) = parts.split_first()?;
    let bar = bar.checked_sub(1)?;
    let sig = meter.at_bar(bar).signature;
    let (beat, bar_len) = (sig.beat(), sig.bar());
    // Each part's step in ticks, and how many of it fit in the part before.
    let units = [
        (beat, bar_len / beat),
        (SIXTEENTH, beat.div_ceil(SIXTEENTH)),
        (1, SIXTEENTH),
    ];
    if rest.len() > units.len() {
        return None;
    }
    let mut tick = meter.bar_tick(bar)?;
    for (i, (&part, &(step, count))) in rest.iter().zip(&units).enumerate() {
        // Beats and 16ths count from 1; the tick within the 16th from 0.
        let index = if i < 2 { part.checked_sub(1)? } else { part };
        if index >= count {
            return None;
        }
        tick = tick.checked_add(index.checked_mul(step)?)?;
    }
    Some(tick)
}

#[cfg(test)]
mod tests {
    use eframe::egui::accesskit::Toggled;
    use eframe::egui::{Key, vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use synth_core::song::BAR;

    use super::*;
    use crate::theme;

    struct State {
        transport: Transport,
        project: Project,
        playback: Playback,
        outputs: Vec<TransportOutput>,
    }

    fn harness() -> Harness<'static, State> {
        let mut harness = Harness::builder()
            // Tall enough for the snap menu to open in full.
            .with_size(vec2(900.0, 400.0))
            .build_ui_state(
                theme::themed(|ui, state: &mut State| {
                    ui.horizontal(|ui| {
                        let out = state.transport.show(ui, &mut state.project, state.playback);
                        state.outputs.push(out);
                    });
                }),
                State {
                    transport: Transport::default(),
                    project: Project::default(),
                    playback: Playback {
                        playing: false,
                        recording: false,
                        available: Ok(()),
                        metronome: false,
                        count_in: true,
                        quantize: false,
                        tempo: TempoChange {
                            tick: 0,
                            bpm: 120.0,
                            ramp: false,
                        },
                        signature: Project::default().meter().at(0),
                    },
                    outputs: Vec::new(),
                },
            );
        harness.run();
        harness
    }

    #[test]
    fn the_playback_buttons_ask_for_their_commands_and_show_their_states() {
        let mut h = harness();
        let ran = |h: &Harness<'_, State>, action| {
            h.state().outputs.iter().any(|o| o.run == Some(action))
        };
        let toggled =
            |h: &Harness<'_, State>, label| h.get_by_label(label).accesskit_node().toggled();
        for (label, action) in [
            ("Play / Stop", Action::PlayStop),
            ("Record", Action::Record),
            ("Metronome", Action::Metronome),
        ] {
            h.get_by_label(label).click();
            h.run();
            assert!(ran(&h, action), "{label}");
            assert_eq!(toggled(&h, label), Some(Toggled::False), "{label}");
        }
        // Counting in, the song isn't playing yet, but Play / Stop shows it would stop.
        h.state_mut().playback.recording = true;
        h.run();
        assert_eq!(toggled(&h, "Play / Stop"), Some(Toggled::True));
        assert_eq!(toggled(&h, "Record"), Some(Toggled::True));
        // Record's options are in the menu beside it.
        h.get_by_label("Recording options").click();
        h.run();
        h.get_by_label("Count-in").click();
        h.run();
        assert!(ran(&h, Action::CountIn));
    }

    #[test]
    fn looping_switches_on_with_4_bars_and_comes_back_with_the_last_range() {
        let mut h = harness();
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(h.state().project.loop_range(), Some((0, 4 * BAR)));
        assert!(h.state().outputs.iter().any(|o| o.loop_changed));
        // A range set on the ruler survives switching looping off and on.
        h.state_mut().project.set_loop_range(Some((BAR, 3 * BAR)));
        h.run();
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(h.state().project.loop_range(), None);
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(h.state().project.loop_range(), Some((BAR, 3 * BAR)));
    }

    #[test]
    fn the_snap_menu_offers_triplets() {
        let mut h = harness();
        for (item, snap) in [("1/8T", Snap::EighthTriplet), ("Off", Snap::Off)] {
            h.get_by_label("snap").click();
            h.run();
            h.get_by_label(item).click();
            h.run();
            assert_eq!(h.state().transport.snap, snap);
        }
    }

    #[test]
    fn snap_steps_follow_the_time_signature_and_triplets_fit_three_in_two() {
        let three_four = TimeSignature { beats: 3, unit: 4 };
        let six_eight = TimeSignature { beats: 6, unit: 8 };
        let bar_and_beat = |sig| (Snap::Bar.step(sig), Snap::Beat.step(sig));
        assert_eq!(bar_and_beat(three_four), (3 * PPQ, PPQ));
        assert_eq!(bar_and_beat(six_eight), (3 * PPQ, PPQ / 2));
        // Three 1/8T in the time of two eighths, three 1/16T in that of two sixteenths.
        assert_eq!(3 * Snap::EighthTriplet.step(three_four), PPQ);
        assert_eq!(3 * Snap::SixteenthTriplet.step(three_four), PPQ / 2);
        assert_eq!(Snap::Off.step(three_four), 1);
    }

    #[test]
    fn a_chosen_time_signature_keeps_the_bar_count_and_loops_4_of_its_bars() {
        let mut h = harness();
        h.get_by_label("Time signature").click();
        h.run();
        h.get_by_label("3/4").click();
        h.run();
        let three_four = TimeSignature { beats: 3, unit: 4 };
        assert_eq!(h.state().project.meter(), &Meter::new(three_four));
        assert_eq!(h.state().project.length(), 4 * three_four.bar());
        assert!(h.state().outputs.iter().any(|o| o.song_changed));
        // The loop it comes back with is 4 bars of 3/4, and its fields count them.
        assert_eq!(h.get_by_label("Loop end").value().as_deref(), Some("5.1"));
        h.get_by_label("Loop").click();
        h.run();
        assert_eq!(
            h.state().project.loop_range(),
            Some((0, 4 * three_four.bar()))
        );
    }

    #[test]
    fn swing_waits_while_recording_even_with_its_menu_open() {
        // A take writes its samples through the swing at its end, so a change during it
        // would move what was played straight before.
        let mut h = harness();
        h.state_mut().playback.recording = true;
        h.run();
        h.get_by_label("Swing").click();
        h.run();
        assert!(
            h.query_by_label("8ths").is_none(),
            "the button opens nothing"
        );
        // A menu open as the take starts offers nothing either.
        h.state_mut().playback.recording = false;
        h.run();
        h.get_by_label("Swing").click();
        h.run();
        h.state_mut().playback.recording = true;
        h.run();
        h.get_by_label("8ths").click();
        h.run();
        assert_eq!(h.state().project.swing(), None);
        assert!(!h.state().outputs.iter().any(|o| o.song_changed));
        // Once the take ends, it changes.
        h.state_mut().playback.recording = false;
        h.run();
        h.get_by_label("8ths").click();
        h.run();
        assert!(h.state().project.swing().is_some());
    }

    #[test]
    fn a_tempo_drag_applies_once_when_it_ends() {
        let mut h = harness();
        let field = h.get_by_label("Tempo").rect().center();
        let press = |h: &Harness<'_, State>, pos, pressed| {
            h.event(eframe::egui::Event::PointerButton {
                pos,
                button: eframe::egui::PointerButton::Primary,
                pressed,
                modifiers: eframe::egui::Modifiers::NONE,
            });
        };
        h.hover_at(field);
        h.run();
        press(&h, field, true);
        h.run();
        for dx in [10.0, 20.0, 30.0, 40.0] {
            h.hover_at(field + eframe::egui::vec2(dx, 0.0));
            h.run();
        }
        // Mid-drag: the song keeps its tempo.
        assert_eq!(h.state().project.tempo().at(0).bpm, 120.0);
        press(&h, field + eframe::egui::vec2(40.0, 0.0), false);
        h.run();
        let bpm = h.state().project.tempo().at(0).bpm;
        assert!(bpm > 125.0, "{bpm}");
        let changes = h.state().outputs.iter().filter(|o| o.tempo_changed);
        assert_eq!(changes.count(), 1);
    }

    /// The change at `tick` in the state's song, as the app passes the one at the playhead.
    fn at_playhead(h: &mut Harness<'_, State>, tick: u32) {
        let change = h.state().project.tempo().at(tick);
        h.state_mut().playback.tempo = change;
        h.run();
    }

    fn tempo(h: &Harness<'_, State>) -> Vec<(u32, f64)> {
        let changes = h.state().project.tempo().changes();
        changes.map(|c| (c.tick, c.bpm)).collect()
    }

    #[test]
    fn the_tempo_field_shows_and_sets_the_tempo_at_the_playhead() {
        let mut h = harness();
        assert!(h.state_mut().project.set_tempo(BAR, 140.0));
        at_playhead(&mut h, BAR + PPQ);
        assert_eq!(
            h.get_by_label("Tempo").value().as_deref(),
            Some("140.0 BPM")
        );
        type_into(&mut h, "Tempo", "150");
        assert_eq!(tempo(&h), [(0, 120.0), (BAR, 150.0)]);
        at_playhead(&mut h, BAR - 1);
        assert_eq!(
            h.get_by_label("Tempo").value().as_deref(),
            Some("120.0 BPM")
        );
        type_into(&mut h, "Tempo", "90");
        assert_eq!(tempo(&h), [(0, 90.0), (BAR, 150.0)]);
    }

    #[test]
    fn the_tempo_field_keeps_the_change_it_began_on_while_the_playhead_moves() {
        let mut h = harness();
        assert!(h.state_mut().project.set_tempo(BAR, 140.0));
        // Typing begins before the change; the song plays on past it before Enter.
        at_playhead(&mut h, BAR - PPQ);
        h.get_by_label("Tempo").click();
        h.run();
        at_playhead(&mut h, BAR + PPQ);
        h.get_by_label("Tempo").type_text("100");
        h.run();
        h.key_press(Key::Enter);
        h.run();
        assert_eq!(tempo(&h), [(0, 100.0), (BAR, 140.0)]);
        // A drag begun after the change sets it, though the playhead loops back before it.
        let field = h.get_by_label("Tempo").rect().center();
        h.hover_at(field);
        h.run();
        h.drag_at(field);
        h.run();
        for dx in [10.0, 20.0, 30.0, 40.0] {
            h.hover_at(field + eframe::egui::vec2(dx, 0.0));
            h.run();
        }
        at_playhead(&mut h, 0);
        h.drop_at(field + eframe::egui::vec2(40.0, 0.0));
        h.run();
        let after = tempo(&h);
        assert_eq!(after[0], (0, 100.0), "the start's tempo stays");
        assert!(after[1].1 > 140.0, "{after:?}");
    }

    #[test]
    fn positions_read_as_bar_beat_and_parse_back() {
        let four = Meter::new(TimeSignature::FOUR_FOUR);
        let cases = [
            (0, "1.1"),
            (BAR + PPQ, "2.2"),
            (2 * BAR + PPQ + PPQ / 2, "3.2.3"),
            (2 * BAR + PPQ + PPQ / 2 + 7, "3.2.3.7"),
        ];
        for (tick, text) in cases {
            assert_eq!(position_text(tick, &four), text);
            assert_eq!(parse_position(text, &four), Some(tick), "{text}");
        }
        assert_eq!(parse_position(" 5 ", &four), Some(4 * BAR), "a bar alone");
        for wrong in ["0", "1.5", "1.1.5", "1.1.1.240", "1.1.1.1.1", "x", "2.", ""] {
            assert_eq!(parse_position(wrong, &four), None, "{wrong:?}");
        }
        // In 6/8 a beat is an eighth note, two 16ths long.
        let six_eight = Meter::new(TimeSignature { beats: 6, unit: 8 });
        assert_eq!(position_text(3 * PPQ + PPQ / 2, &six_eight), "2.2");
        assert_eq!(
            parse_position("1.6.2", &six_eight),
            Some(5 * PPQ / 2 + PPQ / 4)
        );
        assert_eq!(parse_position("1.7", &six_eight), None);
        // Through a signature change: 4/4, then 3/4 from bar 3.
        let mut project = Project::default();
        assert!(project.set_time_signature(2 * BAR, TimeSignature { beats: 3, unit: 4 }));
        let turning = project.meter();
        let cases = [
            (2 * BAR - PPQ, "2.4"),
            (2 * BAR + 2 * PPQ, "3.3"),
            (2 * BAR + 3 * PPQ, "4.1"),
        ];
        for (tick, text) in cases {
            assert_eq!(position_text(tick, turning), text);
            assert_eq!(parse_position(text, turning), Some(tick), "{text}");
        }
        assert_eq!(parse_position("3.4", turning), None, "3/4 has 3 beats");
    }

    #[test]
    fn setting_a_loop_edge_keeps_the_other_one_and_switches_looping_on() {
        let mut transport = Transport::default();
        let mut project = Project::default();
        // Off, the edges come from the loop it would come back with: the first 4 bars.
        assert!(transport.set_loop_start(&mut project, BAR));
        assert_eq!(project.loop_range(), Some((BAR, 4 * BAR)));
        assert!(transport.set_loop_end(&mut project, 2 * BAR));
        assert_eq!(project.loop_range(), Some((BAR, 2 * BAR)));
        assert!(!transport.set_loop_end(&mut project, 2 * BAR), "no change");
        // Past the other edge, the loop runs a bar from the new one.
        assert!(transport.set_loop_start(&mut project, 5 * BAR));
        assert_eq!(project.loop_range(), Some((5 * BAR, 6 * BAR)));
        assert!(transport.set_loop_end(&mut project, 3 * BAR));
        assert_eq!(project.loop_range(), Some((2 * BAR, 3 * BAR)));
        assert!(
            !transport.set_loop_end(&mut project, 0),
            "a loop can't end at 0"
        );
        assert_eq!(project.loop_range(), Some((2 * BAR, 3 * BAR)));
    }

    /// Types `text` into the drag-value field named `name`, then presses Enter. A click
    /// opens it for typing, with its text selected.
    fn type_into(h: &mut Harness<'_, State>, name: &str, text: &str) {
        h.get_by_label(name).click();
        h.run();
        h.get_by_label(name).type_text(text);
        h.run();
        h.key_press(Key::Enter);
        h.run();
    }

    #[test]
    fn typing_a_loop_edge_sets_it_and_switches_looping_on() {
        let mut h = harness();
        type_into(&mut h, "Loop start", "2.1");
        assert_eq!(h.state().project.loop_range(), Some((BAR, 4 * BAR)));
        type_into(&mut h, "Loop end", "3.3");
        assert_eq!(
            h.state().project.loop_range(),
            Some((BAR, 2 * BAR + 2 * PPQ))
        );
        assert!(h.state().outputs.iter().any(|o| o.loop_changed));
    }

    #[test]
    fn the_length_field_sets_whole_bars_down_to_the_last_notes_bar() {
        let mut h = harness();
        type_into(&mut h, "Length", "8");
        assert_eq!(h.state().project.length(), 8 * BAR);
        assert!(h.state().outputs.iter().any(|o| o.song_changed));
        let track = h.state_mut().project.track_mut(0).unwrap();
        track.add_note(synth_core::song::Note::new(5 * BAR, PPQ, 60));
        type_into(&mut h, "Length", "2");
        assert_eq!(
            h.state().project.length(),
            6 * BAR,
            "the note's bar ends the song"
        );
    }
}
