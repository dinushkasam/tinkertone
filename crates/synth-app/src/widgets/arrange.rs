//! The Arrange view (MVP design §2.6): a lane per track, its notes drawn small in the
//! track's colour, the track headers down the left, the ruler along the top with the
//! loop, the song's end and the playhead, and the Time lane under it with the tempo, the
//! time signatures and the scales.
//!
//! - Click a lane or a header: select that track everywhere. A click on a lane outside
//!   the range clears the range.
//! - Drop an instrument from the Library on a header: the track uses it.
//! - Double-click a lane: open that track in the Piano roll, at the beat under the pointer.
//! - Drag across lanes: select a range of whole bars on the tracks the drag covers. The
//!   app's Edit commands then act on it: [`ArrangeView::copy`], [`ArrangeView::delete`],
//!   [`ArrangeView::paste`] and [`ArrangeView::duplicate`]. Tab gives the lanes the focus,
//!   and the commands' keys still work there; the headers and the ruler are the pointer's
//!   alone.
//! - The ruler works as the piano roll's does (see [`super::timeline`]).
//! - The Time lane (beta design §3.1, §3.2) marks the tempo at the start and each tempo
//!   change in its top row: double-click it to add a change at the snap, with the tempo in
//!   effect there; drag a change to move it along the snap, between its neighbours; click
//!   a marker (or Tab to it and press Enter) for its tempo's field, Glide to the next
//!   tempo (but on the last) and, after the start, Delete; a gliding change draws its
//!   slope to the next. While recording, it only shows them. Its bottom row marks the
//!   time signature at the start and each change the same way: a double-click adds one
//!   at the nearest bar line, in the signature already there; a change drags along the
//!   bar lines of the signature before it, between its neighbours; its marker's popup
//!   sets the signature and, after the start, moves the change by its bar number or
//!   deletes it. A third row marks the scale at the start and each scale change (v0.5
//!   design §4) the same way, a change dragging along the bar lines between its
//!   neighbours; its popup offers the Scale menu's choices.
//! - Each header's automation button (beta design §3.3) opens a lane under its track for
//!   the track's volume or pan, or hides it, and clears a line; see [`super::automation`].
//! - Wheel or Shift+wheel: scroll time; Ctrl+wheel: zoom time around the pointer. The
//!   time scrolls a little past the song's end.

use eframe::egui::accesskit::Role;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align2, Button, Checkbox, Color32, DragValue, FontId, Id, Painter, Popup, PopupCloseBehavior,
    Rect, Response, ScrollArea, Sense, Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo,
    pos2, vec2,
};
use synth_core::automation::{BusParam, EffectParam, Param};
use synth_core::engine::MAX_TRACKS;
use synth_core::lfo::MAX_LFOS;
use synth_core::meter::{Meter, SignatureChange};
use synth_core::song::{Note, Project, TimeSignature, Track};

use super::POINTER_ONLY;
use super::automation::{self, FocusedPoint, Owner, Target, effect_help, in_sentence, param_name};
use super::piano_roll;
use super::timeline::{self, RULER_HEIGHT, RULER_HINT, RulerOutput, TimeAxis};
use crate::actions::{self, Action, RECORDING};
use crate::explain::{self, Explanation};
use crate::library;
use crate::mixer::return_name;
use crate::theme;
use crate::tours::{self, Spot};
use crate::tracks::name_stand_in;
use crate::transport::{Snap, position_text, tempo_field};

/// Width of the track headers, left of the lanes; wider while a song's explanation shows
/// each track's role under its name.
const HEADER_WIDTH: f32 = 104.0;
const EXPLAINED_HEADER_WIDTH: f32 = 152.0;
/// While a song's explanation shows: the height of the sections' row over the ruler and
/// the chords' row under it, and the width of the section's card right of the lanes, 40 %
/// of Arrange's within these, once the headers and the least lanes have theirs.
const EXPLAIN_ROW_HEIGHT: f32 = 20.0;
const MIN_LANES_WIDTH: f32 = 160.0;
const MIN_CARD_WIDTH: f32 = 180.0;
const CARD_WIDTH: f32 = 280.0;
/// Width of the automation button at the right of each track's header.
const MENU_BUTTON_WIDTH: f32 = 20.0;
/// The most an automation menu's lanes take before they scroll, px.
const MENU_HEIGHT: f32 = 360.0;
/// The height of a line of a track's roles, in its header.
const ROLE_LINE: f32 = 15.0;
/// Where a track's name starts in its header, right of its colour chip.
const NAME_INSET: f32 = 26.0;
/// Lanes share the height they have, up to this.
const MAX_LANE_HEIGHT: f32 = 72.0;
/// Space above and below a lane's notes, at most.
const NOTE_MARGIN: f32 = 8.0;
/// The height an empty song's hint needs below the lanes: two lines and a button.
const HINT_ROOM: f32 = 88.0;
/// The height of each of the Time lane's three rows, the tempo's, the time signature's and
/// the scale's, between the ruler and the tracks' lanes.
const TIME_ROW_HEIGHT: f32 = 18.0;
/// How to use each part, for the status bar while the pointer is over it.
const LANES_HINT: &str = "Drag across the lanes to select bars · click to select a track · \
                          double-click to open it in the Piano roll · Ctrl+wheel zooms";
const HEADERS_HINT: &str = "Click to select the track";
const TEMPO_HINT: &str = "Double-click to add a tempo change · drag one to move it · click \
                          one to set its tempo";
const SIGNATURE_HINT: &str = "Double-click to add a time signature change · drag one to move \
                              it along the bars · click one to set it";
const SCALE_HINT: &str = "Double-click to add a scale change · drag one to move it along the \
                          bars · click one to set it";

/// What the Arrange view shows, and its range selection. The app keeps it between frames.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrangeView {
    /// The tick at the lanes' left edge.
    pub left: f64,
    /// Points per tick.
    pub zoom: f32,
    /// The selected range, if any.
    pub range: Option<BarRange>,
    /// The tempo a drag on a tempo change's field has reached; it applies when the drag
    /// ends.
    pub dragged_bpm: Option<f64>,
    /// Each track's open automation lane, by place; kept while the app runs.
    pub automation: [Option<Param>; MAX_TRACKS],
    /// The Master row's open automation lane.
    pub master_automation: Option<BusParam>,
    /// Whether the Master row's lane is the one Add automation point adds to: it was opened,
    /// or a point on it focused or edited, since a track was last selected.
    pub master_active: bool,
    /// The automation point with the keyboard's focus, as last shown.
    pub focused_point: Option<FocusedPoint>,
    /// The section whose card shows, in a song with an explanation (beta design §6.7).
    pub section: usize,
    /// The section the playhead was in, as last shown: when it moves into another, the
    /// card follows it.
    pub playhead_section: Option<usize>,
    /// The width the headers and the explanation's card take beside the lanes, as last
    /// shown.
    beside: f32,
}

impl Default for ArrangeView {
    /// Bar 1 at the left, a 4/4 bar 76.8 points wide, and no range.
    fn default() -> Self {
        Self {
            left: 0.0,
            zoom: 0.02,
            range: None,
            dragged_bpm: None,
            automation: [None; MAX_TRACKS],
            master_automation: None,
            master_active: false,
            focused_point: None,
            section: 0,
            playhead_section: None,
            beside: HEADER_WIDTH,
        }
    }
}

/// A time range on a run of tracks: bars `start..end` (ticks, on the song's bar lines,
/// start < end) on tracks `first..=last`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarRange {
    pub first: usize,
    pub last: usize,
    pub start: u32,
    pub end: u32,
}

impl BarRange {
    /// Whether `tick` on track `track` is inside the range.
    fn contains(&self, track: usize, tick: f64) -> bool {
        (self.first..=self.last).contains(&track)
            && (f64::from(self.start)..f64::from(self.end)).contains(&tick)
    }

    /// The indices of `track`'s notes that start inside the range's time.
    fn notes_in(&self, track: &Track) -> std::ops::Range<usize> {
        let notes = track.notes();
        let from = notes.partition_point(|n| n.start < self.start);
        let to = notes.partition_point(|n| n.start < self.end);
        from..to.max(from)
    }
}

/// Notes copied from a range: one list per track of the range, in order, each note's start
/// counted from the range's start; and how many bars the range covered.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RangeClip {
    pub tracks: Vec<Vec<Note>>,
    pub bars: u32,
}

impl ArrangeView {
    /// The range's notes: those starting inside it, on its tracks. None without a range.
    pub fn copy(&self, project: &Project) -> Option<RangeClip> {
        let range = self.range?;
        let tracks = project
            .tracks()
            .iter()
            .skip(range.first)
            .take((range.last + 1).saturating_sub(range.first))
            .map(|track| {
                track.notes()[range.notes_in(track)]
                    .iter()
                    .map(|&n| Note {
                        start: n.start - range.start,
                        ..n
                    })
                    .collect()
            })
            .collect();
        let meter = project.meter();
        Some(RangeClip {
            tracks,
            bars: meter.bar(range.end) - meter.bar(range.start),
        })
    }

    /// Deletes the notes starting inside the range, on its tracks; returns whether any went.
    pub fn delete(&mut self, project: &mut Project) -> bool {
        let Some(range) = self.range else {
            return false;
        };
        let mut any = false;
        for i in range.first..=range.last {
            let Some(track) = project.track_mut(i) else {
                break;
            };
            let inside: Vec<usize> = range.notes_in(track).collect();
            if !inside.is_empty() {
                any |= !track.remove_notes(&inside).is_empty();
            }
        }
        any
    }

    /// Puts `clip`'s notes at `at`, its first list on track `first` and the rest on the
    /// tracks after it (lists for tracks the song doesn't have are left out); the range
    /// moves onto what was pasted, as many bars as were copied, counted in the bars where
    /// it lands. Returns whether any note went in. `at` is where the range starts, so it
    /// should be a bar's start; the notes keep their places in it exactly.
    pub fn paste(
        &mut self,
        project: &mut Project,
        clip: &RangeClip,
        first: usize,
        at: u32,
    ) -> bool {
        let room = project.tracks().len().saturating_sub(first);
        let lists = &clip.tracks[..clip.tracks.len().min(room)];
        // All or none: every note must still fit in the tick range once moved.
        let moved: Option<Vec<Vec<Note>>> = lists
            .iter()
            .map(|notes| {
                notes
                    .iter()
                    .map(|&n| {
                        let note = Note {
                            start: n.start.checked_add(at)?,
                            ..n
                        };
                        note.is_valid().then_some(note)
                    })
                    .collect()
            })
            .collect();
        let Some(moved) = moved else {
            return false;
        };
        let mut any = false;
        for (i, notes) in moved.iter().enumerate() {
            if !notes.is_empty()
                && let Some(track) = project.track_mut(first + i)
            {
                any |= track.add_notes(notes).is_some();
            }
        }
        let meter = project.meter();
        if any
            && let Some(end) = meter.bar_tick(meter.bar(at) + clip.bars)
            && clip.bars > 0
        {
            self.range = Some(BarRange {
                first,
                last: first + lists.len() - 1,
                start: at,
                end,
            });
        }
        any
    }

    /// Copies the range to just after it and moves the range onto the copy, as many bars
    /// on; returns whether any note went in.
    pub fn duplicate(&mut self, project: &mut Project) -> bool {
        let (Some(range), Some(clip)) = (self.range, self.copy(project)) else {
            return false;
        };
        self.paste(project, &clip, range.first, range.end)
    }

    /// Zooms time by `factor` around the lanes' middle (the toolbar's zoom buttons), within
    /// the same zoom range as the piano roll. `width` is the whole view's, headers and all.
    pub fn zoom_by(&mut self, factor: f32, width: f32) {
        let lanes = (width - self.beside).max(0.0);
        timeline::zoom_around(&mut self.left, &mut self.zoom, factor, lanes / 2.0);
        self.left = self.left.max(0.0);
    }

    /// Track `from` went to place `to`: its automation lane goes with it.
    pub fn track_moved(&mut self, from: usize, to: usize) {
        if from < to {
            self.automation[from..=to].rotate_left(1);
        } else {
            self.automation[to..=from].rotate_right(1);
        }
    }

    /// Track `track` is gone: the lanes after it move up.
    pub fn track_removed(&mut self, track: usize) {
        self.automation[track..].rotate_left(1);
        self.automation[MAX_TRACKS - 1] = None;
    }
}

/// What happened in the Arrange view, for the app to act on.
#[derive(Debug, Default)]
pub struct ArrangeOutput {
    /// A lane or a track header was clicked: select this track everywhere.
    pub select_track: Option<usize>,
    /// A lane was double-clicked: open the Piano roll on this track, at this tick.
    pub open_in_piano_roll: Option<(usize, u32)>,
    /// What the ruler did: the loop or the song's end dragged, a loop edge set, a seek.
    pub ruler: RulerOutput,
    /// The empty song's hint's Start screen button was clicked.
    pub start_screen: bool,
    /// The Time lane changed the tempo.
    pub tempo_changed: bool,
    /// The Time lane changed the time signatures.
    pub signature_changed: bool,
    /// An automation lane changed a track's automation.
    pub automation_changed: bool,
    /// The explanation card's Hide was clicked.
    pub hide_explanation: bool,
}

pub struct Arrange<'a> {
    view: &'a mut ArrangeView,
    project: &'a mut Project,
    selected: usize,
    snap: Snap,
    playhead: Option<f64>,
    follow: bool,
    recording: bool,
    explanation: Option<&'a Explanation>,
}

impl<'a> Arrange<'a> {
    /// The Arrange view of `project`, with track `selected` highlighted.
    pub fn new(view: &'a mut ArrangeView, project: &'a mut Project, selected: usize) -> Self {
        Self {
            view,
            project,
            selected,
            snap: Snap::Sixteenth,
            playhead: None,
            follow: false,
            recording: false,
            explanation: None,
        }
    }

    /// Snaps the ruler's loop edges and the tempo changes to `snap` (as the piano roll's
    /// ruler does).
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

    /// While recording, the Time lane only shows the tempo: a take is timed in samples,
    /// which a new tempo would move. The time signatures move no sample.
    pub fn recording(mut self, recording: bool) -> Self {
        self.recording = recording;
        self
    }

    /// Shows `explanation`, if any: the sections over the ruler, the chords under it, each
    /// track's role under its name and the card about a section right of the lanes.
    pub fn explain(mut self, explanation: Option<&'a Explanation>) -> Self {
        self.explanation = explanation;
        self
    }

    /// Shows the Arrange view in all the space left in `ui`.
    pub fn show(self, ui: &mut Ui) -> ArrangeOutput {
        let Self {
            view,
            project,
            selected,
            snap,
            playhead,
            follow,
            recording,
            explanation,
        } = self;
        let mut out = ArrangeOutput::default();
        let id = ui.make_persistent_id("arrange");
        // The card shows the section the playhead moves into, or the one picked since.
        if let Some(explanation) = explanation {
            let meter = project.meter();
            let bar = |tick: f64| meter.bar(tick.max(0.0) as u32);
            let at = playhead.and_then(|tick| explanation.section_at(bar(tick)));
            if at != view.playhead_section {
                view.section = at.unwrap_or(view.section);
                view.playhead_section = at;
            }
        }
        let header = match explanation {
            Some(_) => EXPLAINED_HEADER_WIDTH,
            None => HEADER_WIDTH,
        };
        let size = ui.available_size().max(vec2(
            header + 100.0,
            RULER_HEIGHT + 3.0 * TIME_ROW_HEIGHT + 40.0,
        ));
        let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
        // The headers and some lanes come first; the card takes 40 % of the width out of
        // what is left, and folds away where too little is.
        let room = whole.width() - header - MIN_LANES_WIDTH;
        let card = match explanation {
            Some(_) if room >= MIN_CARD_WIDTH => {
                (0.4 * whole.width()).clamp(MIN_CARD_WIDTH, CARD_WIDTH.min(room))
            }
            _ => 0.0,
        };
        let (outer, card) = whole.split_left_right_at_x(whole.right() - card);
        view.beside = header + card.width();
        let areas = layout(outer, explanation.is_some());
        // A send lane whose return is gone closes.
        let count = project.returns().count();
        for open in &mut view.automation {
            if matches!(*open, Some(Param::Send(n)) if usize::from(n) >= count) {
                *open = None;
            }
        }
        // So does a Master-row lane whose return is gone, or is now of another kind; Add
        // automation point goes back to the track's lane.
        if view
            .master_automation
            .is_some_and(|p| !project.has_bus_param(p))
        {
            view.master_automation = None;
            view.master_active = false;
        }
        let lanes = Lanes::new(
            areas.lanes,
            project.tracks().len(),
            view.automation,
            view.master_automation,
        );

        scroll_and_zoom(ui, view, outer, areas.lanes);
        let span = f64::from(areas.lanes.width() / view.zoom);
        view.left = timeline::place_left(view.left, span, project, playhead, follow);
        // A range on tracks that have gone shrinks to those left, or goes; so does one whose
        // edges a new time signature took off the bar lines.
        let meter = project.meter();
        let on_bars = |r: &BarRange| meter.is_bar_line(r.start) && meter.is_bar_line(r.end);
        view.range = view.range.and_then(|r| {
            (r.first < lanes.count && on_bars(&r)).then(|| BarRange {
                last: r.last.min(lanes.count - 1),
                ..r
            })
        });
        let axis = TimeAxis::new(areas.lanes.left(), view.left, view.zoom);
        let snap = if ui.input(|i| i.modifiers.alt) {
            Snap::Off
        } else {
            snap
        };

        let ruler = ui.interact(areas.ruler, id.with("ruler"), POINTER_ONLY);
        out.ruler = timeline::ruler_input(ui, &ruler, &axis, snap, project, id);
        let time = ui.interact(areas.tempo, id.with("time"), POINTER_ONLY);
        let tempo = TempoLane {
            rect: areas.tempo,
            axis: &axis,
            snap,
            editable: !recording,
            id,
        };
        out.tempo_changed = tempo.show(ui, &time, project, &mut view.dragged_bpm);
        let signatures = ui.interact(areas.signature, id.with("signatures"), POINTER_ONLY);
        let signature = SignatureLane {
            rect: areas.signature,
            axis: &axis,
            id,
        };
        out.signature_changed = signature.show(ui, &signatures, project);
        let scales = ui.interact(areas.scale, id.with("scales"), POINTER_ONLY);
        let scale = ScaleLane {
            rect: areas.scale,
            axis: &axis,
            id,
        };
        scale.show(ui, &scales, project);
        let headers = ui.interact(areas.headers, id.with("headers"), Sense::CLICK);
        if headers.clicked()
            && let Some(pos) = headers.interact_pointer_pos()
            && let Some(track) = lanes.at(pos.y)
        {
            out.select_track = Some(track);
            view.master_active = false;
        }
        // A track's whole row, header and lane, takes an instrument dragged from the Library.
        for track in 0..lanes.count {
            let lane = lanes.lane(track);
            let header = Rect::from_x_y_ranges(areas.headers.x_range(), lane.y_range());
            library::drop_target(ui, header.union(lane), track);
        }
        super::unpressable(ui, id.with("lanes"));
        let lanes_response = ui.interact(areas.lanes, id.with("lanes"), Sense::click_and_drag());
        actions::keys_to_window(ui, &lanes_response);
        lanes_input(
            ui,
            &lanes_response,
            &axis,
            &lanes,
            project,
            view,
            id,
            &mut out,
        );

        let painter = ui.painter_at(outer);
        paint_lanes(
            ui, &painter, &lanes, &axis, project, selected, view.range, playhead,
        );
        paint_headers(
            ui,
            &painter,
            areas.column,
            &lanes,
            project,
            selected,
            explanation,
        );
        // Each track's role and automation menu in its header, and its open lane under its
        // own.
        view.focused_point = None;
        for track in 0..lanes.count {
            let header =
                Rect::from_x_y_ranges(areas.headers.x_range(), lanes.lane(track).y_range());
            if let Some(explanation) = explanation {
                let name = &project.tracks()[track].name;
                if let Some((line, _)) = role_place(ui, header, explanation, name) {
                    let role = id.with(("role", track));
                    explain::role(ui, &painter, line, role, name, explanation);
                }
            }
            let mut open = view.automation[track].map(|p| Target::Track(track, p));
            let owner = Owner::Track(track);
            let menu = automation_menu(ui, id, header, project, owner, &mut open);
            out.automation_changed |= menu.changed;
            view.automation[track] = match open {
                Some(Target::Track(_, param)) => Some(param),
                _ => None,
            };
            if let Some((param, rect)) = lanes.automation(track) {
                let target = Target::Track(track, param);
                let lane = automation::Lane {
                    rect,
                    axis: &axis,
                    snap,
                    target,
                    playhead,
                    id: id.with(("automation lane", target)),
                };
                out.automation_changed |= lane.show(ui, project, &mut view.focused_point);
            }
        }
        // The Master row: its menu, and its open lane under it.
        let header = Rect::from_x_y_ranges(areas.headers.x_range(), lanes.master_row().y_range());
        let mut open = view.master_automation.map(Target::Bus);
        let menu = automation_menu(ui, id, header, project, Owner::Master, &mut open);
        out.automation_changed |= menu.changed;
        // A lane chosen there, even the one already open, or a Clear, makes the Master
        // row's lane the one Add automation point adds to.
        view.master_active |= menu.used;
        view.master_automation = match open {
            Some(Target::Bus(param)) => Some(param),
            _ => None,
        };
        if let Some((param, rect)) = lanes.master_automation() {
            let target = Target::Bus(param);
            let lane = automation::Lane {
                rect,
                axis: &axis,
                snap,
                target,
                playhead,
                id: id.with(("automation lane", target)),
            };
            let changed = lane.show(ui, project, &mut view.focused_point);
            let focused = view.focused_point.is_some_and(|p| p.target == target);
            view.master_active |= changed || focused;
            out.automation_changed |= changed;
        }
        let palette = theme::palette(ui.visuals());
        let font = FontId::proportional(theme::TEXT_SIZE);
        let x = areas.column.left() + 10.0;
        let label = pos2(x, areas.signature.center().y);
        painter.text(
            label,
            Align2::LEFT_CENTER,
            "Time",
            font.clone(),
            palette.muted,
        );
        if let Some(explanation) = explanation {
            let meter = project.meter();
            explain::sections(ui, areas.sections, &axis, meter, explanation, view, id);
            explain::chords(ui, &painter, areas.chords, &axis, meter, explanation, id);
            for (row, name) in [(areas.sections, "Sections"), (areas.chords, "Chords")] {
                let at = pos2(x, row.center().y);
                painter.text(at, Align2::LEFT_CENTER, name, font.clone(), palette.muted);
            }
            if card.width() > 0.0 {
                let rect = card.with_min_x(card.left() + 8.0);
                let mut card = ui.new_child(UiBuilder::new().max_rect(rect));
                out.hide_explanation =
                    explain::card(&mut card, explanation, view.section, project.scales());
            }
        }
        let row = areas.column.x_range();
        painter.hline(row, areas.scale.bottom(), Stroke::new(1.0, palette.border));
        timeline::paint_ruler(
            ui,
            &painter,
            areas.ruler,
            &axis,
            project.meter(),
            project.loop_range(),
            project.length(),
            playhead,
        );
        // An empty song suggests a template (MVP design §2.12).
        if project.tracks().iter().all(|t| t.notes().is_empty()) {
            let start = Action::StartScreen;
            let hint = format!(
                "This song has no notes yet. Start from a template on the {}, or double-click \
                 a track's lane to write in the Piano roll.",
                start.label().to_lowercase()
            );
            // Below the last lane where there is room, so it doesn't sit across a lane.
            let below = Rect::from_min_max(pos2(areas.lanes.left(), lanes.end()), areas.lanes.max);
            let area = if below.height() >= HINT_ROOM {
                below
            } else {
                areas.lanes
            };
            out.start_screen = super::empty_hint(ui, area, &hint, Some(start));
        }

        lanes_response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Arrange"));
        headers.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Track headers"));
        ruler.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Arrange ruler"));
        time.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Tempo lane"));
        signatures.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Time signature lane"));
        scales.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Scale lane"));
        actions::status_hint(&lanes_response, LANES_HINT);
        actions::status_hint(&headers, HEADERS_HINT);
        actions::status_hint(&ruler, RULER_HINT);
        actions::status_hint(&time, TEMPO_HINT);
        actions::status_hint(&signatures, SIGNATURE_HINT);
        actions::status_hint(&scales, SCALE_HINT);
        tours::spot(ui, Spot::Lanes, lanes_response.rect);
        tours::spot(ui, Spot::ScaleLane, scales.rect);
        out
    }
}

/// Where the Arrange view's parts go.
struct Areas {
    /// While a song's explanation shows, its sections' row over the ruler; else empty.
    sections: Rect,
    /// The ruler along the top, right of the header column.
    ruler: Rect,
    /// While a song's explanation shows, its chords' row under the ruler; else empty.
    chords: Rect,
    /// The Time lane under the ruler: its tempo row, its time signature row, then its
    /// scale row.
    tempo: Rect,
    signature: Rect,
    scale: Rect,
    /// The header column down the left, beside the ruler and the Time lane too.
    column: Rect,
    /// The headers: the column beside the lanes.
    headers: Rect,
    lanes: Rect,
}

/// The parts of `outer`; `explained`, with the rows of a song's explanation.
fn layout(outer: Rect, explained: bool) -> Areas {
    let (header, row) = match explained {
        true => (EXPLAINED_HEADER_WIDTH, EXPLAIN_ROW_HEIGHT),
        false => (HEADER_WIDTH, 0.0),
    };
    let left = outer.left() + header;
    let time = TIME_ROW_HEIGHT;
    let rows = [row, RULER_HEIGHT, row, time, time, time];
    let mut top = outer.top();
    let [sections, ruler, chords, tempo, signature, scale] = rows.map(|height| {
        top += height;
        Rect::from_min_max(pos2(left, top - height), pos2(outer.right(), top))
    });
    Areas {
        sections,
        ruler,
        chords,
        tempo,
        signature,
        scale,
        column: Rect::from_min_max(outer.min, pos2(left, outer.bottom())),
        headers: Rect::from_min_max(pos2(outer.left(), top), pos2(left, outer.bottom())),
        lanes: Rect::from_min_max(pos2(left, top), outer.max),
    }
}

/// The Time lane's tempo row: a marker for the tempo at the start and for each tempo
/// change, with its tempo; see the module's notes for what it does.
struct TempoLane<'a> {
    rect: Rect,
    axis: &'a TimeAxis,
    snap: Snap,
    editable: bool,
    id: Id,
}

impl TempoLane<'_> {
    /// Shows the lane, `lane` its response, and applies what was done to `project`'s
    /// tempo; whether it changed. `dragged` is the tempo a drag on a marker's field has
    /// reached.
    fn show(
        &self,
        ui: &Ui,
        lane: &Response,
        project: &mut Project,
        dragged: &mut Option<f64>,
    ) -> bool {
        let before = project.tempo().clone();
        if self.editable
            && lane.double_clicked()
            && let Some(pos) = lane.interact_pointer_pos()
        {
            project.add_tempo_change(self.snap.nearest(project.meter(), self.axis.tick(pos.x)));
        }
        let visuals = ui.visuals();
        let palette = theme::palette(visuals);
        let painter = ui.painter_at(self.rect);
        painter.rect_filled(self.rect, 0.0, palette.panel);
        let end = self.axis.x(f64::from(project.length()));
        timeline::paint_past_end(&painter, self.rect, end, visuals);
        painter.hline(
            self.rect.x_range(),
            self.rect.bottom(),
            Stroke::new(1.0, palette.border),
        );

        let changes: Vec<_> = project.tempo().changes().collect();
        let grab_id = self.id.with("tempo grab");
        // A dragged change: its place in the list, and where it is going.
        let grab = ui.data(|d| d.get_temp::<(usize, u32)>(grab_id));
        let mut moved = None;
        for (i, change) in changes.iter().enumerate() {
            let tick = grab
                .filter(|&(dragged, _)| dragged == i)
                .map_or(change.tick, |(_, to)| to);
            let x = self.axis.x(f64::from(tick));
            let font = FontId::proportional(theme::SMALL_SIZE);
            let text = painter.layout_no_wrap(bpm_text(change.bpm), font, palette.text);
            if let Some(next) = changes.get(i + 1).filter(|_| change.ramp) {
                // The slope to the next change, rising or falling with the tempo, from
                // past the marker's tempo.
                let next_x = self.axis.x(f64::from(next.tick));
                let (low, high) = (self.rect.bottom() - 3.0, self.rect.top() + 3.0);
                let (from, to) = match next.bpm.total_cmp(&change.bpm) {
                    std::cmp::Ordering::Greater => (low, high),
                    std::cmp::Ordering::Less => (high, low),
                    std::cmp::Ordering::Equal => (self.rect.center().y, self.rect.center().y),
                };
                let start = x + text.size().x + 6.0;
                if start < next_x {
                    let y = from + (to - from) * (start - x) / (next_x - x);
                    let stroke = Stroke::new(1.5, visuals.weak_text_color());
                    painter.line_segment([pos2(start, y), pos2(next_x, to)], stroke);
                }
            }
            let marker = Rect::from_min_size(
                pos2(x, self.rect.top()),
                vec2(text.size().x + 8.0, self.rect.height()),
            );
            let name = if i == 0 {
                "Tempo at the start".to_owned()
            } else {
                format!(
                    "Tempo change at {}",
                    position_text(change.tick, project.meter())
                )
            };
            let sense = if i == 0 || !self.editable {
                Sense::click()
            } else {
                Sense::click_and_drag()
            };
            let hit = marker.intersect(self.rect);
            let response = ui.interact(hit, self.id.with(("tempo", i)), sense);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            let help = if i == 0 {
                "Click to set the tempo the song starts at."
            } else {
                "Click to set its tempo or delete it; drag to move it."
            };
            let response = actions::describe(response, &name, help, Ok(()));
            if response.dragged()
                && let (Some(pos), Some(origin)) = (
                    response.interact_pointer_pos(),
                    ui.input(|i| i.pointer.press_origin()),
                )
            {
                let moved_by = self.axis.tick(pos.x) - self.axis.tick(origin.x);
                let to = self
                    .snap
                    .nearest(project.meter(), f64::from(change.tick) + moved_by);
                let next = changes.get(i + 1).map_or(project.length(), |c| c.tick);
                // It stays between its neighbours, and in the song.
                if changes[i - 1].tick < to && to < next {
                    ui.data_mut(|d| d.insert_temp(grab_id, (i, to)));
                }
            }
            if response.drag_stopped() {
                ui.data_mut(|d| d.remove::<(usize, u32)>(grab_id));
                moved = (tick != change.tick).then_some((change.tick, tick));
            }

            let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
            let colour = if response.hovered() || response.dragged() || open {
                visuals.selection.bg_fill
            } else {
                palette.text
            };
            painter.vline(x, self.rect.y_range(), Stroke::new(1.5, colour));
            let top = self.rect.center().y - text.size().y / 2.0;
            painter.galley(pos2(x + 4.0, top), text, palette.text);

            let editable = self.editable;
            Popup::from_toggle_button_response(&response)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    let reason = if editable { Ok(()) } else { Err(RECORDING) };
                    let (field, set) = ui
                        .horizontal(|ui| {
                            let label = ui.label("Beats per minute");
                            let add = |ui: &mut Ui, field: DragValue| {
                                ui.add_enabled(editable, field).labelled_by(label.id)
                            };
                            tempo_field(ui, add, dragged, change.bpm)
                        })
                        .inner;
                    let help = "The tempo from here on, 20 to 300: drag, or click to type.";
                    actions::describe(field, "Beats per minute", help, reason);
                    if let Some(bpm) = set {
                        project.set_tempo(change.tick, bpm);
                    }
                    if i + 1 < changes.len() {
                        let mut ramp = change.ramp;
                        let glide = Checkbox::new(&mut ramp, "Glide to the next tempo");
                        let glide = ui.add_enabled(editable, glide);
                        let help = "The tempo moves smoothly from here to the next change's.";
                        if actions::describe(glide, "Glide to the next tempo", help, reason)
                            .changed()
                        {
                            project.set_tempo_ramp(change.tick, ramp);
                        }
                    }
                    if i > 0
                        && ui
                            .add_enabled(editable, Button::new("Delete tempo change"))
                            .clicked()
                    {
                        project.remove_tempo_change(change.tick);
                        ui.close();
                    }
                });
        }
        if let Some((from, to)) = moved {
            project.move_tempo_change(from, to);
        }
        *project.tempo() != before
    }
}

/// A tempo as its marker shows it: to 0.01 BPM, without trailing zeros.
fn bpm_text(bpm: f64) -> String {
    ((bpm * 100.0).round() / 100.0).to_string()
}

/// The Time lane's time signature row: a marker for the time signature at the start and
/// for each change; see the module's notes for what it does.
struct SignatureLane<'a> {
    rect: Rect,
    axis: &'a TimeAxis,
    id: Id,
}

impl SignatureLane<'_> {
    /// Shows the row, `lane` its response, and applies what was done to `project`'s time
    /// signatures; whether they changed.
    fn show(&self, ui: &Ui, lane: &Response, project: &mut Project) -> bool {
        let meter_before = project.meter().clone();
        if lane.double_clicked()
            && let Some(pos) = lane.interact_pointer_pos()
        {
            project.add_signature_change(Snap::Bar.nearest(project.meter(), self.axis.tick(pos.x)));
        }
        let visuals = ui.visuals();
        let palette = theme::palette(visuals);
        let painter = ui.painter_at(self.rect);
        painter.rect_filled(self.rect, 0.0, palette.panel);
        let end = self.axis.x(f64::from(project.length()));
        timeline::paint_past_end(&painter, self.rect, end, visuals);

        let changes: Vec<_> = project.meter().changes().collect();
        let bars = project.meter().bar(project.length());
        let grab_id = self.id.with("signature grab");
        // A dragged change: its place in the list, and where it is going.
        let grab = ui.data(|d| d.get_temp::<(usize, u32)>(grab_id));
        let mut moved = None;
        for (i, change) in changes.iter().enumerate() {
            // A change after the start moves along the bar lines of the signature before
            // it, between the bars of its neighbours (or the song's end).
            let prev = i.checked_sub(1).map(|i| changes[i]);
            let limit = changes.get(i + 1).map_or(bars, |next| next.bar);
            let tick = grab
                .filter(|&(dragged, _)| dragged == i)
                .map_or(change.tick, |(_, to)| to);
            let x = self.axis.x(f64::from(tick));
            let font = FontId::proportional(theme::SMALL_SIZE);
            let text = painter.layout_no_wrap(change.signature.to_string(), font, palette.text);
            let marker = Rect::from_min_size(
                pos2(x, self.rect.top()),
                vec2(text.size().x + 8.0, self.rect.height()),
            );
            let name = match prev {
                None => "Time signature at the start".to_owned(),
                Some(_) => format!("Time signature change at bar {}", change.bar + 1),
            };
            let sense = match prev {
                None => Sense::click(),
                Some(_) => Sense::click_and_drag(),
            };
            let hit = marker.intersect(self.rect);
            let response = ui.interact(hit, self.id.with(("signature", i)), sense);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            let help = match prev {
                None => "Click to set the time signature the song starts in.",
                Some(_) => {
                    "Click to set its time signature, move it or delete it; drag to move it."
                }
            };
            let response = actions::describe(response, &name, help, Ok(()));
            if response.dragged()
                && let Some(prev) = prev
                && let (Some(pos), Some(origin)) = (
                    response.interact_pointer_pos(),
                    ui.input(|i| i.pointer.press_origin()),
                )
            {
                let moved_by = self.axis.tick(pos.x) - self.axis.tick(origin.x);
                let bars_on = (f64::from(change.tick - prev.tick) + moved_by)
                    / f64::from(prev.signature.bar());
                let bar = (prev.bar + bars_on.round().max(1.0) as u32).min(limit - 1);
                if bar > prev.bar
                    && let Some(to) = bar_after(prev, bar)
                {
                    ui.data_mut(|d| d.insert_temp(grab_id, (i, to)));
                }
            }
            if response.drag_stopped() {
                ui.data_mut(|d| d.remove::<(usize, u32)>(grab_id));
                moved = (tick != change.tick).then_some((change.tick, tick));
            }

            let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
            let colour = if response.hovered() || response.dragged() || open {
                visuals.selection.bg_fill
            } else {
                palette.text
            };
            painter.vline(x, self.rect.y_range(), Stroke::new(1.5, colour));
            let top = self.rect.center().y - text.size().y / 2.0;
            painter.galley(pos2(x + 4.0, top), text, palette.text);

            Popup::from_toggle_button_response(&response)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    let mut chosen = change.signature;
                    ui.horizontal_wrapped(|ui| {
                        for choice in TimeSignature::CHOICES {
                            let item = ui.selectable_value(&mut chosen, choice, choice.to_string());
                            let help = "The time signature from here on. The bar lines move over \
                                        the same notes, and the song keeps its number of bars.";
                            actions::describe(item, &choice.to_string(), help, Ok(()));
                        }
                    });
                    if chosen != change.signature {
                        project.set_time_signature(change.tick, chosen);
                    }
                    let Some(prev) = prev else {
                        return;
                    };
                    let mut bar = change.bar + 1;
                    let field = ui
                        .horizontal(|ui| {
                            let label = ui.label("Bar");
                            let field = DragValue::new(&mut bar)
                                .range(prev.bar + 2..=limit)
                                .speed(0.05);
                            ui.add_enabled(prev.bar + 2 <= limit, field)
                                .labelled_by(label.id)
                        })
                        .inner;
                    let help = "The bar it starts at, between the changes either side of it: \
                                drag, or click to type.";
                    actions::describe(field, "Bar", help, Ok(()));
                    if bar != change.bar + 1
                        && let Some(to) = bar_after(prev, bar - 1)
                    {
                        project.move_signature_change(change.tick, to);
                    }
                    if ui.button("Delete time signature change").clicked() {
                        project.remove_signature_change(change.tick);
                        ui.close();
                    }
                });
        }
        if let Some((from, to)) = moved {
            project.move_signature_change(from, to);
        }
        *project.meter() != meter_before
    }
}

/// The Time lane's scale row: a marker for the scale at the start and for each change; see
/// the module's notes for what it does.
struct ScaleLane<'a> {
    rect: Rect,
    axis: &'a TimeAxis,
    id: Id,
}

impl ScaleLane<'_> {
    /// Shows the row, `lane` its response, and applies what was done to `project`'s scales.
    fn show(&self, ui: &Ui, lane: &Response, project: &mut Project) {
        let meter = project.meter().clone();
        let bar_at = |x: f32| meter.bar(Snap::Bar.nearest(&meter, self.axis.tick(x).max(0.0)));
        let x_of = |bar| {
            self.axis
                .x(f64::from(meter.bar_tick(bar).unwrap_or(u32::MAX)))
        };
        if lane.double_clicked()
            && let Some(pos) = lane.interact_pointer_pos()
        {
            project.add_scale_change(bar_at(pos.x));
        }
        let visuals = ui.visuals();
        let palette = theme::palette(visuals);
        let painter = ui.painter_at(self.rect);
        painter.rect_filled(self.rect, 0.0, palette.panel);
        let end = self.axis.x(f64::from(project.length()));
        timeline::paint_past_end(&painter, self.rect, end, visuals);

        let changes: Vec<_> = project.scales().changes().collect();
        let bars = meter.bar(project.length());
        let grab_id = self.id.with("scale grab");
        // A dragged change: its place in the list, and the bar it is going to.
        let grab = ui.data(|d| d.get_temp::<(usize, u32)>(grab_id));
        let mut moved = None;
        for (i, change) in changes.iter().enumerate() {
            // A change after the start moves between the bars of its neighbours (or the
            // song's end).
            let prev = i.checked_sub(1).map(|i| changes[i]);
            let limit = changes.get(i + 1).map_or(bars, |next| next.bar);
            let bar = grab
                .filter(|&(dragged, _)| dragged == i)
                .map_or(change.bar, |(_, to)| to);
            let x = x_of(bar);
            let font = FontId::proportional(theme::SMALL_SIZE);
            let shown = change
                .scale
                .map_or_else(|| "None".to_owned(), |s| s.to_string());
            let text = painter.layout_no_wrap(shown, font, palette.text);
            let marker = Rect::from_min_size(
                pos2(x, self.rect.top()),
                vec2(text.size().x + 8.0, self.rect.height()),
            );
            let name = match prev {
                None => "Scale at the start".to_owned(),
                Some(_) => format!("Scale change at bar {}", change.bar + 1),
            };
            let sense = match prev {
                None => Sense::click(),
                Some(_) => Sense::click_and_drag(),
            };
            let hit = marker.intersect(self.rect);
            let response = ui.interact(hit, self.id.with(("scale", i)), sense);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
            let help = match prev {
                None => "Click to set the scale the song starts in.",
                Some(_) => "Click to set its scale, move it or delete it; drag to move it.",
            };
            let response = actions::describe(response, &name, help, Ok(()));
            if response.dragged()
                && let Some(prev) = prev
                && let (Some(pos), Some(origin)) = (
                    response.interact_pointer_pos(),
                    ui.input(|i| i.pointer.press_origin()),
                )
            {
                let to = bar_at(x_of(change.bar) + pos.x - origin.x);
                ui.data_mut(|d| d.insert_temp(grab_id, (i, to.clamp(prev.bar + 1, limit - 1))));
            }
            if response.drag_stopped() {
                ui.data_mut(|d| d.remove::<(usize, u32)>(grab_id));
                moved = (bar != change.bar).then_some((change.bar, bar));
            }

            let open = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
            let colour = if response.hovered() || response.dragged() || open {
                visuals.selection.bg_fill
            } else {
                palette.text
            };
            painter.vline(x, self.rect.y_range(), Stroke::new(1.5, colour));
            let top = self.rect.center().y - text.size().y / 2.0;
            painter.galley(pos2(x + 4.0, top), text, palette.text);

            Popup::from_toggle_button_response(&response)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .show(|ui| {
                    let mut chosen = change.scale;
                    piano_roll::scale_choices(ui, &mut chosen);
                    if chosen != change.scale {
                        project.set_scale(change.bar, chosen);
                    }
                    let Some(prev) = prev else {
                        return;
                    };
                    ui.separator();
                    let mut bar = change.bar + 1;
                    let field = ui
                        .horizontal(|ui| {
                            let label = ui.label("Bar");
                            let field = DragValue::new(&mut bar)
                                .range(prev.bar + 2..=limit)
                                .speed(0.05);
                            ui.add_enabled(prev.bar + 2 <= limit, field)
                                .labelled_by(label.id)
                        })
                        .inner;
                    let help = "The bar it starts at, between the changes either side of it: \
                                drag, or click to type.";
                    actions::describe(field, "Bar", help, Ok(()));
                    if bar != change.bar + 1 {
                        project.move_scale_change(change.bar, bar - 1);
                    }
                    if ui.button("Delete scale change").clicked() {
                        project.remove_scale_change(change.bar);
                        ui.close();
                    }
                });
        }
        if let Some((from, to)) = moved {
            project.move_scale_change(from, to);
        }
    }
}

/// Where bar `bar` would start were the bars after `change` all of its signature; none
/// past the last tick.
fn bar_after(change: SignatureChange, bar: u32) -> Option<u32> {
    (bar - change.bar)
        .checked_mul(change.signature.bar())?
        .checked_add(change.tick)
}

/// The lanes, one per track from the top, each with its open automation lane under it,
/// all sharing the height they have up to [`MAX_LANE_HEIGHT`] each.
#[derive(Clone, Copy, Debug)]
struct Lanes {
    rect: Rect,
    height: f32,
    count: usize,
    open: [Option<Param>; MAX_TRACKS],
    master: Option<BusParam>,
}

impl Lanes {
    /// `count` tracks' lanes in `rect`, each with its `open` automation lane under it, then
    /// the Master row and its open lane.
    fn new(
        rect: Rect,
        count: usize,
        open: [Option<Param>; MAX_TRACKS],
        master: Option<BusParam>,
    ) -> Self {
        let rows =
            count + open[..count].iter().flatten().count() + 1 + usize::from(master.is_some());
        let height = (rect.height() / rows.max(1) as f32)
            .min(MAX_LANE_HEIGHT)
            .floor()
            .max(1.0);
        Self {
            rect,
            height,
            count,
            open,
            master,
        }
    }

    /// The Master row, under the last track's lanes.
    fn master_row(&self) -> Rect {
        Rect::from_min_size(
            pos2(self.rect.left(), self.bottom()),
            vec2(self.rect.width(), self.height),
        )
    }

    /// The Master row's open automation lane, under it, and what it automates.
    fn master_automation(&self) -> Option<(BusParam, Rect)> {
        let row = self.master_row();
        self.master
            .map(|param| (param, row.translate(vec2(0.0, self.height))))
    }

    /// The bottom of everything: the Master row and its lane.
    fn end(&self) -> f32 {
        self.master_automation()
            .map_or(self.master_row(), |(_, lane)| lane)
            .bottom()
    }

    /// The row track `i`'s lane is in, counting the automation lanes above it.
    fn row(&self, i: usize) -> usize {
        i + self.open[..i].iter().flatten().count()
    }

    /// Track `i`'s lane.
    fn lane(&self, i: usize) -> Rect {
        Rect::from_min_size(
            pos2(
                self.rect.left(),
                self.rect.top() + self.row(i) as f32 * self.height,
            ),
            vec2(self.rect.width(), self.height),
        )
    }

    /// Track `i`'s open automation lane, under its own, and what it automates.
    fn automation(&self, i: usize) -> Option<(Param, Rect)> {
        let lane = self.lane(i);
        self.open[i].map(|param| (param, lane.translate(vec2(0.0, self.height))))
    }

    /// The bottom of the last row.
    fn bottom(&self) -> f32 {
        self.rect.top() + self.row(self.count) as f32 * self.height
    }

    /// The track whose lane, or automation lane, is at height `y`, if any.
    fn at(&self, y: f32) -> Option<usize> {
        let row = ((y - self.rect.top()) / self.height).floor();
        (row >= 0.0 && y < self.bottom()).then(|| self.track_in(row as usize))
    }

    /// The track whose lane, or automation lane, is nearest height `y`.
    fn nearest(&self, y: f32) -> usize {
        let row = ((y - self.rect.top()) / self.height).floor().max(0.0) as usize;
        self.track_in(row).min(self.count.saturating_sub(1))
    }

    /// The track whose lane or automation lane is row `row`; past the last, the count.
    fn track_in(&self, row: usize) -> usize {
        (0..self.count)
            .find(|&i| row < self.row(i + 1))
            .unwrap_or(self.count)
    }
}

/// The range a drag from `from` to `to` (each a tick and a track) selects: the bars it
/// touches, at least one, on the tracks from one to the other.
fn bar_range(from: (f64, usize), to: (f64, usize), meter: &Meter) -> BarRange {
    let start = Snap::Bar.down(meter, from.0.min(to.0));
    let last = from.0.max(to.0).max(0.0).ceil() as u32;
    let up = meter.bar(last) + u32::from(!meter.is_bar_line(last));
    let end = meter
        .bar_tick(up.max(meter.bar(start) + 1))
        .unwrap_or(meter.max_length());
    BarRange {
        first: from.1.min(to.1),
        last: from.1.max(to.1),
        start,
        end,
    }
}

/// Wheel scrolling and zooming over the Arrange view; it takes the scroll for itself, so
/// a scroll area around it stays put.
fn scroll_and_zoom(ui: &Ui, view: &mut ArrangeView, outer: Rect, lanes: Rect) {
    if ui.rect_contains_pointer(outer)
        && let Some(pointer) = ui.input(|i| i.pointer.hover_pos())
    {
        let (scroll, zoom) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta()));
        if zoom != 1.0 {
            // The tick under the pointer stays there.
            let offset = pointer.x - lanes.left();
            timeline::zoom_around(&mut view.left, &mut view.zoom, zoom, offset);
        }
        if scroll != Vec2::ZERO {
            // Lanes don't scroll up and down: either way of the wheel moves in time.
            view.left -= f64::from((scroll.x + scroll.y) / view.zoom);
            ui.ctx().input_mut(|i| i.smooth_scroll_delta = Vec2::ZERO);
        }
    }
}

/// Clicks and drags on the lanes: a click selects the track (and outside the range,
/// clears it), a double-click asks for the Piano roll there, a drag draws a range.
#[expect(clippy::too_many_arguments)]
fn lanes_input(
    ui: &Ui,
    response: &Response,
    axis: &TimeAxis,
    lanes: &Lanes,
    project: &Project,
    view: &mut ArrangeView,
    id: Id,
    out: &mut ArrangeOutput,
) {
    let drag_id = id.with("range drag");
    if response.drag_started()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin())
    {
        let from = (axis.tick(origin.x), lanes.nearest(origin.y));
        ui.data_mut(|d| d.insert_temp(drag_id, from));
    }
    if response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
        && let Some(from) = ui.data(|d| d.get_temp::<(f64, usize)>(drag_id))
    {
        let to = (axis.tick(pos.x), lanes.nearest(pos.y));
        view.range = Some(bar_range(from, to, project.meter()));
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<(f64, usize)>(drag_id));
    }

    if response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let track = lanes.at(pos.y);
        let tick = axis.tick(pos.x);
        if track.is_some() {
            out.select_track = track;
            // Add automation point adds to the track's lane again, the selected one's too.
            view.master_active = false;
        }
        let inside = view
            .range
            .zip(track)
            .is_some_and(|(range, track)| range.contains(track, tick));
        if !inside {
            view.range = None;
        }
        if response.double_clicked()
            && let Some(track) = track
        {
            out.open_in_piano_roll = Some((track, Snap::Beat.down(project.meter(), tick)));
        }
    }
}

/// The colour of track `track`, dimmed into `behind` if it is muted.
fn track_colour(track: &Track, behind: Color32, dim: f32) -> Color32 {
    let colour = theme::track_colour(track.colour);
    if track.mute {
        theme::mix(behind, colour, dim)
    } else {
        colour
    }
}

/// The lanes: the selected track's highlighted, the loop, the range, bar and beat lines,
/// every track's notes, the stretch past the end and the playhead.
#[expect(clippy::too_many_arguments)]
fn paint_lanes(
    ui: &Ui,
    painter: &Painter,
    lanes: &Lanes,
    axis: &TimeAxis,
    project: &Project,
    selected: usize,
    range: Option<BarRange>,
    playhead: Option<f64>,
) {
    let visuals = ui.visuals();
    let palette = theme::palette(visuals);
    let rect = lanes.rect;
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let background = visuals.extreme_bg_color;
    painter.rect_filled(rect, 0.0, background);
    if selected < lanes.count {
        let fill = theme::mix(background, palette.raised, 0.7);
        painter.rect_filled(lanes.lane(selected), 0.0, fill);
    }
    timeline::paint_loop(&painter, rect, axis, project.loop_range(), visuals);
    let accent = visuals.selection.bg_fill;
    let range_rect = range.map(|r| {
        Rect::from_min_max(
            pos2(axis.x(f64::from(r.start)), lanes.lane(r.first).top()),
            pos2(axis.x(f64::from(r.end)), lanes.lane(r.last).bottom()),
        )
    });
    if let Some(r) = range_rect {
        painter.rect_filled(r, 0.0, accent.gamma_multiply(0.14));
    }
    let meter = project.meter();
    timeline::paint_columns(&painter, rect, axis, Snap::Beat, meter, visuals);
    for i in 0..lanes.count {
        let bottom = lanes.lane(i).bottom();
        painter.hline(rect.x_range(), bottom, Stroke::new(1.0, palette.border));
    }
    painter.hline(
        rect.x_range(),
        lanes.master_row().bottom(),
        Stroke::new(1.0, palette.border),
    );
    for (i, track) in project.tracks().iter().enumerate() {
        let colour = track_colour(track, background, 0.3);
        paint_lane_notes(&painter, axis, lanes.lane(i), track.notes(), colour);
    }
    if let Some(r) = range_rect {
        painter.rect_stroke(
            r.shrink(1.0),
            theme::CHIP_RADIUS,
            Stroke::new(1.5, accent),
            StrokeKind::Inside,
        );
    }
    let end = axis.x(f64::from(project.length()));
    timeline::paint_past_end(&painter, rect, end, visuals);
    timeline::paint_playhead(&painter, rect, axis, playhead, visuals);
}

/// A track's notes drawn small in `lane`, their pitch mapped into its height between the
/// track's lowest and highest key.
fn paint_lane_notes(
    painter: &Painter,
    axis: &TimeAxis,
    lane: Rect,
    notes: &[Note],
    colour: Color32,
) {
    let (Some(low), Some(high)) = (
        notes.iter().map(|n| n.key).min(),
        notes.iter().map(|n| n.key).max(),
    ) else {
        return;
    };
    let inner = lane.shrink2(vec2(0.0, NOTE_MARGIN.min(lane.height() / 4.0)));
    let span = f32::from(high - low).max(1.0);
    let height = (inner.height() / (span + 1.0)).clamp(2.0, 4.0);
    let (left, right) = (axis.tick(lane.left()), axis.tick(lane.right()));
    for note in notes {
        // The notes are sorted by start.
        if f64::from(note.start) > right {
            break;
        }
        if f64::from(note.end()) < left {
            continue;
        }
        let y =
            inner.bottom() - height - f32::from(note.key - low) / span * (inner.height() - height);
        let x = axis.x(f64::from(note.start));
        let block = Rect::from_min_max(
            pos2(x, y),
            pos2(
                (axis.x(f64::from(note.end())) - 1.0).max(x + 1.5),
                y + height,
            ),
        );
        painter.rect_filled(block, 1.0, colour);
    }
}

/// A lane an automation menu offers: what it automates, its help, and why it can't be
/// opened, if it can't.
struct LaneItem {
    target: Target,
    help: String,
    why: Result<(), &'static str>,
}

/// The lanes `owner`'s automation menu offers, in order: a track's sends only to the
/// returns the song has.
fn lane_items(project: &Project, owner: Owner) -> Vec<LaneItem> {
    let returns = project.returns();
    match owner {
        Owner::Track(track) => {
            let filterless = project.tracks()[track].instrument.filter.is_none();
            (Param::ALL.into_iter())
                .filter(|&p| !matches!(p, Param::Send(n) if usize::from(n) >= returns.count()))
                .map(|param| {
                    let help = match param {
                        Param::Gain => "The track's volume, −60 to +12 dB.".to_owned(),
                        Param::Pan => "Where the track sits, left to right.".to_owned(),
                        Param::Send(n) => format!(
                            "How much of the track goes to the {} return, −60 to +12 dB.",
                            return_name(returns, usize::from(n)).to_lowercase()
                        ),
                        Param::Brightness => "Moves the tone filter's cutoff on every note of \
                                              the track, up to 4 octaves either way."
                            .to_owned(),
                        Param::Effect(e) => effect_help(e).to_owned(),
                        Param::LfoRate(n) => format!(
                            "How fast LFO {} cycles, from 0.05 to 30 Hz, or a whole note to a \
                             64th in Tempo.",
                            n + 1
                        ),
                        Param::LfoDepth(n) => format!(
                            "How far LFO {} moves its target, from none to its most.",
                            n + 1
                        ),
                    };
                    // Brightness moves the tone filter, and an LFO lane its LFO, so each
                    // needs it on.
                    let t = &project.tracks()[track];
                    let why = match param {
                        Param::Brightness if filterless => Err(NO_TONE_FILTER),
                        Param::LfoRate(n) | Param::LfoDepth(n) if t.lfo(n).is_none() => {
                            Err(LFO_OFF[usize::from(n)])
                        }
                        _ => Ok(()),
                    };
                    let target = Target::Track(track, param);
                    LaneItem { target, help, why }
                })
                .collect()
        }
        // The master's, and each return's the song has, for its kind.
        Owner::Master => (BusParam::ALL.into_iter())
            .filter(|&param| project.has_bus_param(param))
            .map(|param| {
                let help = match param {
                    BusParam::MasterGain => "The master's volume, −60 to +12 dB.",
                    BusParam::Master(e) | BusParam::Return(_, e) => effect_help(e),
                };
                let target = Target::Bus(param);
                LaneItem {
                    target,
                    help: help.to_owned(),
                    why: Ok(()),
                }
            })
            .collect(),
    }
}

/// What an automation menu did in a frame.
struct MenuOutput {
    /// A Clear changed the automation.
    changed: bool,
    /// A lane was chosen, or the open lane's line cleared, whether or not anything changed:
    /// the menu's row is the one being worked on.
    used: bool,
}

/// `owner`'s automation button at the right of its `header`, and its menu: which lane
/// shows under its row, and Clear for each line with points.
fn automation_menu(
    ui: &Ui,
    id: Id,
    header: Rect,
    project: &mut Project,
    owner: Owner,
    open: &mut Option<Target>,
) -> MenuOutput {
    // Inside its row, however low, so it never covers another track's.
    let size = vec2(MENU_BUTTON_WIDTH, (header.height() - 4.0).clamp(0.0, 20.0));
    let centre = pos2(
        header.right() - 4.0 - MENU_BUTTON_WIDTH / 2.0,
        header.center().y,
    );
    let rect = Rect::from_center_size(centre, size);
    let response = ui.interact(rect, id.with(("automation menu", owner)), Sense::click());
    let (name, help) = match owner {
        Owner::Track(track) => {
            let t = &project.tracks()[track];
            let name = name_stand_in(&t.name, track).unwrap_or_else(|| t.name.clone());
            let help = "Shows a lane under the track for its volume, pan, a send, its brightness \
                        or one of its effects' settings: the line through its points sets it \
                        as the song plays.";
            (name, help)
        }
        Owner::Master => {
            let help = "Shows a lane under the Master row for the master's volume, one of its \
                        effects' settings, or one of a return's: the line through its points \
                        sets it as the song plays.";
            ("Master".to_owned(), help)
        }
    };
    let name = format!("{name} automation");
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    let response = actions::describe(response, &name, help, Ok(()));
    let palette = theme::palette(ui.visuals());
    let items = lane_items(project, owner);
    let automated = items
        .iter()
        .any(|item| !item.target.line(project).is_empty());
    let open_now = Popup::is_id_open(ui.ctx(), Popup::default_response_id(&response));
    let colour = if response.hovered() || open_now {
        ui.visuals().selection.bg_fill
    } else if automated {
        palette.text
    } else {
        palette.muted
    };
    // A small line through points, drawn rather than a glyph, so it needs no icon font.
    let r = Rect::from_center_size(centre, Vec2::splat(12.0f32.min(size.y)));
    let at = |x: f32, y: f32| pos2(r.left() + x * r.width(), r.top() + y * r.height());
    let line = vec![at(0.0, 0.8), at(0.35, 0.35), at(0.65, 0.65), at(1.0, 0.15)];
    ui.painter_at(rect)
        .add(Shape::line(line, Stroke::new(1.5, colour)));

    let (mut changed, mut used) = (false, false);
    Popup::from_toggle_button_response(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let none = (
                None,
                "No automation lane".to_owned(),
                "Hides the lane; its points stay.".to_owned(),
                Ok(()),
            );
            let lanes: Vec<_> = (items.iter())
                .map(|item| {
                    let text = format!("{} lane", item.target.name(project));
                    (Some(item.target), text, item.help.clone(), item.why)
                })
                .collect();
            // A Clear for each line with points.
            let cleared: Vec<_> = (items.iter())
                .map(|item| item.target)
                .filter(|target| !target.line(project).is_empty())
                .collect();
            // The effects' many lanes scroll, so the menu fits a short window, and their
            // Clears with them, so every one stays within reach.
            ScrollArea::vertical()
                .max_height(MENU_HEIGHT)
                .show(ui, |ui| {
                    for (choice, text, help, why) in std::iter::once(none).chain(lanes) {
                        // A line between the mix's lanes and the effects'.
                        if matches!(
                            choice,
                            Some(Target::Track(_, Param::Effect(EffectParam::LowCutHz)))
                                | Some(Target::Bus(BusParam::Master(EffectParam::LowCutHz)))
                        ) {
                            ui.separator();
                        }
                        let item = ui.add_enabled_ui(why.is_ok(), |ui| {
                            ui.selectable_value(open, choice, &text)
                        });
                        if actions::describe(item.inner, &text, &help, why).clicked() {
                            used |= choice.is_some();
                            ui.close();
                        }
                    }
                    if !cleared.is_empty() {
                        ui.separator();
                    }
                    for target in cleared {
                        let ticks: Vec<u32> = target
                            .line(project)
                            .points()
                            .iter()
                            .map(|p| p.tick)
                            .collect();
                        let name = in_sentence(&target.name(project));
                        let text = format!("Clear {name} automation");
                        let button = ui.add(Button::new(&text));
                        let help = match target {
                            Target::Track(..) => {
                                "Deletes every point of the line, so the Mixer sets it again."
                            }
                            Target::Bus(_) => {
                                "Deletes every point of the line, so the Master strip sets it \
                                 again."
                            }
                        };
                        if actions::describe(button, &text, help, Ok(())).clicked() {
                            for tick in ticks {
                                changed |= target.remove(project, tick);
                            }
                            // Only the open lane's: a hidden line cleared changes no
                            // target.
                            used |= *open == Some(target);
                            ui.close();
                        }
                    }
                });
        });
    MenuOutput { changed, used }
}

/// Why a track's Brightness lane can't be opened: its instrument has no tone filter to move.
pub const NO_TONE_FILTER: &str = "The instrument has no tone filter. Switch one on in Sound to \
                                  automate its brightness.";

/// Why a track's LFO lanes can't be opened: the LFO is off.
pub const LFO_OFF: [&str; MAX_LFOS] = [
    "LFO 1 is off. Switch it on in Sound to automate its rate or depth.",
    "LFO 2 is off. Switch it on in Sound to automate its rate or depth.",
];

/// The header column: beside each lane, a colour chip and the track's name, the selected
/// track's raised. With `explanation`, a track with a role has its name above the middle,
/// leaving the line below it for the role.
fn paint_headers(
    ui: &Ui,
    painter: &Painter,
    column: Rect,
    lanes: &Lanes,
    project: &Project,
    selected: usize,
    explanation: Option<&Explanation>,
) {
    let tracks = project.tracks();
    let palette = theme::palette(ui.visuals());
    let painter = painter.with_clip_rect(column.intersect(painter.clip_rect()));
    painter.rect_filled(column, 0.0, palette.panel);
    for (i, track) in tracks.iter().enumerate() {
        let r = Rect::from_x_y_ranges(column.x_range(), lanes.lane(i).y_range());
        if i == selected {
            painter.rect_filled(
                r.shrink2(vec2(4.0, 4.0)),
                theme::CONTROL_RADIUS,
                palette.raised,
            );
        }
        let chip_height = (r.height() - 24.0).clamp(12.0, 28.0);
        let chip =
            Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(4.0, chip_height));
        // A blank name shows its stand-in, muted.
        let stand_in = name_stand_in(&track.name, i);
        let name_colour = if track.mute || stand_in.is_some() {
            palette.muted
        } else {
            palette.text
        };
        painter.rect_filled(
            chip,
            theme::CHIP_RADIUS,
            track_colour(track, palette.panel, 0.4),
        );
        // A long name ends in "…" where the automation button cuts it.
        let x = r.left() + NAME_INSET;
        let name = stand_in.as_deref().unwrap_or(&track.name).to_owned();
        let font = FontId::proportional(theme::TEXT_SIZE);
        let mut job = LayoutJob::simple_singleline(name, font.clone(), name_colour);
        let role = explanation.and_then(|e| role_place(ui, r, e, &track.name));
        let room = match role {
            Some((line, false)) => line.left() - 6.0 - x,
            _ => r.right() - MENU_BUTTON_WIDTH - 8.0 - x,
        };
        job.wrap = TextWrapping::truncate_at_width(room.max(0.0));
        let galley = painter.layout_job(job);
        let top = match role {
            Some((_, true)) => r.center().y - galley.size().y,
            _ => r.center().y - galley.size().y / 2.0,
        };
        painter.galley(pos2(x, top), galley, name_colour);
        let mut bottom = r.bottom();
        if let Some((param, lane)) = lanes.automation(i) {
            let name = param_name(param, project.returns());
            let row = Rect::from_x_y_ranges(column.x_range(), lane.y_range());
            let id = ui.scope_id().with(("lane name", i));
            lane_name(ui, &painter, row, &name, palette.muted, id);
            bottom = lane.bottom();
        }
        painter.hline(column.x_range(), bottom, Stroke::new(1.0, palette.border));
    }
    // The Master row: its name, and its open lane's.
    let font = FontId::proportional(theme::TEXT_SIZE);
    let row = lanes.master_row();
    let x = column.left() + NAME_INSET;
    painter.text(
        pos2(x, row.center().y),
        Align2::LEFT_CENTER,
        "Master",
        font.clone(),
        palette.text,
    );
    let mut bottom = row.bottom();
    if let Some((param, lane)) = lanes.master_automation() {
        let name = automation::bus_param_name(param, project.returns());
        let row = Rect::from_x_y_ranges(column.x_range(), lane.y_range());
        lane_name(
            ui,
            &painter,
            row,
            &name,
            palette.muted,
            ui.scope_id().with("master lane name"),
        );
        bottom = lane.bottom();
    }
    painter.hline(
        column.x_range(),
        row.top(),
        Stroke::new(1.0, palette.border),
    );
    painter.hline(column.x_range(), bottom, Stroke::new(1.0, palette.border));
    painter.vline(
        column.right(),
        column.y_range(),
        Stroke::new(1.0, palette.border),
    );
}

/// A lane's `name` in its header `row`, in `colour`, under its owner's name: wrapped onto
/// two lines at whole words, in the small type the lane's own labels use, and only where
/// two lines still don't fit (or the row is too low for two) cut off with "…". The
/// automation button sits in the owner's row above, so the name has the column's width.
/// The full name is its tooltip where it is cut, and its name for screen readers.
fn lane_name(ui: &Ui, painter: &Painter, row: Rect, name: &str, colour: Color32, id: Id) {
    let x = row.left() + NAME_INSET;
    let room = (row.right() - 6.0 - x).max(0.0);
    let layout = |rows: usize| {
        let font = FontId::proportional(theme::SMALL_SIZE);
        let mut job = LayoutJob::simple(name.to_owned(), font, colour, room);
        job.wrap = TextWrapping {
            max_width: room,
            max_rows: rows,
            break_anywhere: false,
            overflow_character: Some('…'),
        };
        painter.layout_job(job)
    };
    let mut galley = layout(2);
    if galley.size().y > row.height() {
        galley = layout(1);
    }
    let top = row.center().y - galley.size().y / 2.0;
    let rect = Rect::from_min_size(pos2(x, top), galley.size());
    let elided = galley.elided;
    painter.galley(rect.min, galley, colour);
    let response = ui.interact(rect, id, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
    if elided {
        response.on_hover_text(name);
    }
}

/// Where track `name`'s roles go in its `header`, if it has any, and whether on a line of
/// their own: under its name where the lane has room for two lines, else at the right of
/// its name's line, the name cut short before them.
fn role_place(
    ui: &Ui,
    header: Rect,
    explanation: &Explanation,
    name: &str,
) -> Option<(Rect, bool)> {
    let shown = explanation.roles_shown(name)?;
    let (left, right) = (
        header.left() + NAME_INSET,
        header.right() - MENU_BUTTON_WIDTH - 8.0,
    );
    let y = header.center().y;
    if header.height() >= 2.0 * ROLE_LINE {
        return Some((Rect::from_x_y_ranges(left..=right, y..=y + ROLE_LINE), true));
    }
    let font = FontId::proportional(theme::SMALL_SIZE);
    let width = (ui.ctx()).fonts_mut(|f| f.layout_no_wrap(shown, font, Color32::WHITE).size().x);
    let half = ROLE_LINE / 2.0;
    Some((
        Rect::from_x_y_ranges((right - width).max(left)..=right, y - half..=y + half),
        false,
    ))
}

#[cfg(test)]
mod tests {
    use eframe::egui::{
        Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, Pos2, TouchPhase,
    };
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use synth_core::instrument::Instrument;
    use synth_core::song::{BAR, PPQ};

    use super::*;

    struct State {
        view: ArrangeView,
        project: Project,
        selected: usize,
        snap: Snap,
        playhead: Option<f64>,
        follow: bool,
        recording: bool,
        explanation: Option<&'static Explanation>,
        /// Every output, oldest first.
        outputs: Vec<ArrangeOutput>,
    }

    /// Arrange over a song with a track per list in `tracks`, holding its notes.
    fn harness_with(tracks: &[&[Note]]) -> Harness<'static, State> {
        let mut project = Project::default();
        for (i, notes) in tracks.iter().enumerate() {
            if i > 0 {
                let track = Track::new(format!("Track {}", i + 1), Instrument::init());
                project.add_track(track).unwrap();
            }
            if !notes.is_empty() {
                project.track_mut(i).unwrap().add_notes(notes).unwrap();
            }
        }
        let mut harness = Harness::builder()
            .with_size(vec2(800.0, 420.0))
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                |ui, state: &mut State| {
                    let out = Arrange::new(&mut state.view, &mut state.project, state.selected)
                        .snap(state.snap)
                        .playhead(state.playhead)
                        .follow(state.follow)
                        .recording(state.recording)
                        .explain(state.explanation)
                        .show(ui);
                    state.outputs.push(out);
                },
                State {
                    view: ArrangeView::default(),
                    project,
                    selected: 0,
                    snap: Snap::Sixteenth,
                    playhead: None,
                    follow: false,
                    recording: false,
                    explanation: None,
                    outputs: Vec::new(),
                },
            );
        harness.run();
        harness
    }

    /// Four empty tracks.
    fn harness() -> Harness<'static, State> {
        harness_with(&[&[], &[], &[], &[]])
    }

    /// Double-clicks the lane at bar 4, drags the change at bar 2 to bar 3, then opens the
    /// popup of the change at bar 2 or 3, whichever is there, and presses its Delete.
    fn time_lane_gestures(h: &mut Harness<'_, State>) {
        let lane = h.get_by_label("Tempo lane").rect();
        let at = |h: &Harness<'_, State>, tick: u32| {
            pos2(axis(h).x(f64::from(tick)) + 4.0, lane.center().y)
        };
        let bar_4 = at(h, 3 * BAR);
        h.hover_at(bar_4);
        h.run();
        for _ in 0..2 {
            press(h, bar_4, true, Modifiers::NONE);
            press(h, bar_4, false, Modifiers::NONE);
            h.step();
        }
        h.run();
        // Frame by frame, and the pointer off the markers after, as their tooltips repaint.
        let (from, to) = (at(h, BAR), at(h, 2 * BAR));
        h.hover_at(from);
        h.step();
        press(h, from, true, Modifiers::NONE);
        h.step();
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.step();
        }
        press(h, to, false, Modifiers::NONE);
        h.step();
        h.hover_at(pos2(to.x, lane.bottom() + 40.0));
        h.run_steps(10);
        let marker = ["Tempo change at 3.1", "Tempo change at 2.1"]
            .into_iter()
            .find(|name| h.query_by_label(name).is_some())
            .unwrap();
        h.get_by_label(marker).click();
        h.run();
        h.get_by_label("Delete tempo change").click();
        h.run();
    }

    #[test]
    fn while_recording_the_time_lane_only_shows_the_tempo() {
        let mut h = harness();
        assert!(h.state_mut().project.set_tempo(BAR, 90.0));
        let song = h.state().project.clone();
        h.state_mut().recording = true;
        h.run();
        time_lane_gestures(&mut h);
        assert_eq!(h.state().project, song);
        assert!(!any_output(&h, |o| o.tempo_changed));
        // Not recording, the same gestures add a change at bar 4, move bar 2's to bar 3
        // and delete it.
        let mut h = harness();
        assert!(h.state_mut().project.set_tempo(BAR, 90.0));
        h.run();
        time_lane_gestures(&mut h);
        let ticks: Vec<u32> = h
            .state()
            .project
            .tempo()
            .changes()
            .map(|c| c.tick)
            .collect();
        // A few points past bar 4: on the snap's 16th after it.
        assert_eq!(ticks, [0, 3 * BAR + PPQ / 4]);
    }

    fn lanes(h: &Harness<'_, State>) -> Lanes {
        let rect = h.get_by_label("Arrange").rect();
        Lanes::new(
            rect,
            h.state().project.tracks().len(),
            h.state().view.automation,
            h.state().view.master_automation,
        )
    }

    fn axis(h: &Harness<'_, State>) -> TimeAxis {
        let view = &h.state().view;
        TimeAxis::new(
            h.get_by_label("Arrange").rect().left(),
            view.left,
            view.zoom,
        )
    }

    /// Where `bars` bars in (plus a little) is, in the middle of track `track`'s lane.
    fn at(h: &Harness<'_, State>, bars: f64, track: usize) -> Pos2 {
        let x = axis(h).x(bars * f64::from(BAR)) + 1.0;
        pos2(x, lanes(h).lane(track).center().y)
    }

    fn notes(h: &Harness<'_, State>, track: usize) -> Vec<Note> {
        h.state().project.tracks()[track].notes().to_vec()
    }

    fn press(h: &Harness<'_, State>, pos: Pos2, pressed: bool, modifiers: Modifiers) {
        h.event(Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers,
        });
    }

    fn click(h: &mut Harness<'_, State>, pos: Pos2) {
        h.hover_at(pos);
        h.run();
        press(h, pos, true, Modifiers::NONE);
        press(h, pos, false, Modifiers::NONE);
        h.run();
    }

    fn drag(h: &mut Harness<'_, State>, from: Pos2, to: Pos2) {
        h.hover_at(from);
        h.run();
        press(h, from, true, Modifiers::NONE);
        h.run();
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.run();
        }
        press(h, to, false, Modifiers::NONE);
        h.run();
    }

    /// `notches` small wheel steps of `delta` at `pos`, in one frame.
    fn wheel(
        h: &mut Harness<'_, State>,
        pos: Pos2,
        delta: Vec2,
        notches: usize,
        modifiers: Modifiers,
    ) {
        h.hover_at(pos);
        h.run();
        for _ in 0..notches {
            h.event(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta,
                phase: TouchPhase::Move,
                source: MouseWheelSource::Unknown,
                modifiers,
            });
        }
        h.run();
    }

    fn any_output(h: &Harness<'_, State>, f: impl Fn(&ArrangeOutput) -> bool) -> bool {
        h.state().outputs.iter().any(f)
    }

    fn range(first: usize, last: usize, bars: std::ops::Range<u32>) -> Option<BarRange> {
        Some(BarRange {
            first,
            last,
            start: bars.start * BAR,
            end: bars.end * BAR,
        })
    }

    #[test]
    fn dragging_across_lanes_selects_the_bars_it_touches_on_the_tracks_it_covers() {
        let mut h = harness();
        // Back and up, from the middle of bar 3 on the third track to bar 1 on the first.
        let (from, to) = (at(&h, 2.5, 2), at(&h, 0.5, 0));
        drag(&mut h, from, to);
        assert_eq!(h.state().view.range, range(0, 2, 0..3));
        // Forward and down, within bar 2: still a whole bar.
        let (from, to) = (at(&h, 1.2, 1), at(&h, 1.4, 3));
        drag(&mut h, from, to);
        assert_eq!(h.state().view.range, range(1, 3, 1..2));
        // Below the last lane, the range stops at the last track.
        let below = pos2(at(&h, 5.5, 3).x, lanes(&h).lane(3).bottom() + 30.0);
        let from = at(&h, 4.1, 3);
        drag(&mut h, from, below);
        assert_eq!(h.state().view.range, range(3, 3, 4..6));
    }

    #[test]
    fn a_click_selects_the_track_and_outside_the_range_clears_it() {
        let mut h = harness();
        h.state_mut().view.range = range(0, 1, 0..2);
        h.run();
        let inside = at(&h, 1.0, 1);
        click(&mut h, inside);
        assert!(any_output(&h, |o| o.select_track == Some(1)));
        assert_eq!(h.state().view.range, range(0, 1, 0..2), "kept");
        let outside = at(&h, 3.2, 3);
        click(&mut h, outside);
        assert!(any_output(&h, |o| o.select_track == Some(3)));
        assert_eq!(h.state().view.range, None);
        // A header selects its track too.
        let headers = h.get_by_label("Track headers").rect();
        let header = pos2(headers.center().x, lanes(&h).lane(2).center().y);
        click(&mut h, header);
        assert!(any_output(&h, |o| o.select_track == Some(2)));
    }

    #[test]
    fn a_range_keeps_to_the_tracks_left_and_to_the_bar_lines() {
        let mut h = harness();
        // On the last three of four tracks: the last goes, and the range keeps to two.
        h.state_mut().view.range = range(1, 3, 0..3);
        assert!(h.state_mut().project.remove_track(3).is_some());
        h.run();
        assert_eq!(h.state().view.range, range(1, 2, 0..3));
        // Its first track gone, it goes.
        h.state_mut().view.range = range(2, 2, 0..1);
        assert!(h.state_mut().project.remove_track(2).is_some());
        h.run();
        assert_eq!(h.state().view.range, None);
        // Three 4/4 bars are four of 3/4, still on its bar lines; in 5/4 they aren't.
        h.state_mut().view.range = range(0, 1, 0..3);
        for (beats, kept) in [(3, range(0, 1, 0..3)), (5, None)] {
            let sig = TimeSignature { beats, unit: 4 };
            assert!(h.state_mut().project.set_time_signature(0, sig));
            h.run();
            assert_eq!(h.state().view.range, kept, "{beats}/4");
        }
    }

    /// Arrange over four empty tracks in 4/4 that turns to 3/4 at bar 3.
    fn turning_to_three_four() -> Harness<'static, State> {
        let mut h = harness();
        let three_four = TimeSignature { beats: 3, unit: 4 };
        assert!(
            h.state_mut()
                .project
                .set_time_signature(2 * BAR, three_four)
        );
        h.run();
        h
    }

    #[test]
    fn a_drag_across_the_lanes_selects_whole_bars_through_a_signature_change() {
        let mut h = turning_to_three_four();
        // From inside bar 2 (4/4) to inside bar 4 (3/4): bars 2 to 4.
        let lane = lanes(&h).lane(0).center().y;
        let x = |h: &Harness<'_, State>, tick: u32| axis(h).x(f64::from(tick));
        let (from, to) = (x(&h, BAR + PPQ), x(&h, 2 * BAR + 4 * PPQ));
        drag(&mut h, pos2(from, lane), pos2(to, lane));
        let range = h.state().view.range.unwrap();
        assert_eq!((range.start, range.end), (BAR, 2 * BAR + 6 * PPQ));
    }

    #[test]
    fn the_bar_and_beat_snaps_count_from_a_signature_change() {
        let mut h = turning_to_three_four();
        let ruler = h.get_by_label("Arrange ruler").rect();
        let seek = |h: &mut Harness<'_, State>, snap: Snap, tick: u32| {
            h.state_mut().snap = snap;
            h.state_mut().outputs.clear();
            h.run();
            let pos = pos2(axis(h).x(f64::from(tick)) + 1.0, ruler.center().y);
            click(h, pos);
            h.state().outputs.iter().find_map(|o| o.ruler.seek)
        };
        // Bar 4 starts 3 beats after bar 3, not 4; a click in it seeks there on the Bar
        // snap, and to its second beat on the Beat snap.
        let bar_4 = 2 * BAR + 3 * PPQ;
        assert_eq!(seek(&mut h, Snap::Bar, bar_4 + PPQ + 100), Some(bar_4));
        assert_eq!(
            seek(&mut h, Snap::Beat, bar_4 + PPQ + 100),
            Some(bar_4 + PPQ)
        );
        // Just before the change, the Bar snap rounds to the change rather than past it.
        let meter = h.state().project.meter().clone();
        assert_eq!(Snap::Bar.nearest(&meter, f64::from(2 * BAR - 100)), 2 * BAR);
        assert_eq!(Snap::Bar.nearest(&meter, f64::from(bar_4 - 100)), bar_4);
    }

    #[test]
    fn the_ruler_numbers_the_bars_through_a_signature_change() {
        let h = turning_to_three_four();
        let ruler = h.get_by_label("Arrange ruler").rect();
        let axis = axis(&h);
        let numbered =
            timeline::numbered_bars(h.state().project.meter(), &axis, axis.tick(ruler.right()));
        let bar = |tick: u32, n: u64| (tick, n);
        assert_eq!(
            numbered[..6],
            [
                bar(0, 1),
                bar(BAR, 2),
                bar(2 * BAR, 3),
                bar(2 * BAR + 3 * PPQ, 4),
                bar(2 * BAR + 6 * PPQ, 5),
                bar(2 * BAR + 9 * PPQ, 6),
            ]
        );
        // Each bar once, in order, numbered on from there.
        assert!(
            numbered
                .windows(2)
                .all(|w| w[0].0 < w[1].0 && w[0].1 + 1 == w[1].1)
        );
    }

    #[test]
    fn a_double_click_asks_to_open_the_piano_roll_on_that_track_at_that_beat() {
        let mut h = harness();
        // A beat and 300 ticks into bar 2, on the third track.
        let pos = pos2(
            axis(&h).x(f64::from(BAR + PPQ + 300)),
            lanes(&h).lane(2).center().y,
        );
        click(&mut h, pos);
        assert!(
            !any_output(&h, |o| o.open_in_piano_roll.is_some()),
            "a click alone"
        );
        press(&h, pos, true, Modifiers::NONE);
        press(&h, pos, false, Modifiers::NONE);
        h.run();
        assert!(any_output(&h, |o| o.open_in_piano_roll == Some((2, BAR + PPQ))));
        assert!(any_output(&h, |o| o.select_track == Some(2)));
    }

    #[test]
    fn copy_then_paste_puts_the_notes_on_other_tracks_at_another_bar_and_the_range_follows() {
        let first: &[Note] = &[
            Note::new(0, PPQ, 60),
            Note::new(BAR + PPQ, PPQ, 64),
            // Starts where the range ends: left out.
            Note::new(2 * BAR, PPQ, 67),
        ];
        let second: &[Note] = &[Note::new(PPQ / 2, 3 * PPQ, 48)];
        let mut h = harness_with(&[first, second, &[], &[]]);
        let (from, to) = (at(&h, 0.2, 0), at(&h, 1.8, 1));
        drag(&mut h, from, to);
        assert_eq!(h.state().view.range, range(0, 1, 0..2));
        let clip = h.state().view.copy(&h.state().project).unwrap();
        assert_eq!(
            clip,
            RangeClip {
                tracks: vec![first[..2].to_vec(), second.to_vec()],
                bars: 2,
            }
        );
        // At bar 5 on the third and fourth tracks.
        let state = h.state_mut();
        assert!(state.view.paste(&mut state.project, &clip, 2, 4 * BAR));
        h.run();
        assert_eq!(
            notes(&h, 2),
            [
                Note::new(4 * BAR, PPQ, 60),
                Note::new(5 * BAR + PPQ, PPQ, 64)
            ]
        );
        assert_eq!(notes(&h, 3), [Note::new(4 * BAR + PPQ / 2, 3 * PPQ, 48)]);
        assert_eq!(h.state().view.range, range(2, 3, 4..6));
        assert_eq!(notes(&h, 0), first, "the source stays");
        // On the last track, the second list has no track to go to.
        let state = h.state_mut();
        assert!(state.view.paste(&mut state.project, &clip, 3, 8 * BAR));
        assert_eq!(notes(&h, 3).len(), 3);
        assert_eq!(h.state().view.range, range(3, 3, 8..10));
    }

    #[test]
    fn bars_pasted_or_duplicated_past_a_signature_change_keep_their_count_and_the_range() {
        let mut h = harness_with(&[&[Note::new(0, PPQ, 60)], &[]]);
        let three_four = TimeSignature { beats: 3, unit: 4 };
        assert!(
            h.state_mut()
                .project
                .set_time_signature(2 * BAR, three_four)
        );
        h.run();
        // Bar 1, in 4/4, pasted at bar 3, in 3/4: the range is bar 3, three beats long.
        h.state_mut().view.range = range(0, 0, 0..1);
        let clip = h.state().view.copy(&h.state().project).unwrap();
        let state = h.state_mut();
        assert!(state.view.paste(&mut state.project, &clip, 0, 2 * BAR));
        h.run();
        let bar_4 = 2 * BAR + 3 * PPQ;
        let on = |start, end| {
            Some(BarRange {
                first: 0,
                last: 0,
                start,
                end,
            })
        };
        assert_eq!(h.state().view.range, on(2 * BAR, bar_4), "kept a frame on");
        // Duplicated, it moves on a bar of 3/4, and stays.
        let state = h.state_mut();
        assert!(state.view.duplicate(&mut state.project));
        h.run();
        assert_eq!(h.state().view.range, on(bar_4, bar_4 + 3 * PPQ));
        assert_eq!(notes(&h, 0)[2], Note::new(bar_4, PPQ, 60));
    }

    #[test]
    fn delete_removes_only_the_notes_starting_in_the_range_on_its_tracks() {
        let first: &[Note] = &[
            // Starts before the range and runs into it: it stays.
            Note::new(BAR - PPQ / 2, PPQ, 62),
            Note::new(BAR + PPQ, PPQ, 64),
            Note::new(2 * BAR + PPQ, 2 * BAR, 67),
            Note::new(3 * BAR, PPQ, 69),
        ];
        let second: &[Note] = &[Note::new(BAR, PPQ, 50)];
        let mut h = harness_with(&[first, second]);
        let state = h.state_mut();
        state.view.range = range(0, 0, 1..3);
        assert!(state.view.delete(&mut state.project));
        assert_eq!(notes(&h, 0), [first[0], first[3]]);
        assert_eq!(notes(&h, 1), second, "not on the range's tracks");
        let state = h.state_mut();
        assert!(!state.view.delete(&mut state.project), "nothing left there");
    }

    #[test]
    fn duplicate_puts_a_copy_right_after_the_range_and_moves_the_range_onto_it() {
        // The second note runs past the range's end; its copy keeps its place and length.
        let first: &[Note] = &[
            Note::new(PPQ, PPQ, 60),
            Note::new(BAR + 3 * PPQ, 2 * PPQ, 62),
        ];
        let mut h = harness_with(&[first, &[]]);
        let state = h.state_mut();
        state.view.range = range(0, 1, 0..2);
        assert!(state.view.duplicate(&mut state.project));
        let copies = [
            Note::new(2 * BAR + PPQ, PPQ, 60),
            Note::new(3 * BAR + 3 * PPQ, 2 * PPQ, 62),
        ];
        assert_eq!(notes(&h, 0)[2..], copies);
        assert_eq!(h.state().view.range, range(0, 1, 2..4));
        // Again: the copy of the copy goes after it.
        let state = h.state_mut();
        assert!(state.view.duplicate(&mut state.project));
        assert_eq!(notes(&h, 0)[4], Note::new(4 * BAR + PPQ, PPQ, 60));
        assert_eq!(h.state().view.range, range(0, 1, 4..6));
        assert!(notes(&h, 1).is_empty());
    }

    #[test]
    fn the_arrange_ruler_seeks_on_a_click_and_draws_a_loop_on_a_drag() {
        let mut h = harness();
        let ruler = h.get_by_label("Arrange ruler").rect();
        let on_ruler = |h: &Harness<'_, State>, tick: u32| {
            pos2(axis(h).x(f64::from(tick)) + 1.0, ruler.center().y)
        };
        let seek = on_ruler(&h, BAR + 130);
        click(&mut h, seek);
        assert!(any_output(&h, |o| o.ruler.seek == Some(BAR)));
        let (from, to) = (on_ruler(&h, PPQ), on_ruler(&h, 5 * PPQ - 20));
        drag(&mut h, from, to);
        assert_eq!(h.state().project.loop_range(), Some((PPQ, 5 * PPQ)));
        assert!(any_output(&h, |o| o.ruler.loop_changed));
        assert_eq!(h.state().view.range, None, "the ruler draws no range");
    }

    #[test]
    fn the_arrange_rulers_end_flag_drags_by_bars_and_its_menu_sets_the_loop() {
        let mut h = harness_with(&[&[Note::new(2 * BAR, PPQ, 60)]]);
        let ruler = h.get_by_label("Arrange ruler").rect();
        // In the ruler's top half by the end flag, or along the loop's strip at its bottom.
        let on_ruler = |h: &Harness<'_, State>, tick: u32, top: bool| {
            let y = if top {
                ruler.top() + 4.0
            } else {
                ruler.bottom() - 3.0
            };
            pos2(axis(h).x(f64::from(tick)), y)
        };
        let (flag, to) = (
            on_ruler(&h, 4 * BAR, true),
            on_ruler(&h, 6 * BAR + PPQ, true),
        );
        drag(&mut h, flag, to);
        assert_eq!(h.state().project.length(), 6 * BAR, "to the nearest bar");
        assert!(any_output(&h, |o| o.ruler.length_changed));
        let (flag, to) = (on_ruler(&h, 6 * BAR, true), on_ruler(&h, PPQ, true));
        drag(&mut h, flag, to);
        assert_eq!(
            h.state().project.length(),
            3 * BAR,
            "the note's bar ends the song"
        );
        for (item, tick) in [("Set loop start", 2 * PPQ), ("Set loop end", 6 * PPQ)] {
            let at = on_ruler(&h, tick + 10, false);
            h.hover_at(at);
            h.run();
            for pressed in [true, false] {
                h.event(Event::PointerButton {
                    pos: at,
                    button: PointerButton::Secondary,
                    pressed,
                    modifiers: Modifiers::NONE,
                });
            }
            h.run();
            h.get_by_label(item).click();
            h.run();
        }
        assert!(any_output(&h, |o| o.ruler.set_loop_start == Some(2 * PPQ)));
        assert!(any_output(&h, |o| o.ruler.set_loop_end == Some(6 * PPQ)));
    }

    #[test]
    fn a_followed_playhead_turns_the_page_when_it_leaves_the_view() {
        let mut h = harness();
        assert!(h.state_mut().project.set_length(32 * BAR));
        // About 680 points at 0.02 points per tick: the view spans some 34 000 ticks.
        h.state_mut().playhead = Some(40_000.0);
        h.run();
        assert_eq!(h.state().view.left, 0.0, "not followed");
        h.state_mut().follow = true;
        h.run();
        let left = h.state().view.left;
        assert!((38_000.0..40_000.0).contains(&left), "{left}");
    }

    #[test]
    fn ctrl_wheel_zooms_around_the_pointer_and_time_stops_two_bars_past_the_end() {
        let mut h = harness();
        assert!(h.state_mut().project.set_length(16 * BAR));
        h.run();
        let pointer = at(&h, 3.3, 1);
        let before = h.state().view.clone();
        let tick_under_pointer = axis(&h).tick(pointer.x);
        wheel(&mut h, pointer, vec2(0.0, 5.0), 1, Modifiers::CTRL);
        assert!(h.state().view.zoom > before.zoom, "ctrl+wheel up zooms in");
        assert!((axis(&h).tick(pointer.x) - tick_under_pointer).abs() < 1.0);
        // Zoomed out as far as it goes, as in the piano roll.
        wheel(&mut h, pointer, vec2(0.0, -5.0), 100, Modifiers::CTRL);
        assert_eq!(h.state().view.zoom, *timeline::ZOOM_RANGE.start());
        h.state_mut().view.zoom = 0.02;
        h.run();
        // The wheel moves on in time, and stops with 2 bars past the end in view.
        wheel(&mut h, pointer, vec2(0.0, -5.0), 4, Modifiers::NONE);
        let left = h.state().view.left;
        assert!((left - 1_000.0).abs() < 1e-6, "20 points: {left}");
        wheel(&mut h, pointer, vec2(0.0, -5.0), 400, Modifiers::SHIFT);
        let span = f64::from(lanes(&h).rect.width() / h.state().view.zoom);
        let left = h.state().view.left;
        assert!((left - (f64::from(18 * BAR) - span)).abs() < 1e-6, "{left}");
    }

    #[test]
    fn zoom_buttons_zoom_around_the_middle_within_the_piano_rolls_range() {
        let mut view = ArrangeView {
            left: f64::from(BAR),
            ..ArrangeView::default()
        };
        // Lanes 400 points wide: their middle is 200 points, 10 000 ticks, in.
        let middle = view.left + 200.0 / f64::from(view.zoom);
        view.zoom_by(2.0, HEADER_WIDTH + 400.0);
        assert_eq!(view.zoom, 0.04);
        assert!((view.left + 200.0 / f64::from(view.zoom) - middle).abs() < 1e-6);
        view.zoom_by(1e6, HEADER_WIDTH + 400.0);
        assert_eq!(view.zoom, *timeline::ZOOM_RANGE.end());
    }

    #[test]
    fn a_narrow_arrange_keeps_its_lanes_and_folds_the_explanations_card_away() {
        let (name, song) = crate::start::demos().last().unwrap();
        let mut h = harness();
        // The app's fonts, which have the chord row's "…".
        theme::install(&h.ctx);
        h.state_mut().project = song.clone();
        h.state_mut().explanation = crate::start::explanation(name);
        for (width, card) in [(300.0, false), (520.0, true), (800.0, true)] {
            h.set_size(vec2(width, 420.0));
            h.run_steps(12);
            let lanes = h.get_by_label("Arrange").rect();
            let at = format!("{width} wide: lanes {lanes:?}");
            assert!(lanes.width() >= 120.0 && lanes.right() <= width, "{at}");
            let ruler = h.get_by_label("Arrange ruler").rect();
            assert!(ruler.width() >= 120.0, "{at}");
            assert_eq!(h.query_by_role(Role::Note).is_some(), card, "{at}");
        }
    }
}
