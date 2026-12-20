//! The drum grid (beta design §6.4): a drum track's hits, a row per drum and a column per
//! step of each bar, in that bar's time signature. The hits are the track's notes.
//!
//! - Rows, by key from the top: the keys the instrument's zones play (a zone on one key,
//!   or a fixed-pitch zone's root), a Classic synth drum's own key, and every key the track
//!   has notes on, so no hit is hidden. Each is named for its General MIDI drum, and a
//!   Classic synth drum's for the instrument.
//! - Columns: the snap's steps (1/16 for Bar and Off), counted afresh from each bar line,
//!   so a bar's last step is short where the step doesn't divide it.
//! - Click a step: add a hit there, a note a step long at [`NORMAL`], or remove the hits
//!   there. Shift-click: add a hit at [`ACCENT`], or accent the hits there, or take the
//!   accent off hits that all have it.
//! - Click a row's name: hear its drum.
//! - Keyboard: the arrows move between steps, Space or Enter toggles one, and Shift with
//!   either accents it; a name plays with Space or Enter.

use std::collections::BTreeSet;
use std::ops::Range;

use eframe::egui::accesskit::Role;
use eframe::egui::{
    Align2, Button, Color32, Event, FontId, Key, Rect, ScrollArea, Sense, Stroke, StrokeKind, Ui,
    WidgetInfo, vec2,
};
use synth_core::instrument::{Category, Instrument};
use synth_core::song::{Note, Project, TimeSignature, Track};

use super::canvas::note_name;
use crate::actions;
use crate::library;
use crate::theme;
use crate::tours::{self, Spot};
use crate::transport::Snap;

/// A hit's velocity, and an accented one's.
pub const NORMAL: f32 = 0.7;
pub const ACCENT: f32 = 0.95;
/// The names' column, a row's height, a step's width, the gap between bars and the bar
/// numbers' strip above the steps, in points.
const NAMES_WIDTH: f32 = 120.0;
const ROW_HEIGHT: f32 = 24.0;
const STEP_WIDTH: f32 = 22.0;
const BAR_GAP: f32 = 6.0;
const HEADER_HEIGHT: f32 = 20.0;
/// How to use the steps and the names, for the status bar while the pointer is over them.
const STEP_HINT: &str = "Click a step to add or remove a hit · Shift-click to accent it · \
                         arrows move, Space or Enter toggles, with Shift accents";
const NAME_HINT: &str = "Click a drum's name to hear it";
/// Rows for drums whose zones name no keys: kick, snare and closed hi-hat, as the
/// Library's groove plays.
const FALLBACK_ROWS: [u8; 3] = [36, 38, 42];
/// The General MIDI drums, from key 35.
const GM_FIRST: u8 = 35;
const GM_DRUMS: [&str; 47] = [
    "Bass drum",
    "Kick",
    "Side stick",
    "Snare",
    "Hand clap",
    "Electric snare",
    "Low floor tom",
    "Closed hi-hat",
    "High floor tom",
    "Pedal hi-hat",
    "Low tom",
    "Open hi-hat",
    "Low-mid tom",
    "High-mid tom",
    "Crash",
    "High tom",
    "Ride",
    "China cymbal",
    "Ride bell",
    "Tambourine",
    "Splash",
    "Cowbell",
    "Crash 2",
    "Vibraslap",
    "Ride 2",
    "High bongo",
    "Low bongo",
    "Muted high conga",
    "Open high conga",
    "Low conga",
    "High timbale",
    "Low timbale",
    "High agogo",
    "Low agogo",
    "Cabasa",
    "Maracas",
    "Short whistle",
    "Long whistle",
    "Short guiro",
    "Long guiro",
    "Claves",
    "High wood block",
    "Low wood block",
    "Muted cuica",
    "Open cuica",
    "Muted triangle",
    "Open triangle",
];

/// Whether `inst` is drums, which the grid shows: a kit (category Drums), an instrument
/// whose every zone plays at fixed pitch, or a Classic synth drum.
pub fn is_drums(inst: &Instrument) -> bool {
    let zones = inst.zones();
    inst.category == Category::Drums
        || (!zones.is_empty() && zones.iter().all(|z| z.fixed_pitch))
        || library::piece_key(inst).is_some()
}

/// The keys of `track`'s rows, from the top.
pub fn rows(track: &Track) -> Vec<u8> {
    let inst = &track.instrument;
    let mut keys: BTreeSet<u8> = (inst.zones().iter())
        .filter_map(|z| match z.keys {
            (low, high) if low == high => Some(low),
            (low, high) if z.fixed_pitch => Some(z.root.clamp(low, high)),
            _ => None,
        })
        .collect();
    keys.extend(library::piece_key(inst));
    if keys.is_empty() {
        keys.extend(FALLBACK_ROWS);
    }
    keys.extend(track.notes().iter().map(|n| n.key));
    keys.into_iter().collect()
}

/// The name of `inst`'s drum on `key`: a Classic synth drum's own, else the General MIDI
/// drum's, else the note's ("C6").
pub fn drum_name(inst: &Instrument, key: u8) -> String {
    if library::piece_key(inst) == Some(key) {
        return inst.name.clone();
    }
    (key.checked_sub(GM_FIRST))
        .and_then(|i| GM_DRUMS.get(usize::from(i)))
        .map_or_else(|| note_name(key), |&name| name.to_owned())
}

/// A step's length in ticks with `snap`, in `sig`: the snap's, but 1/16 for Bar and Off,
/// which would give a step a bar or a tick long.
pub fn step(snap: Snap, sig: TimeSignature) -> u32 {
    match snap {
        Snap::Bar | Snap::Off => Snap::Sixteenth,
        snap => snap,
    }
    .step(sig)
}

/// How far an empty step's edge goes from the border colour towards the muted one: far
/// enough to stand 3:1 from the pane and from both beat shades in both themes (WCAG 2.1
/// SC 1.4.11), so every step can be seen.
const EMPTY_EDGE: f32 = 0.75;
/// The share of the accent in the softest hit's fill; louder hits take more of it, up to
/// all of it. The softest still stands 3:1 from either beat shade and the pane in both
/// themes, whichever accent the settings choose.
const SOFTEST_FILL: f32 = 0.85;

/// A step's ground in palette `p`: beats alternate between the raised colour and the
/// background, so the bar reads. Neither is the pane's colour, the panel.
fn ground(p: &theme::Palette, odd: bool) -> Color32 {
    if odd { p.background } else { p.raised }
}

/// The edge drawn around an empty step.
fn empty_edge(p: &theme::Palette) -> Color32 {
    theme::mix(p.border, p.muted, EMPTY_EDGE)
}

/// The fill of a step on `ground` holding hits, the loudest at `loudest`: the accent, as
/// the Piano roll's notes, more strongly the louder it is.
fn hit_fill(p: &theme::Palette, ground: Color32, loudest: f32) -> Color32 {
    let strength = SOFTEST_FILL + (1.0 - SOFTEST_FILL) * loudest.clamp(0.0, 1.0);
    theme::mix(ground, p.accent, strength)
}

/// The colour of an accented step's dot: the text colour that reads on its `fill`, or the
/// fill itself where notes `off` the step leave the ground inside its ring.
fn accent_dot(fill: Color32, off: bool) -> Color32 {
    if off { fill } else { theme::text_on(fill) }
}

/// Whether a hit at `vel` shows as accented: nearer [`ACCENT`] than [`NORMAL`].
pub fn is_accent(vel: f32) -> bool {
    vel >= (NORMAL + ACCENT) / 2.0
}

/// A bar of the grid.
struct Bar {
    /// From 0.
    number: u32,
    start: u32,
    end: u32,
    step: u32,
    beat: u32,
    /// Its time signature, where it changes (and at the first bar).
    change: Option<TimeSignature>,
    /// Its left edge, from the first bar's.
    x: f32,
}

impl Bar {
    fn steps(&self) -> u32 {
        (self.end - self.start).div_ceil(self.step)
    }

    fn width(&self) -> f32 {
        self.steps() as f32 * STEP_WIDTH
    }

    /// The ticks step `i` covers, ending by the bar's end.
    fn cell(&self, i: u32) -> Range<u32> {
        let start = self.start + i * self.step;
        start..(start + self.step).min(self.end)
    }
}

/// The song's bars, each in its time signature, with steps of `snap`.
fn bars(project: &Project, snap: Snap) -> Vec<Bar> {
    let meter = project.meter();
    let mut bars = Vec::new();
    let mut x = 0.0;
    for number in 0.. {
        let Some(start) = meter.bar_tick(number).filter(|&t| t < project.length()) else {
            break;
        };
        let change = meter.at_bar(number);
        let sig = change.signature;
        let bar = Bar {
            number,
            start,
            end: start + sig.bar(),
            step: step(snap, sig),
            beat: sig.beat(),
            change: (change.bar == number).then_some(sig),
            x,
        };
        x += bar.width() + BAR_GAP;
        bars.push(bar);
    }
    bars
}

/// The indices of `notes`' hits on `key` in `cell`: the notes on it starting there.
fn hits(notes: &[Note], key: u8, cell: Range<u32>) -> impl Iterator<Item = usize> + '_ {
    let first = notes.partition_point(|n| n.start < cell.start);
    let end = notes.partition_point(|n| n.start < cell.end);
    (first..end).filter(move |&i| notes[i].key == key)
}

/// What a click on the step `cell` of `key`'s row does to `track`, `accent` if with Shift;
/// the name of its undo step. Without hits there, it adds one a step long; else a click
/// removes them, and Shift accents them, or takes the accent off if they all have it.
pub fn toggle(track: &mut Track, key: u8, cell: Range<u32>, accent: bool) -> &'static str {
    let there: Vec<usize> = hits(track.notes(), key, cell.clone()).collect();
    if there.is_empty() {
        let vel = if accent { ACCENT } else { NORMAL };
        let hit = Note {
            start: cell.start,
            len: cell.end - cell.start,
            key,
            vel,
        };
        track.add_note(hit).expect("a step is a valid note");
        return if accent { "Add accent" } else { "Add hit" };
    }
    if !accent {
        track.remove_notes(&there);
        return "Remove hit";
    }
    let accented = there.iter().all(|&i| is_accent(track.notes()[i].vel));
    let vel = if accented { NORMAL } else { ACCENT };
    track
        .edit_notes(&there, |note| Note { vel, ..note })
        .expect("velocities in range");
    if accented {
        "Remove accent"
    } else {
        "Accent hit"
    }
}

/// Whether Shift was held for this frame's click: by the key or button that made it.
fn shift_click(ui: &Ui) -> bool {
    ui.input(|i| {
        i.modifiers.shift
            || i.events.iter().any(|e| match e {
                Event::Key {
                    key: Key::Enter | Key::Space,
                    pressed: true,
                    modifiers,
                    ..
                }
                | Event::PointerButton {
                    pressed: false,
                    modifiers,
                    ..
                } => modifiers.shift,
                _ => false,
            })
    })
}

/// What happened in the drum grid, for the app.
#[derive(Debug, Default)]
pub struct GridOutput {
    /// The notes changed: the name of the undo step.
    pub edit: Option<&'static str>,
    /// The key of the row whose name was pressed, to play its drum.
    pub play: Option<u8>,
}

pub struct DrumGrid<'a> {
    project: &'a mut Project,
    track: usize,
    snap: Snap,
}

impl<'a> DrumGrid<'a> {
    /// A drum grid for track `track` of `project`, in sixteenths.
    pub fn new(project: &'a mut Project, track: usize) -> Self {
        Self {
            project,
            track,
            snap: Snap::Sixteenth,
        }
    }

    /// Steps of `snap` (see [`step`]).
    pub fn snap(mut self, snap: Snap) -> Self {
        self.snap = snap;
        self
    }

    /// Shows the grid in the space left in `ui`; for a track that isn't drums, says so.
    pub fn show(self, ui: &mut Ui) -> GridOutput {
        let mut out = GridOutput::default();
        let Some(track) = self.project.tracks().get(self.track) else {
            return out;
        };
        let inst = &track.instrument;
        if !is_drums(inst) {
            let text = format!(
                "This track plays {}, which isn't drums. Select a drum track, or give this \
                 one Drums from the Library.",
                inst.name
            );
            super::empty_hint(ui, ui.available_rect_before_wrap(), &text, None);
            return out;
        }
        let rows = rows(track);
        let names: Vec<String> = rows.iter().map(|&key| drum_name(inst, key)).collect();
        let bars = bars(self.project, self.snap);
        let notes = track.notes();
        let p = theme::palette(ui.visuals());
        let id = ui.make_persistent_id("drum grid");
        let height = HEADER_HEIGHT + rows.len() as f32 * ROW_HEIGHT;
        // The step clicked, and the step the arrows move to.
        let mut clicked: Option<(u8, Range<u32>, bool)> = None;
        let mut moved: Option<(usize, usize, u32)> = None;

        let grid = ScrollArea::vertical()
            .id_salt(id.with("rows"))
            .auto_shrink(false)
            .show(ui, |ui| {
                ui.horizontal_top(|ui| {
                    let (column, _) =
                        ui.allocate_exact_size(vec2(NAMES_WIDTH, height), Sense::hover());
                    for (r, (&key, name)) in rows.iter().zip(&names).enumerate() {
                        let rect = Rect::from_min_size(
                            column.min + vec2(0.0, HEADER_HEIGHT + r as f32 * ROW_HEIGHT),
                            vec2(NAMES_WIDTH, ROW_HEIGHT),
                        )
                        .shrink2(vec2(0.0, 1.0));
                        let button = Button::new(name.as_str()).truncate().min_size(rect.size());
                        let response = ui.put(rect, button);
                        actions::status_hint(&response, NAME_HINT);
                        if actions::describe(response, name, "Plays this drum.", Ok(())).clicked() {
                            out.play = Some(key);
                        }
                    }
                    ScrollArea::horizontal()
                        .id_salt(id.with("steps"))
                        .auto_shrink([false, true])
                        .show_viewport(ui, |ui, viewport| {
                            let width = bars.last().map_or(0.0, |b| b.x + b.width());
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(width, height), Sense::hover());
                            let origin = rect.min;
                            let at = |b: &Bar, r: usize, i: u32| {
                                Rect::from_min_size(
                                    origin
                                        + vec2(
                                            b.x + i as f32 * STEP_WIDTH,
                                            HEADER_HEIGHT + r as f32 * ROW_HEIGHT,
                                        ),
                                    vec2(STEP_WIDTH, ROW_HEIGHT),
                                )
                                .shrink(1.0)
                            };
                            let cell_id = |key: u8, start: u32| id.with((key, start));
                            let painter = ui.painter().clone();
                            let font = FontId::proportional(theme::SMALL_SIZE);
                            let shown = (bars.iter().enumerate())
                                .filter(|(_, b)| {
                                    b.x < viewport.max.x && b.x + b.width() > viewport.min.x
                                })
                                .map(|(index, b)| {
                                    let first = ((viewport.min.x - b.x) / STEP_WIDTH).max(0.0);
                                    let last = ((viewport.max.x - b.x) / STEP_WIDTH).ceil();
                                    let steps = first as u32..(last as u32).min(b.steps());
                                    (index, b, steps)
                                });
                            for (_, b, _) in shown.clone() {
                                let label = match b.change {
                                    Some(sig) => format!("{}  {sig}", b.number + 1),
                                    None => (b.number + 1).to_string(),
                                };
                                let corner = origin + vec2(b.x + 2.0, 2.0);
                                painter.text(
                                    corner,
                                    Align2::LEFT_TOP,
                                    label,
                                    font.clone(),
                                    p.muted,
                                );
                            }
                            for (r, (&key, name)) in rows.iter().zip(&names).enumerate() {
                                for (index, b, steps) in shown.clone() {
                                    for i in steps {
                                        let cell = b.cell(i);
                                        let rect = at(b, r, i);
                                        let response = ui.interact(
                                            rect,
                                            cell_id(key, cell.start),
                                            Sense::click(),
                                        );
                                        let (count, loudest, off) = hits(notes, key, cell.clone())
                                            .fold(
                                                (0, 0.0_f32, false),
                                                |(count, loudest, off), n| {
                                                    let note = notes[n];
                                                    (
                                                        count + 1,
                                                        loudest.max(note.vel),
                                                        off || note.start != cell.start,
                                                    )
                                                },
                                            );
                                        let odd = ((cell.start - b.start) / b.beat) % 2 == 1;
                                        let ground = ground(&p, odd);
                                        painter.rect_filled(rect, theme::CHIP_RADIUS, ground);
                                        if count == 0 {
                                            painter.rect_stroke(
                                                rect,
                                                theme::CHIP_RADIUS,
                                                Stroke::new(1.0, empty_edge(&p)),
                                                StrokeKind::Inside,
                                            );
                                        } else {
                                            let fill = hit_fill(&p, ground, loudest);
                                            if off {
                                                // Off the step: ringed, not filled.
                                                painter.rect_stroke(
                                                    rect.shrink(1.0),
                                                    theme::CHIP_RADIUS,
                                                    Stroke::new(2.0, fill),
                                                    StrokeKind::Inside,
                                                );
                                            } else {
                                                painter.rect_filled(rect, theme::CHIP_RADIUS, fill);
                                            }
                                            if is_accent(loudest) {
                                                // On the fill, or inside a ring on the ground.
                                                let dot = accent_dot(fill, off);
                                                painter.circle_filled(rect.center(), 3.0, dot);
                                            }
                                        }
                                        if response.hovered() {
                                            painter.rect_stroke(
                                                rect,
                                                theme::CHIP_RADIUS,
                                                Stroke::new(1.0, p.text),
                                                StrokeKind::Outside,
                                            );
                                        }
                                        actions::status_hint(&response, STEP_HINT);
                                        let label = || {
                                            format!("{name}, bar {}, step {}", b.number + 1, i + 1)
                                        };
                                        response.widget_info(|| {
                                            let mut value = match (count, is_accent(loudest)) {
                                                (0, _) => "Empty",
                                                (_, false) => "Hit",
                                                (_, true) => "Accented hit",
                                            }
                                            .to_owned();
                                            if off {
                                                value.push_str(", off the step");
                                            }
                                            WidgetInfo {
                                                current_text_value: Some(value),
                                                ..WidgetInfo::selected(
                                                    Role::CheckBox,
                                                    true,
                                                    count > 0,
                                                    label(),
                                                )
                                            }
                                        });
                                        if response.clicked() {
                                            clicked = Some((key, cell.clone(), shift_click(ui)));
                                        }
                                        if response.has_focus() {
                                            ui.memory_mut(|m| {
                                                m.set_focus_lock_filter(response.id, super::ARROWS)
                                            });
                                            let pressed = |key| ui.input(|i| i.key_pressed(key));
                                            let last_row = rows.len() - 1;
                                            moved = if pressed(Key::ArrowUp) && r > 0 {
                                                Some((r - 1, index, i))
                                            } else if pressed(Key::ArrowDown) && r < last_row {
                                                Some((r + 1, index, i))
                                            } else if pressed(Key::ArrowLeft) {
                                                match (i, index) {
                                                    (0, 0) => None,
                                                    (0, _) => Some((
                                                        r,
                                                        index - 1,
                                                        bars[index - 1].steps() - 1,
                                                    )),
                                                    _ => Some((r, index, i - 1)),
                                                }
                                            } else if pressed(Key::ArrowRight) {
                                                if i + 1 < b.steps() {
                                                    Some((r, index, i + 1))
                                                } else if index + 1 < bars.len() {
                                                    Some((r, index + 1, 0))
                                                } else {
                                                    None
                                                }
                                            } else {
                                                moved
                                            };
                                        }
                                    }
                                }
                            }
                            // The step the arrows reach comes into view with the focus.
                            if let Some((r, index, i)) = moved {
                                let b = &bars[index];
                                let target = cell_id(rows[r], b.cell(i).start);
                                ui.memory_mut(|m| m.request_focus(target));
                                ui.scroll_to_rect(at(b, r, i), None);
                            }
                        });
                });
            });
        let content = Rect::from_min_size(grid.inner_rect.min, grid.content_size);
        tours::spot(ui, Spot::DrumGrid, content.intersect(grid.inner_rect));

        if let Some((key, cell, accent)) = clicked
            && let Some(track) = self.project.track_mut(self.track)
        {
            out.edit = Some(toggle(track, key, cell, accent));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use eframe::egui::Modifiers;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use synth_core::song::{BAR, PPQ};

    use super::*;

    struct State {
        project: Project,
        snap: Snap,
        /// Every output, oldest first.
        outputs: Vec<GridOutput>,
    }

    /// The recorded kit, Drums.
    fn kit() -> Instrument {
        let json = include_str!("../../../../library/drums.instrument.json");
        synth_core::file::instrument_from_json(json).unwrap()
    }

    /// A song of 4/4 then 3/4 from bar 2, with `notes` on its first track, which plays
    /// `inst`.
    fn song(inst: Instrument, notes: &[Note]) -> Project {
        let mut project = Project::default();
        assert!(project.set_time_signature(BAR, TimeSignature { beats: 3, unit: 4 }));
        let track = project.track_mut(0).unwrap();
        track.instrument = Arc::new(inst);
        for &note in notes {
            track.add_note(note).unwrap();
        }
        project
    }

    fn harness(project: Project) -> Harness<'static, State> {
        let mut h = Harness::builder()
            .with_size(vec2(900.0, 400.0))
            .build_ui_state(
                |ui, state: &mut State| {
                    let out = DrumGrid::new(&mut state.project, 0)
                        .snap(state.snap)
                        .show(ui);
                    state.outputs.push(out);
                },
                State {
                    project,
                    snap: Snap::Sixteenth,
                    outputs: Vec::new(),
                },
            );
        h.run();
        h
    }

    fn step_label(drum: &str, bar: u32, step: u32) -> String {
        format!("{drum}, bar {bar}, step {step}")
    }

    fn has_step(h: &Harness<'_, State>, drum: &str, bar: u32, step: u32) -> bool {
        h.query_by_label(&step_label(drum, bar, step)).is_some()
    }

    /// What step `step` of bar `bar` in `drum`'s row says it holds.
    fn holds(h: &Harness<'_, State>, drum: &str, bar: u32, step: u32) -> String {
        let label = step_label(drum, bar, step);
        h.get_by_label(&label).value().unwrap_or_default()
    }

    fn click(h: &mut Harness<'_, State>, drum: &str, bar: u32, step: u32, modifiers: Modifiers) {
        h.get_by_label(&step_label(drum, bar, step))
            .click_modifiers(modifiers);
        h.run();
    }

    fn notes(h: &Harness<'_, State>) -> Vec<Note> {
        h.state().project.tracks()[0].notes().to_vec()
    }

    /// The name of the last edit's undo step.
    fn last_edit(h: &Harness<'_, State>) -> Option<&'static str> {
        h.state().outputs.iter().rev().find_map(|o| o.edit)
    }

    fn hit(start: u32, len: u32, key: u8, vel: f32) -> Note {
        Note {
            start,
            len,
            key,
            vel,
        }
    }

    fn names(h: &Harness<'_, State>) -> Vec<String> {
        (h.get_all_by_role(Role::Button))
            .map(|b| b.accesskit_node().label().unwrap_or_default())
            .collect()
    }

    #[test]
    fn a_row_per_drum_by_key_and_steps_follow_each_bars_time_signature() {
        let mut h = harness(song(kit(), &[]));
        assert_eq!(
            names(&h),
            [
                "Bass drum",
                "Kick",
                "Snare",
                "Closed hi-hat",
                "Pedal hi-hat",
                "Low tom",
                "Open hi-hat",
                "High-mid tom",
                "Crash",
                "Ride",
                "Ride bell"
            ]
        );
        // Sixteen 16ths in a 4/4 bar, twelve in a 3/4 one.
        assert!(has_step(&h, "Ride bell", 1, 16) && !has_step(&h, "Kick", 1, 17));
        assert!(has_step(&h, "Kick", 2, 12) && !has_step(&h, "Kick", 2, 13));
        // Eighth-note triplets: twelve, then nine.
        h.state_mut().snap = Snap::EighthTriplet;
        h.run();
        assert!(has_step(&h, "Kick", 1, 12) && !has_step(&h, "Kick", 1, 13));
        assert!(has_step(&h, "Kick", 2, 9) && !has_step(&h, "Kick", 2, 10));
        // A snap of a bar, or none, gives 16ths.
        for snap in [Snap::Bar, Snap::Off] {
            h.state_mut().snap = snap;
            h.run();
            assert!(has_step(&h, "Kick", 1, 16) && !has_step(&h, "Kick", 1, 17));
        }
    }

    #[test]
    fn a_click_adds_or_removes_a_hit_and_shift_click_accents_it() {
        let mut h = harness(song(kit(), &[]));
        let sixteenth = PPQ / 4;
        assert_eq!(holds(&h, "Kick", 1, 1), "Empty");
        click(&mut h, "Kick", 1, 1, Modifiers::NONE);
        assert_eq!(last_edit(&h), Some("Add hit"));
        assert_eq!(notes(&h), [hit(0, sixteenth, 36, NORMAL)]);
        assert_eq!(holds(&h, "Kick", 1, 1), "Hit");
        // In the 3/4 bar, its fourth 16th.
        click(&mut h, "Snare", 2, 4, Modifiers::NONE);
        assert_eq!(
            notes(&h)[1],
            hit(BAR + 3 * sixteenth, sixteenth, 38, NORMAL)
        );
        click(&mut h, "Kick", 1, 1, Modifiers::SHIFT);
        assert_eq!(last_edit(&h), Some("Accent hit"));
        assert_eq!(notes(&h)[0].vel, ACCENT);
        assert_eq!(holds(&h, "Kick", 1, 1), "Accented hit");
        click(&mut h, "Kick", 1, 1, Modifiers::SHIFT);
        assert_eq!(last_edit(&h), Some("Remove accent"));
        assert_eq!(notes(&h)[0].vel, NORMAL);
        click(&mut h, "Kick", 1, 1, Modifiers::NONE);
        assert_eq!(last_edit(&h), Some("Remove hit"));
        assert_eq!(notes(&h), [hit(BAR + 3 * sixteenth, sixteenth, 38, NORMAL)]);
        click(&mut h, "Closed hi-hat", 1, 3, Modifiers::SHIFT);
        assert_eq!(last_edit(&h), Some("Add accent"));
        assert_eq!(notes(&h)[0], hit(2 * sixteenth, sixteenth, 42, ACCENT));
    }

    #[test]
    fn a_hit_lasts_its_step_and_a_bars_short_last_step_ends_with_the_bar() {
        let mut project = song(kit(), &[]);
        // Bar 3 in 5/8: seven and a half eighth-note triplets.
        let bar_3 = BAR + 2880;
        assert!(project.set_time_signature(bar_3, TimeSignature { beats: 5, unit: 8 }));
        let mut h = harness(project);
        h.state_mut().snap = Snap::EighthTriplet;
        h.run();
        click(&mut h, "Kick", 1, 2, Modifiers::NONE);
        click(&mut h, "Kick", 3, 8, Modifiers::NONE);
        assert_eq!(
            notes(&h),
            [
                hit(PPQ / 3, PPQ / 3, 36, NORMAL),
                hit(bar_3 + 7 * PPQ / 3, PPQ / 6, 36, NORMAL)
            ]
        );
    }

    #[test]
    fn the_arrows_move_between_steps_and_space_or_enter_toggle_shift_accenting() {
        let mut h = harness(song(kit(), &[]));
        let sixteenth = PPQ / 4;
        let press = |h: &mut Harness<'_, State>, modifiers: Modifiers, key: Key| {
            h.key_press_modifiers(modifiers, key);
            h.run();
        };
        h.get_by_label(&step_label("Kick", 1, 1)).focus();
        h.run();
        // Nothing before the first step: it stays.
        press(&mut h, Modifiers::NONE, Key::ArrowLeft);
        press(&mut h, Modifiers::NONE, Key::Space);
        assert_eq!(last_edit(&h), Some("Add hit"));
        assert_eq!(notes(&h), [hit(0, sixteenth, 36, NORMAL)]);
        h.get_by_label(&step_label("Kick", 1, 16)).focus();
        h.run();
        // On from a 4/4 bar's last step to the 3/4 bar's first, then down to the snare.
        press(&mut h, Modifiers::NONE, Key::ArrowRight);
        press(&mut h, Modifiers::NONE, Key::ArrowDown);
        press(&mut h, Modifiers::SHIFT, Key::Enter);
        assert_eq!(last_edit(&h), Some("Add accent"));
        assert_eq!(notes(&h)[1], hit(BAR, sixteenth, 38, ACCENT));
        // Back to the last step of the 4/4 bar, then up past the kick to the bass drum, the
        // top row, and past it.
        press(&mut h, Modifiers::NONE, Key::ArrowLeft);
        press(&mut h, Modifiers::NONE, Key::Enter);
        assert_eq!(notes(&h)[1], hit(BAR - sixteenth, sixteenth, 38, NORMAL));
        press(&mut h, Modifiers::NONE, Key::ArrowUp);
        press(&mut h, Modifiers::NONE, Key::ArrowUp);
        press(&mut h, Modifiers::NONE, Key::ArrowUp);
        press(&mut h, Modifiers::NONE, Key::Space);
        assert!(h.get_by_label(&step_label("Bass drum", 1, 16)).is_focused());
        assert_eq!(
            notes(&h),
            [
                hit(0, sixteenth, 36, NORMAL),
                hit(BAR - sixteenth, sixteenth, 38, NORMAL),
                hit(BAR - sixteenth, sixteenth, 35, NORMAL),
                hit(BAR, sixteenth, 38, ACCENT)
            ]
        );
    }

    #[test]
    fn hits_off_the_step_or_at_other_velocities_show_as_such_and_a_click_removes_them() {
        let notes_in = [
            hit(100, 200, 36, 0.5),
            hit(240, 240, 38, 0.9),
            hit(0, 240, 90, 0.7),
        ];
        let mut h = harness(song(kit(), &notes_in));
        assert_eq!(holds(&h, "Kick", 1, 1), "Hit, off the step");
        assert_eq!(holds(&h, "Kick", 1, 2), "Empty");
        assert_eq!(holds(&h, "Snare", 1, 2), "Accented hit");
        // A note on a key the kit doesn't play gets a row of its own.
        assert_eq!(names(&h).last().map(String::as_str), Some("F#6"));
        assert_eq!(holds(&h, "F#6", 1, 1), "Hit");
        click(&mut h, "Kick", 1, 1, Modifiers::NONE);
        assert_eq!(last_edit(&h), Some("Remove hit"));
        assert_eq!(notes(&h), [notes_in[2], notes_in[1]]);
    }

    #[test]
    fn a_rows_name_plays_its_drum_and_a_classic_drum_has_its_own_row() {
        let mut h = harness(song(kit(), &[]));
        h.get_by_role_and_label(Role::Button, "Snare").click();
        h.run();
        assert!(h.state().outputs.iter().any(|o| o.play == Some(38)));
        assert!(h.state().outputs.iter().all(|o| o.edit.is_none()));
        // Space plays it from the keyboard.
        h.state_mut().outputs.clear();
        h.get_by_role_and_label(Role::Button, "Kick").focus();
        h.run();
        h.key_press(Key::Space);
        h.run();
        assert!(h.state().outputs.iter().any(|o| o.play == Some(36)));

        // Its own name, not the General MIDI "Closed hi-hat", on its preview's key.
        let hi_hat = library::classic_synth()
            .find(|i| i.name == "Hi-hat")
            .unwrap();
        let mut h = harness(song(hi_hat, &[]));
        assert_eq!(names(&h), ["Hi-hat"]);
        click(&mut h, "Hi-hat", 1, 1, Modifiers::NONE);
        assert_eq!(notes(&h), [hit(0, PPQ / 4, 42, NORMAL)]);
    }

    /// #257: in both themes and with every accent, each step state stands at least 3:1
    /// (WCAG 2.1 SC 1.4.11) from what is around it on either beat shade: an empty step's
    /// edge from the ground and the pane; a hit's fill, at any velocity, from them too; an
    /// accent's dot from what it sits on; the hover outline and the focus ring from the pane
    /// they are drawn on. The two shades, which carry no state, only need telling apart
    /// from each other and from the pane. In the dark theme the odd beats' shade was the
    /// pane's colour, so their empty steps couldn't be seen at all.
    #[test]
    fn every_step_state_stands_out_on_both_beat_shades_in_both_themes() {
        use theme::{Accent, DARK, LIGHT, contrast};
        let at_least = |a: Color32, b: Color32, ratio: f32, what: &str| {
            let c = contrast(a, b);
            assert!(c >= ratio, "{what}: {a:?} on {b:?} is {c:.2}:1");
        };
        for accent in Accent::ALL {
            let (dark, light) = accent.colours();
            for (theme, p) in [
                (
                    "dark",
                    theme::Palette {
                        accent: dark,
                        ..DARK
                    },
                ),
                (
                    "light",
                    theme::Palette {
                        accent: light,
                        ..LIGHT
                    },
                ),
            ] {
                let pane = p.panel;
                let [even, odd] = [ground(&p, false), ground(&p, true)];
                for (a, b, what) in [
                    (even, odd, "the shades"),
                    (even, pane, "even"),
                    (odd, pane, "odd"),
                ] {
                    at_least(a, b, 1.04, &format!("{theme}: {what} apart"));
                }
                at_least(p.text, pane, 3.0, &format!("{theme}: hover"));
                at_least(p.accent, pane, 3.0, &format!("{theme} {accent:?}: focus"));
                for (ground, shade) in [(even, "even"), (odd, "odd")] {
                    let on = format!("{theme} {accent:?}, {shade} beat");
                    let edge = empty_edge(&p);
                    at_least(edge, ground, 3.0, &format!("{on}: empty step's edge"));
                    at_least(edge, pane, 3.0, &format!("{on}: empty step on the pane"));
                    for vel in [0.0, NORMAL, ACCENT, 1.0] {
                        let fill = hit_fill(&p, ground, vel);
                        at_least(fill, ground, 3.0, &format!("{on}: hit at {vel}"));
                        at_least(fill, pane, 3.0, &format!("{on}: hit at {vel} on the pane"));
                        if is_accent(vel) {
                            let dot = accent_dot(fill, false);
                            at_least(dot, fill, 3.0, &format!("{on}: dot at {vel}"));
                            let ringed = accent_dot(fill, true);
                            at_least(ringed, ground, 3.0, &format!("{on}: ringed dot at {vel}"));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_track_that_isnt_drums_is_told_so_and_one_of_fixed_pitch_zones_is_drums() {
        let h = harness(song(Instrument::init(), &[]));
        assert!(h.query_by_label_contains("which isn't drums").is_some());
        assert!(h.query_all_by_role(Role::CheckBox).next().is_none());
        let mut drum = Instrument::init();
        drum.zone_mut(0).unwrap().fixed_pitch = true;
        let h = harness(song(drum, &[]));
        assert!(h.query_by_label_contains("which isn't drums").is_none());
        assert!(h.query_all_by_role(Role::CheckBox).next().is_some());
    }
}
