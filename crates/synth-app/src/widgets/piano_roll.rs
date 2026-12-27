//! The piano roll: one track's notes on a grid of bars and beats, a key strip that
//! auditions, and a ruler with the playhead, the loop and the song's end (design §9; MVP
//! design §2.7, §2.8).
//!
//! - Three tools (1, 2, 3) say what the left button does on the grid:
//!   - Select: click a note to select it, Shift-click to add or take one away, drag a box
//!     to select the notes it touches (with Shift, as well as those already selected);
//!   - Draw (the POC's way): click an empty cell to add a note with the last used length,
//!     or drag to draw one as long as the drag;
//!   - Erase: click or drag over notes to erase them.
//! - With Select or Draw, drag a note to move it, or its right edge to resize it, with the
//!   other selected notes; Ctrl-drag copies them, and the copies move. Clicking a note
//!   makes its length the one new notes get. Alt while dragging ignores snap.
//! - Right-click a note: remove it.
//! - The app's Edit commands work on the selection: [`RollView::delete`],
//!   [`RollView::copy`], [`RollView::paste`], [`RollView::duplicate`], [`RollView::shift`]
//!   and [`RollView::quantize`]. Tab gives the grid the focus, and the commands' keys still
//!   work there; the key strip, the ruler and the velocity lane are the pointer's alone.
//! - Press the key strip: audition the key (drag along it to play others).
//! - Click the ruler: seek. Drag along it: draw a new loop; drag a loop edge, or the
//!   loop's middle, to resize or move it; drag the end flag to change the song's length.
//!   Right-click it: set the loop's start or end there.
//! - Wheel / Shift+wheel / Ctrl+wheel: scroll pitch / scroll time / zoom time. The time
//!   scrolls a little past the song's end.
//! - The chord helper (beta design §6.5): [`chord_name`] names the selected notes' chord,
//!   [`RollView::invert`] turns it, and with a chord picked in [`chord_strip`], the Draw
//!   tool's click places it ([`RollView::place`]).

use std::ops::RangeInclusive;

use eframe::egui::accesskit::Role;
use eframe::egui::{
    self, Align2, Button, Color32, ComboBox, CursorIcon, Event, FontId, Id, Painter, PointerButton,
    PopupCloseBehavior, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, Tooltip,
    Ui, Vec2, WidgetInfo, pos2, vec2,
};
use synth_core::meter::Meter;
use synth_core::scales::Scales;
use synth_core::song::{Note, PITCH_CLASSES, PPQ, Project, Scale, ScaleKind, Track};
use synth_core::theory::{self, Chord};

use super::POINTER_ONLY;
use super::canvas::{is_black, note_name};
use super::timeline::{self, EDGE_GRAB, RULER_HEIGHT, RULER_HINT, RulerOutput, TimeAxis};
use crate::actions::{self, Action};
use crate::hints::NoteHint;
use crate::keyboard::{NoteEvent, NoteHolds};
use crate::theme;
use crate::tours::{self, Spot};
use crate::transport::Snap;

/// Height of a key's row, in points.
const KEY_HEIGHT: f32 = 14.0;
const KEYS_WIDTH: f32 = 44.0;
/// The velocity lane's height, at most. In a short piano roll it gives way first, so the
/// grid keeps an octave in view, down to [`MIN_VELOCITY_HEIGHT`].
const VELOCITY_HEIGHT: f32 = 90.0;
const MIN_VELOCITY_HEIGHT: f32 = 40.0;
/// The grid's height the lane leaves it while it can: an octave of rows.
const OCTAVE_HEIGHT: f32 = 12.0 * KEY_HEIGHT;
/// The lane's margins above full velocity and below none, in points.
const VELOCITY_TOP: f32 = 12.0;
const VELOCITY_BOTTOM: f32 = 8.0;
/// The softest velocity the lane sets: MIDI's 1, since a note at 0 never sounds.
const MIN_VELOCITY: f32 = 1.0 / 127.0;
/// How to use each part, for the status bar while the pointer is over it.
const DRAW_HINT: &str = "Click to add a note, or drag to draw one · drag a note to move it, \
                         or its right edge to resize · Ctrl-drag copies · right-click \
                         removes · Alt ignores the snap";
const SELECT_HINT: &str = "Click a note to select it, Shift-click to add · drag a box to \
                           select · drag selected notes to move them · Ctrl-drag copies · Alt \
                           ignores the snap";
const ERASE_HINT: &str = "Click or drag over notes to erase them";
const PLACE_HINT: &str = "Click to place the chord picked in the strip: its root lands on the \
                          row clicked, or the nearest above with that note · click the chord \
                          again to put it back";
const HINTED_HINT: &str = "A ring marks a hint: the note is outside the song's key, or clashes \
                           with another track's · the hints menu above dismisses it for the \
                           song";
/// A hint in a note's tooltip wraps at this width.
const HINT_WIDTH: f32 = 280.0;
const KEYS_HINT: &str = "Press a key to hear it · drag along the keys to play others";
const VELOCITY_HINT: &str = "Drag a note's bar to set its velocity, the other selected \
                             notes' with it · drag across the bars to draw a line through \
                             them";
/// MIDI keys.
const KEYS: f32 = 128.0;

/// What the grid's left button does (MVP design §2.7).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    /// Click notes to select them, Shift-click to add more, or drag a box around them.
    Select,
    /// Click to add a note, or drag to draw one: the POC's way.
    #[default]
    Draw,
    /// Click or drag over notes to erase them.
    Erase,
}

/// What the piano roll shows, which notes are selected, and the length new notes get. The
/// app keeps it between frames.
#[derive(Clone, Debug, PartialEq)]
pub struct RollView {
    /// The tick at the grid's left edge.
    pub left: f64,
    /// The key at the grid's top edge: key `k`'s row runs from `k + 1` down to `k`.
    pub top: f32,
    /// Points per tick.
    pub zoom: f32,
    /// The length new notes get: that of the last note added, resized or clicked.
    pub note_len: u32,
    /// What the grid's left button does.
    pub tool: Tool,
    /// The selected notes, as sorted indices into the shown track's notes.
    pub selected: Vec<usize>,
    /// The track the selection is of: showing another clears it.
    selection_track: usize,
    /// The note under the pointer in the last frame, which Delete removes while no note
    /// is selected.
    pub hovered: Option<usize>,
    /// New and dragged notes land on the scale's nearest key, while the song has a scale.
    pub snap_to_scale: bool,
    /// The other tracks' notes show faintly behind the shown track's.
    pub ghosts: bool,
    /// The chord helper's row shows under the toolbar.
    pub chord_helper: bool,
    /// Notes outside the key, and clashes, are ringed (beta design §6.6).
    pub hints: bool,
    /// The chord picked in the chord helper's strip, which the Draw tool places.
    pub chord: Option<Chord>,
    /// The chord helper's strip shows the key's seventh chords, not its triads.
    pub sevenths: bool,
}

impl Default for RollView {
    /// Bar 1 at the left, C4 in view, a 16th note 24 points wide, the Draw tool, ghost
    /// notes and the chord helper on, no hints, triads, and nothing selected.
    fn default() -> Self {
        Self {
            left: 0.0,
            top: 78.0,
            zoom: 0.1,
            note_len: PPQ / 4,
            tool: Tool::Draw,
            selected: Vec::new(),
            selection_track: 0,
            hovered: None,
            snap_to_scale: false,
            ghosts: true,
            chord_helper: true,
            hints: false,
            chord: None,
            sevenths: false,
        }
    }
}

impl RollView {
    /// Selects every note of `track`.
    pub fn select_all(&mut self, track: &Track) {
        self.selected = (0..track.notes().len()).collect();
    }

    /// Forgets the selection, for notes changed under it: undone, or a new song.
    pub fn deselect(&mut self) {
        self.selected.clear();
        self.hovered = None;
    }

    /// The selection is the shown track's: showing track `track`, after another, forgets
    /// it. The app calls it too when another track is selected, so commands never act on
    /// another track's selection while the Piano roll is out of sight.
    pub fn show_track(&mut self, track: usize) {
        if self.selection_track != track {
            self.deselect();
            self.selection_track = track;
        }
    }

    fn is_selected(&self, i: usize) -> bool {
        self.selected.binary_search(&i).is_ok()
    }

    /// Selects note `i` alone, or with `add`, toggles it.
    fn pick(&mut self, i: usize, add: bool) {
        match (add, self.selected.binary_search(&i)) {
            (false, _) => self.selected = vec![i],
            (true, Ok(at)) => {
                self.selected.remove(at);
            }
            (true, Err(at)) => self.selected.insert(at, i),
        }
    }

    fn select(&mut self, mut indices: Vec<usize>) {
        indices.sort_unstable();
        indices.dedup();
        self.selected = indices;
    }

    /// Note `i` is gone: the selected notes after it move down a place.
    fn forget(&mut self, i: usize) {
        self.selected.retain(|&s| s != i);
        for s in &mut self.selected {
            if *s > i {
                *s -= 1;
            }
        }
        self.hovered = None;
    }

    /// Deletes the selected notes, or with none selected, the note under the pointer;
    /// returns whether any went.
    pub fn delete(&mut self, track: &mut Track) -> bool {
        if self.selected.is_empty() {
            return self
                .hovered
                .take()
                .is_some_and(|i| track.remove_note(i).is_some());
        }
        let removed = track.remove_notes(&self.selected);
        self.deselect();
        !removed.is_empty()
    }

    /// The selected notes, in order.
    pub fn copy(&self, track: &Track) -> Vec<Note> {
        let notes = track.notes();
        self.selected
            .iter()
            .filter_map(|&i| notes.get(i).copied())
            .collect()
    }

    /// Adds `notes`, moved together so the earliest starts at `at`, and selects them;
    /// returns whether they went in.
    pub fn paste(&mut self, track: &mut Track, notes: &[Note], at: u32) -> bool {
        let Some(first) = notes.iter().map(|n| n.start).min() else {
            return false;
        };
        let moved: Option<Vec<Note>> = notes
            .iter()
            .map(|&n| {
                let start = (n.start - first).checked_add(at)?;
                Some(Note { start, ..n })
            })
            .collect();
        let Some(indices) = moved.and_then(|moved| track.add_notes(&moved)) else {
            return false;
        };
        self.select(indices);
        true
    }

    /// Copies the selected notes to just after them, as far on as they span rounded up
    /// to the snap step, and selects the copies; returns whether they went in.
    pub fn duplicate(&mut self, track: &mut Track, snap: u32) -> bool {
        let notes = self.copy(track);
        let first = notes.iter().map(|n| n.start).min();
        let end = notes.iter().map(Note::end).max();
        let (Some(first), Some(end)) = (first, end) else {
            return false;
        };
        let span = (end - first).div_ceil(snap).max(1).saturating_mul(snap);
        first
            .checked_add(span)
            .is_some_and(|at| self.paste(track, &notes, at))
    }

    /// Moves the selected notes `ticks` later and `keys` higher, all or none: `false` if
    /// any would go before the song's start or off the keyboard.
    pub fn shift(&mut self, track: &mut Track, ticks: i64, keys: i16) -> bool {
        self.shifted(track, ticks, keys).is_some()
    }

    /// [`RollView::shift`], returning the selected notes' new indices in the order the
    /// selection had them.
    fn shifted(&mut self, track: &mut Track, ticks: i64, keys: i16) -> Option<Vec<usize>> {
        let picked = self.copy(track);
        let earliest = picked.iter().map(|n| n.start).min()?;
        let lowest = picked.iter().map(|n| n.key).min()?;
        let highest = picked.iter().map(|n| n.key).max()?;
        let fits = i64::from(earliest) + ticks >= 0
            && i16::from(lowest) + keys >= 0
            && i16::from(highest) + keys <= 127;
        if !fits || (ticks, keys) == (0, 0) {
            return None;
        }
        let moved = track.edit_notes(&self.selected, |n| Note {
            // Past the last tick, the note is invalid and nothing moves.
            start: u32::try_from(i64::from(n.start) + ticks).unwrap_or(u32::MAX),
            key: (i16::from(n.key) + keys) as u8,
            ..n
        })?;
        self.select(moved.clone());
        Some(moved)
    }

    /// Moves each selected note's start to the nearest step of `snap`'s grid in `meter`;
    /// returns whether the notes could take their places.
    pub fn quantize(&mut self, track: &mut Track, snap: Snap, meter: &Meter) -> bool {
        let moved = track.edit_notes(&self.selected, |n| Note {
            start: snap.nearest(meter, f64::from(n.start)),
            ..n
        });
        moved.is_some_and(|moved| {
            self.select(moved);
            true
        })
    }

    /// Adds the picked chord at `start`, its notes as long as new notes are, its lowest
    /// note on `lowest` or the nearest key above with that note ([`Chord::keys`]), and
    /// selects it; returns whether it went in.
    pub fn place(&mut self, track: &mut Track, lowest: u8, start: u32) -> bool {
        let Some(keys) = self.chord.and_then(|chord| chord.keys(lowest)) else {
            return false;
        };
        let notes: Vec<Note> = keys
            .into_iter()
            .map(|key| Note::new(0, self.note_len, key))
            .collect();
        self.paste(track, &notes, start)
    }

    /// Turns the selected notes, as a chord, to its next inversion (`up`) or previous one
    /// ([`inverted`]); returns whether they could.
    pub fn invert(&mut self, track: &mut Track, up: bool) -> bool {
        let keys: Vec<u8> = self.copy(track).iter().map(|n| n.key).collect();
        let Ok(turned) = inverted(&keys, up) else {
            return false;
        };
        let mut turned = turned.into_iter();
        let edit = |n: Note| Note {
            key: turned.next().expect("a key for each selected note"),
            ..n
        };
        track.edit_notes(&self.selected, edit).is_some()
    }
}

/// Why the chord helper can't turn the selected notes.
pub const NOT_A_CHORD: &str = "The selected notes aren't a chord";
pub const OFF_THE_KEYBOARD: &str = "The chord would go off the keyboard";

/// MIDI keys `keys`, as a chord, turned to its next inversion (`up`) or previous one, in
/// the same order: the chord in close position, its bass the first key above the old bass,
/// or going down, within the octave below it; each key goes to its note there, a doubled
/// note keeping its octaves above the lowest of its kind. Each key's timing is its note's.
pub fn inverted(keys: &[u8], up: bool) -> Result<Vec<u8>, &'static str> {
    let chord = *theory::name_chord(keys).first().ok_or(NOT_A_CHORD)?;
    let tones = chord.quality.intervals().len() as u8;
    let inversion = (chord.inversion + if up { 1 } else { tones - 1 }) % tones;
    let bass = *keys.iter().min().expect("a chord has keys");
    let lowest = if up {
        Some(bass + 1)
    } else {
        bass.checked_sub(12)
    };
    let voicing = lowest
        .and_then(|lowest| Chord { inversion, ..chord }.keys(lowest))
        .ok_or(OFF_THE_KEYBOARD)?;
    let lowest_of = |key: u8| *keys.iter().filter(|&&k| k % 12 == key % 12).min().unwrap();
    keys.iter()
        .map(|&key| {
            let new = voicing.iter().find(|&&v| v % 12 == key % 12)?;
            new.checked_add(key - lowest_of(key)).filter(|&k| k <= 127)
        })
        .collect::<Option<_>>()
        .ok_or(OFF_THE_KEYBOARD)
}

/// What happened in the piano roll, for the app to pass on to the engine.
#[derive(Debug, Default)]
pub struct RollOutput {
    /// The track's notes changed.
    pub notes_changed: bool,
    /// What the ruler did: the loop or the song's end dragged, a loop edge set, a seek.
    pub ruler: RulerOutput,
    /// Key strip presses and releases, in order.
    pub audition: Vec<NoteEvent>,
    /// The Draw tool placed the picked chord.
    pub placed: bool,
}

/// What a drag on the grid is doing.
#[derive(Clone, Debug, PartialEq)]
enum Drag {
    /// Moving the selected notes, held by note `note`, `offset` ticks after its start.
    Move { note: usize, offset: f64 },
    /// Resizing the selected notes by note `note`'s right edge.
    Resize { note: usize },
    /// Drawing note `note`: its end follows the pointer.
    Draw { note: usize },
    /// A box from `from` (a tick and a key position), selecting the notes it touches as
    /// well as `kept`.
    Select { from: (f64, f32), kept: Vec<usize> },
}

/// A note under the pointer: its body, or near its right edge.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Body(usize),
    Edge(usize),
}

impl Hit {
    fn note(self) -> usize {
        match self {
            Hit::Body(i) | Hit::Edge(i) => i,
        }
    }
}

pub struct PianoRoll<'a> {
    view: &'a mut RollView,
    project: &'a mut Project,
    track: usize,
    snap: Snap,
    playhead: Option<f64>,
    follow: bool,
    held: Option<&'a NoteHolds>,
    hints: &'a [NoteHint],
}

impl<'a> PianoRoll<'a> {
    /// A piano roll for track `track` of `project`.
    pub fn new(view: &'a mut RollView, project: &'a mut Project, track: usize) -> Self {
        Self {
            view,
            project,
            track,
            snap: Snap::Sixteenth,
            playhead: None,
            follow: false,
            held: None,
            hints: &[],
        }
    }

    /// Snaps notes and the ruler to `snap`'s grid.
    pub fn snap(mut self, snap: Snap) -> Self {
        self.snap = snap;
        self
    }

    /// Draws the playhead at `tick`.
    pub fn playhead(mut self, tick: Option<f64>) -> Self {
        self.playhead = tick;
        self
    }

    /// Turns the page when the playhead leaves the view, so it stays in sight.
    pub fn follow(mut self, follow: bool) -> Self {
        self.follow = follow;
        self
    }

    /// Lights up the key strip's keys that `held` holds, such as notes played on the
    /// computer keyboard.
    pub fn held(mut self, held: &'a NoteHolds) -> Self {
        self.held = Some(held);
        self
    }

    /// Rings the notes `hints` are on, and adds each hint to its note's tooltip.
    pub fn hints(mut self, hints: &'a [NoteHint]) -> Self {
        self.hints = hints;
        self
    }

    /// Shows the piano roll in all the space left in `ui`.
    pub fn show(self, ui: &mut Ui) -> RollOutput {
        let Self {
            view,
            project,
            track: shown,
            snap,
            playhead,
            follow,
            held,
            hints,
        } = self;
        let mut out = RollOutput::default();
        let id = ui.make_persistent_id("piano roll");
        let size = ui
            .available_size()
            .max(vec2(KEYS_WIDTH + 100.0, RULER_HEIGHT + 90.0));
        let (outer, _) = ui.allocate_exact_size(size, Sense::hover());
        let Areas {
            ruler: ruler_rect,
            keys: keys_rect,
            grid: grid_rect,
            lane: lane_rect,
            label: label_rect,
        } = layout(outer);

        scroll_and_zoom(ui, view, outer, grid_rect);
        let span = f64::from(grid_rect.width() / view.zoom);
        view.left = timeline::place_left(view.left, span, project, playhead, follow);
        let meter = project.meter().clone();
        let scales = project.scales().clone();
        let grid = Grid::new(grid_rect, view);
        let alt = ui.input(|i| i.modifiers.alt);
        let snap = if alt { Snap::Off } else { snap };
        // Alt ignores the scale too.
        let snapping = Snapping {
            snap,
            meter: &meter,
            scales: (view.snap_to_scale && !alt).then_some(&scales),
        };

        let ruler = ui.interact(ruler_rect, id.with("ruler"), POINTER_ONLY);
        out.ruler = timeline::ruler_input(ui, &ruler, &grid.time, snap, project, id);
        let keys = ui.interact(keys_rect, id.with("keys"), POINTER_ONLY);
        let sounding = keys_input(ui, &keys, &grid, id, &mut out);
        super::unpressable(ui, id.with("grid"));
        let grid_response = ui.interact(grid_rect, id.with("grid"), Sense::click_and_drag());
        actions::keys_to_window(ui, &grid_response);
        let lane = ui.interact(lane_rect, id.with("velocity"), POINTER_ONLY);
        let (loop_range, length) = (project.loop_range(), project.length());
        view.show_track(shown);
        let Some(track) = project.track_mut(shown) else {
            return out;
        };
        let count = track.notes().len();
        view.selected.retain(|&i| i < count);
        let state = grid_input(
            ui,
            &grid_response,
            &grid,
            snapping,
            view,
            track,
            id,
            &mut out,
        );
        let line = velocity_input(ui, &lane, &grid, view, track, id, &mut out);

        match state.hot {
            _ if view.tool == Tool::Erase => {}
            Some(Hit::Edge(_)) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
            Some(Hit::Body(_)) if grid_response.dragged_by(PointerButton::Primary) => {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing)
            }
            Some(Hit::Body(_)) => ui.ctx().set_cursor_icon(CursorIcon::Grab),
            None => {}
        }
        let painter = ui.painter_at(outer);
        let tracks = project.tracks();
        let notes = tracks[shown].notes();
        let ghosts = tracks
            .iter()
            .enumerate()
            .filter(|&(i, _)| view.ghosts && i != shown)
            .map(|(_, other)| other);
        paint_grid(
            ui,
            &painter,
            &grid,
            snap,
            &meter,
            &scales,
            ghosts,
            notes,
            &view.selected,
            loop_range,
            length,
            playhead,
            state.hot,
            hints,
        );
        if let Some(rect) = state.select_box {
            let selection = ui.visuals().selection;
            painter.with_clip_rect(grid_rect).rect(
                rect,
                0.0,
                selection.bg_fill.gamma_multiply(0.15),
                Stroke::new(1.0, selection.bg_fill),
                StrokeKind::Inside,
            );
        }
        timeline::paint_ruler(
            ui, &painter, ruler_rect, &grid.time, &meter, loop_range, length, playhead,
        );
        paint_key_changes(ui, &painter, ruler_rect, &grid.time, &meter, &scales);
        let lit = |key: u8| Some(key) == sounding || held.is_some_and(|h| h.is_held(key));
        paint_keys(ui, &painter, keys_rect, &grid, lit);
        paint_velocity(
            ui,
            &painter,
            lane_rect,
            label_rect,
            &grid,
            notes,
            &view.selected,
            line,
        );
        if notes.is_empty() {
            let draw = Action::DrawTool;
            let keys = actions::keys_text(ui.ctx(), &draw.keys()[0]);
            let tool = draw.label().to_lowercase();
            let hint = format!("Click to add a note, or press {keys} for the {tool} tool");
            super::empty_hint(ui, grid_rect, &hint, None);
        }
        // The name of the note pointed at, or of the one being moved: where it will land;
        // and its hints.
        let hot = state.hot.and_then(|hit| notes.get(hit.note()));
        let hot_hints: Vec<&NoteHint> = (hints.iter())
            .filter(|h| hot.is_some_and(|note| h.note == *note))
            .collect();
        if state.select_box.is_none()
            && let Some(note) = hot
            && !egui::Popup::is_any_open(ui.ctx())
        {
            // Extend: the tooltip keeps last frame's width, so "D4" after "C4" would wrap.
            Tooltip::for_widget(&grid_response)
                .at_pointer()
                .gap(12.0)
                .show(|ui| {
                    ui.add(egui::Label::new(note_name(note.key)).extend());
                    for hint in &hot_hints {
                        ui.set_max_width(HINT_WIDTH);
                        ui.label(&hint.text);
                    }
                });
        }

        grid_response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Piano roll"));
        keys.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Keys"));
        ruler.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Ruler"));
        lane.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Velocity"));
        let hint = match view.tool {
            _ if !hot_hints.is_empty() => HINTED_HINT,
            Tool::Select => SELECT_HINT,
            Tool::Draw if view.chord.is_some() => PLACE_HINT,
            Tool::Draw => DRAW_HINT,
            Tool::Erase => ERASE_HINT,
        };
        actions::status_hint(&grid_response, hint);
        actions::status_hint(&keys, KEYS_HINT);
        actions::status_hint(&ruler, RULER_HINT);
        actions::status_hint(&lane, VELOCITY_HINT);
        tours::spot(ui, Spot::RollGrid, grid_response.rect);
        tours::spot(ui, Spot::RollKeys, keys.rect);
        tours::spot(ui, Spot::Velocity, lane.rect);
        out
    }
}

/// The scale helper's menu (MVP design §2.7): None, the twelve keys, then the kinds in the
/// key chosen. It stays open for a key and a kind, and its button shows the scale. It sets
/// the scale in effect in bar `bar`: the start's, or the change's before it. True when the
/// project's scale changed.
pub fn scale_menu(ui: &mut Ui, project: &mut Project, bar: u32) -> bool {
    let change = project.scales().at_bar(bar);
    let scale = change.scale;
    let mut chosen = scale;
    let muted = theme::palette(ui.visuals()).muted;
    let caption = ui.label(RichText::new("Scale").color(muted));
    let text = scale.map_or_else(|| "None".to_owned(), |s| s.to_string());
    let menu = ComboBox::from_id_salt("scale")
        .selected_text(text)
        .width(112.0)
        .height(f32::INFINITY)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| scale_choices(ui, &mut chosen));
    let help = "The key and scale at the playhead: rows outside it are shaded, and with Snap \
                to scale, new and dragged notes land on it. Arrange's Time lane can change it \
                at a bar.";
    tours::spot(ui, Spot::ScaleMenu, menu.response.rect);
    actions::describe(menu.response.labelled_by(caption.id), "Scale", help, Ok(()));
    chosen != scale && project.set_scale(change.bar, chosen)
}

/// The scale menu's choices, which Arrange's scale markers offer too: None, the twelve
/// keys, then the kinds in the key `chosen`, which a click sets.
pub fn scale_choices(ui: &mut Ui, chosen: &mut Option<Scale>) {
    if ui.selectable_label(chosen.is_none(), "None").clicked() {
        *chosen = None;
    }
    ui.separator();
    // A key keeps the kind chosen; the first gives a major scale.
    let kind = chosen.map_or(ScaleKind::Major, |s| s.kind);
    eframe::egui::Grid::new("keys").show(ui, |ui| {
        for (root, name) in (0..).zip(PITCH_CLASSES) {
            let on = chosen.is_some_and(|s| s.root == root);
            if ui.selectable_label(on, name).clicked() {
                *chosen = Some(Scale { root, kind });
            }
            if root == 5 {
                ui.end_row();
            }
        }
    });
    ui.separator();
    let root = chosen.map_or(0, |s| s.root);
    for kind in ScaleKind::ALL {
        let choice = Scale { root, kind };
        if ui
            .selectable_label(*chosen == Some(choice), choice.to_string())
            .clicked()
        {
            *chosen = Some(choice);
        }
    }
}

/// The key the chord helper works in at bar `bar` (beta design §6.5): the song's scale
/// there, or without one, the key guessed from the notes between the scale changes either
/// side (`true`); `None` with neither.
pub fn helper_key(project: &Project, bar: u32) -> Option<(Scale, bool)> {
    match project.scales().at_bar(bar).scale {
        Some(scale) => Some((scale, false)),
        None => theory::song_key(project, bar).map(|guess| (guess.scale, true)),
    }
}

/// A chord in words, spelt as `key` spells notes: "C major", "B diminished".
pub fn chord_words(chord: Chord, key: Option<Scale>) -> String {
    format!(
        "{} {}",
        theory::spell(chord.root, key),
        chord.quality.name()
    )
}

/// The chord helper's name for the chord that MIDI keys `keys` make (beta design §6.5):
/// its symbol and, in `key`, its Roman numeral, then the other names its notes go by, in
/// the theory core's order. "no chord" for notes that make none.
pub fn chord_name(ui: &mut Ui, keys: &[u8], key: Option<Scale>) {
    let muted = theme::palette(ui.visuals()).muted;
    let caption = ui.label(RichText::new("Chord").color(muted));
    let names = theory::name_chord(keys);
    let text = match (names.first(), key) {
        _ if keys.is_empty() => "none selected".to_owned(),
        (None, _) => "no chord".to_owned(),
        (Some(chord), Some(key)) => format!("{} · {}", chord.name(Some(key)), chord.numeral(key)),
        (Some(chord), None) => chord.name(None),
    };
    let help = "The chord the selected notes make: a chord is three or more different notes \
                sounding together. Its name is its root, the note it is built on, then its \
                kind (m is minor, dim diminished, 7 adds a seventh), over its lowest note when \
                that isn't the root (C/E). The Roman numeral counts which step of the key the \
                root is on: I is the key's home chord, upper case major and lower case minor.";
    actions::describe(
        ui.label(text).labelled_by(caption.id),
        "Chord",
        help,
        Ok(()),
    );
    if names.len() > 1 {
        let others: Vec<String> = names[1..].iter().map(|c| c.name(key)).collect();
        let also = ui.label(RichText::new(format!("or {}", others.join(", "))).color(muted));
        let help = "The same notes go by these names too; the lowest note decides which comes \
                    first.";
        actions::describe(also, "Other names", help, Ok(()));
    }
}

/// The chord helper's strip (beta design §6.5): `key`'s chords, I to vii°, or with
/// `sevenths`, Imaj7 to viiø7, each a button named by numeral and symbol, the `picked` one
/// shown on, after the key, whether it was guessed and the Sevenths switch. A click picks
/// a chord, or picked, puts it back; returns the chord clicked, to be heard. Without a
/// key, says how to get one.
pub fn chord_strip(
    ui: &mut Ui,
    picked: &mut Option<Chord>,
    sevenths: &mut bool,
    key: Option<(Scale, bool)>,
) -> Option<Chord> {
    let palette = theme::palette(ui.visuals());
    let Some((key, guessed)) = key else {
        *picked = None;
        let hint = "No key yet: choose one from Scale, or add notes for the app to guess it";
        ui.label(RichText::new(hint).color(palette.muted));
        return None;
    };
    let (caption, help) = if guessed {
        let caption = format!("Chords of {} (guessed)", theory::key_name(key));
        let help = "The key the notes around the playhead seem to be in. Choose a Scale to \
                    set the key yourself.";
        (caption, help)
    } else {
        let caption = format!("Chords of {}", theory::key_name(key));
        (
            caption,
            "The key chosen in Scale at the playhead, and the chord on each of its steps.",
        )
    };
    let caption = ui.label(RichText::new(caption).color(palette.muted));
    actions::describe(caption, "Key", help, Ok(()));
    let switch = ui.checkbox(sevenths, "Sevenths");
    tours::spot(ui, Spot::Sevenths, switch.rect);
    let help = "Shows the key's seventh chords: each chord with one more third stacked on \
                top, as Cmaj7, Dm7 and G7. Off, its triads.";
    actions::describe(switch, "Sevenths", help, Ok(()));
    let chords = theory::key_chords(key, *sevenths);
    // A chord from another key, or a triad once sevenths show, isn't in the strip to put
    // back.
    if picked.is_some_and(|p| !chords.contains(&p)) {
        *picked = None;
    }
    let place = Action::PlaceChord;
    let keys = actions::keys_text(ui.ctx(), &place.keys()[0]);
    let mut clicked = None;
    for chord in chords {
        let on = *picked == Some(chord);
        let label = format!("{} {}", chord.numeral(key), chord.name(Some(key)));
        let fill = theme::mix(palette.panel, palette.accent, theme::ON_ACCENT);
        let button = match on {
            true => Button::new(&label).fill(fill),
            false => Button::new(&label),
        };
        let response = ui.add(button);
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, on, &label));
        let help = format!(
            "{}. Click to hear it and pick it, then click in the grid with the Draw tool to \
             place it, or press {keys} to place it at the playhead. Click it again to put it \
             back.",
            chord_words(chord, Some(key))
        );
        if actions::describe(response, &label, &help, Ok(())).clicked() {
            *picked = (!on).then_some(chord);
            clicked = Some(chord);
        }
    }
    clicked
}

/// Where the piano roll's parts go.
struct Areas {
    /// The ruler along the top.
    ruler: Rect,
    /// The key strip down the left.
    keys: Rect,
    grid: Rect,
    /// The velocity lane along the bottom.
    lane: Rect,
    /// Under the key strip, beside the lane: its name.
    label: Rect,
}

fn layout(outer: Rect) -> Areas {
    let (left, top) = (outer.left() + KEYS_WIDTH, outer.top() + RULER_HEIGHT);
    let below_ruler = outer.bottom() - top;
    let lane = (below_ruler - OCTAVE_HEIGHT).clamp(MIN_VELOCITY_HEIGHT, VELOCITY_HEIGHT);
    let lane_top = outer.bottom() - lane;
    Areas {
        ruler: Rect::from_min_max(pos2(left, outer.top()), pos2(outer.right(), top)),
        keys: Rect::from_min_max(pos2(outer.left(), top), pos2(left, lane_top)),
        grid: Rect::from_min_max(pos2(left, top), pos2(outer.right(), lane_top)),
        lane: Rect::from_min_max(pos2(left, lane_top), outer.max),
        label: Rect::from_min_max(pos2(outer.left(), lane_top), pos2(left, outer.bottom())),
    }
}

/// The height of velocity `vel` in the lane `lane`.
fn velocity_y(lane: Rect, vel: f32) -> f32 {
    lane.bottom() - VELOCITY_BOTTOM - (lane.height() - VELOCITY_TOP - VELOCITY_BOTTOM) * vel
}

/// The velocity at height `y` in the lane `lane`, from MIDI's 1 to full.
fn lane_velocity(lane: Rect, y: f32) -> f32 {
    let span = (lane.height() - VELOCITY_TOP - VELOCITY_BOTTOM).max(1.0);
    ((lane.bottom() - VELOCITY_BOTTOM - y) / span).clamp(MIN_VELOCITY, 1.0)
}

/// Where a note's bar stands: just after its start.
fn bar_x(grid: &Grid, note: &Note) -> f32 {
    grid.x(f64::from(note.start)) + 2.0
}

/// The note whose bar is under `pos`; of notes starting together, the one whose bar's head
/// is nearest.
fn bar_at(notes: &[Note], grid: &Grid, lane: Rect, pos: Pos2) -> Option<usize> {
    let distance = |n: &Note| (velocity_y(lane, n.vel) - pos.y).abs();
    notes
        .iter()
        .enumerate()
        .filter(|(_, n)| (bar_x(grid, n) - pos.x).abs() <= EDGE_GRAB)
        .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
        .map(|(i, _)| i)
}

/// A drag in the velocity lane, with the velocities the notes it changes had when it
/// began, so dragging back puts them back.
#[derive(Clone, Debug, PartialEq)]
enum VelocityDrag {
    /// Note `note`'s bar: the notes in `from` change by as much as it does.
    Bar {
        note: usize,
        from: Vec<(usize, f32)>,
    },
    /// A line from `start` (a tick and a velocity): each note in `from` that starts under
    /// it takes the line's height there.
    Line {
        start: (f64, f32),
        from: Vec<(usize, f32)>,
    },
}

/// The velocity lane (MVP design §2.7): drag a note's bar, or click it, to set its
/// velocity, the other selected notes' changing by as much; drag from elsewhere to draw a
/// line, setting the notes under it (the selected ones, if any are) to its height. Returns
/// the line being drawn, on screen, and where the readout goes with its velocity.
fn velocity_input(
    ui: &Ui,
    response: &Response,
    grid: &Grid,
    view: &mut RollView,
    track: &mut Track,
    id: Id,
    out: &mut RollOutput,
) -> Option<VelocityLine> {
    let lane = response.rect;
    let drag_id = id.with("velocity drag");
    let shift = ui.input(|i| i.modifiers.shift);
    let start = |pos: Pos2, view: &mut RollView, notes: &[Note]| {
        let with_velocities =
            |indices: &[usize]| indices.iter().map(|&i| (i, notes[i].vel)).collect();
        match bar_at(notes, grid, lane, pos) {
            Some(note) => {
                if !view.is_selected(note) {
                    view.pick(note, shift);
                }
                VelocityDrag::Bar {
                    note,
                    from: with_velocities(&view.selected),
                }
            }
            None => {
                let all: Vec<usize> = (0..notes.len()).collect();
                let picked = if view.selected.is_empty() {
                    &all
                } else {
                    &view.selected
                };
                VelocityDrag::Line {
                    start: (grid.tick(pos.x), lane_velocity(lane, pos.y)),
                    from: with_velocities(picked),
                }
            }
        }
    };
    // The left button draws; the right one is for removing notes.
    if response.drag_started_by(PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let drag = start(origin, view, track.notes());
        ui.data_mut(|d| d.insert_temp(drag_id, drag));
    }
    let pointer = response.interact_pointer_pos();
    let mut shown = None;
    if response.dragged_by(PointerButton::Primary)
        && let Some(pos) = pointer
        && let Some(drag) = ui.data(|d| d.get_temp::<VelocityDrag>(drag_id))
    {
        let vel = set_velocities(&drag, pos, grid, lane, track, out);
        if let VelocityDrag::Line { start, .. } = drag {
            let from = pos2(grid.x(start.0), velocity_y(lane, start.1));
            shown = Some(VelocityLine {
                from: Some(from),
                to: pos2(pos.x, velocity_y(lane, vel)),
                vel,
            });
        } else {
            shown = Some(VelocityLine {
                from: None,
                to: pos2(pos.x, velocity_y(lane, vel)),
                vel,
            });
        }
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<VelocityDrag>(drag_id));
    }
    if response.clicked()
        && let Some(pos) = pointer
        && bar_at(track.notes(), grid, lane, pos).is_some()
    {
        let drag = start(pos, view, track.notes());
        set_velocities(&drag, pos, grid, lane, track, out);
    }
    shown
}

/// What the lane shows of a drag: the line from where it began (none for a bar), to the
/// pointer's velocity, `vel`, for the readout.
#[derive(Clone, Copy, Debug)]
struct VelocityLine {
    from: Option<Pos2>,
    to: Pos2,
    vel: f32,
}

/// Applies `drag` with the pointer at `pos`; returns the velocity there.
fn set_velocities(
    drag: &VelocityDrag,
    pos: Pos2,
    grid: &Grid,
    lane: Rect,
    track: &mut Track,
    out: &mut RollOutput,
) -> f32 {
    let vel = lane_velocity(lane, pos.y);
    let set: Vec<(usize, f32)> = match drag {
        VelocityDrag::Bar { note, from } => {
            let held = from
                .iter()
                .find(|(i, _)| i == note)
                .map_or(vel, |&(_, v)| v);
            from.iter()
                .map(|&(i, v)| (i, (v + vel - held).clamp(MIN_VELOCITY, 1.0)))
                .collect()
        }
        VelocityDrag::Line { start, from } => {
            let end = (grid.tick(pos.x), vel);
            let (a, b) = if start.0 <= end.0 {
                (*start, end)
            } else {
                (end, *start)
            };
            let notes = track.notes();
            from.iter()
                .map(|&(i, v)| {
                    let tick = notes.get(i).map_or(f64::NAN, |n| f64::from(n.start));
                    if !(a.0..=b.0).contains(&tick) {
                        return (i, v);
                    }
                    let along = if b.0 > a.0 {
                        ((tick - a.0) / (b.0 - a.0)) as f32
                    } else {
                        0.0
                    };
                    (i, (a.1 + (b.1 - a.1) * along).clamp(MIN_VELOCITY, 1.0))
                })
                .collect()
        }
    };
    let indices: Vec<usize> = set.iter().map(|&(i, _)| i).collect();
    let mut velocities = set.iter().map(|&(_, v)| v);
    let edit = |n: Note| Note {
        vel: velocities.next().unwrap_or(n.vel),
        ..n
    };
    if track.edit_notes(&indices, edit).is_some() {
        out.notes_changed = true;
    }
    vel
}

/// The velocity lane: a bar per note, from the baseline to its velocity, the selected ones
/// in full and ringed; guides at half and full velocity; and the line or the bar being
/// dragged, with the velocity as MIDI's 0–127.
#[expect(clippy::too_many_arguments)]
fn paint_velocity(
    ui: &Ui,
    painter: &Painter,
    lane: Rect,
    label: Rect,
    grid: &Grid,
    notes: &[Note],
    selected: &[usize],
    line: Option<VelocityLine>,
) {
    let visuals = ui.visuals();
    let accent = visuals.selection.bg_fill;
    painter.rect_filled(label, 0.0, visuals.faint_bg_color);
    painter.text(
        label.left_top() + vec2(6.0, 12.0),
        Align2::LEFT_CENTER,
        "Velocity",
        FontId::proportional(11.0),
        visuals.weak_text_color(),
    );
    let painter = painter.with_clip_rect(lane);
    painter.rect_filled(lane, 0.0, visuals.extreme_bg_color);
    painter.hline(
        lane.x_range(),
        lane.top(),
        Stroke::new(1.0, visuals.weak_text_color()),
    );
    let guide = Stroke::new(1.0, visuals.weak_text_color().gamma_multiply(0.5));
    for vel in [0.5, 1.0] {
        let y = velocity_y(lane, vel);
        painter.add(Shape::dashed_line(
            &[pos2(lane.left(), y), pos2(lane.right(), y)],
            guide,
            4.0,
            4.0,
        ));
    }
    let baseline = velocity_y(lane, 0.0);
    painter.hline(lane.x_range(), baseline, guide);
    let (left, right) = (grid.tick(lane.left()), grid.tick(lane.right()));
    for (i, note) in notes.iter().enumerate() {
        let start = f64::from(note.start);
        if start < left - 1.0 / f64::from(grid.time.zoom) || start > right {
            continue;
        }
        let (x, top) = (bar_x(grid, note), velocity_y(lane, note.vel));
        let picked = selected.binary_search(&i).is_ok();
        let (fill, head) = if picked {
            (accent, 3.5)
        } else {
            (accent.gamma_multiply(0.6), 3.0)
        };
        let stem = Rect::from_min_max(pos2(x - 1.0, top), pos2(x + 1.0, baseline));
        painter.rect_filled(stem, 0.0, fill);
        painter.circle_filled(pos2(x, top), head, fill);
        if picked {
            painter.circle_stroke(
                pos2(x, top),
                head + 1.5,
                Stroke::new(1.5, visuals.strong_text_color()),
            );
        }
    }
    let Some(line) = line else {
        return;
    };
    if let Some(from) = line.from {
        painter.line_segment([from, line.to], Stroke::new(2.0, accent));
        painter.circle_filled(from, 3.5, accent);
        painter.circle(
            line.to,
            4.0,
            visuals.extreme_bg_color,
            Stroke::new(2.0, accent),
        );
    }
    // The readout: the velocity under the pointer, as MIDI counts it.
    let chip = Rect::from_min_size(line.to + vec2(10.0, -9.0), vec2(32.0, 18.0));
    let chip = chip.translate(vec2((lane.right() - chip.right()).min(0.0), 0.0));
    painter.rect(
        chip,
        theme::CHIP_RADIUS,
        visuals.window_fill,
        Stroke::new(1.0, visuals.weak_text_color()),
        StrokeKind::Inside,
    );
    painter.text(
        chip.center(),
        Align2::CENTER_CENTER,
        ((line.vel * 127.0).round() as u8).to_string(),
        theme::number_font(),
        visuals.text_color(),
    );
}

/// Wheel scrolling and zooming over the piano roll; it takes the scroll for itself, so a
/// scroll area around it stays put.
fn scroll_and_zoom(ui: &Ui, view: &mut RollView, outer: Rect, grid: Rect) {
    if ui.rect_contains_pointer(outer)
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
    {
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        if zoom != 1.0 {
            // The tick under the pointer stays there.
            let offset = pointer.x - grid.left();
            timeline::zoom_around(&mut view.left, &mut view.zoom, zoom, offset);
        }
        if scroll != Vec2::ZERO {
            view.top += scroll.y / KEY_HEIGHT;
            view.left -= f64::from(scroll.x / view.zoom);
            ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
    let rows = grid.height() / KEY_HEIGHT;
    view.top = view.top.clamp(rows.min(KEYS), KEYS);
}

/// Maps between ticks and keys and the grid on screen.
#[derive(Clone, Copy, Debug)]
struct Grid {
    rect: Rect,
    time: TimeAxis,
    top: f32,
}

impl Grid {
    fn new(rect: Rect, view: &RollView) -> Self {
        Self {
            rect,
            time: TimeAxis::new(rect.left(), view.left, view.zoom),
            top: view.top,
        }
    }

    fn x(&self, tick: f64) -> f32 {
        self.time.x(tick)
    }

    fn tick(&self, x: f32) -> f64 {
        self.time.tick(x)
    }

    /// The height of key position `key` (a row spans `k + 1` down to `k`).
    fn y(&self, key: f32) -> f32 {
        self.rect.top() + (self.top - key) * KEY_HEIGHT
    }

    /// The key position at height `y`, unrounded: the inverse of [`Grid::y`].
    fn key_position(&self, y: f32) -> f32 {
        self.top - (y - self.rect.top()) / KEY_HEIGHT
    }

    /// The key whose row is at height `y`.
    fn key(&self, y: f32) -> Option<u8> {
        let key = self.key_position(y).floor();
        (0.0..KEYS).contains(&key).then_some(key as u8)
    }

    fn note_rect(&self, note: &Note) -> Rect {
        let key = f32::from(note.key);
        Rect::from_min_max(
            pos2(self.x(f64::from(note.start)), self.y(key + 1.0)),
            pos2(self.x(f64::from(note.end())), self.y(key)),
        )
    }

    /// The rows in view, lowest key first.
    fn keys(&self) -> RangeInclusive<u8> {
        let lowest = (self.top - self.rect.height() / KEY_HEIGHT)
            .floor()
            .max(0.0);
        let highest = (self.top.ceil() - 1.0).clamp(0.0, KEYS - 1.0);
        lowest as u8..=highest as u8
    }
}

/// The note under `pos`, the topmost (last drawn) first.
fn hit(notes: &[Note], grid: &Grid, pos: Pos2) -> Option<Hit> {
    if !grid.rect.contains(pos) {
        return None;
    }
    notes.iter().enumerate().rev().find_map(|(i, note)| {
        let rect = grid.note_rect(note);
        rect.contains(pos).then(|| {
            if pos.x >= rect.right() - EDGE_GRAB.min(rect.width() / 3.0) {
                Hit::Edge(i)
            } else {
                Hit::Body(i)
            }
        })
    })
}

/// Pressing the key strip auditions the key under the pointer; returns that key. Losing
/// window focus lets go, since the button's release may never arrive.
fn keys_input(
    ui: &Ui,
    response: &Response,
    grid: &Grid,
    id: Id,
    out: &mut RollOutput,
) -> Option<u8> {
    let sounding_id = id.with("audition");
    let before: Option<u8> = ui.data(|d| d.get_temp(sounding_id)).flatten();
    let focused = ui.input(|i| {
        i.focused
            && !i
                .events
                .iter()
                .any(|e| matches!(e, Event::WindowFocused(false)))
    });
    let now = if focused && response.is_pointer_button_down_on() {
        response.interact_pointer_pos().and_then(|p| grid.key(p.y))
    } else {
        None
    };
    if now != before {
        out.audition.extend(before.map(NoteEvent::Off));
        out.audition.extend(now.map(NoteEvent::On));
        ui.data_mut(|d| d.insert_temp(sounding_id, now));
    }
    now
}

/// Where new and dragged notes land: on `snap`'s grid in `meter`'s bars, and with
/// `scales`, on the nearest key of the scale of the bar they start in.
#[derive(Clone, Copy, Debug)]
struct Snapping<'a> {
    snap: Snap,
    meter: &'a Meter,
    scales: Option<&'a Scales>,
}

impl Snapping<'_> {
    /// `key`, or with a scale at `tick`, the scale's key nearest it.
    fn key(self, tick: u32, key: u8) -> u8 {
        let bar = self.meter.bar(tick);
        let scale = self.scales.and_then(|s| s.at_bar(bar).scale);
        scale.map_or(key, |scale| scale.nearest(key))
    }

    /// `tick` on the grid, rounded down.
    fn down(self, tick: f64) -> u32 {
        self.snap.down(self.meter, tick)
    }

    /// `tick` on the grid's nearest step.
    fn nearest(self, tick: f64) -> u32 {
        self.snap.nearest(self.meter, tick)
    }

    /// The grid's step at `tick`.
    fn step(self, tick: u32) -> u32 {
        self.snap.step_at(self.meter, tick)
    }
}

/// What the grid shows of the pointer's work.
struct GridState {
    /// The note under the pointer, or held by a drag.
    hot: Option<Hit>,
    /// The selection box being dragged out, on screen.
    select_box: Option<Rect>,
}

/// The tools at work on the grid (MVP design §2.7): selecting, adding, drawing, moving,
/// resizing, copying and erasing notes, and removing one with a right-click.
#[expect(clippy::too_many_arguments)]
fn grid_input(
    ui: &Ui,
    response: &Response,
    grid: &Grid,
    snap: Snapping,
    view: &mut RollView,
    track: &mut Track,
    id: Id,
    out: &mut RollOutput,
) -> GridState {
    let drag_id = id.with("drag");
    let pointer = response
        .interact_pointer_pos()
        .or_else(|| response.hover_pos());
    let (shift, ctrl) = ui.input(|i| (i.modifiers.shift, i.modifiers.command));

    // A drag takes hold of what is under the press; it takes the left button, as the
    // right one removes a note.
    if response.drag_started_by(PointerButton::Primary)
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let drag = start_drag(origin, grid, snap, view, track, shift, ctrl, out);
        ui.data_mut(|d| d.insert_temp(drag_id, drag));
    }
    let mut dragging: Option<Drag> = ui.data(|d| d.get_temp(drag_id)).flatten();
    if response.dragged_by(PointerButton::Primary)
        && let Some(pos) = pointer
        && let Some(drag) = dragging.take()
    {
        dragging = drag_to(drag, pos, grid, snap, view, track, out);
        ui.data_mut(|d| d.insert_temp(drag_id, dragging.clone()));
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<Option<Drag>>(drag_id));
    }

    // The eraser takes each note the pointer passes over while a button is down.
    if view.tool == Tool::Erase
        && response.is_pointer_button_down_on()
        && ui.input(|i| i.pointer.primary_down())
        && let Some(pos) = pointer
        && let Some(hit) = hit(track.notes(), grid, pos)
    {
        track.remove_note(hit.note());
        view.forget(hit.note());
        out.notes_changed = true;
    }
    if response.clicked()
        && let Some(pos) = pointer
    {
        click(pos, grid, snap, view, track, shift, out);
    }
    if response.secondary_clicked()
        && let Some(pos) = pointer
        && let Some(hit) = hit(track.notes(), grid, pos)
    {
        track.remove_note(hit.note());
        view.forget(hit.note());
        out.notes_changed = true;
        dragging = None;
        ui.data_mut(|d| d.remove::<Option<Drag>>(drag_id));
    }

    let select_box = match (&dragging, pointer) {
        (Some(Drag::Select { from, .. }), Some(pos)) => {
            let corner = pos2(grid.x(from.0), grid.y(from.1));
            Some(Rect::from_two_pos(corner, pos))
        }
        _ => None,
    };
    let hot = match dragging {
        Some(Drag::Move { note, .. }) => Some(Hit::Body(note)),
        Some(Drag::Resize { note } | Drag::Draw { note }) => Some(Hit::Edge(note)),
        Some(Drag::Select { .. }) | None => response
            .hover_pos()
            .and_then(|pos| hit(track.notes(), grid, pos)),
    };
    view.hovered = hot.map(Hit::note);
    GridState { hot, select_box }
}

/// What a drag from `origin` takes hold of: a note, which joins the selection if it
/// wasn't in it (alone, or with Shift, added); with Draw, a new note; with Select, a
/// selection box. Ctrl on a note copies the selected notes, and the copies move.
#[expect(clippy::too_many_arguments)]
fn start_drag(
    origin: Pos2,
    grid: &Grid,
    snap: Snapping,
    view: &mut RollView,
    track: &mut Track,
    shift: bool,
    ctrl: bool,
    out: &mut RollOutput,
) -> Option<Drag> {
    if view.tool == Tool::Erase {
        return None;
    }
    let Some(hit) = hit(track.notes(), grid, origin) else {
        if view.tool == Tool::Select {
            let kept = if shift {
                view.selected.clone()
            } else {
                Vec::new()
            };
            let from = (grid.tick(origin.x), grid.key_position(origin.y));
            return Some(Drag::Select { from, kept });
        }
        if view.chord.is_some() {
            // A drag from an empty cell places the picked chord, as a click does.
            place_at(origin, grid, snap, view, track, out);
            return None;
        }
        let start = snap.down(grid.tick(origin.x));
        let key = snap.key(start, grid.key(origin.y)?);
        let len = snap.step(start);
        let i = track.add_note(Note::new(start, len, key))?;
        // As the last note added, its length is the one new notes get, a step until the
        // drag makes it longer.
        view.note_len = len;
        view.pick(i, false);
        out.notes_changed = true;
        return Some(Drag::Draw { note: i });
    };
    let mut note = hit.note();
    if !view.is_selected(note) {
        view.pick(note, shift);
    }
    if ctrl && matches!(hit, Hit::Body(_)) {
        let place = view.selected.binary_search(&note).ok()?;
        let copies = view.copy(track);
        let copies = track.add_notes(&copies)?;
        note = copies[place];
        view.select(copies);
        out.notes_changed = true;
    }
    Some(match hit {
        Hit::Body(_) => Drag::Move {
            note,
            offset: grid.tick(origin.x) - f64::from(track.notes()[note].start),
        },
        Hit::Edge(_) => Drag::Resize { note },
    })
}

/// Follows a drag to the pointer at `pos`; returns the drag, following its note to its
/// new index, or `None` if the note is gone.
fn drag_to(
    drag: Drag,
    pos: Pos2,
    grid: &Grid,
    snap: Snapping,
    view: &mut RollView,
    track: &mut Track,
    out: &mut RollOutput,
) -> Option<Drag> {
    match drag {
        Drag::Move { note, offset } => {
            let current = *track.notes().get(note)?;
            let start = snap.nearest(grid.tick(pos.x) - offset);
            // Above or below the grid, the note stays on the edge row.
            let y = pos.y.clamp(grid.rect.top() + 0.5, grid.rect.bottom() - 0.5);
            let key = grid.key(y).map_or(current.key, |key| snap.key(start, key));
            let ticks = i64::from(start) - i64::from(current.start);
            let keys = i16::from(key) - i16::from(current.key);
            // The held note's place in the selection, to follow it.
            let place = view.selected.binary_search(&note).ok()?;
            if let Some(moved) = view.shifted(track, ticks, keys) {
                out.notes_changed = true;
                return Some(Drag::Move {
                    note: moved[place],
                    offset,
                });
            }
            Some(Drag::Move { note, offset })
        }
        Drag::Resize { note } => {
            let current = *track.notes().get(note)?;
            let end = snap.nearest(grid.tick(pos.x));
            let len = end
                .saturating_sub(current.start)
                .max(snap.step(current.start));
            let by = i64::from(len) - i64::from(current.len);
            // Each selected note changes by as much, keeping at least a snap step where it
            // starts, in the time signature there.
            let resize = |n: Note| Note {
                len: u32::try_from((i64::from(n.len) + by).max(i64::from(snap.step(n.start))))
                    .unwrap_or(u32::MAX),
                ..n
            };
            if by != 0 && track.edit_notes(&view.selected, resize).is_some() {
                view.note_len = len;
                out.notes_changed = true;
            }
            Some(Drag::Resize { note })
        }
        Drag::Draw { note } => {
            let current = *track.notes().get(note)?;
            let end = snap.nearest(grid.tick(pos.x));
            let len = end
                .saturating_sub(current.start)
                .max(snap.step(current.start));
            if len != current.len && track.resize_note(note, len) {
                view.note_len = len;
                out.notes_changed = true;
            }
            Some(Drag::Draw { note })
        }
        Drag::Select { from, kept } => {
            let (tick, key) = (grid.tick(pos.x), grid.key_position(pos.y));
            let (first, last) = (from.0.min(tick), from.0.max(tick));
            let (low, high) = (from.1.min(key), from.1.max(key));
            let boxed = track.notes().iter().enumerate().filter(|(_, n)| {
                f64::from(n.start) < last
                    && f64::from(n.end()) > first
                    && f32::from(n.key) + 1.0 > low
                    && f32::from(n.key) < high
            });
            view.select(kept.iter().copied().chain(boxed.map(|(i, _)| i)).collect());
            Some(Drag::Select { from, kept })
        }
    }
}

/// A press and release without a drag. On a note: selects it alone (with Shift, toggles
/// it), and makes its length the one new notes get. Elsewhere, Draw adds a note there, or
/// the chord picked, and Select clears the selection (unless Shift is held). The eraser
/// erased on the press.
fn click(
    pos: Pos2,
    grid: &Grid,
    snap: Snapping,
    view: &mut RollView,
    track: &mut Track,
    shift: bool,
    out: &mut RollOutput,
) {
    match (view.tool, hit(track.notes(), grid, pos)) {
        (Tool::Erase, _) => {}
        (_, Some(hit)) => {
            let i = hit.note();
            view.note_len = track.notes()[i].len;
            view.pick(i, shift);
        }
        (Tool::Select, None) => {
            if !shift {
                view.selected.clear();
            }
        }
        (Tool::Draw, None) if view.chord.is_some() => place_at(pos, grid, snap, view, track, out),
        (Tool::Draw, None) => {
            if let Some(key) = grid.key(pos.y) {
                let start = snap.down(grid.tick(pos.x));
                let note = Note::new(start, view.note_len, snap.key(start, key));
                if let Some(i) = track.add_note(note) {
                    view.pick(i, false);
                    out.notes_changed = true;
                }
            }
        }
    }
}

/// Places the picked chord at `pos`: from its row ([`RollView::place`]), at the snap step
/// at or before it. Snap to scale leaves it be: its notes are the chord's.
fn place_at(
    pos: Pos2,
    grid: &Grid,
    snap: Snapping,
    view: &mut RollView,
    track: &mut Track,
    out: &mut RollOutput,
) {
    if let Some(key) = grid.key(pos.y) {
        out.placed = view.place(track, key, snap.down(grid.tick(pos.x)));
        out.notes_changed |= out.placed;
    }
}

/// Each scale change after the start named in the ruler at its bar ("D major", "No scale"),
/// in muted text after the bar's number, so the roll says where the key changes. A name
/// that doesn't fit before the next bar line is left out rather than cut short.
fn paint_key_changes(
    ui: &Ui,
    painter: &Painter,
    rect: Rect,
    axis: &TimeAxis,
    meter: &Meter,
    scales: &Scales,
) {
    let painter = painter.with_clip_rect(rect);
    let muted = theme::palette(ui.visuals()).muted;
    let font = FontId::proportional(theme::SMALL_SIZE);
    let numbered = timeline::numbered_bars(meter, axis, axis.tick(rect.right()));
    for change in scales.changes().skip(1) {
        let (Some(tick), Some(next)) = (meter.bar_tick(change.bar), meter.bar_tick(change.bar + 1))
        else {
            continue;
        };
        let (x, end) = (axis.x(f64::from(tick)), axis.x(f64::from(next)));
        if end < rect.left() || x > rect.right() {
            continue;
        }
        // Past the bar's number where the ruler shows one, as `paint_ruler` lays it out.
        let number = numbered
            .iter()
            .find(|(t, _)| *t == tick)
            .map_or(0.0, |(_, n)| {
                let number = painter.layout_no_wrap(n.to_string(), font.clone(), muted);
                number.size().x + 6.0
            });
        let name = change
            .scale
            .map_or_else(|| "No scale".to_owned(), |s| s.to_string());
        let text = painter.layout_no_wrap(name, font.clone(), muted);
        let left = x + 3.0 + number;
        if left + text.size().x + 3.0 > end {
            continue;
        }
        let top = rect.center().y - text.size().y / 2.0;
        painter.galley(pos2(left, top), text, muted);
    }
}

/// The grid: rows (in each bar, those off its scale in `scales` shaded; without one, none),
/// columns, the loop, the stretch past the end, the `ghosts` (other tracks) faintly in their
/// colours, then `notes`, a ring around each note `hints` are on, and the playhead over
/// them.
#[expect(clippy::too_many_arguments)]
fn paint_grid<'a>(
    ui: &Ui,
    painter: &Painter,
    grid: &Grid,
    snap: Snap,
    meter: &Meter,
    scales: &Scales,
    ghosts: impl Iterator<Item = &'a Track>,
    notes: &[Note],
    selected: &[usize],
    loop_range: Option<(u32, u32)>,
    length: u32,
    playhead: Option<f64>,
    hot: Option<Hit>,
    hints: &[NoteHint],
) {
    let visuals = ui.visuals();
    let rect = grid.rect;
    let painter = painter.with_clip_rect(rect);
    let line = visuals.weak_text_color();
    let behind = visuals.extreme_bg_color;
    painter.rect_filled(rect, 0.0, behind);

    // Rows: those off each stretch's scale shaded (none without one), a line under every C.
    let shaded = theme::off_scale_row(&theme::palette(visuals), visuals.dark_mode);
    let changes: Vec<_> = scales.changes().collect();
    let x = |bar| {
        meter
            .bar_tick(bar)
            .map_or(rect.right(), |t| grid.x(f64::from(t)))
    };
    for key in grid.keys() {
        let (top, bottom) = (grid.y(f32::from(key) + 1.0), grid.y(f32::from(key)));
        for (i, change) in changes.iter().enumerate() {
            if change.scale.is_some_and(|scale| !scale.contains(key)) {
                let start = if i == 0 { rect.left() } else { x(change.bar) };
                let end = changes.get(i + 1).map_or(rect.right(), |next| x(next.bar));
                let row = Rect::from_x_y_ranges(start..=end, top..=bottom);
                painter.rect_filled(row, 0.0, shaded);
            }
        }
        let stroke = if key.is_multiple_of(12) {
            Stroke::new(1.0, line.gamma_multiply(0.45))
        } else {
            Stroke::new(1.0, line.gamma_multiply(0.1))
        };
        painter.hline(rect.x_range(), bottom, stroke);
    }

    // Columns: snap steps, beats and bars, as far apart as the zoom allows.
    timeline::paint_columns(&painter, rect, &grid.time, snap, meter, visuals);
    timeline::paint_loop(&painter, rect, &grid.time, loop_range, visuals);
    timeline::paint_past_end(&painter, rect, grid.x(f64::from(length)), visuals);

    let left = grid.tick(rect.left());
    let right = grid.tick(rect.right());
    let keys = grid.keys();
    let in_view = |note: &Note| {
        f64::from(note.end()) >= left && f64::from(note.start) <= right && keys.contains(&note.key)
    };
    // Other tracks' notes, faintly in their colours, so harmonies line up.
    let (fill, edge) = if visuals.dark_mode {
        (0.1, 0.3)
    } else {
        (0.12, 0.35)
    };
    for other in ghosts {
        let colour = theme::track_colour(other.colour);
        let fill = theme::mix(behind, colour, fill);
        let edge = Stroke::new(1.0, theme::mix(behind, colour, edge));
        for note in other.notes().iter().filter(|n| in_view(n)) {
            painter.rect(grid.note_rect(note), 2.0, fill, edge, StrokeKind::Inside);
        }
    }
    for (i, note) in notes.iter().enumerate() {
        if !in_view(note) {
            continue;
        }
        let note_rect = grid.note_rect(note);
        let hot = hot.is_some_and(|h| h.note() == i);
        // Selected notes are filled in full and outlined, as the mockup has them.
        let picked = selected.binary_search(&i).is_ok();
        let fill = visuals.selection.bg_fill.gamma_multiply(if hot || picked {
            1.0
        } else {
            0.55 + 0.45 * note.vel
        });
        if hot || picked {
            painter.rect_filled(note_rect, 2.0, fill);
            let width = if picked { 1.5 } else { 1.0 };
            let outline = Stroke::new(width, visuals.strong_text_color());
            painter.rect_stroke(note_rect, 2.0, outline, StrokeKind::Inside);
        } else {
            // The fill, rounded, inside a square outline in the background's colour: it
            // looks as a rounded outline does but for a few pixels at each corner, at a
            // third of the vertices, so 2,000 notes in view keep to 60 fps.
            painter.rect_filled(note_rect.shrink(1.0), 1.0, fill);
            painter.rect_stroke(note_rect, 0.0, Stroke::new(1.0, behind), StrokeKind::Inside);
        }
    }
    // Over every note, so a neighbour never hides one.
    let ring = Stroke::new(1.5, visuals.warn_fg_color);
    for hint in hints.iter().filter(|h| in_view(&h.note)) {
        let around = grid.note_rect(&hint.note).expand(1.0);
        painter.rect_stroke(around, 3.0, ring, StrokeKind::Outside);
    }

    timeline::paint_playhead(&painter, rect, &grid.time, playhead, visuals);
}

/// The key strip; keys for which `lit` is true are drawn pressed.
fn paint_keys(ui: &Ui, painter: &Painter, rect: Rect, grid: &Grid, lit: impl Fn(u8) -> bool) {
    let visuals = ui.visuals();
    let painter = painter.with_clip_rect(rect);
    for key in grid.keys() {
        let row = Rect::from_x_y_ranges(
            rect.x_range(),
            grid.y(f32::from(key) + 1.0)..=grid.y(f32::from(key)),
        );
        let (fill, text) = if lit(key) {
            (visuals.selection.bg_fill, visuals.strong_text_color())
        } else if is_black(key) {
            (Color32::from_gray(45), Color32::from_gray(200))
        } else {
            (Color32::from_gray(215), Color32::from_gray(40))
        };
        painter.rect_filled(row.shrink2(vec2(0.0, 0.5)), 0.0, fill);
        if key.is_multiple_of(12) {
            painter.text(
                pos2(row.right() - 4.0, row.center().y),
                Align2::RIGHT_CENTER,
                format!("C{}", i32::from(key / 12) - 1),
                FontId::proportional(10.0),
                text,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{
        Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, TouchPhase,
    };
    use egui_kittest::kittest::Queryable;
    use egui_kittest::{Harness, HarnessBuilder};
    use synth_core::song::{BAR, TimeSignature};

    use super::timeline::line_step;
    use super::*;

    struct State {
        view: RollView,
        project: Project,
        /// The track shown.
        track: usize,
        snap: Snap,
        playhead: Option<f64>,
        follow: bool,
        held: NoteHolds,
        /// Every output, oldest first.
        outputs: Vec<RollOutput>,
        rect: Rect,
    }

    fn harness_with(notes: &[Note]) -> Harness<'static, State> {
        let mut project = Project::default();
        for &note in notes {
            project.track_mut(0).unwrap().add_note(note).unwrap();
        }
        build(Harness::builder(), project)
    }

    /// The piano roll of `project`'s first track, from `builder`.
    fn build(builder: HarnessBuilder<State>, project: Project) -> Harness<'static, State> {
        let mut harness = builder
            .with_size(vec2(800.0, 420.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                |ui, state: &mut State| {
                    state.rect = ui.available_rect_before_wrap();
                    let out = PianoRoll::new(&mut state.view, &mut state.project, state.track)
                        .snap(state.snap)
                        .playhead(state.playhead)
                        .follow(state.follow)
                        .held(&state.held)
                        .show(ui);
                    state.outputs.push(out);
                },
                State {
                    view: RollView::default(),
                    project,
                    track: 0,
                    snap: Snap::Sixteenth,
                    playhead: None,
                    follow: false,
                    held: NoteHolds::default(),
                    outputs: Vec::new(),
                    rect: Rect::NOTHING,
                },
            );
        harness.run();
        harness
    }

    fn harness() -> Harness<'static, State> {
        harness_with(&[])
    }

    fn grid(h: &Harness<'_, State>) -> Grid {
        let state = h.state();
        Grid::new(layout(state.rect).grid, &state.view)
    }

    /// Where `tick` (plus a little) and the middle of `key`'s row are on screen.
    fn at(h: &Harness<'_, State>, tick: f64, key: u8) -> Pos2 {
        let grid = grid(h);
        pos2(grid.x(tick) + 1.0, grid.y(f32::from(key) + 0.5))
    }

    fn notes(h: &Harness<'_, State>) -> Vec<Note> {
        h.state().project.tracks()[0].notes().to_vec()
    }

    fn press(
        h: &Harness<'_, State>,
        pos: Pos2,
        button: PointerButton,
        pressed: bool,
        modifiers: Modifiers,
    ) {
        h.event(Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers,
        });
    }

    fn click(h: &mut Harness<'_, State>, pos: Pos2, button: PointerButton) {
        h.hover_at(pos);
        h.run();
        press(h, pos, button, true, Modifiers::NONE);
        press(h, pos, button, false, Modifiers::NONE);
        h.run();
    }

    fn drag(h: &mut Harness<'_, State>, from: Pos2, to: Pos2, modifiers: Modifiers) {
        h.event(Event::ModifiersChanged(modifiers));
        h.hover_at(from);
        h.run();
        press(h, from, PointerButton::Primary, true, modifiers);
        h.run();
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.run();
        }
        press(h, to, PointerButton::Primary, false, modifiers);
        h.run();
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run();
    }

    fn wheel(h: &mut Harness<'_, State>, pos: Pos2, delta: Vec2, modifiers: Modifiers) {
        h.hover_at(pos);
        h.run();
        h.event(Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Unknown,
            modifiers,
        });
        h.run();
    }

    fn any_output(h: &Harness<'_, State>, f: impl Fn(&RollOutput) -> bool) -> bool {
        h.state().outputs.iter().any(f)
    }

    #[test]
    fn clicking_an_empty_cell_adds_a_note_at_the_snapped_start_with_the_last_length() {
        let mut h = harness();
        // Inside the second 16th of the bar, on C4.
        let cell = at(&h, 300.0, 60);
        click(&mut h, cell, PointerButton::Primary);
        assert_eq!(notes(&h), [Note::new(240, PPQ / 4, 60)]);
        assert!(any_output(&h, |o| o.notes_changed));
        // A clicked note's length becomes the one new notes get.
        let track = h.state_mut().project.track_mut(0).unwrap();
        track.add_note(Note::new(2 * PPQ, PPQ, 64));
        h.run();
        let long_note = at(&h, f64::from(2 * PPQ), 64);
        click(&mut h, long_note, PointerButton::Primary);
        assert_eq!(h.state().view.note_len, PPQ);
        let cell = at(&h, f64::from(BAR), 62);
        click(&mut h, cell, PointerButton::Primary);
        assert_eq!(notes(&h)[2], Note::new(BAR, PPQ, 62));
    }

    #[test]
    fn dragging_a_note_moves_it_in_time_and_pitch_on_the_snap_grid() {
        let mut h = harness_with(&[Note::new(0, PPQ, 60)]);
        // Grabbed 100 ticks in, dropped a beat and a bit later, two keys up.
        let (from, to) = (at(&h, 100.0, 60), at(&h, f64::from(PPQ) + 150.0, 62));
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(notes(&h), [Note::new(PPQ, PPQ, 62)]);
        // With Alt, off the grid: 70 ticks on.
        let (from, to) = (
            at(&h, f64::from(PPQ) + 100.0, 62),
            at(&h, f64::from(PPQ) + 170.0, 62),
        );
        drag(&mut h, from, to, Modifiers::ALT);
        let moved = notes(&h)[0];
        assert!((PPQ + 60..PPQ + 80).contains(&moved.start), "{moved:?}");
    }

    #[test]
    fn a_swung_song_shows_its_notes_where_they_are_written() {
        // A 16th on the off-beat, which hard 8ths swing plays from 720 to 780.
        let mut project = Project::default();
        let note = Note::new(PPQ / 2, PPQ / 8, 60);
        project.track_mut(0).unwrap().add_note(note).unwrap();
        project.set_swing(Some(synth_core::swing::Swing {
            unit: synth_core::swing::SwingUnit::Eighths,
            amount: 0.75,
        }));
        let mut h = build(Harness::builder().wgpu(), project);
        // Zoomed in, so a 16th is 48 pixels wide.
        h.state_mut().view.zoom = 0.4;
        h.run();
        let image = h.render().expect("a wgpu adapter");
        // Each away from the column lines.
        let background = colour_at(&h, &image, PPQ + PPQ / 16, 60);
        assert_ne!(
            colour_at(&h, &image, 520, 60),
            background,
            "where it's written"
        );
        assert_eq!(
            colour_at(&h, &image, 740, 60),
            background,
            "not where it plays"
        );
    }

    #[test]
    fn the_note_pointed_at_or_being_moved_is_named_by_the_pointer() {
        let mut h = harness_with(&[Note::new(0, PPQ, 60), Note::new(2 * PPQ, PPQ, 61)]);
        h.hover_at(at(&h, 100.0, 60));
        h.run();
        let line = h.get_by_label("C4").rect().height();
        h.hover_at(at(&h, f64::from(2 * PPQ) + 100.0, 61));
        h.run();
        h.get_by_label("C#4");
        h.hover_at(at(&h, f64::from(BAR), 60));
        h.run();
        assert!(h.query_by_label("C4").is_none(), "nothing on empty grid");

        // While moved two keys up, it names the key it will land on.
        let (from, to) = (at(&h, 100.0, 60), at(&h, 100.0, 62));
        h.hover_at(from);
        h.run();
        press(&h, from, PointerButton::Primary, true, Modifiers::NONE);
        h.run();
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.run();
        }
        let name = h.get_by_label("D4").rect();
        assert_eq!(name.height(), line, "D4 stays on one line after C4");
        assert!(h.query_by_label("C4").is_none());
        press(&h, to, PointerButton::Primary, false, Modifiers::NONE);
        h.run();

        // A selection box drawn across a note names nothing.
        h.state_mut().view.tool = Tool::Select;
        let (from, to) = (at(&h, f64::from(BAR), 64), at(&h, 100.0, 62));
        h.hover_at(from);
        h.run();
        press(&h, from, PointerButton::Primary, true, Modifiers::NONE);
        h.run();
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.run();
        }
        assert!(h.query_by_label("D4").is_none(), "no name while selecting");
        press(&h, to, PointerButton::Primary, false, Modifiers::NONE);
        h.run();
    }

    #[test]
    fn dragging_a_notes_right_edge_resizes_it_and_sets_the_new_note_length() {
        let mut h = harness_with(&[Note::new(0, PPQ, 60)]);
        // A point (10 ticks) inside the note's right edge.
        let (edge, to) = (
            at(&h, f64::from(PPQ) - 20.0, 60),
            at(&h, f64::from(2 * PPQ) + 30.0, 60),
        );
        drag(&mut h, edge, to, Modifiers::NONE);
        assert_eq!(notes(&h), [Note::new(0, 2 * PPQ, 60)]);
        assert_eq!(h.state().view.note_len, 2 * PPQ);
        // Never shorter than one snap step.
        let (edge, to) = (at(&h, f64::from(2 * PPQ) - 20.0, 60), at(&h, -100.0, 60));
        drag(&mut h, edge, to, Modifiers::NONE);
        assert_eq!(notes(&h)[0].len, PPQ / 4);
    }

    #[test]
    fn notes_resized_together_each_keep_a_beat_of_their_own_signature() {
        // 4/4, then 6/8 from bar 2: on the Beat snap a beat is a quarter, then an eighth.
        let start = |h: &mut Harness<'_, State>, notes: &[Note]| {
            let mut project = Project::default();
            let six_eight = TimeSignature { beats: 6, unit: 8 };
            assert!(project.set_time_signature(BAR, six_eight));
            project.track_mut(0).unwrap().add_notes(notes).unwrap();
            h.state_mut().project = project;
            h.state_mut().view.selected = vec![0, 1];
            h.state_mut().snap = Snap::Beat;
            h.run();
        };
        let mut h = harness();
        // The 6/8 note shrunk to its eighth: the 4/4 one keeps its quarter.
        start(
            &mut h,
            &[Note::new(0, 2 * PPQ, 60), Note::new(BAR, 2 * PPQ, 62)],
        );
        let edge = at(&h, f64::from(BAR + 2 * PPQ) - 20.0, 62);
        let to = at(&h, f64::from(BAR) - 500.0, 62);
        drag(&mut h, edge, to, Modifiers::NONE);
        let lens: Vec<u32> = notes(&h).iter().map(|n| n.len).collect();
        assert_eq!(lens, [PPQ, PPQ / 2]);
        // The 4/4 note shrunk to its quarter: the 6/8 one may reach its eighth.
        start(
            &mut h,
            &[Note::new(0, 2 * PPQ, 60), Note::new(BAR, PPQ, 62)],
        );
        let (edge, to) = (at(&h, f64::from(2 * PPQ) - 20.0, 60), at(&h, -500.0, 60));
        drag(&mut h, edge, to, Modifiers::NONE);
        let lens: Vec<u32> = notes(&h).iter().map(|n| n.len).collect();
        assert_eq!(lens, [PPQ, PPQ / 2]);
    }

    #[test]
    fn right_click_removes_the_note_under_the_pointer_and_the_selection_follows() {
        let mut h = harness_with(&[Note::new(0, PPQ, 60), Note::new(PPQ, PPQ, 62)]);
        h.state_mut().view.selected = vec![1];
        h.run();
        let first = at(&h, 100.0, 60);
        click(&mut h, first, PointerButton::Primary);
        // Clicked, it is selected alone; right-clicked, it goes.
        assert_eq!(h.state().view.selected, [0]);
        h.state_mut().view.selected = vec![1];
        click(&mut h, first, PointerButton::Secondary);
        assert_eq!(notes(&h), [Note::new(PPQ, PPQ, 62)]);
        assert_eq!(h.state().view.selected, [0], "still the D");
    }

    #[test]
    fn right_button_drags_draw_erase_and_move_nothing() {
        let mut h = harness_with(&[Note::new(0, PPQ, 60)]);
        let right_drag = |h: &mut Harness<'_, State>, from: Pos2, to: Pos2| {
            h.hover_at(from);
            h.run();
            press(h, from, PointerButton::Secondary, true, Modifiers::NONE);
            h.run();
            for k in 1..=4 {
                h.hover_at(from + (to - from) * (k as f32 / 4.0));
                h.run();
            }
            press(h, to, PointerButton::Secondary, false, Modifiers::NONE);
            h.run();
        };
        let song = |h: &Harness<'_, State>| {
            let project = &h.state().project;
            (notes(h), project.loop_range(), project.length())
        };
        let before = song(&h);
        // Drawing on an empty stretch, down a velocity bar, and a loop along the ruler.
        let (from, to) = (
            at(&h, f64::from(2 * PPQ), 64),
            at(&h, f64::from(3 * PPQ), 64),
        );
        right_drag(&mut h, from, to);
        let (from, to) = (bar(&h, 0, 0.9), bar(&h, 0, 0.2));
        right_drag(&mut h, from, to);
        let (from, to) = (on_ruler(&h, PPQ, false), on_ruler(&h, 3 * PPQ, false));
        right_drag(&mut h, from, to);
        // And erasing across the note.
        h.state_mut().view.tool = Tool::Erase;
        let (from, to) = (at(&h, 10.0, 60), at(&h, 400.0, 60));
        right_drag(&mut h, from, to);
        assert_eq!(song(&h), before);
    }

    /// A left click at `pos` with `modifiers` held.
    fn click_with(h: &mut Harness<'_, State>, pos: Pos2, modifiers: Modifiers) {
        h.event(Event::ModifiersChanged(modifiers));
        h.hover_at(pos);
        h.run();
        press(h, pos, PointerButton::Primary, true, modifiers);
        press(h, pos, PointerButton::Primary, false, modifiers);
        h.run();
        h.event(Event::ModifiersChanged(Modifiers::NONE));
        h.run();
    }

    #[test]
    fn a_click_selects_a_note_alone_and_shift_click_toggles_one() {
        let rising = [0, 1, 2].map(|beat| Note::new(beat * PPQ, PPQ, 60 + 2 * beat as u8));
        let mut h = harness_with(&rising);
        let on = |h: &Harness<'_, State>, beat: u32| {
            at(h, f64::from(beat * PPQ) + 100.0, 60 + 2 * beat as u8)
        };
        let (a, b, c) = (on(&h, 0), on(&h, 1), on(&h, 2));
        click_with(&mut h, a, Modifiers::NONE);
        click_with(&mut h, c, Modifiers::SHIFT);
        assert_eq!(h.state().view.selected, [0, 2]);
        click_with(&mut h, a, Modifiers::SHIFT);
        assert_eq!(h.state().view.selected, [2]);
        click_with(&mut h, b, Modifiers::NONE);
        assert_eq!(h.state().view.selected, [1]);
        // With Draw, a click on an empty cell adds a note, selected alone.
        let empty = at(&h, f64::from(4 * PPQ), 72);
        click_with(&mut h, empty, Modifiers::NONE);
        assert_eq!(h.state().view.selected, [3]);
        assert_eq!(notes(&h)[3].key, 72);
    }

    #[test]
    fn a_box_selects_the_notes_it_touches_and_shift_keeps_the_rest() {
        let mut h = harness_with(&[
            Note::new(0, PPQ, 60),
            Note::new(PPQ, PPQ, 62),
            Note::new(4 * PPQ, PPQ, 72),
        ]);
        h.state_mut().view.tool = Tool::Select;
        h.run();
        // From an empty cell after the second note, back over the first two.
        let (from, to) = (at(&h, f64::from(2 * PPQ) + 50.0, 63), at(&h, 50.0, 59));
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(h.state().view.selected, [0, 1]);
        let (from, to) = (
            at(&h, f64::from(5 * PPQ) + 50.0, 73),
            at(&h, f64::from(4 * PPQ) - 50.0, 71),
        );
        drag(&mut h, from, to, Modifiers::SHIFT);
        assert_eq!(h.state().view.selected, [0, 1, 2]);
        assert_eq!(notes(&h).len(), 3, "selecting moves nothing");
        // A click on an empty cell clears the selection.
        let empty = at(&h, f64::from(7 * PPQ), 66);
        click_with(&mut h, empty, Modifiers::NONE);
        assert!(h.state().view.selected.is_empty());
    }

    #[test]
    fn dragging_a_selected_note_moves_every_selected_note_together() {
        let mut h = harness_with(&[
            Note::new(0, PPQ, 60),
            Note::new(PPQ, PPQ, 64),
            Note::new(2 * PPQ, PPQ, 67),
        ]);
        h.state_mut().view.selected = vec![0, 1];
        h.run();
        // The first, held, goes a beat later and two keys up; the second goes with it.
        let (from, to) = (at(&h, 100.0, 60), at(&h, f64::from(PPQ) + 100.0, 62));
        drag(&mut h, from, to, Modifiers::NONE);
        let moved = [
            Note::new(PPQ, PPQ, 62),
            Note::new(2 * PPQ, PPQ, 67),
            Note::new(2 * PPQ, PPQ, 66),
        ];
        assert_eq!(notes(&h), moved);
        assert_eq!(
            h.state().view.selected,
            [0, 2],
            "the selection follows the notes"
        );
    }

    #[test]
    fn an_edge_resizes_every_selected_note_by_as_much() {
        let mut h = harness_with(&[Note::new(0, PPQ, 60), Note::new(PPQ, PPQ / 2, 64)]);
        h.state_mut().view.selected = vec![0, 1];
        h.run();
        let (edge, to) = (
            at(&h, f64::from(PPQ) - 20.0, 60),
            at(&h, f64::from(2 * PPQ) - 20.0, 60),
        );
        drag(&mut h, edge, to, Modifiers::NONE);
        let longer = [Note::new(0, 2 * PPQ, 60), Note::new(PPQ, 3 * PPQ / 2, 64)];
        assert_eq!(notes(&h), longer);
    }

    #[test]
    fn ctrl_drag_copies_the_selected_notes_and_the_copies_move() {
        let mut h = harness_with(&[Note::new(0, PPQ, 60), Note::new(PPQ, PPQ, 64)]);
        h.state_mut().view.selected = vec![0, 1];
        h.run();
        let (from, to) = (at(&h, 100.0, 60), at(&h, f64::from(4 * PPQ) + 100.0, 60));
        drag(&mut h, from, to, Modifiers::COMMAND);
        let copied = [
            Note::new(0, PPQ, 60),
            Note::new(PPQ, PPQ, 64),
            Note::new(4 * PPQ, PPQ, 60),
            Note::new(5 * PPQ, PPQ, 64),
        ];
        assert_eq!(notes(&h), copied);
        assert_eq!(h.state().view.selected, [2, 3], "the copies");
    }

    #[test]
    fn the_draw_tool_draws_a_note_as_long_as_the_drag() {
        let mut h = harness();
        let (from, to) = (
            at(&h, f64::from(PPQ) + 10.0, 60),
            at(&h, f64::from(3 * PPQ) + 10.0, 60),
        );
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(notes(&h), [Note::new(PPQ, 2 * PPQ, 60)]);
        assert_eq!(
            h.state().view.note_len,
            2 * PPQ,
            "the next note gets its length"
        );
        assert_eq!(h.state().view.selected, [0]);
        // Drawn a step long, the drag making it no longer, it sets the length too.
        let (from, to) = (
            at(&h, f64::from(4 * PPQ) + 10.0, 62),
            at(&h, f64::from(4 * PPQ) + 100.0, 62),
        );
        drag(&mut h, from, to, Modifiers::NONE);
        let cell = at(&h, f64::from(6 * PPQ) + 10.0, 64);
        click(&mut h, cell, PointerButton::Primary);
        assert_eq!(notes(&h)[2], Note::new(6 * PPQ, PPQ / 4, 64));
    }

    #[test]
    fn the_eraser_erases_each_note_the_pointer_passes_over() {
        let mut h = harness_with(&[
            Note::new(0, PPQ, 60),
            Note::new(PPQ, PPQ, 60),
            Note::new(2 * PPQ, PPQ, 60),
            Note::new(0, PPQ, 72),
        ]);
        h.state_mut().view.tool = Tool::Erase;
        h.run();
        // Along C4's row through the first two; the third and the C5 stay.
        let (from, to) = (at(&h, 100.0, 60), at(&h, f64::from(PPQ) + 500.0, 60));
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(
            notes(&h),
            [Note::new(0, PPQ, 72), Note::new(2 * PPQ, PPQ, 60)]
        );
        let c5 = at(&h, 100.0, 72);
        click(&mut h, c5, PointerButton::Primary);
        assert_eq!(notes(&h), [Note::new(2 * PPQ, PPQ, 60)]);
    }

    #[test]
    fn with_snap_to_scale_new_and_dragged_notes_land_on_the_scales_nearest_key() {
        let mut h = harness_with(&[Note::new(0, PPQ / 4, 60)]);
        let pentatonic = Scale {
            root: 0,
            kind: ScaleKind::MajorPentatonic,
        };
        assert!(h.state_mut().project.set_scale(0, Some(pentatonic)));
        h.state_mut().view.snap_to_scale = true;
        h.run();
        // A click on F♯ adds a G; a note drawn from B starts on the C above.
        let f_sharp = at(&h, f64::from(PPQ), 66);
        click(&mut h, f_sharp, PointerButton::Primary);
        assert_eq!(notes(&h)[1], Note::new(PPQ, PPQ / 4, 67));
        let (from, to) = (
            at(&h, f64::from(2 * PPQ) + 10.0, 71),
            at(&h, f64::from(3 * PPQ) + 10.0, 71),
        );
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(notes(&h)[2], Note::new(2 * PPQ, PPQ, 72));
        // The C dragged up to F lands on E; with Alt, on F itself.
        let (from, to) = (at(&h, 10.0, 60), at(&h, 10.0, 65));
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(notes(&h)[0].key, 64);
        let (from, to) = (at(&h, 10.0, 64), at(&h, 10.0, 65));
        drag(&mut h, from, to, Modifiers::ALT);
        assert_eq!(notes(&h)[0].key, 65);
        // From a change to D major at bar 2, C♯ is in the scale: a click there keeps it.
        let d_major = Scale {
            root: 2,
            kind: ScaleKind::Major,
        };
        assert!(h.state_mut().project.set_scale(1, Some(d_major)));
        let c_sharp = at(&h, f64::from(BAR), 61);
        click(&mut h, c_sharp, PointerButton::Primary);
        assert_eq!(notes(&h)[3].key, 61);
        // With Snap to scale off, a note goes where it is put.
        h.state_mut().view.snap_to_scale = false;
        let f_sharp = at(&h, f64::from(BAR), 66);
        click(&mut h, f_sharp, PointerButton::Primary);
        assert_eq!(notes(&h)[4], Note::new(BAR, PPQ, 66));
    }

    /// Each text the last frame painted, with where it lies.
    fn painted_texts(h: &Harness<'_, State>) -> Vec<(String, Rect)> {
        fn walk(shape: &Shape, out: &mut Vec<(String, Rect)>) {
            match shape {
                Shape::Text(text) => out.push((
                    text.galley.text().to_owned(),
                    text.galley.rect.translate(text.pos.to_vec2()),
                )),
                Shape::Vec(shapes) => shapes.iter().for_each(|s| walk(s, out)),
                _ => {}
            }
        }
        let mut out = Vec::new();
        for clipped in &h.output().shapes {
            walk(&clipped.shape, &mut out);
        }
        out
    }

    #[test]
    fn the_ruler_names_each_key_change_after_its_bar_number_where_it_fits() {
        let mut project = Project::default();
        let c_major = Scale {
            root: 0,
            kind: ScaleKind::Major,
        };
        assert!(project.set_scale(0, Some(c_major)));
        assert!(project.set_scale(1, Some(Scale { root: 2, ..c_major })));
        assert!(project.set_scale(2, None));
        let mut h = build(Harness::builder(), project);
        // Bars 192 points wide, so the first three are in view.
        h.state_mut().view.zoom = 0.05;
        h.run();
        let texts = painted_texts(&h);
        let find = |name: &str| -> Vec<Rect> {
            (texts.iter().filter(|(t, _)| t == name))
                .map(|(_, r)| *r)
                .collect()
        };
        // The changes at bars 2 and 3 are named; the start's C major isn't.
        let d_major = find("D major");
        assert_eq!(d_major.len(), 1, "{texts:?}");
        assert_eq!(find("No scale").len(), 1);
        assert_eq!(find("C major").len(), 0, "the start's scale");
        // Inside bar 2, after its number.
        let bar_2 = grid(&h).x(f64::from(BAR));
        let number = (find("2").into_iter())
            .find(|r| (r.left() - bar_2).abs() < 6.0)
            .expect("bar 2's number");
        assert!(
            d_major[0].left() > number.right(),
            "{d_major:?} after {number:?}"
        );
        assert!(d_major[0].right() < grid(&h).x(f64::from(2 * BAR)));
        // Too narrow a bar leaves it out.
        h.state_mut().view.zoom = 0.01;
        h.run();
        let texts = painted_texts(&h);
        assert!(!texts.iter().any(|(t, _)| t == "D major"), "{texts:?}");
    }

    /// The colour of the render at the middle of `key`'s row, `tick` (plus a little) in.
    fn colour_at(h: &Harness<'_, State>, image: &image::RgbaImage, tick: u32, key: u8) -> [u8; 4] {
        let pos = at(h, f64::from(tick), key);
        image.get_pixel(pos.x as u32 + 4, pos.y as u32).0
    }

    #[test]
    fn rows_off_the_scale_are_shaded_only_with_a_scale_and_ghost_notes_show_only_the_other_tracks()
    {
        // A note on C5 in the first track and on D5 in the second, in D major.
        let mut project = Project::default();
        let bass = Track::new("Bass", synth_core::instrument::Instrument::init());
        project.add_track(bass).unwrap();
        let (c5, d5) = (Note::new(0, PPQ, 72), Note::new(0, PPQ, 74));
        project.track_mut(0).unwrap().add_note(c5).unwrap();
        project.track_mut(1).unwrap().add_note(d5).unwrap();
        let d_major = Scale {
            root: 2,
            kind: ScaleKind::Major,
        };
        assert!(project.set_scale(0, Some(d_major)));
        let mut h = build(Harness::builder().wgpu(), project);
        let render = |h: &mut Harness<'_, State>| h.render().expect("a wgpu adapter");
        // An empty stretch, away from the column lines.
        let empty = 2 * PPQ + PPQ / 8;

        // In D major, F is shaded like D♯, and F♯ is plain like E; without a scale, no row
        // is shaded, the black keys' included, so nothing looks like C major.
        let image = render(&mut h);
        let row = |image: &image::RgbaImage, key| colour_at(&h, image, empty, key);
        let rgb = |[r, g, b, _]: [u8; 4]| Color32::from_rgb(r, g, b);
        let shading = theme::contrast(rgb(row(&image, 64)), rgb(row(&image, 63)));
        assert!(shading >= 1.2, "shading shows plainly: {shading:.2}");
        assert_eq!(row(&image, 65), row(&image, 63), "F is off D major");
        assert_eq!(row(&image, 66), row(&image, 64), "F♯ is in it");
        // From a change to C major at bar 2, F is plain there and F♯ shaded.
        let c_major = Scale { root: 0, ..d_major };
        assert!(h.state_mut().project.set_scale(1, Some(c_major)));
        h.run();
        let image = render(&mut h);
        let row = |image: &image::RgbaImage, key| colour_at(&h, image, BAR + empty, key);
        assert_eq!(row(&image, 65), row(&image, 64), "F is in C major");
        assert_eq!(row(&image, 66), row(&image, 63), "F♯ is off it");
        assert!(h.state_mut().project.remove_scale_change(1));
        h.state_mut().project.set_scale(0, None);
        h.run();
        let image = render(&mut h);
        let row = |image: &image::RgbaImage, key| colour_at(&h, image, empty, key);
        for (key, name) in [(63, "D♯"), (65, "F"), (66, "F♯"), (70, "A♯")] {
            assert_eq!(row(&image, key), row(&image, 64), "{name} is plain like E");
        }

        // Each track's own note is drawn in full, the other's faintly: something between
        // its row's background and a full note. Off, the other's is gone, and the track's
        // own note looks the same either way: no ghost of it lies under it.
        for (shown, own, other) in [(0, 72, 74), (1, 74, 72)] {
            h.state_mut().track = shown;
            h.state_mut().view.ghosts = true;
            h.run();
            let image = render(&mut h);
            let at_note = |key| colour_at(&h, &image, PPQ / 2, key);
            let background = colour_at(&h, &image, empty, other);
            let own_note = at_note(own);
            assert_ne!(
                at_note(other),
                background,
                "track {shown}: the other's ghost"
            );
            assert_ne!(at_note(other), own_note, "track {shown}: its own note");
            h.state_mut().view.ghosts = false;
            h.run();
            let image = render(&mut h);
            let at_note = |key| colour_at(&h, &image, PPQ / 2, key);
            let background = colour_at(&h, &image, empty, other);
            assert_eq!(at_note(other), background, "track {shown}: ghosts off");
            assert_eq!(at_note(own), own_note, "track {shown}: its own note alike");
        }
    }

    /// Where note `i`'s velocity bar reaches velocity `vel`.
    fn bar(h: &Harness<'_, State>, i: usize, vel: f32) -> Pos2 {
        let lane = h.get_by_label("Velocity").rect();
        pos2(bar_x(&grid(h), &notes(h)[i]), velocity_y(lane, vel))
    }

    /// Where `tick` and velocity `vel` are in the lane.
    fn in_lane(h: &Harness<'_, State>, tick: u32, vel: f32) -> Pos2 {
        let lane = h.get_by_label("Velocity").rect();
        pos2(grid(h).x(f64::from(tick)), velocity_y(lane, vel))
    }

    fn assert_velocities(h: &Harness<'_, State>, expected: &[f32]) {
        let actual: Vec<f32> = notes(h).iter().map(|n| n.vel).collect();
        let close = actual.len() == expected.len()
            && actual
                .iter()
                .zip(expected)
                .all(|(a, e)| (a - e).abs() < 2e-3);
        assert!(close, "{actual:?}, not {expected:?}");
    }

    #[test]
    fn dragging_a_bar_sets_its_velocity_and_the_selected_notes_change_by_as_much() {
        let at_vel = |start, vel| Note {
            vel,
            ..Note::new(start, PPQ, 60)
        };
        let mut h = harness_with(&[at_vel(0, 0.8), at_vel(PPQ, 0.4), at_vel(2 * PPQ, 0.6)]);
        h.state_mut().view.selected = vec![0, 1];
        h.run();
        // The first's bar, from 0.8 down to 0.5: the second, selected, goes from 0.4 to 0.1.
        let (from, to) = (bar(&h, 0, 0.8), bar(&h, 0, 0.5));
        drag(&mut h, from, to, Modifiers::NONE);
        assert_velocities(&h, &[0.5, 0.1, 0.6]);
        // A click on the third's bar sets it there, and selects it alone.
        let top = bar(&h, 2, 1.0);
        click(&mut h, top, PointerButton::Primary);
        assert_velocities(&h, &[0.5, 0.1, 1.0]);
        assert_eq!(h.state().view.selected, [2]);
        // Dragged below the lane, it stops at MIDI's 1: a note at 0 would never sound.
        let (from, below) = (bar(&h, 2, 1.0), bar(&h, 2, 0.0) + vec2(0.0, 30.0));
        drag(&mut h, from, below, Modifiers::NONE);
        assert_velocities(&h, &[0.5, 0.1, 1.0 / 127.0]);
    }

    #[test]
    fn within_one_drag_the_selected_notes_floor_at_midi_1_and_come_back() {
        let at_vel = |start, vel| Note {
            vel,
            ..Note::new(start, PPQ, 60)
        };
        let mut h = harness_with(&[at_vel(0, 0.8), at_vel(PPQ, 0.4)]);
        h.state_mut().view.selected = vec![0, 1];
        h.run();
        // Down from 0.8 to 0.2, which takes the second below 0, then back up to 0.6.
        let (from, low, back) = (bar(&h, 0, 0.8), bar(&h, 0, 0.2), bar(&h, 0, 0.6));
        h.hover_at(from);
        h.run();
        press(&h, from, PointerButton::Primary, true, Modifiers::NONE);
        h.run();
        h.hover_at(low);
        h.run();
        assert_velocities(&h, &[0.2, 1.0 / 127.0]);
        h.hover_at(back);
        h.run();
        press(&h, back, PointerButton::Primary, false, Modifiers::NONE);
        h.run();
        assert_velocities(&h, &[0.6, 0.2]);
    }

    #[test]
    fn a_line_drawn_across_the_lane_ramps_the_notes_under_it() {
        let mut h = harness_with(&[0, 1, 2, 3].map(|beat| Note::new(beat * PPQ, PPQ, 60)));
        // From after the last note at full velocity, back to between the first two at a
        // quarter: the first note, outside the line, keeps 0.8.
        let (from, to) = (
            in_lane(&h, 3 * PPQ + PPQ / 2, 1.0),
            in_lane(&h, PPQ / 2, 0.25),
        );
        drag(&mut h, from, to, Modifiers::NONE);
        assert_velocities(&h, &[0.8, 0.375, 0.625, 0.875]);
        // With notes selected, the line sets only those.
        h.state_mut().view.selected = vec![1];
        let (from, to) = (
            in_lane(&h, PPQ / 2, 0.5),
            in_lane(&h, 3 * PPQ + PPQ / 2, 0.5),
        );
        drag(&mut h, from, to, Modifiers::NONE);
        assert_velocities(&h, &[0.8, 0.5, 0.625, 0.875]);
    }

    #[test]
    fn pressing_the_key_strip_auditions_the_keys_under_the_pointer() {
        let mut h = harness();
        let keys = h.get_by_label("Keys").rect();
        let row = |key: u8| pos2(keys.center().x, grid(&h).y(f32::from(key) + 0.5));
        let (c4, d4) = (row(60), row(62));
        h.hover_at(c4);
        h.run();
        press(&h, c4, PointerButton::Primary, true, Modifiers::NONE);
        h.run();
        h.hover_at(d4);
        h.run();
        press(&h, d4, PointerButton::Primary, false, Modifiers::NONE);
        h.run();
        let events: Vec<NoteEvent> = h
            .state()
            .outputs
            .iter()
            .flat_map(|o| o.audition.clone())
            .collect();
        assert_eq!(
            events,
            [
                NoteEvent::On(60),
                NoteEvent::Off(60),
                NoteEvent::On(62),
                NoteEvent::Off(62)
            ]
        );
    }

    #[test]
    fn keys_held_from_another_input_light_up_on_the_key_strip() {
        let mut h = harness();
        // D4, played on the computer keyboard.
        h.state_mut().held.apply(NoteEvent::On(62));
        h.run();
        let keys = h.get_by_label("Keys").rect();
        let at_key = |key: u8| {
            let p = pos2(keys.left() + 8.0, grid(&h).y(f32::from(key) + 0.5));
            (p.x as u32, p.y as u32)
        };
        let ((dx, dy), (ex, ey)) = (at_key(62), at_key(64));
        let image = h.render().unwrap();
        let lit = image.get_pixel(dx, dy).0;
        let unlit = image.get_pixel(ex, ey).0;
        let selection = h.ctx.global_style().visuals.selection.bg_fill;
        assert_eq!(&lit[..3], &selection.to_array()[..3], "D4 is lit");
        assert_eq!(&unlit[..3], &[215, 215, 215], "E4 is a plain white key");
    }

    #[test]
    fn the_key_strip_lets_go_when_the_window_loses_focus() {
        let mut h = harness();
        let keys = h.get_by_label("Keys").rect();
        let c4 = pos2(keys.center().x, grid(&h).y(60.5));
        h.hover_at(c4);
        h.run();
        press(&h, c4, PointerButton::Primary, true, Modifiers::NONE);
        h.run();
        // Alt-Tab with the button still down: no release arrives.
        h.input_mut().focused = false;
        h.event(Event::WindowFocused(false));
        h.run();
        let events: Vec<NoteEvent> = h
            .state()
            .outputs
            .iter()
            .flat_map(|o| o.audition.clone())
            .collect();
        assert_eq!(events, [NoteEvent::On(60), NoteEvent::Off(60)]);
    }

    #[test]
    fn the_ruler_seeks_on_a_click_and_sets_the_loop_on_a_drag() {
        let mut h = harness();
        let ruler = h.get_by_label("Ruler").rect();
        let on_ruler = |tick: f64| pos2(grid(&h).x(tick) + 1.0, ruler.center().y);
        let (seek, from, to) = (
            on_ruler(f64::from(BAR) + 130.0),
            on_ruler(f64::from(PPQ)),
            on_ruler(f64::from(5 * PPQ) - 20.0),
        );
        click(&mut h, seek, PointerButton::Primary);
        assert!(any_output(&h, |o| o.ruler.seek == Some(BAR)));
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(h.state().project.loop_range(), Some((PPQ, 5 * PPQ)));
        assert!(any_output(&h, |o| o.ruler.loop_changed));
    }

    /// Where `tick` is on the ruler: in its top half, by the end flag, or along the
    /// loop's strip at its bottom.
    fn on_ruler(h: &Harness<'_, State>, tick: u32, top: bool) -> Pos2 {
        let ruler = h.get_by_label("Ruler").rect();
        let y = if top {
            ruler.top() + 4.0
        } else {
            ruler.bottom() - 3.0
        };
        pos2(grid(h).x(f64::from(tick)), y)
    }

    #[test]
    fn a_loop_edge_drags_on_its_own_and_the_middle_moves_the_whole_loop() {
        let mut h = harness();
        h.state_mut().project.set_loop_range(Some((PPQ, 5 * PPQ)));
        h.run();
        let (from, to) = (on_ruler(&h, PPQ, false), on_ruler(&h, PPQ / 2 + 10, false));
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(h.state().project.loop_range(), Some((PPQ / 2, 5 * PPQ)));
        let (from, to) = (
            on_ruler(&h, 5 * PPQ, false),
            on_ruler(&h, 6 * PPQ + 10, false),
        );
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(h.state().project.loop_range(), Some((PPQ / 2, 6 * PPQ)));
        // Held 1 520 ticks in, the loop moves along whole, by the snap.
        let (from, to) = (on_ruler(&h, 2_000, false), on_ruler(&h, 2_960, false));
        drag(&mut h, from, to, Modifiers::NONE);
        assert_eq!(h.state().project.loop_range(), Some((1_440, 6_720)));
        assert!(any_output(&h, |o| o.ruler.loop_changed));
    }

    #[test]
    fn the_end_flag_drags_by_whole_bars_and_stops_at_the_last_notes_bar() {
        let mut h = harness_with(&[Note::new(2 * BAR, PPQ, 60)]);
        // Ten bars in view.
        h.state_mut().view.zoom = 0.02;
        h.run();
        let (flag, to) = (
            on_ruler(&h, 4 * BAR, true),
            on_ruler(&h, 6 * BAR + PPQ, true),
        );
        drag(&mut h, flag, to, Modifiers::NONE);
        assert_eq!(h.state().project.length(), 6 * BAR, "to the nearest bar");
        assert!(any_output(&h, |o| o.ruler.length_changed));
        // Flung past the note's bar in a single frame, the end still stops at that bar.
        let (flag, to) = (on_ruler(&h, 6 * BAR, true), on_ruler(&h, PPQ, true));
        h.hover_at(flag);
        h.run();
        press(&h, flag, PointerButton::Primary, true, Modifiers::NONE);
        h.run();
        h.hover_at(to);
        h.run();
        press(&h, to, PointerButton::Primary, false, Modifiers::NONE);
        h.run();
        assert_eq!(
            h.state().project.length(),
            3 * BAR,
            "the note's bar ends the song"
        );
        // The flag's tip, as far right as it is drawn, takes hold of it too.
        let tip = vec2(7.0, 0.0);
        let (flag, to) = (on_ruler(&h, 3 * BAR, true), on_ruler(&h, 5 * BAR, true));
        drag(&mut h, flag + tip, to + tip, Modifiers::NONE);
        assert_eq!(h.state().project.length(), 5 * BAR);
        assert_eq!(h.state().project.loop_range(), None, "no loop drawn");
    }

    #[test]
    fn the_rulers_menu_asks_to_set_the_loop_start_or_end_where_it_opened() {
        let mut h = harness();
        for (item, tick) in [("Set loop start", 2 * PPQ), ("Set loop end", 6 * PPQ)] {
            let at = on_ruler(&h, tick + 10, false);
            click(&mut h, at, PointerButton::Secondary);
            h.get_by_label(item).click();
            h.run();
        }
        assert!(any_output(&h, |o| o.ruler.set_loop_start == Some(2 * PPQ)));
        assert!(any_output(&h, |o| o.ruler.set_loop_end == Some(6 * PPQ)));
    }

    #[test]
    fn time_scrolls_two_bars_past_the_end_and_no_further() {
        let mut h = harness();
        // Scrolled, followed or zoomed far to the right: the view stops 2 bars past the end.
        h.state_mut().view.left = 1e9;
        h.run();
        let span = f64::from(grid(&h).rect.width() / h.state().view.zoom);
        let left = h.state().view.left;
        assert!((left - (f64::from(6 * BAR) - span)).abs() < 1e-6, "{left}");
    }

    #[test]
    fn in_3_4_the_end_flag_moves_by_bars_of_3_4() {
        let mut h = harness();
        let three_four = TimeSignature { beats: 3, unit: 4 };
        assert!(h.state_mut().project.set_time_signature(0, three_four));
        h.state_mut().view.zoom = 0.02;
        h.run();
        let bar = three_four.bar();
        let (flag, to) = (
            on_ruler(&h, 4 * bar, true),
            on_ruler(&h, 6 * bar + PPQ, true),
        );
        drag(&mut h, flag, to, Modifiers::NONE);
        assert_eq!(h.state().project.length(), 6 * bar);
    }

    #[test]
    fn grid_lines_follow_a_triplet_snap_and_thin_out_by_doubling() {
        let four = TimeSignature::FOUR_FOUR;
        // Lines need 5 points between them. 1/16T lines, then 1/8T, beats, bars, pairs of bars.
        assert_eq!(line_step(PPQ / 6, four, 0.05), PPQ / 6);
        assert_eq!(line_step(PPQ / 6, four, 0.02), PPQ / 3);
        assert_eq!(line_step(PPQ / 6, four, 0.01), PPQ);
        assert_eq!(line_step(PPQ / 6, four, 0.001), 2 * BAR);
        // A 1/32 snap thins out through 1/16 and 1/8; in 3/4 a bar is 3 beats.
        assert_eq!(line_step(PPQ / 8, four, 0.02), PPQ / 2);
        let three_four = TimeSignature { beats: 3, unit: 4 };
        assert_eq!(line_step(PPQ / 4, three_four, 0.002), 3 * PPQ);
        // Without a snap, the grid starts at beats.
        assert_eq!(line_step(1, four, 0.1), PPQ);
    }

    #[test]
    fn a_followed_playhead_turns_the_page_when_it_leaves_the_view() {
        let mut h = harness();
        // 756 points at 0.1 points per tick: the view spans 7 560 ticks.
        h.state_mut().playhead = Some(8_000.0);
        h.run();
        assert_eq!(h.state().view.left, 0.0, "not followed");
        h.state_mut().follow = true;
        h.run();
        let left = h.state().view.left;
        assert!((7_000.0..8_000.0).contains(&left), "{left}");
        // Back at the start (a loop wrapped): the page turns back.
        h.state_mut().playhead = Some(100.0);
        h.run();
        assert_eq!(h.state().view.left, 0.0);
    }

    #[test]
    fn the_wheel_scrolls_pitch_shift_scrolls_time_and_ctrl_zooms() {
        let mut h = harness();
        let middle = at(&h, 600.0, 60);
        let before = h.state().view.clone();
        wheel(&mut h, middle, vec2(0.0, 5.0), Modifiers::NONE);
        assert!(
            h.state().view.top > before.top,
            "wheel up shows higher keys"
        );
        wheel(&mut h, middle, vec2(0.0, -5.0), Modifiers::SHIFT);
        assert!(
            h.state().view.left > before.left,
            "shift+wheel down moves on in time"
        );
        let tick_under_pointer = grid(&h).tick(middle.x);
        wheel(&mut h, middle, vec2(0.0, 5.0), Modifiers::CTRL);
        assert!(h.state().view.zoom > before.zoom, "ctrl+wheel up zooms in");
        assert!((grid(&h).tick(middle.x) - tick_under_pointer).abs() < 1.0);
    }

    #[test]
    fn every_interaction_works_on_a_500_note_track() {
        let dense: Vec<Note> = (0..500)
            .map(|i| Note::new(i * PPQ / 2, PPQ / 2, 48 + (i % 24) as u8))
            .collect();
        let mut h = harness_with(&dense);
        // Add in an empty cell; then move the note at beat 13 (C4) up a key, resize it
        // and remove it.
        let empty = at(&h, 10.0, 75);
        click(&mut h, empty, PointerButton::Primary);
        assert_eq!(notes(&h).len(), 501);
        let start = 12 * PPQ / 2;
        let (from, to) = (
            at(&h, f64::from(start) + 10.0, 60),
            at(&h, f64::from(start) + 10.0, 61),
        );
        drag(&mut h, from, to, Modifiers::NONE);
        assert!(notes(&h).contains(&Note::new(start, PPQ / 2, 61)));
        let (edge, to) = (
            at(&h, f64::from(start + PPQ / 2) - 20.0, 61),
            at(&h, f64::from(start) + 230.0, 61),
        );
        drag(&mut h, edge, to, Modifiers::NONE);
        assert!(notes(&h).contains(&Note::new(start, PPQ / 4, 61)));
        let moved = at(&h, f64::from(start) + 10.0, 61);
        click(&mut h, moved, PointerButton::Secondary);
        assert_eq!(notes(&h).len(), 500);
    }

    #[test]
    fn a_chord_turns_in_close_position_keeping_its_doubled_notes_and_the_keyboard() {
        // C3 C4 E4 G4: E3 G3 C4 C5, the doubled C an octave above the other.
        assert_eq!(inverted(&[48, 60, 64, 67], true), Ok(vec![60, 72, 52, 55]));
        // Spread out, it closes up: C3 G4 E5 turns to E3 G3 C4.
        assert_eq!(inverted(&[48, 67, 76], true), Ok(vec![60, 55, 52]));
        // Going down, the new bass is within the octave below the old: G3 C4 E4.
        assert_eq!(inverted(&[60, 64, 67], false), Ok(vec![60, 64, 55]));
        // A seventh has four inversions; Cmaj7/B goes back to C E G B.
        assert_eq!(inverted(&[59, 60, 64, 67], true), Ok(vec![71, 60, 64, 67]));
        assert_eq!(inverted(&[60, 62], true), Err(NOT_A_CHORD));
        assert_eq!(inverted(&[120, 124, 127], true), Err(OFF_THE_KEYBOARD));
        assert_eq!(inverted(&[0, 4, 7], false), Err(OFF_THE_KEYBOARD));
    }
}
