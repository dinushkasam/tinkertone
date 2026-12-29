//! The Sound view (MVP design §2.9): the selected track's instrument. A header with its
//! name, category and files, and Pick from Library; the zone map; the selected zone's
//! Waves, Partials, Noise and Envelopes sections, which fold away; the whole instrument's
//! tone filter, voice and gain; and the audition strip along the bottom, which plays the
//! zone being edited. It is laid out as its approved mockup (`mockups/sound.rs`):
//! everything above the audition strip scrolls when the pane is too short for it.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui::accesskit::Role;
use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, ComboBox, Context, CursorIcon, DragValue, FontId, Id, Margin, Pos2,
    Rect, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, Vec2, WidgetInfo,
    pos2, vec2,
};
use egui_material_icons::icons::{
    ICON_ADD, ICON_BAR_CHART, ICON_CHEVRON_RIGHT, ICON_EXPAND_MORE, ICON_PLAY_ARROW,
    ICON_SHOW_CHART,
};
use synth_core::bake::Baker;
use synth_core::curve::{Curve, Domain, Interp, Point};
use synth_core::envelope::{Envelope, Sustain};
use synth_core::instrument::{
    ATTACK_RANGE, CUTOFF_RANGE, Category, DEFAULT_GAIN, DEFAULT_GLIDE, DETUNE_CENTS_RANGE,
    FILTER_OCTAVES_RANGE, FilterMode, GLIDE_RANGE, Instrument, MAX_BOOST, MAX_KEYFRAMES,
    MAX_UNISON, Sound, ToneFilter, VELOCITY_CURVE_RANGE,
};
use synth_core::lfo::{
    self as lfo, LFO_FADE_RANGE, LFO_HZ_RANGE, Lfo, LfoRate, LfoShape, LfoSync, LfoTarget, MAX_LFOS,
};
use synth_core::wave::Wave;

use crate::actions::{self, Action, Availability, DIALOG_OPEN, WaveShape};
use crate::app::AUDITION_VELOCITY;
use crate::file_menu::{self, Picking};
use crate::keyboard::{NoteEvent, NoteHolds};
use crate::mixer::{NOTE_VALUES, capitalised, db_text, hz_text, nearest_note, percent, signed};
use crate::presets;
use crate::theme::{
    self, CHIP_RADIUS, CONTROL_HEIGHT, INLINE_ICON_SIZE, PANEL_RADIUS, Palette, SMALL_SIZE,
};
use crate::tours::{self, Spot};
use crate::widgets::canvas::{self, note_name};
use crate::widgets::curve_editor::{self, CurveEditor, XLabels, YLine, shape_curve};
use crate::widgets::harmonic_bars::HarmonicBars;
use crate::widgets::knob::{Knob, RADIUS, Travel};
use crate::widgets::noise_bands::{self, default_noise, noise_plot};
use crate::widgets::partials_editor::{
    default_partials, field_rows, partial_fields, partials_plot,
};
use crate::widgets::zone_map::{self, GUTTER, KeyAxis, MAP_BLOCK, zone_bar};
use crate::widgets::{POINTER_ONLY, empty_hint};

/// Padding inside the pane and inside the section cards.
const PAD: f32 = 12.0;
/// Height of a section card's header row.
const CARD_HEADER: f32 = 36.0;
/// Height of a row of the header: the name, Category and buttons.
const HEADER_ROW: f32 = 28.0;
/// Height of the audition key strip.
const AUDITION_HEIGHT: f32 = 52.0;
/// Width of the right column, the whole instrument's settings.
const INSTRUMENT_WIDTH: f32 = 348.0;
/// The instrument column's height, less the LFO section's rows: beside the zone's
/// sections, the least height they share; below them, its own.
const INSTRUMENT_HEIGHT: f32 = 520.0;
/// The LFO section's rows: its first alone, and with the shown LFO's settings while it
/// is on.
const LFO_HEIGHT: f32 = 24.0;
const LFO_ON_HEIGHT: f32 = 100.0;
/// The least height of Waves and the row of Partials, Noise and Envelopes under it. A
/// pane shorter than they and the instrument column need scrolls everything above the
/// audition strip, which stays put.
const MIDDLE_MIN: f32 = 450.0;
/// Height of the row of Partials, Noise and Envelopes.
const ROW_HEIGHT: f32 = 216.0;
/// The least height of Waves.
const WAVES_MIN: f32 = MIDDLE_MIN - ROW_HEIGHT - 8.0;
/// The narrowest the zone's sections get with Partials, Noise and Envelopes side by side,
/// and Waves' keyframes beside Curve, Harmonics and the zoom; narrower, the three go one
/// under another, and the instrument column goes below them rather than beside.
const SECTIONS_MIN: f32 = 770.0;
/// Width of the keyframe strip and the morph envelope, left of the wave editor.
const STRIP_WIDTH: f32 = 296.0;
const THUMB_HEIGHT: f32 = 40.0;
/// A row of the keyframe strip: a thumbnail and its number under it.
const THUMB_ROW: f32 = THUMB_HEIGHT + 20.0;

/// The keyframe strip's slots for `count` keyframes (each, and a tile that adds one, at
/// least 6) and its rows: past 8 slots, two.
fn strip_slots(count: usize) -> (usize, usize) {
    let slots = (count + usize::from(count < MAX_KEYFRAMES)).max(6);
    (slots, if slots > 8 { 2 } else { 1 })
}
/// Heights of the level and pitch lanes and of a row of labelled fields.
const LEVEL_LANE: f32 = 44.0;
const PITCH_LANE: f32 = 52.0;
const FIELDS: f32 = 40.0;
/// Pitch envelope ranges the pitch lane fits itself to, in semitones either way.
const PITCH_RANGES: &[f32] = &[1.0, 2.0, 6.0, 12.0, 24.0, 48.0];
/// The tone filter's graph: its dB range, bottom to top.
const GRAPH_DB: (f32, f32) = (-36.0, 18.0);

/// Why Add keyframe and Duplicate keyframe wait.
const FULL: &str = "A sound has at most 16 keyframes";
const _: () = assert!(MAX_KEYFRAMES == 16, "FULL names the limit");
const AUDITION_HINT: &str = "Press a key to hear the zone being edited · drag along to play others";

/// The sections of the selected zone, each of which folds away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Waves,
    Partials,
    Noise,
    Envelopes,
}

/// The view's own state: what is selected in it, which sections are folded, instrument
/// files being opened or saved and where their dialogs start, and a baker for converting
/// keyframes. None of it is part of the project, so none of it is undone.
pub struct SoundView {
    zone: usize,
    keyframe: usize,
    partial: usize,
    band: usize,
    /// The LFO shown.
    lfo: usize,
    folded: [bool; 4],
    /// Where the file dialogs start: the folder of My instruments, if there is one.
    folder: Option<PathBuf>,
    /// The open file dialog, and where its choice arrives (`None` if cancelled). It runs
    /// on its own thread, so the window keeps drawing meanwhile.
    dialog: Option<(Dialog, Receiver<Option<PathBuf>>)>,
    /// The outcome of the last file operation.
    message: Option<Result<String, String>>,
    baker: Baker,
    /// The key the audition strip sounds while it is pressed.
    sounding: Option<u8>,
    /// Whether the wheel changed a noise band's Q in this frame.
    wheeling: bool,
    /// Whether Pick from Library was pressed in this frame.
    pick: bool,
    /// The file an instrument was saved to in this frame.
    saved: Option<PathBuf>,
    /// Shows file dialogs; tests answer them instead.
    picker: fn(Picking) -> Receiver<Option<PathBuf>>,
}

#[derive(Clone, Copy)]
enum Dialog {
    Open,
    Save,
}

/// What the view did to the instrument in a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Nothing.
    Unchanged,
    /// An edit.
    Edited,
    /// An instrument file opened in its place.
    Opened,
}

/// The track whose instrument the view shows.
pub struct Owner<'a> {
    pub name: &'a str,
    pub colour: Color32,
    /// Each LFO's rate and depth lines' places at the playhead, where its lanes in Arrange
    /// set them: the knobs show them, locked (T25.6).
    pub lfo_lanes: [LfoLanes; MAX_LFOS],
}

/// An LFO's rate and depth lines' places at the playhead, where it has them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LfoLanes {
    pub rate: Option<f32>,
    pub depth: Option<f32>,
}

/// Why an LFO's rate or depth can't be set while a lane in Arrange sets it.
pub const LFO_RATE_AUTOMATED: &str =
    "It follows the track's LFO rate automation in Arrange. Clear it there to set it here.";
pub const LFO_DEPTH_AUTOMATED: &str =
    "It follows the track's LFO depth automation in Arrange. Clear it there to set it here.";

/// What a frame of the view did.
pub struct SoundOutput {
    pub change: Change,
    /// Audition strip presses and releases, in order.
    pub audition: Vec<NoteEvent>,
    /// The velocity they play at: the middle of the velocities where the selected zone
    /// plays alone, outside its crossfades.
    pub velocity: f32,
    /// Whether an edit is under way that the pointer's buttons and the keyboard don't
    /// show: the wheel turning a noise band's Q, which smooth scrolling spreads over many
    /// frames. The app takes it as a gesture, so one turn is one undo step.
    pub gesture: bool,
    /// Pick from Library was pressed: the app shows the Library.
    pub pick: bool,
    /// An instrument file was saved there: the Library reads My instruments again.
    pub saved: Option<PathBuf>,
}

impl Default for SoundView {
    fn default() -> Self {
        Self::new(None)
    }
}

impl SoundView {
    /// The view, its file dialogs starting in `folder` (the folder of My instruments)
    /// if there is one.
    pub fn new(folder: Option<PathBuf>) -> Self {
        Self {
            zone: 0,
            keyframe: 0,
            partial: 0,
            band: 0,
            lfo: 0,
            folded: [false; 4],
            folder,
            dialog: None,
            message: None,
            baker: Baker::new(),
            sounding: None,
            wheeling: false,
            pick: false,
            saved: None,
            picker: file_menu::show_dialog,
        }
    }

    /// Whether an instrument file dialog is open; its file goes to the instrument shown
    /// when the choice arrives.
    pub fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }

    /// Opens the instrument file dialog as Open… does, with the choice to come through the
    /// sender returned rather than from a real dialog.
    #[cfg(test)]
    pub fn hold_open_dialog(&mut self) -> std::sync::mpsc::Sender<Option<PathBuf>> {
        let (send, receive) = std::sync::mpsc::channel();
        self.dialog = Some((Dialog::Open, receive));
        send
    }

    /// Answers file dialogs as a test says, with `file_menu::tests::pick_in_dialog`, rather
    /// than showing them.
    #[cfg(test)]
    pub fn answer_dialogs_in_tests(&mut self) {
        self.picker = file_menu::tests::test_picker;
    }

    /// The zone the view shows.
    #[cfg(test)]
    pub fn zone(&self) -> usize {
        self.zone
    }

    /// Shows `inst`, the instrument of `owner`; `holds` lights the keys other inputs hold
    /// on the audition strip.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        inst: &mut Instrument,
        owner: &Owner<'_>,
        holds: &NoteHolds,
    ) -> SoundOutput {
        let opened = self.finish_dialog(inst);
        self.zone = self.zone.min(inst.zones().len() - 1);
        let body = ui.available_rect_before_wrap();
        ui.allocate_rect(body, Sense::hover());
        let inner = body.shrink(PAD);
        let axis = KeyAxis::new(inst, inner.left() + GUTTER, inner.right());

        // The audition strip stays at the bottom of the pane.
        let audition = Rect::from_min_max(
            pos2(inner.left(), inner.bottom() - AUDITION_HEIGHT),
            inner.max,
        );
        let mut events = Vec::new();
        self.audition(ui, audition, &axis, inst, holds, &mut events);
        tours::spot(ui, Spot::SoundKeys, audition);
        let velocity = audition_velocity(inst, self.zone);

        // Everything above it scrolls when the pane is too short to show it all.
        let view = Rect::from_min_max(body.min, pos2(body.right(), audition.top() - PAD));
        let mut above = ui.new_child(UiBuilder::new().id_salt("sound view").max_rect(view));
        let mut changed = false;
        ScrollArea::vertical()
            .id_salt("sound scroll")
            .auto_shrink(false)
            .show(&mut above, |ui| {
                let width = view.width() - 2.0 * PAD;
                let bar = zone_map::bar_height(ui, width);
                let header = HeaderLayout::new(ui, inst, width);
                let fixed = PAD + header.height + 12.0 + bar + 8.0 + MAP_BLOCK + 12.0;
                let keyframes = inst
                    .zones()
                    .get(self.zone)
                    .map_or(1, |z| z.sound.waves().len());
                let middle = self.middle_min(width, keyframes, self.instrument_height(inst));
                let height = view.height().max(fixed + middle);
                let (content, _) =
                    ui.allocate_exact_size(vec2(view.width(), height), Sense::hover());
                changed = self.content(ui, content, inst, owner, &axis, &header);
            });
        let change = if opened {
            Change::Opened
        } else if changed {
            Change::Edited
        } else {
            Change::Unchanged
        };
        SoundOutput {
            change,
            audition: events,
            velocity,
            gesture: std::mem::take(&mut self.wheeling),
            pick: std::mem::take(&mut self.pick),
            saved: std::mem::take(&mut self.saved),
        }
    }

    /// Everything above the audition strip, laid out in `content`. True if it changed.
    fn content(
        &mut self,
        ui: &mut Ui,
        content: Rect,
        inst: &mut Instrument,
        owner: &Owner<'_>,
        axis: &KeyAxis,
        layout: &HeaderLayout,
    ) -> bool {
        let inner = Rect::from_min_max(
            content.min + vec2(PAD, PAD),
            pos2(content.right() - PAD, content.bottom()),
        );
        let w = inner.width();
        let header = Rect::from_min_size(inner.min, vec2(w, layout.height));
        let mut changed = self.header(ui, header, layout, inst, owner);

        let bar = Rect::from_min_size(
            pos2(inner.left(), header.bottom() + 12.0),
            vec2(w, zone_map::bar_height(ui, w)),
        );
        changed |= zone_bar(ui, bar, inst, &mut self.zone);
        let map = Rect::from_min_size(pos2(inner.left(), bar.bottom() + 8.0), vec2(w, MAP_BLOCK));
        changed |= zone_map::zone_map(ui, map, axis, inst, &mut self.zone, owner.colour);
        self.zone = self.zone.min(inst.zones().len() - 1);

        let middle = Rect::from_min_max(pos2(inner.left(), map.bottom() + 12.0), inner.max);
        let (main, side) = if Self::beside(w) {
            let main = Rect::from_min_max(
                middle.min,
                pos2(middle.right() - INSTRUMENT_WIDTH - PAD, middle.bottom()),
            );
            (
                main,
                Rect::from_min_max(pos2(main.right() + PAD, middle.top()), middle.max),
            )
        } else {
            let main = Rect::from_min_max(
                middle.min,
                pos2(
                    middle.right(),
                    middle.bottom() - self.instrument_height(inst) - 12.0,
                ),
            );
            (
                main,
                Rect::from_min_max(pos2(main.left(), main.bottom() + 12.0), middle.max),
            )
        };
        changed |= self.instrument(ui, side, inst, owner);

        let colour = owner.colour;
        let zone = self.zone;
        let sound = &mut inst.zone_mut(zone).expect("the selected zone").sound;
        let [waves, partials, noise, envelopes] = self.sections(main);
        changed |= self.waves(ui, waves, sound, colour);
        changed |= self.partials(ui, partials, sound, colour);
        changed |= self.noise(ui, noise, sound, colour);
        changed |= self.envelopes(ui, envelopes, sound, colour);
        changed
    }

    /// Whether the instrument column fits beside the zone's sections across `width`, or
    /// goes below them.
    fn beside(width: f32) -> bool {
        width >= SECTIONS_MIN + PAD + INSTRUMENT_WIDTH
    }

    /// Whether Partials, Noise and Envelopes sit side by side across `width`, rather than
    /// one under another.
    fn in_row(width: f32) -> bool {
        width >= SECTIONS_MIN
    }

    /// The height `section` of Partials, Noise and Envelopes needs with the sections
    /// `width` wide: a folded one shrinks to its header, and Partials grows for each row
    /// of fields past the first.
    fn row_height(&self, section: Section, width: f32) -> f32 {
        let card_width = if Self::in_row(width) {
            (width - 16.0) / 3.0
        } else {
            width
        };
        let rows = field_rows(card_width - 2.0 * PAD);
        if self.is_folded(section) {
            CARD_HEADER
        } else if section == Section::Partials {
            ROW_HEIGHT + (rows - 1) as f32 * FIELDS
        } else {
            ROW_HEIGHT
        }
    }

    /// The least height of the zone's sections and the instrument column, `width` wide,
    /// with `keyframes` keyframes in the selected zone and the column `instrument` high.
    fn middle_min(&self, width: f32, keyframes: usize, instrument: f32) -> f32 {
        let beside = Self::beside(width);
        let main = if beside {
            width - INSTRUMENT_WIDTH - PAD
        } else {
            width
        };
        let row = [Section::Partials, Section::Noise, Section::Envelopes];
        let heights = row.map(|s| self.row_height(s, main));
        let below = if Self::in_row(main) {
            8.0 + heights.into_iter().fold(0.0, f32::max)
        } else {
            heights.iter().map(|h| h + 8.0).sum()
        };
        let waves = if self.is_folded(Section::Waves) {
            CARD_HEADER
        } else {
            // A second row of keyframes takes its height from the morph lane.
            WAVES_MIN + (strip_slots(keyframes).1 - 1) as f32 * THUMB_ROW
        };
        if beside {
            instrument.max(waves + below)
        } else {
            waves + below + 12.0 + instrument
        }
    }

    /// Where Waves, Partials, Noise and Envelopes go in `main`: Waves on top, taking the
    /// room the others leave, and under it the others side by side or one under another.
    fn sections(&self, main: Rect) -> [Rect; 4] {
        let row = [Section::Partials, Section::Noise, Section::Envelopes];
        let w = main.width();
        let heights = row.map(|s| self.row_height(s, w));
        let all_folded = row.iter().all(|&s| self.is_folded(s));
        if Self::in_row(w) {
            // A folded section shrinks to its header, and the others take its room.
            let row_height = if all_folded {
                CARD_HEADER
            } else if self.is_folded(Section::Waves) {
                main.height() - CARD_HEADER - 8.0
            } else {
                heights.into_iter().fold(0.0, f32::max)
            };
            let top = main.bottom() - row_height;
            let third = (w - 16.0) / 3.0;
            let cell = |i: f32| {
                Rect::from_min_size(
                    pos2(main.left() + i * (third + 8.0), top),
                    vec2(third, row_height),
                )
            };
            let waves = Rect::from_min_max(main.min, pos2(main.right(), top - 8.0));
            return [waves, cell(0.0), cell(1.0), cell(2.0)];
        }
        let below: f32 = heights.iter().map(|h| h + 8.0).sum();
        let waves_height = if self.is_folded(Section::Waves) {
            CARD_HEADER
        } else {
            main.height() - below
        };
        let waves = Rect::from_min_size(main.min, vec2(w, waves_height));
        let mut top = waves.bottom() + 8.0;
        let [a, b, c] = heights.map(|h| {
            let r = Rect::from_min_size(pos2(main.left(), top), vec2(w, h));
            top = r.bottom() + 8.0;
            r
        });
        [waves, a, b, c]
    }

    /// The instrument column's height for `inst`: taller while the LFO shown is on.
    fn instrument_height(&self, inst: &Instrument) -> f32 {
        let lfo_on = inst.voice.lfos[self.lfo].is_some();
        INSTRUMENT_HEIGHT + if lfo_on { LFO_ON_HEIGHT } else { LFO_HEIGHT }
    }

    fn is_folded(&self, section: Section) -> bool {
        self.folded[section as usize]
    }

    // -----------------------------------------------------------------------------------
    // Header

    /// The instrument's name and category, what it holds, Open… and Save as…, and Pick
    /// from Library, in `rect` as `layout` places them.
    fn header(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        layout: &HeaderLayout,
        inst: &mut Instrument,
        owner: &Owner,
    ) -> bool {
        let p = theme::palette(ui.visuals());
        let row = Rect::from_min_size(rect.min, vec2(rect.width(), HEADER_ROW));
        let y = row.center().y;
        let chip = Rect::from_center_size(pos2(row.left() + 2.0, y), vec2(4.0, 24.0));
        ui.painter().rect_filled(chip, CHIP_RADIUS, owner.colour);

        // The name, edited in place.
        let left = chip.right() + 6.0;
        let field = Rect::from_min_size(pos2(left, y - 12.0), vec2(layout.name_width, 24.0));
        let edit = TextEdit::singleline(&mut inst.name)
            .frame(egui::Frame::NONE.inner_margin(Margin::symmetric(4, 2)))
            .font(theme::heading_font())
            .desired_width(layout.name_width);
        let response = ui.put(field, edit);
        response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Instrument name"));
        let help = "The instrument's name; Save as… offers it as the file name.";
        let mut changed = actions::describe(response, "Name", help, Ok(())).changed();
        let category_left = pos2(field.right() + 6.0, y);
        let category = self.category(ui, category_left, layout.category_width, inst);
        changed |= category.0;
        let named = Rect::from_min_max(field.min, pos2(category.1, field.bottom()));
        tours::spot(ui, Spot::SoundName, named);

        // Pick from Library at the right, then Save as… and Open….
        let idle: Availability = if self.dialog.is_none() {
            Ok(())
        } else {
            Err(DIALOG_OPEN)
        };
        for (action, offset) in layout.buttons {
            let available = if action == Action::PickFromLibrary {
                Ok(())
            } else {
                idle
            };
            if canvas::action_button(ui, rect.min + offset, action, available) {
                match action {
                    Action::PickFromLibrary => self.pick = true,
                    Action::OpenInstrument => self.start_dialog(ui.ctx(), Dialog::Open, &inst.name),
                    _ => self.start_dialog(ui.ctx(), Dialog::Save, &inst.name),
                }
            }
        }
        // The first row's room ends before its buttons.
        let right = (layout.buttons.iter())
            .filter(|(_, offset)| offset.y == 0.0)
            .fold(row.right(), |right, (_, offset)| {
                right.min(row.left() + offset.x - 8.0)
            });

        // What the instrument holds, cut short where the buttons need the room.
        let zones = inst.zones().len();
        let plural = if zones == 1 { "" } else { "s" };
        let caption = format!("{zones} zone{plural} · track {}", owner.name);
        let x = category.1 + 12.0;
        let mut job =
            LayoutJob::simple_singleline(caption, FontId::proportional(theme::TEXT_SIZE), p.muted);
        job.wrap = TextWrapping::truncate_at_width((right - 12.0 - x).max(0.0));
        let galley = ui.painter().layout_job(job);
        let x_end = x + galley.size().x + 12.0;
        ui.painter()
            .galley(pos2(x, y - galley.size().y / 2.0), galley, p.muted);
        let x = x_end;

        // The outcome of the last file operation, where there is room for it.
        let room = Rect::from_min_max(pos2(x, row.top()), pos2(right - 12.0, row.bottom()));
        if let Some(message) = &self.message
            && room.width() > 40.0
        {
            let (text, colour) = match message {
                Ok(done) => (done, p.muted),
                Err(error) => (error, ui.visuals().error_fg_color),
            };
            ui.painter().with_clip_rect(room).text(
                pos2(room.left(), y),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(SMALL_SIZE),
                colour,
            );
            let response = ui.interact(room, Id::unique("sound file message"), Sense::hover());
            response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
        }
        changed
    }

    /// The instrument's category as a chip `width` wide, its left edge centred on
    /// `left_centre`, whose menu sets it. Whether it changed, and the chip's right edge.
    fn category(
        &mut self,
        ui: &mut Ui,
        left_centre: Pos2,
        width: f32,
        inst: &mut Instrument,
    ) -> (bool, f32) {
        let p = theme::palette(ui.visuals());
        let font = FontId::proportional(SMALL_SIZE);
        let name = inst.category.name();
        let rect = Rect::from_min_size(left_centre - vec2(0.0, 10.0), vec2(width, 20.0));
        let response = ui.interact(rect, Id::unique("sound category"), Sense::click());
        response.widget_info(|| {
            let mut info = WidgetInfo::labeled(Role::ComboBox, true, "Category");
            info.current_text_value = Some(name.to_owned());
            info
        });
        let fill = if response.hovered() {
            theme::mix(p.raised, p.text, 0.08)
        } else {
            p.raised
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            CHIP_RADIUS,
            fill,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        painter.text(rect.center(), Align2::CENTER_CENTER, name, font, p.muted);
        let help = "The kind of instrument: the Library lists it under this category.";
        let response = actions::describe(response, "Category", help, Ok(()));
        let mut chosen = None;
        egui::Popup::menu(&response).show(|ui| {
            for category in Category::ALL {
                if ui
                    .selectable_label(inst.category == category, category.name())
                    .clicked()
                {
                    chosen = Some(category);
                    ui.close();
                }
            }
        });
        let changed = chosen.is_some_and(|c| c != inst.category);
        if let Some(category) = chosen {
            inst.category = category;
        }
        (changed, rect.right())
    }

    /// Selects the zone the Piano roll's keys play at middle C ([`starting_zone`]) and the
    /// first keyframe, partial and band, as for an instrument just opened or a track just
    /// selected.
    pub fn select_start(&mut self, inst: &Instrument) {
        self.zone = starting_zone(inst);
        self.keyframe = 0;
        self.partial = 0;
        self.band = 0;
    }

    /// Opens `dialog` on a thread of its own, in the folder of My instruments (made if it
    /// isn't there yet), so a saved instrument joins the Library unless you choose
    /// elsewhere.
    fn start_dialog(&mut self, ctx: &Context, dialog: Dialog, name: &str) {
        let picking = Picking {
            dialog: match dialog {
                Dialog::Open => file_menu::Dialog::Open,
                Dialog::Save => file_menu::Dialog::SaveAs,
            },
            // Without the folder, the dialog starts where the system chooses.
            folder: (self.folder.clone()).filter(|folder| std::fs::create_dir_all(folder).is_ok()),
            file_name: format!("{name}.json"),
            filters: vec![("Instrument".to_owned(), vec![".json"])],
            ctx: ctx.clone(),
        };
        self.dialog = Some((dialog, (self.picker)(picking)));
    }

    /// Opens or saves the file chosen in the dialog, once the choice arrives. Returns
    /// whether `inst` changed.
    fn finish_dialog(&mut self, inst: &mut Instrument) -> bool {
        let Some((dialog, receive)) = &self.dialog else {
            return false;
        };
        let dialog = *dialog;
        let chosen = match receive.try_recv() {
            Ok(chosen) => chosen,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => None,
        };
        self.dialog = None;
        let Some(path) = chosen else { return false };
        let shown = path.display();
        match dialog {
            Dialog::Open => match presets::load(&path) {
                Ok(loaded) => {
                    *inst = loaded;
                    self.select_start(inst);
                    self.message = Some(Ok(format!("Opened {shown}")));
                    true
                }
                Err(e) => {
                    self.message = Some(Err(format!("Could not open {shown}: {e}")));
                    false
                }
            },
            Dialog::Save => {
                // My instruments lists only .json files.
                let path = file_menu::with_extension(path, ".json");
                let shown = path.display();
                self.message = Some(match presets::save(&path, inst) {
                    Ok(()) => {
                        self.saved = Some(path.clone());
                        Ok(format!("Saved {shown}"))
                    }
                    Err(e) => Err(format!("Could not save {shown}: {e}")),
                });
                false
            }
        }
    }

    // -----------------------------------------------------------------------------------
    // Section cards

    /// A section card at `rect` with `title` and a muted `summary` in its header; a
    /// foldable one has a chevron that folds it. Returns the content's rectangle, or
    /// `None` while folded.
    fn card(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        title: &str,
        summary: &str,
        section: Option<Section>,
    ) -> Option<Rect> {
        let p = theme::palette(ui.visuals());
        ui.painter().rect(
            rect,
            PANEL_RADIUS,
            p.panel,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        let y = rect.top() + CARD_HEADER / 2.0;
        let heading = theme::heading_font();
        let title_width = canvas::text_width(ui, title, &heading);
        let x = match section {
            Some(section) => {
                let folded = self.is_folded(section);
                let hit = Rect::from_min_size(
                    pos2(rect.left() + 4.0, rect.top() + 4.0),
                    vec2(INLINE_ICON_SIZE + 14.0 + title_width, CARD_HEADER - 8.0),
                );
                let name = format!("{title} section");
                let response = ui.interact(hit, Id::unique(("fold", title)), Sense::click());
                response.widget_info(|| WidgetInfo::selected(Role::Button, true, !folded, &name));
                let help = "Folds the section away, or opens it again.";
                if actions::describe(response, title, help, Ok(()))
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.folded[section as usize] = !folded;
                }
                let glyph = if self.is_folded(section) {
                    ICON_CHEVRON_RIGHT
                } else {
                    ICON_EXPAND_MORE
                };
                icon(
                    ui.painter(),
                    pos2(rect.left() + 8.0 + INLINE_ICON_SIZE / 2.0, y),
                    glyph,
                    p.muted,
                );
                rect.left() + 8.0 + INLINE_ICON_SIZE + 6.0
            }
            None => rect.left() + PAD,
        };
        let painter = ui.painter();
        painter.text(pos2(x, y), Align2::LEFT_CENTER, title, heading, p.text);
        painter.with_clip_rect(rect).text(
            pos2(x + title_width + 10.0, y + 1.0),
            Align2::LEFT_CENTER,
            summary,
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );
        let folded = section.is_some_and(|s| self.is_folded(s));
        (!folded).then(|| {
            Rect::from_min_max(
                pos2(rect.left() + PAD, rect.top() + CARD_HEADER),
                pos2(rect.right() - PAD, rect.bottom() - PAD),
            )
        })
    }

    // -----------------------------------------------------------------------------------
    // The selected zone

    /// Waves (design §2.9): the keyframe strip, the morph envelope, and the selected
    /// keyframe's editor with its Curve or Harmonics choice, which converts it.
    fn waves(&mut self, ui: &mut Ui, rect: Rect, sound: &mut Sound, colour: Color32) -> bool {
        let p = theme::palette(ui.visuals());
        self.keyframe = self.keyframe.min(sound.waves().len() - 1);
        let count = sound.waves().len();
        let summary = if count == 1 {
            "1 keyframe".to_owned()
        } else {
            let end = sound.morph.curve().points().last().map_or(0.0, |p| p.x);
            format!("{count} keyframes · morph over {end:.1} s")
        };
        let mut changed = false;
        let header_right = pos2(rect.right() - PAD, rect.top() + CARD_HEADER / 2.0);
        let Some(content) = self.card(ui, rect, "Waves", &summary, Some(Section::Waves)) else {
            return tone_level(ui, header_right, sound);
        };
        changed |= tone_level(ui, header_right, sound);
        let strip_width = STRIP_WIDTH.min(content.width() * 0.4);
        let strip = Rect::from_min_size(content.min, vec2(strip_width, content.height()));
        let editor = Rect::from_min_max(pos2(strip.right() + 16.0, content.top()), content.max);

        // Keyframe thumbnails, and a tile to add one.
        let painter = ui.painter();
        painter.text(
            strip.left_top(),
            Align2::LEFT_TOP,
            "Keyframes",
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );
        // Past 8 slots, the thumbnails take two rows.
        let (slots, rows) = strip_slots(count);
        let per_row = slots.div_ceil(rows);
        let thumb_w = (strip_width - 6.0 * (per_row - 1) as f32) / per_row as f32;
        let top = strip.top() + 18.0;
        let thumb = |k: usize| {
            Rect::from_min_size(
                pos2(
                    strip.left() + (k % per_row) as f32 * (thumb_w + 6.0),
                    top + (k / per_row) as f32 * THUMB_ROW,
                ),
                vec2(thumb_w, THUMB_HEIGHT),
            )
        };
        let mut command = None;
        for k in 0..count {
            let r = thumb(k);
            if let Some(c) = self.thumbnail(ui, r, sound, k, colour) {
                command = Some(c);
            }
        }
        if count < MAX_KEYFRAMES && add_tile(ui, thumb(count)) {
            command = Some(KeyframeCommand::Add);
        }
        let tiles = Rect::from_min_max(
            pos2(strip.left(), top),
            pos2(strip.right(), top + rows as f32 * THUMB_ROW),
        );
        tours::spot(ui, Spot::Keyframes, tiles);
        if let Some(command) = command {
            changed |= self.keyframe_command(sound, command);
        }

        // The morph envelope: which keyframe sounds, over time.
        let morph_top = top + rows as f32 * THUMB_ROW + 6.0;
        ui.painter().text(
            pos2(strip.left(), morph_top),
            Align2::LEFT_TOP,
            "Morph",
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );
        let morph = Rect::from_min_max(pos2(strip.left(), morph_top + 18.0), strip.max);
        tours::spot(ui, Spot::Morph, morph);
        let lines = (0..count)
            .map(|k| YLine {
                y: if count > 1 {
                    k as f32 / (count - 1) as f32
                } else {
                    0.0
                },
                label: (k + 1).to_string(),
                highlight: k == self.keyframe,
            })
            .collect();
        changed |= in_rect(ui, morph, "morph", |ui| {
            CurveEditor::envelope("morph", &mut sound.morph, Domain::MORPH)
                .colour(colour)
                .fill()
                .y_lines(lines)
                .x_labels(XLabels::Ends)
                .inset(Margin {
                    left: 22,
                    top: 10,
                    right: 10,
                    bottom: 22,
                })
                .zoom(Id::unique("sound morph zoom"))
                .height(morph.height())
                .label("Morph envelope")
                .show(ui)
                .changed()
        });

        changed |= self.wave_editor(ui, editor, sound, colour);
        changed
    }

    /// One keyframe's thumbnail: click to show it, right-click for its menu.
    fn thumbnail(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        sound: &Sound,
        k: usize,
        colour: Color32,
    ) -> Option<KeyframeCommand> {
        let p = theme::palette(ui.visuals());
        let selected = k == self.keyframe;
        let name = format!("Keyframe {}", k + 1);
        let response = ui.interact(rect, Id::unique(("keyframe", k)), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, &name));
        let help = "Shows this keyframe in the wave editor; right-click for its shapes, to \
                    duplicate or to delete it.";
        let response = actions::describe(response, &name, help, Ok(()));
        if response.clicked() {
            self.keyframe = k;
        }
        let painter = ui.painter();
        painter.rect(
            rect,
            CHIP_RADIUS,
            if selected {
                canvas::soft_bg(&p, p.accent, 0.14)
            } else {
                p.background
            },
            if selected {
                Stroke::new(2.0, p.accent)
            } else {
                Stroke::new(1.0, p.border)
            },
            StrokeKind::Inside,
        );
        let inner = rect.shrink2(vec2(4.0, 7.0));
        let points: Vec<Pos2> = cycle(&sound.waves()[k])
            .into_iter()
            .map(|(t, v)| {
                pos2(
                    inner.left() + t * inner.width(),
                    inner.center().y - v * inner.height() / 2.0,
                )
            })
            .collect();
        painter.add(Shape::line(
            points,
            Stroke::new(1.2, if selected { p.accent } else { colour }),
        ));
        painter.text(
            pos2(rect.center().x, rect.bottom() + 9.0),
            Align2::CENTER_CENTER,
            (k + 1).to_string(),
            theme::number_font(),
            if selected { p.text } else { p.muted },
        );

        let count = sound.waves().len();
        let mut command = None;
        response.context_menu(|ui| {
            for shape in WaveShape::ALL {
                if actions::menu_item(ui, Action::Shape(shape), Ok(())) {
                    command = Some(KeyframeCommand::Shape(k, shape));
                    ui.close();
                }
            }
            ui.separator();
            if actions::menu_item(ui, Action::DuplicateKeyframe, room(count)) {
                command = Some(KeyframeCommand::Duplicate(k));
                ui.close();
            }
            let last: Availability = if count > 1 {
                Ok(())
            } else {
                Err("A sound keeps at least one keyframe")
            };
            if actions::menu_item(ui, Action::DeleteKeyframe, last) {
                command = Some(KeyframeCommand::Delete(k));
                ui.close();
            }
        });
        command
    }

    /// Carries out a keyframe command; true if the sound changed.
    fn keyframe_command(&mut self, sound: &mut Sound, command: KeyframeCommand) -> bool {
        match command {
            KeyframeCommand::Add => match sound.push_wave(Curve::sine()) {
                Some(k) => {
                    self.keyframe = k;
                    true
                }
                None => false,
            },
            KeyframeCommand::Duplicate(k) => match sound.duplicate_wave(k) {
                Some(copy) => {
                    self.keyframe = copy;
                    true
                }
                None => false,
            },
            KeyframeCommand::Delete(k) => {
                let removed = sound.remove_wave(k);
                self.keyframe = self.keyframe.min(sound.waves().len() - 1);
                removed
            }
            KeyframeCommand::Shape(k, shape) => {
                self.keyframe = k;
                let wave = sound.wave_mut(k).expect("an existing keyframe");
                let new = Wave::Curve(shape_curve(shape));
                let changed = *wave != new;
                *wave = new;
                changed
            }
        }
    }

    /// The selected keyframe's editor: Curve or Harmonics, the zoom, and the editor.
    fn wave_editor(&mut self, ui: &mut Ui, rect: Rect, sound: &mut Sound, colour: Color32) -> bool {
        let k = self.keyframe;
        let mut changed = false;
        let wave = sound
            .wave_mut(k)
            .expect("the keyframe index is kept in range");
        let harmonics = matches!(wave, Wave::Harmonics(_));
        let width = rect.width().min(220.0);
        let bar = Rect::from_min_size(rect.min, vec2(width, CONTROL_HEIGHT + 4.0));
        let items = [
            (
                Some(ICON_SHOW_CHART),
                "Curve",
                Action::ConvertToCurve.label(),
            ),
            (
                Some(ICON_BAR_CHART),
                "Harmonics",
                Action::ConvertToHarmonics.label(),
            ),
        ];
        let responses = canvas::segments(
            ui,
            bar,
            Id::unique("wave kind"),
            &items,
            usize::from(harmonics),
        );
        for (i, response) in responses.into_iter().enumerate() {
            let action = if i == 0 {
                Action::ConvertToCurve
            } else {
                Action::ConvertToHarmonics
            };
            if actions::tooltip(response, action, Ok(())).clicked() {
                match wave {
                    Wave::Harmonics(h) if i == 0 => {
                        *wave = self.baker.harmonics_to_curve(h).into();
                        changed = true;
                    }
                    Wave::Curve(c) if i == 1 => {
                        *wave = self.baker.curve_to_harmonics(c).into();
                        changed = true;
                    }
                    _ => {}
                }
            }
        }
        let zoom = Id::unique(if matches!(wave, Wave::Harmonics(_)) {
            "sound harmonics zoom"
        } else {
            "sound wave zoom"
        });
        // Beside Curve and Harmonics, or under them where they would meet.
        let beside = bar.right() + 8.0 + curve_editor::zoom_controls_width(ui) <= rect.right();
        let zoom_top = if beside {
            rect.top()
        } else {
            rect.top() + 36.0
        };
        curve_editor::zoom_controls(ui, pos2(rect.right(), zoom_top), zoom);

        let area = Rect::from_min_max(pos2(rect.left(), zoom_top + 36.0), rect.max);
        tours::spot(ui, Spot::Wave, area);
        if matches!(wave, Wave::Harmonics(_)) {
            tours::spot(ui, Spot::Harmonics, area);
        }
        changed |= in_rect(ui, area, "wave", |ui| match wave {
            Wave::Curve(curve) => {
                let points = curve.points().len();
                CurveEditor::new(("wave", k), curve, Domain::WAVE)
                    .wave()
                    .colour(colour)
                    .fill()
                    .corner_label(format!("Keyframe {} · {points} points", k + 1))
                    .corner_hint("Ctrl+wheel zooms · Fit shows all")
                    .x_labels(XLabels::Quarters)
                    .inset(Margin {
                        left: 12,
                        top: 28,
                        right: 12,
                        bottom: 24,
                    })
                    .zoom(zoom)
                    .height(area.height())
                    .label(format!("Wave keyframe {}", k + 1))
                    .show(ui)
                    .changed()
            }
            // One view along the harmonics for every keyframe, to compare them.
            Wave::Harmonics(harmonics) => HarmonicBars::new("harmonics", harmonics)
                .colour(colour)
                .zoom(zoom)
                .height(area.height())
                .label(format!("Harmonics keyframe {}", k + 1))
                .show(ui)
                .changed(),
        });
        changed
    }

    /// Partials (design §2.9): overtones at their own ratios as bars over the harmonic
    /// grid, their level envelope, and the selected one's fields.
    fn partials(&mut self, ui: &mut Ui, rect: Rect, sound: &mut Sound, colour: Color32) -> bool {
        tours::spot(ui, Spot::Partials, rect);
        let overtones = sound.partials.as_ref().map(|partials| {
            let n = partials.partials().len();
            if n == 1 {
                "1 overtone".to_owned()
            } else {
                format!("{n} overtones")
            }
        });
        // A cymbal's tones come from its recording and play with the partials; they
        // can't be edited, so they are only counted here.
        let tones = (sound.tones.as_ref()).map(|tones| format!("{} tones", tones.count()));
        let summary = match (overtones, tones) {
            (Some(overtones), Some(tones)) => format!("{overtones} and {tones}"),
            (Some(only), None) | (None, Some(only)) => only,
            (None, None) => "Off".to_owned(),
        };
        let mut changed = section_switch(
            ui,
            rect,
            "Partials",
            "Adds overtones at their own ratios, each dying away at its own speed, as struck \
             strings and drums have. Off removes them.",
            &mut sound.partials,
            default_partials,
        );
        let Some(content) = self.card(ui, rect, "Partials", &summary, Some(Section::Partials))
        else {
            return changed;
        };
        let fields_height = FIELDS * field_rows(content.width()) as f32;
        let fields = Rect::from_min_max(
            pos2(content.left(), content.bottom() - fields_height),
            content.max,
        );
        let lane_bottom = fields.top() - 8.0;
        let lane = Rect::from_min_max(
            pos2(content.left(), lane_bottom - LEVEL_LANE),
            pos2(content.right(), lane_bottom),
        );
        let plot_bottom = if sound.partials.is_some() {
            lane.top() - 8.0
        } else {
            lane_bottom
        };
        let plot = Rect::from_min_max(content.min, pos2(content.right(), plot_bottom));
        changed |= partials_plot(ui, plot, &mut sound.partials, &mut self.partial, colour);
        if sound.partials.is_none() {
            let hint = "Partials are off. Double-click here to add one, or switch Partials on.";
            empty_hint(ui, plot, hint, None);
        }
        if let Some(partials) = &mut sound.partials {
            changed |= level_lane(ui, lane, "partials level", &mut partials.level, colour);
        }
        changed |= partial_fields(ui, fields, &mut sound.partials, self.partial);
        changed
    }

    /// Noise (design §2.9): up to eight filter bands over the noise's spectrum, the noise
    /// level envelope, the selected band's own level envelope if it has one, and whether
    /// the amp scales the noise.
    fn noise(&mut self, ui: &mut Ui, rect: Rect, sound: &mut Sound, colour: Color32) -> bool {
        tours::spot(ui, Spot::Noise, rect);
        let summary = match &sound.noise {
            Some(noise) => {
                let n = noise.bands().len();
                if n == 1 {
                    "1 band".to_owned()
                } else {
                    format!("{n} bands")
                }
            }
            None => "Off".to_owned(),
        };
        let mut changed = section_switch(
            ui,
            rect,
            "Noise",
            "Adds filtered noise to the sound, for breath, bow or hiss. Off removes it.",
            &mut sound.noise,
            default_noise,
        );
        let Some(content) = self.card(ui, rect, "Noise", &summary, Some(Section::Noise)) else {
            return changed;
        };
        let lane = Rect::from_min_max(
            pos2(content.left(), content.bottom() - LEVEL_LANE),
            content.max,
        );
        // The selected band's own level, if it has one, in a lane over the noise's.
        let own_level = (sound.noise.as_ref())
            .and_then(|n| n.bands().get(self.band))
            .is_some_and(|b| b.level.is_some());
        let band_lane = lane.translate(vec2(0.0, -LEVEL_LANE - 4.0));
        let top_lane = if own_level { band_lane } else { lane };
        let switch_y = top_lane.top() - 8.0 - CONTROL_HEIGHT / 2.0;
        let plot_bottom = if sound.noise.is_some() {
            switch_y - CONTROL_HEIGHT / 2.0 - 8.0
        } else {
            content.bottom()
        };
        let plot = Rect::from_min_max(content.min, pos2(content.right(), plot_bottom));
        let out = noise_plot(ui, plot, &mut sound.noise, &mut self.band, colour);
        changed |= out.changed;
        self.wheeling |= out.wheeling;
        if sound.noise.is_none() {
            let hint = "Noise is off. Double-click here to add a band, or switch Noise on.";
            empty_hint(ui, plot, hint, None);
        }
        if let Some(noise) = &mut sound.noise {
            let label = "Follows amp";
            let font = FontId::proportional(theme::TEXT_SIZE);
            let p = theme::palette(ui.visuals());
            let x = content.left();
            ui.painter().text(
                pos2(x, switch_y),
                Align2::LEFT_CENTER,
                label,
                font.clone(),
                p.muted,
            );
            let x = x + canvas::text_width(ui, label, &font) + 8.0;
            let help = "On, the amp envelope scales the noise with the tone. Off, the noise \
                        plays at its own level, for a pick's, bow's or hammer's noise louder \
                        than the tone at the attack.";
            changed |= canvas::switch(
                ui,
                pos2(x + 14.0, switch_y),
                Id::unique("noise follows amp"),
                &mut noise.follows_amp,
                label,
                help,
            );
            changed |= level_lane(ui, lane, "noise level", &mut noise.level, colour);
            let band = self.band;
            if let Some(level) = (noise.bands_mut().get_mut(band))
                .and_then(|b| b.level.as_mut())
                .filter(|_| own_level)
            {
                let which = format!("noise band {} level", band + 1);
                changed |= level_lane(ui, band_lane, &which, level, colour);
            }
        }
        changed
    }

    /// Envelopes (design §2.9): amp, the keyframes' own level while it is on, and pitch;
    /// and the zone's boost above its amp.
    fn envelopes(&mut self, ui: &mut Ui, rect: Rect, sound: &mut Sound, colour: Color32) -> bool {
        let header_right = pos2(rect.right() - PAD, rect.top() + CARD_HEADER / 2.0);
        let Some(content) = self.card(ui, rect, "Envelopes", "", Some(Section::Envelopes)) else {
            return keyframes_level(ui, header_right, sound);
        };
        let mut changed = keyframes_level(ui, header_right, sound);
        let pitch = Rect::from_min_max(
            pos2(content.left(), content.bottom() - PITCH_LANE),
            content.max,
        );
        let keys = Rect::from_min_max(
            pos2(content.left(), pitch.top() - 8.0 - LEVEL_LANE),
            pos2(content.right(), pitch.top() - 8.0),
        );
        let amp_bottom = if sound.tone_level.is_some() {
            keys.top() - 8.0
        } else {
            pitch.top() - 8.0
        };
        let amp = Rect::from_min_max(content.min, pos2(content.right(), amp_bottom));
        tours::spot(ui, Spot::AmpEnvelope, amp);
        changed |= in_rect(ui, amp, "amp", |ui| {
            CurveEditor::envelope("amp", &mut sound.amp, Domain::LEVEL)
                .colour(colour)
                .fill()
                .corner_label("Amp")
                .inset(Margin {
                    left: 10,
                    top: 24,
                    right: 10,
                    bottom: 8,
                })
                .zoom(Id::unique("sound amp zoom"))
                .height(amp.height())
                .label("Amp envelope")
                .show(ui)
                .changed()
        });
        changed |= boost(ui, pos2(amp.right() - 4.0, amp.top() + 12.0), sound);
        if let Some(level) = &mut sound.tone_level {
            changed |= in_rect(ui, keys, "keyframes level", |ui| {
                CurveEditor::envelope("keyframes level", level, Domain::LEVEL)
                    .colour(colour)
                    .fill()
                    .corner_label("Keyframes")
                    .inset(Margin {
                        left: 48,
                        top: 8,
                        right: 8,
                        bottom: 6,
                    })
                    .zoom(Id::unique("sound keyframes level zoom"))
                    .height(keys.height())
                    .label("Keyframes level envelope")
                    .show(ui)
                    .changed()
            });
        }
        tours::spot(ui, Spot::PitchEnvelope, pitch);
        changed |= in_rect(ui, pitch, "pitch", |ui| {
            CurveEditor::envelope("pitch", &mut sound.pitch, Domain::PITCH)
                .colour(colour)
                .corner_label("Pitch")
                .zero_line(Some("0 st".to_owned()))
                .fit_y(PITCH_RANGES, "st")
                .snap_y(1.0)
                .inset(Margin {
                    left: 48,
                    top: 8,
                    right: 10,
                    bottom: 8,
                })
                .zoom(Id::unique("sound pitch zoom"))
                .height(pitch.height())
                .label("Pitch envelope")
                .show(ui)
                .changed()
        });
        changed
    }

    // -----------------------------------------------------------------------------------
    // The whole instrument

    /// The whole instrument (design §2.9): tone filter, voice, LFOs and gain.
    fn instrument(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        inst: &mut Instrument,
        owner: &Owner<'_>,
    ) -> bool {
        let colour = owner.colour;
        let p = theme::palette(ui.visuals());
        let Some(content) = self.card(ui, rect, "Instrument", "All zones", None) else {
            return false;
        };
        let mut changed = false;
        let mut y = content.top();
        let sub = |ui: &Ui, y: f32, text: &str| {
            ui.painter().text(
                pos2(content.left(), y),
                Align2::LEFT_CENTER,
                text,
                FontId::proportional(theme::TEXT_SIZE),
                p.text,
            );
        };

        // Tone filter.
        sub(ui, y + 12.0, "Tone filter");
        let switch_row = Rect::from_min_size(pos2(content.left(), y), vec2(content.width(), 24.0));
        let mut on = inst.filter.is_some();
        let help = "Shapes the keyframes and partials of every zone; the noise has its own \
                    bands. Off, the tone passes as it is.";
        if canvas::switch(
            ui,
            pos2(content.right() - 14.0, y + 12.0),
            Id::unique("tone filter on"),
            &mut on,
            "Tone filter",
            help,
        ) {
            inst.filter = on.then(default_filter);
            changed = true;
        }
        y += 32.0;
        let mut shown = inst.filter.clone().unwrap_or_else(default_filter);
        let filter_rows = Rect::from_min_max(
            pos2(content.left(), y),
            pos2(content.right(), y + 32.0 + 68.0 + 16.0 + 64.0),
        );
        tours::spot(ui, Spot::ToneFilter, switch_row.union(filter_rows));
        let mut rows = ui.new_child(
            UiBuilder::new()
                .id_salt("tone filter")
                .max_rect(filter_rows),
        );
        if !on {
            rows.disable();
            rows.set_opacity(0.45);
        }
        tone_filter(&mut rows, filter_rows, &mut shown, colour);
        if on && inst.filter.as_ref() != Some(&shown) {
            inst.filter = Some(shown);
            changed = true;
        }
        y = filter_rows.bottom() + 12.0;
        rule(ui, &p, content, y);
        y += 12.0;

        // Voice.
        let voice_top = y;
        sub(ui, y + 12.0, "Voice");
        let voice = &mut inst.voice;
        let seg = Rect::from_min_size(pos2(content.right() - 96.0, y), vec2(96.0, CONTROL_HEIGHT));
        let names: Vec<(String, String)> = (1..=MAX_UNISON)
            .map(|n| (n.to_string(), format!("Unison {n}")))
            .collect();
        let items: Vec<_> = names
            .iter()
            .map(|(text, name)| (None, text.as_str(), name.as_str()))
            .collect();
        let responses = canvas::segments(
            ui,
            seg,
            Id::unique("unison"),
            &items,
            usize::from(voice.unison - 1),
        );
        for (copies, response) in (1..).zip(responses) {
            let help = "How many copies of the keyframes each note plays, detuned and spread \
                        apart; partials and noise play once. With Detune at 0 they play as \
                        one.";
            if actions::describe(response, &format!("Unison {copies}"), help, Ok(())).clicked()
                && voice.unison != copies
            {
                voice.unison = copies;
                changed = true;
            }
        }
        ui.painter().text(
            pos2(seg.left() - 8.0, y + 12.0),
            Align2::RIGHT_CENTER,
            "Unison",
            FontId::proportional(theme::TEXT_SIZE),
            p.muted,
        );
        // The knobs' arcs 12 px under Unison, as a section's rows sit under its rule.
        y += 24.0 + 12.0;
        let step = content.width() / 5.0;
        let centre = |i: f32| pos2(content.left() + step * (i + 0.5), y + 16.0);
        let knobs = [
            Knob::new(
                &mut voice.detune_cents,
                Travel::linear(DETUNE_CENTS_RANGE, 0.0),
                "Detune",
                cents,
                "How far apart the unison copies are tuned. At 0 a note plays one copy.",
            ),
            Knob::new(
                &mut voice.spread,
                Travel::linear(0.0..=1.0, 0.0),
                "Spread",
                percent,
                "How far the unison copies sit either side of the voice's place.",
            ),
            Knob::new(
                &mut voice.key_pan,
                Travel::linear(-1.0..=1.0, 0.0),
                "Key pan",
                signed_percent,
                "Places each note by its key: low keys left and high keys right, or the other \
                 way round below 0.",
            )
            .bipolar(),
            Knob::new(
                &mut voice.velocity_curve,
                // Linear, since a log travel can't reach 0, the organ's curve.
                Travel::linear(VELOCITY_CURVE_RANGE, 1.0),
                "Vel curve",
                two_decimals,
                "How a note's level follows its velocity: 1 is even, above 1 soft notes are \
                 quieter, and at 0 every note plays at full level.",
            ),
            Knob::new(
                &mut voice.variation,
                Travel::linear(0.0..=1.0, 0.0),
                "Variation",
                percent,
                "How far each note's level, pitch and brightness move at random, so repeated \
                 notes don't sound mechanical.",
            ),
        ];
        for (i, knob) in knobs.into_iter().enumerate() {
            let id = Id::unique(("voice knob", i));
            changed |= knob.show(ui, centre(i as f32), id).changed();
        }
        y += 64.0 + 12.0;
        // Legato and its glide, and the attack, under the first three knobs.
        let centre = |i: f32| pos2(content.left() + step * (i + 0.5), y + 16.0);
        let help = "One note at a time: a note that starts where the last one ends, or while \
                    it sounds, carries it on with no new attack, gliding to its pitch. The \
                    same key again starts afresh.";
        changed |= canvas::switch(
            ui,
            centre(0.0),
            Id::unique("legato"),
            &mut voice.legato,
            "Legato",
            help,
        );
        for (text, dy, font, colour) in [
            (
                "Legato",
                10.0,
                FontId::proportional(theme::SMALL_SIZE),
                p.muted,
            ),
            (
                if voice.legato { "On" } else { "Off" },
                24.0,
                theme::number_font(),
                p.text,
            ),
        ] {
            let at = centre(0.0) + vec2(0.0, RADIUS + dy);
            ui.painter()
                .text(at, Align2::CENTER_CENTER, text, font, colour);
        }
        let mut glide = ui.new_child(UiBuilder::new().id_salt("glide"));
        if !voice.legato {
            glide.disable();
            glide.set_opacity(0.45);
        }
        let knob = Knob::new(
            &mut voice.glide,
            Travel::linear(GLIDE_RANGE, DEFAULT_GLIDE),
            "Glide",
            millis,
            "How long a legato note takes to slide to its pitch. At 0 it moves at once.",
        );
        let knob = knob.why_disabled("Switch Legato on to glide from note to note.");
        changed |= knob
            .show(&mut glide, centre(1.0), Id::unique("glide"))
            .changed();
        let knob = Knob::new(
            &mut voice.attack,
            Travel::linear(ATTACK_RANGE, 0.0),
            "Attack",
            millis,
            "How long a note takes to swell in at full velocity, five times as long at the \
             softest; each zone's onset plays that quickly, never slower than recorded. At 0 \
             notes start as recorded.",
        );
        changed |= knob.show(ui, centre(2.0), Id::unique("attack")).changed();
        y += 64.0 + 12.0;
        let voice_rows = Rect::from_x_y_ranges(content.x_range(), voice_top..=y);
        tours::spot(ui, Spot::Voice, voice_rows);
        rule(ui, &p, content, y);
        y += 12.0;

        changed |= self.lfos(ui, content, y, &mut inst.voice.lfos, &owner.lfo_lanes);

        // Gain, at the bottom, 12 px under the LFO's rows.
        changed |= gain_row(ui, content, &mut inst.gain);
        changed
    }

    /// The LFOs, from `top` across `content`: which one is shown and whether it is on, and
    /// while it is, its target, its shape, and its rate, depth and fade-in, the rate in Hz
    /// or as a note value, and whether each note starts it or it follows the beat. True if
    /// one changed.
    fn lfos(
        &mut self,
        ui: &mut Ui,
        content: Rect,
        top: f32,
        lfos: &mut [Option<Lfo>; MAX_LFOS],
        lanes: &[LfoLanes; MAX_LFOS],
    ) -> bool {
        let lanes = lanes[self.lfo];
        let p = theme::palette(ui.visuals());
        let mut changed = false;
        let mut y = top;
        let font = FontId::proportional(theme::TEXT_SIZE);
        ui.painter().text(
            pos2(content.left(), y + 12.0),
            Align2::LEFT_CENTER,
            "LFO",
            font.clone(),
            p.text,
        );
        let x = content.left() + canvas::text_width(ui, "LFO", &font) + 12.0;
        let seg = Rect::from_min_size(pos2(x, y), vec2(64.0, CONTROL_HEIGHT));
        let items = [(None, "1", "LFO 1"), (None, "2", "LFO 2")];
        let responses = canvas::segments(ui, seg, Id::unique("lfo shown"), &items, self.lfo);
        for (i, response) in responses.into_iter().enumerate() {
            // A dot marks an LFO that is on.
            if lfos[i].is_some() {
                let r = response.rect;
                ui.painter()
                    .circle_filled(pos2(r.right() - 7.0, r.top() + 7.0), 2.5, p.accent);
            }
            let help = "Which of the instrument's two LFOs to show. Each moves the pitch, \
                        volume, tone filter or pan of every note, over and over.";
            if actions::describe(response, &format!("LFO {}", i + 1), help, Ok(())).clicked() {
                self.lfo = i;
            }
        }
        let lfo = &mut lfos[self.lfo];
        let mut on = lfo.is_some();
        let help = "Switches the LFO shown on or off. Off, it moves nothing.";
        if canvas::switch(
            ui,
            pos2(content.right() - 14.0, y + 12.0),
            Id::unique("lfo on"),
            &mut on,
            "LFO on",
            help,
        ) {
            *lfo = on.then(Lfo::default);
            changed = true;
        }
        // Off, it has nothing to set; the column grows to show its settings once on.
        let Some(mut shown) = *lfo else {
            return changed;
        };
        // Its target and shape as menus between the LFOs and the switch.
        let x = seg.right() + 8.0;
        let width = ((content.right() - 36.0 - x - 8.0) / 2.0).min(120.0);
        let menu = |i: f32| {
            Rect::from_min_size(pos2(x + i * (width + 8.0), y), vec2(width, CONTROL_HEIGHT))
        };
        let target = shown.target;
        lfo_menu(
            ui,
            menu(0.0),
            "LFO target",
            "What it moves: the pitch in cents (vibrato), the volume in dB (tremolo), the tone \
             filter's cutoff in octaves, which needs the tone filter on, or each note's place \
             (auto-pan).",
            &[
                (LfoTarget::Pitch, "Pitch"),
                (LfoTarget::Volume, "Volume"),
                (LfoTarget::Filter, "Filter"),
                (LfoTarget::Pan, "Pan"),
            ],
            &mut shown.target,
        );
        if shown.target != target {
            shown.depth = shown.target.default_depth();
        }
        lfo_menu(
            ui,
            menu(1.0),
            "LFO shape",
            "Its cycle: a sine's smooth swing, a triangle's even sweeps, a square's jumps, a \
             saw's sweep up and drop, or a random value held through each cycle.",
            &[
                (LfoShape::Sine, "Sine"),
                (LfoShape::Triangle, "Triangle"),
                (LfoShape::Square, "Square"),
                (LfoShape::Saw, "Saw"),
                (LfoShape::Random, "Random"),
            ],
            &mut shown.shape,
        );
        y += CONTROL_HEIGHT + 12.0;

        // Rate, depth and fade-in; the rate's unit and the phase under the last two
        // columns.
        let step = content.width() / 5.0;
        let centre = |i: f32| pos2(content.left() + step * (i + 0.5), y + 16.0);
        // While a lane sets them, the rate and depth show its value at the playhead, locked.
        let mut locked = ui.new_child(UiBuilder::new().id_salt("lfo rate lock"));
        let mut rate = lanes
            .rate
            .map_or(shown.rate, |place| lfo::rate_at(place, shown.rate));
        if lanes.rate.is_some() {
            locked.disable();
        }
        let why_rate = lanes.rate.map_or(Ok(()), |_| Err(LFO_RATE_AUTOMATED));
        match &mut rate {
            LfoRate::Hz(hz) => {
                let knob = Knob::new(
                    hz,
                    Travel::log(LFO_HZ_RANGE, 5.0),
                    "Rate",
                    lfo_hz,
                    "How many times a second it cycles.",
                );
                knob.name("LFO rate").why_disabled(LFO_RATE_AUTOMATED).show(
                    &mut locked,
                    centre(0.0),
                    Id::unique("lfo rate"),
                );
            }
            LfoRate::Note(value) => note_value(&mut locked, centre(0.0), step, value, why_rate),
        }
        if lanes.rate.is_none() {
            shown.rate = rate;
        }
        let (depth_text, readout): (_, fn(f32) -> String) = match shown.target {
            LfoTarget::Pitch => ("How far it moves the pitch either way.", cents),
            LfoTarget::Volume => ("How far it dips the volume.", lfo_db),
            LfoTarget::Filter => ("How far it moves the cutoff either way.", octaves),
            LfoTarget::Pan => ("How far it moves each note either way.", percent),
        };
        let travel = Travel::linear(shown.target.depth_range(), shown.target.default_depth());
        let mut locked = ui.new_child(UiBuilder::new().id_salt("lfo depth lock"));
        let mut depth = lanes
            .depth
            .map_or(shown.depth, |p| lfo::depth_at(p, shown.target));
        if lanes.depth.is_some() {
            locked.disable();
        }
        let knob = Knob::new(&mut depth, travel, "Depth", readout, depth_text);
        knob.name("LFO depth")
            .why_disabled(LFO_DEPTH_AUTOMATED)
            .show(&mut locked, centre(1.0), Id::unique("lfo depth"));
        if lanes.depth.is_none() {
            shown.depth = depth;
        }
        let knob = Knob::new(
            &mut shown.fade_in,
            Travel::linear(LFO_FADE_RANGE, 0.0),
            "Fade in",
            seconds,
            "How long it takes from each note's start to reach its depth. At 0 it starts at \
             once.",
        );
        knob.show(ui, centre(2.0), Id::unique("lfo fade in"));

        let right = Rect::from_min_size(
            pos2(content.left() + 3.0 * step + 4.0, y),
            vec2(2.0 * step - 4.0, CONTROL_HEIGHT),
        );
        let in_hz = matches!(shown.rate, LfoRate::Hz(_));
        let items = [
            (None, "Hz", "LFO rate in Hz"),
            (None, "Tempo", "LFO rate as a note value"),
        ];
        let responses = canvas::segments(
            ui,
            right,
            Id::unique("lfo rate unit"),
            &items,
            usize::from(!in_hz),
        );
        let helps = [
            "The rate is a number of cycles a second, whatever the tempo.",
            "The rate follows the song's tempo: one cycle each note value.",
        ];
        for ((response, help), hz) in responses.into_iter().zip(helps).zip([true, false]) {
            if actions::describe(response, if hz { "Hz" } else { "Tempo" }, help, Ok(())).clicked()
                && in_hz != hz
            {
                shown.rate = if hz {
                    LfoRate::Hz(5.0)
                } else {
                    LfoRate::Note(0.25)
                };
            }
        }
        let below = right.translate(vec2(0.0, CONTROL_HEIGHT + 8.0));
        let items = [
            (None, "Per note", "LFO starts with each note"),
            (None, "On beat", "LFO follows the beat"),
        ];
        let beat = shown.sync == LfoSync::Beat;
        let responses =
            canvas::segments(ui, below, Id::unique("lfo sync"), &items, usize::from(beat));
        let helps = [
            "Each note starts its own LFO, from the start of a cycle.",
            "Every note follows the song's position, so they move together, in time with the \
             beat; while the song is stopped, they follow the app's own clock.",
        ];
        for ((response, help), sync) in responses
            .into_iter()
            .zip(helps)
            .zip([LfoSync::Note, LfoSync::Beat])
        {
            let text = if sync == LfoSync::Note {
                "Per note"
            } else {
                "On beat"
            };
            if actions::describe(response, text, help, Ok(())).clicked() {
                shown.sync = sync;
            }
        }
        if *lfo != Some(shown) {
            *lfo = Some(shown);
            changed = true;
        }
        changed
    }

    // -----------------------------------------------------------------------------------
    // Audition

    /// The audition strip (design §2.9): keys that play the selected zone, its keys
    /// highlighted, lined up with the zone map. Presses and releases go to `events`.
    fn audition(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        axis: &KeyAxis,
        inst: &Instrument,
        holds: &NoteHolds,
        events: &mut Vec<NoteEvent>,
    ) {
        let p = theme::palette(ui.visuals());
        let dark = ui.visuals().dark_mode;
        let zone = &inst.zones()[self.zone];
        let y = rect.center().y;
        let painter = ui.painter();
        icon(
            painter,
            pos2(rect.left() + 8.0, y - 9.0),
            ICON_PLAY_ARROW,
            p.accent,
        );
        painter.text(
            pos2(rect.left() + 20.0, y - 9.0),
            Align2::LEFT_CENTER,
            "Audition",
            FontId::proportional(theme::TEXT_SIZE),
            p.text,
        );
        let mut caption = format!("{}–{}", note_name(zone.keys.0), note_name(zone.keys.1));
        if let Some(layer) = zone_map::layer_name(inst, self.zone) {
            caption = format!("{caption} · {layer}");
        }
        painter.text(
            pos2(rect.left(), y + 10.0),
            Align2::LEFT_CENTER,
            caption,
            FontId::proportional(SMALL_SIZE),
            p.muted,
        );

        let strip = Rect::from_min_max(pos2(axis.x(*axis.keys().start()), rect.top()), rect.max);
        let black_bottom = strip.top() + strip.height() * 0.6;
        let response = ui.interact(strip, Id::unique("audition keys"), POINTER_ONLY);
        response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Audition keys"));
        actions::status_hint(&response, AUDITION_HINT);
        // The key under a pressed pointer sounds; losing window focus lets go, since the
        // button's release may never arrive.
        let focused = ui.input(|i| i.focused);
        let now = (focused && response.is_pointer_button_down_on())
            .then(|| response.interact_pointer_pos())
            .flatten()
            .and_then(|pos| key_under(axis, pos, black_bottom));
        if now != self.sounding {
            events.extend(self.sounding.map(NoteEvent::Off));
            events.extend(now.map(NoteEvent::On));
            self.sounding = now;
        }

        let range = instrument_range(inst);
        let (white_base, black_base) = if dark {
            (theme::mix(p.raised, p.text, 0.7), p.background)
        } else {
            (p.panel, theme::mix(p.text, p.panel, 0.12))
        };
        let colour = |key: u8| {
            let black = canvas::is_black(key);
            let base = if black { black_base } else { white_base };
            if holds.is_held(key) || self.sounding == Some(key) {
                theme::mix(base, p.accent, 0.85)
            } else if (zone.keys.0..=zone.keys.1).contains(&key) {
                theme::mix(base, p.accent, if black { 0.7 } else { 0.4 })
            } else if key < range.0 || key > range.1 {
                theme::mix(base, p.panel, 0.45)
            } else {
                base
            }
        };
        let line = Stroke::new(
            1.0,
            if dark {
                theme::mix(white_base, p.background, 0.4)
            } else {
                p.border
            },
        );
        let painter = ui.painter();
        let (low, high) = (*axis.keys().start(), *axis.keys().end());
        // White keys run the strip's height; a black key's column has the white keys
        // beside it below its own top part.
        for key in low..=high {
            let (left, right) = axis.span(key, key);
            let mid = (left + right) / 2.0;
            if canvas::is_black(key) {
                for (from, to, white) in [
                    (left, mid, key.checked_sub(1)),
                    (mid, right, key.checked_add(1)),
                ] {
                    if let Some(white) = white.filter(|w| *w <= 127) {
                        painter.rect_filled(
                            Rect::from_min_max(pos2(from, black_bottom), pos2(to, strip.bottom())),
                            0.0,
                            colour(white),
                        );
                    }
                }
            } else {
                painter.rect_filled(
                    Rect::from_min_max(pos2(left, strip.top()), pos2(right, strip.bottom())),
                    0.0,
                    colour(key),
                );
            }
        }
        for key in low..=high {
            let (left, right) = axis.span(key, key);
            let mid = (left + right) / 2.0;
            if canvas::is_black(key) {
                painter.rect_filled(
                    Rect::from_min_max(pos2(left, strip.top()), pos2(right, black_bottom)),
                    0.0,
                    colour(key),
                );
                painter.vline(mid, black_bottom..=strip.bottom(), line);
            } else if key > low && !canvas::is_black(key - 1) {
                painter.vline(left, strip.y_range(), line);
            }
            if key % 12 == 0 {
                painter.text(
                    pos2(mid, strip.bottom() - 9.0),
                    Align2::CENTER_CENTER,
                    note_name(key),
                    FontId::proportional(SMALL_SIZE),
                    theme::text_on(colour(key)),
                );
            }
        }
        // The zone's root key.
        if axis.keys().contains(&zone.root) {
            let root = pos2(axis.centre(zone.root), black_bottom - 8.0);
            painter.circle_filled(root, 3.0, if dark { white_base } else { p.accent });
        }
        painter.rect_stroke(
            strip,
            CHIP_RADIUS,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
    }
}

/// The header laid out once a frame, for its height and its drawing alike, with the name
/// and category as they were when the frame began.
struct HeaderLayout {
    /// The widths of the name field and the Category chip.
    name_width: f32,
    category_width: f32,
    /// Where each button's top-left goes from the header's.
    buttons: [(Action, Vec2); 3],
    /// A row, and one more for each the buttons wrap onto.
    height: f32,
}

impl HeaderLayout {
    /// The header `width` wide for `inst`. Pick from Library, Save as… and Open… go right
    /// to left after the name and Category, each that doesn't fit starting a row of its
    /// own under them, as `horizontal_wrapped` would, so none covers another control. A
    /// pane narrower than a button clips it, as it does the name.
    fn new(ui: &Ui, inst: &Instrument, width: f32) -> Self {
        let name_width =
            (canvas::text_width(ui, &inst.name, &theme::heading_font()) + 12.0).clamp(48.0, 280.0);
        let small = FontId::proportional(SMALL_SIZE);
        let category_width = canvas::text_width(ui, inst.category.name(), &small) + 16.0;
        // The track's chip and the gaps before the name and Category, as `header` has
        // them, and the room before the caption.
        let mut left = 16.0 + name_width + category_width + 12.0;
        let mut right = width;
        let mut top = 0.0;
        let buttons = [
            Action::PickFromLibrary,
            Action::SaveInstrument,
            Action::OpenInstrument,
        ]
        .map(|action| {
            let button = canvas::button_width(ui, action);
            if right - button < left {
                top += HEADER_ROW + 8.0;
                left = 0.0;
                right = width;
            }
            right -= button;
            let at = vec2(right, top);
            right -= 8.0;
            (action, at)
        });
        Self {
            name_width,
            category_width,
            buttons,
            height: top + HEADER_ROW,
        }
    }
}

/// What a keyframe's menu or the add tile asked for.
#[derive(Clone, Copy)]
enum KeyframeCommand {
    Add,
    Duplicate(usize),
    Delete(usize),
    Shape(usize, WaveShape),
}

/// Whether there is room for another keyframe among `count`.
fn room(count: usize) -> Availability {
    if count < MAX_KEYFRAMES {
        Ok(())
    } else {
        Err(FULL)
    }
}

/// The tile after the thumbnails that adds a keyframe. True when clicked.
fn add_tile(ui: &mut Ui, rect: Rect) -> bool {
    let p = theme::palette(ui.visuals());
    let response = ui.interact(rect, Id::unique("add keyframe"), Sense::click());
    let label = Action::AddKeyframe.label();
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    let hovered = response.hovered();
    let painter = ui.painter();
    painter.rect(
        rect,
        CHIP_RADIUS,
        if hovered { p.raised } else { p.panel },
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    icon(painter, rect.center(), ICON_ADD, p.muted);
    actions::tooltip(response, Action::AddKeyframe, Ok(())).clicked()
}

/// `points` of one cycle of `wave`, as (t, value) with t 0..1 and values scaled to -1..1,
/// for its thumbnail.
fn cycle(wave: &Wave) -> Vec<(f32, f32)> {
    match wave {
        Wave::Curve(curve) => curve
            .polyline(12)
            .into_iter()
            .map(|p| (p.x, p.y.clamp(-1.0, 1.0)))
            .collect(),
        Wave::Harmonics(harmonics) => {
            const SAMPLES: usize = 48;
            // The first 64 harmonics draw the shape well at a thumbnail's size.
            let parts: Vec<(f32, f32)> = harmonics
                .amps()
                .iter()
                .zip(harmonics.phases())
                .take(64)
                .map(|(&a, &ph)| (a, ph))
                .collect();
            let raw: Vec<(f32, f32)> = (0..=SAMPLES)
                .map(|i| {
                    let t = i as f32 / SAMPLES as f32;
                    let v = parts
                        .iter()
                        .enumerate()
                        .map(|(h, &(a, ph))| {
                            a * (std::f32::consts::TAU * (h + 1) as f32 * t + ph).sin()
                        })
                        .sum::<f32>();
                    (t, v)
                })
                .collect();
            let peak = raw.iter().fold(0.0_f32, |m, &(_, v)| m.max(v.abs()));
            let scale = if peak > 0.0 { 1.0 / peak } else { 0.0 };
            raw.into_iter().map(|(t, v)| (t, v * scale)).collect()
        }
    }
}

/// The waves' level field at the right of the Waves card's header, its right edge and
/// middle at `right_middle`, and the fine tables switch left of it. True if either
/// changed.
fn tone_level(ui: &mut Ui, right_middle: Pos2, sound: &mut Sound) -> bool {
    let p = theme::palette(ui.visuals());
    let field = Rect::from_min_size(
        pos2(right_middle.x - 64.0, right_middle.y - CONTROL_HEIGHT / 2.0),
        vec2(64.0, CONTROL_HEIGHT),
    );
    let mut level = sound.tone_gain * 100.0;
    let drag = DragValue::new(&mut level)
        .range(0.0..=100.0)
        .speed(0.5)
        .fixed_decimals(0)
        .suffix(" %");
    let response = ui.put(field, drag);
    response.widget_info(|| WidgetInfo {
        label: Some("Waves level".to_owned()),
        ..WidgetInfo::drag_value(true, f64::from(level))
    });
    let help = "The level of the keyframes; at 0 only the partials and noise sound.";
    let mut changed = actions::describe(response, "Level", help, Ok(())).changed();
    let font = FontId::proportional(SMALL_SIZE);
    let label_left = field.left() - 8.0 - canvas::text_width(ui, "Level", &font);
    ui.painter().text(
        pos2(field.left() - 8.0, right_middle.y),
        Align2::RIGHT_CENTER,
        "Level",
        font,
        p.muted,
    );
    if changed {
        sound.tone_gain = (level / 100.0).clamp(0.0, 1.0);
    }
    let help = "On, the keyframes keep a table for every count of overtones under 32, so a \
                high note plays every overtone below half the sample rate, not as few as half \
                of them. Off, one table per octave, which takes less memory.";
    changed |= labelled_switch(
        ui,
        pos2(label_left - 16.0, right_middle.y),
        "Fine tables",
        help,
        &mut sound.fine_tables,
    );
    changed
}

/// A switch with its label to its left, its right edge and middle at `right_middle`.
/// True if it switched.
fn labelled_switch(
    ui: &mut Ui,
    right_middle: Pos2,
    label: &str,
    help: &str,
    on: &mut bool,
) -> bool {
    let p = theme::palette(ui.visuals());
    let centre = pos2(right_middle.x - 14.0, right_middle.y);
    ui.painter().text(
        pos2(centre.x - 22.0, right_middle.y),
        Align2::RIGHT_CENTER,
        label,
        FontId::proportional(SMALL_SIZE),
        p.muted,
    );
    canvas::switch(
        ui,
        centre,
        Id::unique(("labelled switch", label)),
        on,
        label,
        help,
    )
}

/// The keyframes' level switch at the right of the Envelopes card's header: on gives the
/// keyframes a level of their own, at full level until edited. True if it switched.
fn keyframes_level(ui: &mut Ui, right_middle: Pos2, sound: &mut Sound) -> bool {
    let mut on = sound.tone_level.is_some();
    let help = "On, the keyframes get a level envelope of their own under the amp, so they \
                can rise and fall apart from the partials. Off, the amp alone shapes them.";
    let switched = labelled_switch(ui, right_middle, "Keyframes level", help, &mut on);
    if switched {
        sound.tone_level = on.then(full_level);
    }
    switched
}

/// Full level while the key is held.
fn full_level() -> Envelope {
    let curve = Curve::new(
        vec![Point::new(0.0, 1.0), Point::new(0.1, 1.0)],
        vec![Interp::Linear],
    )
    .expect("a valid curve");
    Envelope::new(curve, Some(Sustain::Point(1))).expect("a valid envelope")
}

/// The boost field, its right edge and middle at `right_middle`. True if it changed.
fn boost(ui: &mut Ui, right_middle: Pos2, sound: &mut Sound) -> bool {
    let p = theme::palette(ui.visuals());
    let field = Rect::from_min_size(
        pos2(right_middle.x - 64.0, right_middle.y - CONTROL_HEIGHT / 2.0),
        vec2(64.0, CONTROL_HEIGHT),
    );
    let most = 20.0 * MAX_BOOST.log10();
    let mut db = 20.0 * sound.boost.log10();
    let drag = DragValue::new(&mut db)
        .range(0.0..=most)
        .speed(0.1)
        .fixed_decimals(1)
        .suffix(" dB");
    let response = ui.put(field, drag);
    response.widget_info(|| WidgetInfo {
        label: Some("Boost".to_owned()),
        ..WidgetInfo::drag_value(true, f64::from(db))
    });
    let help = "Lifts the whole zone, keyframes, partials and noise, above its amp, up to \
                +12 dB, for a zone whose amp at full still plays too quietly.";
    let changed = actions::describe(response, "Boost", help, Ok(())).changed();
    ui.painter().text(
        pos2(field.left() - 8.0, right_middle.y),
        Align2::RIGHT_CENTER,
        "Boost",
        FontId::proportional(SMALL_SIZE),
        p.muted,
    );
    if changed {
        sound.boost = 10.0_f32.powf(db / 20.0).clamp(1.0, MAX_BOOST);
    }
    changed
}

/// A section's on/off switch at the right of its card's header: on puts `make()` in
/// `layer`, off takes it away. True if it changed.
fn section_switch<T>(
    ui: &mut Ui,
    card: Rect,
    name: &str,
    help: &str,
    layer: &mut Option<T>,
    make: fn() -> T,
) -> bool {
    let mut on = layer.is_some();
    let centre = pos2(card.right() - PAD - 14.0, card.top() + CARD_HEADER / 2.0);
    let switched = canvas::switch(
        ui,
        centre,
        Id::unique(("section on", name)),
        &mut on,
        name,
        help,
    );
    if switched {
        *layer = on.then(make);
    }
    switched
}

/// A level envelope's lane, labelled "Level". True if it changed.
fn level_lane(
    ui: &mut Ui,
    rect: Rect,
    which: &str,
    envelope: &mut Envelope,
    colour: Color32,
) -> bool {
    in_rect(ui, rect, which, |ui| {
        CurveEditor::envelope(which, envelope, Domain::LEVEL)
            .colour(colour)
            .fill()
            .corner_label("Level")
            .inset(Margin {
                left: 48,
                top: 8,
                right: 8,
                bottom: 6,
            })
            .zoom(Id::unique(("sound level zoom", which)))
            .height(rect.height())
            .label(format!("{} envelope", capitalised(which)))
            .show(ui)
            .changed()
    })
}

/// The tone filter's rows in `rect`: its type and envelope switch, its response (and its
/// envelope, while on), and its knobs.
fn tone_filter(ui: &mut Ui, rect: Rect, filter: &mut ToneFilter, colour: Color32) {
    let p = theme::palette(ui.visuals());
    let mut y = rect.top();
    let combo = Rect::from_min_size(pos2(rect.left(), y), vec2(120.0, CONTROL_HEIGHT));
    let mut mode = filter.mode;
    let menu = ui.scope_builder(UiBuilder::new().max_rect(combo), |ui| {
        ComboBox::from_id_salt("tone filter type")
            .selected_text(mode_name(mode))
            .width(combo.width())
            .show_ui(ui, |ui| {
                for m in [
                    FilterMode::LowPass,
                    FilterMode::BandPass,
                    FilterMode::HighPass,
                ] {
                    ui.selectable_value(&mut mode, m, mode_name(m));
                }
            })
    });
    let response = menu.inner.response;
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, "Tone filter type"));
    let help = "Which part of the tone the filter keeps: the lows, a band, or the highs.";
    actions::describe(response, "Type", help, Ok(()));
    filter.mode = mode;

    let label = "Envelope";
    let x = rect.left() + 136.0;
    ui.painter().text(
        pos2(x, y + 12.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(theme::TEXT_SIZE),
        p.muted,
    );
    let x = x + canvas::text_width(ui, label, &FontId::proportional(theme::TEXT_SIZE)) + 8.0;
    let mut on = filter.envelope.is_some();
    let help = "Moves the cutoff over each note's life, by the envelope times its depth.";
    if canvas::switch(
        ui,
        pos2(x + 14.0, y + 12.0),
        Id::unique("filter envelope on"),
        &mut on,
        "Tone filter envelope",
        help,
    ) {
        filter.envelope = on.then(|| (default_filter_envelope(), 2.0));
    }
    y += 32.0;

    // The response, and beside it the envelope while it is on.
    let graph = Rect::from_min_size(pos2(rect.left(), y), vec2(rect.width(), 68.0));
    let (response_rect, envelope_rect) = if filter.envelope.is_some() {
        let half = (graph.width() - 8.0) / 2.0;
        (
            Rect::from_min_size(graph.min, vec2(half, graph.height())),
            Some(Rect::from_min_max(
                pos2(graph.right() - half, graph.top()),
                graph.max,
            )),
        )
    } else {
        (graph, None)
    };
    paint_response(ui, &p, response_rect, filter, colour);
    if let (Some(area), Some((envelope, _))) = (envelope_rect, &mut filter.envelope) {
        in_rect(ui, area, "filter envelope", |ui| {
            CurveEditor::envelope("filter envelope", envelope, Domain::LEVEL)
                .colour(colour)
                .fill()
                .corner_label("Envelope")
                .inset(Margin {
                    left: 8,
                    top: 22,
                    right: 8,
                    bottom: 6,
                })
                .zoom(Id::unique("sound filter envelope zoom"))
                .height(area.height())
                .label("Filter envelope")
                .show(ui)
                .changed()
        });
    }
    y += 68.0 + 16.0;

    let step = rect.width() / 5.0;
    let centre = |i: f32| pos2(rect.left() + step * (i + 0.5), y + 16.0);
    let mut depth = filter.envelope.as_ref().map_or(0.0, |(_, d)| *d);
    let knobs = [
        Knob::new(
            &mut filter.cutoff_hz,
            Travel::log(CUTOFF_RANGE, 2_000.0),
            "Cutoff",
            hz_text,
            "The filter's frequency at the zone's root key.",
        ),
        Knob::new(
            &mut filter.resonance,
            Travel::linear(0.0..=1.0, 0.0),
            "Resonance",
            two_decimals,
            "How much the filter rings at its cutoff.",
        ),
        Knob::new(
            &mut filter.key_track,
            Travel::linear(0.0..=1.0, 0.5),
            "Key track",
            percent,
            "How far the cutoff follows the note: at 0 it stays put, at 100 % it moves with \
             the pitch.",
        ),
        Knob::new(
            &mut filter.velocity_octaves,
            Travel::linear(FILTER_OCTAVES_RANGE, 0.0),
            "Velocity",
            octaves,
            "How far the cutoff moves at full velocity, in octaves.",
        )
        .bipolar(),
    ];
    for (i, knob) in knobs.into_iter().enumerate() {
        knob.show(ui, centre(i as f32), Id::unique(("filter knob", i)));
    }
    let mut depth_ui = ui.new_child(UiBuilder::new().id_salt("filter depth").max_rect(rect));
    if filter.envelope.is_none() {
        depth_ui.disable();
        depth_ui.set_opacity(0.45);
    }
    let knob = Knob::new(
        &mut depth,
        Travel::linear(FILTER_OCTAVES_RANGE, 2.0),
        "Env depth",
        octaves,
        "How far the envelope moves the cutoff at its top, in octaves.",
    )
    .bipolar()
    .why_disabled("The filter envelope is off");
    knob.show(&mut depth_ui, centre(4.0), Id::unique(("filter knob", 4)));
    if let Some((_, d)) = &mut filter.envelope {
        *d = depth;
    }
}

/// The tone filter's response from 20 Hz to 20 kHz, a dashed line at its cutoff.
fn paint_response(ui: &Ui, p: &Palette, rect: Rect, filter: &ToneFilter, colour: Color32) {
    let painter = ui.painter();
    canvas::area(painter, p, rect);
    let plot = rect.shrink(8.0);
    let (low, high) = (*CUTOFF_RANGE.start(), *CUTOFF_RANGE.end());
    let x_of = |hz: f32| plot.left() + (hz / low).ln() / (high / low).ln() * plot.width();
    let points: Vec<Pos2> = (0..=96)
        .map(|i| {
            let hz = low * (high / low).powf(i as f32 / 96.0);
            let gain = noise_bands::filter_gain(filter.mode, filter.cutoff_hz, filter.q(), hz);
            let db = 20.0 * gain.max(1e-6).log10();
            let t = ((db - GRAPH_DB.0) / (GRAPH_DB.1 - GRAPH_DB.0)).clamp(0.0, 1.0);
            pos2(x_of(hz), plot.bottom() - t * plot.height())
        })
        .collect();
    let cut = x_of(filter.cutoff_hz);
    painter.extend(Shape::dashed_line(
        &[pos2(cut, rect.top() + 2.0), pos2(cut, rect.bottom() - 2.0)],
        Stroke::new(1.0, p.border),
        3.0,
        3.0,
    ));
    canvas::curve(
        &painter.with_clip_rect(rect.shrink(1.0)),
        &points,
        Some(rect.bottom() - 1.0),
        colour,
        canvas::soft_bg(p, colour, 0.14),
    );
}

/// The Gain row at the bottom of `content`: a slider and a field in dB. True if it
/// changed.
fn gain_row(ui: &mut Ui, content: Rect, gain: &mut f32) -> bool {
    let p = theme::palette(ui.visuals());
    let y = content.bottom() - CONTROL_HEIGHT / 2.0;
    ui.painter().text(
        pos2(content.left(), y),
        Align2::LEFT_CENTER,
        "Gain",
        FontId::proportional(theme::TEXT_SIZE),
        p.text,
    );
    let before = *gain;
    let field = Rect::from_min_size(
        pos2(content.right() - 76.0, y - CONTROL_HEIGHT / 2.0),
        vec2(76.0, CONTROL_HEIGHT),
    );
    let mut db = gain_db(*gain);
    let drag = DragValue::new(&mut db)
        .range(GAIN_FLOOR_DB..=0.0)
        .speed(0.1)
        .custom_formatter(|db, _| {
            if db <= f64::from(GAIN_FLOOR_DB) {
                "−∞ dB".to_owned()
            } else {
                db_text(db as f32)
            }
        })
        .custom_parser(|text| {
            let text = text.trim().trim_end_matches("dB").trim().replace('−', "-");
            text.parse::<f64>().ok()
        });
    let response = ui.put(field, drag);
    response.widget_info(|| WidgetInfo {
        label: Some("Instrument gain in dB".to_owned()),
        ..WidgetInfo::drag_value(true, f64::from(db))
    });
    let help = "The instrument's volume, before the track's fader.";
    if actions::describe(response, "Gain", help, Ok(())).changed() {
        *gain = if db <= GAIN_FLOOR_DB {
            0.0
        } else {
            10f32.powf(db / 20.0).clamp(0.0, 1.0)
        };
    }

    // The slider moves the gain evenly, as the mockup draws it.
    let track = Rect::from_min_max(
        pos2(content.left() + 56.0, y - 2.0),
        pos2(field.left() - 16.0, y + 2.0),
    );
    let hit = track.expand2(vec2(8.0, 8.0));
    let response = ui.interact(
        hit,
        Id::unique("instrument gain slider"),
        Sense::click_and_drag(),
    );
    let travel = Travel::linear(0.0..=1.0, DEFAULT_GAIN);
    let mut value = *gain;
    if response.dragged()
        && let Some(pos) = response.interact_pointer_pos()
        && !ui.input(|i| i.modifiers.shift)
    {
        value = travel.value((pos.x - track.left()) / track.width());
    } else {
        travel.adjust(ui, &response, &mut value, vec2(1.0, 0.0), track.width());
    }
    travel.declare(ui, &response, value, "Instrument gain");
    let help = "The instrument's volume. Drag along; Shift moves finely, double-click resets.";
    actions::describe(response, "Gain", help, Ok(()));
    *gain = value;
    let painter = ui.painter();
    painter.rect_filled(track, 2.0, p.background);
    let at = track.left() + travel.position(*gain) * track.width();
    painter.rect_filled(
        Rect::from_min_max(track.min, pos2(at, track.bottom())),
        2.0,
        canvas::soft(&p, p.accent, 0.7),
    );
    painter.circle_filled(pos2(at, y), 7.0, p.raised);
    painter.circle_stroke(pos2(at, y), 7.0, Stroke::new(1.0, p.border));
    painter.circle_filled(pos2(at, y), 3.0, p.accent);
    *gain != before
}

/// The gain field's floor, which reads −∞.
const GAIN_FLOOR_DB: f32 = -60.0;

fn gain_db(gain: f32) -> f32 {
    if gain <= 0.0 {
        GAIN_FLOOR_DB
    } else {
        (20.0 * gain.log10()).max(GAIN_FLOOR_DB)
    }
}

/// A thin line across `content` at `y`.
fn rule(ui: &Ui, p: &Palette, content: Rect, y: f32) {
    ui.painter()
        .hline(content.x_range(), y, Stroke::new(1.0, p.border));
}

/// Runs `add` in a child `Ui` covering `rect`.
fn in_rect<R>(ui: &mut Ui, rect: Rect, salt: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    let mut child = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(rect));
    add(&mut child)
}

fn icon(
    painter: &egui::Painter,
    centre: Pos2,
    glyph: egui_material_icons::MaterialIcon,
    colour: Color32,
) {
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        glyph.codepoint,
        FontId::new(INLINE_ICON_SIZE, glyph.font_family()),
        colour,
    );
}

/// The key under `pos` on the audition strip: a black key in the top part of its column,
/// below it the white key beside it on that side.
fn key_under(axis: &KeyAxis, pos: Pos2, black_bottom: f32) -> Option<u8> {
    let key = axis.key_at(pos.x)?;
    if pos.y <= black_bottom || !canvas::is_black(key) {
        return Some(key);
    }
    let (left, right) = axis.span(key, key);
    if pos.x < (left + right) / 2.0 {
        key.checked_sub(1)
    } else {
        Some(key + 1).filter(|&k| k <= 127)
    }
}

/// The lowest and highest key any zone plays.
fn instrument_range(inst: &Instrument) -> (u8, u8) {
    let zones = inst.zones();
    let low = zones.iter().map(|z| z.keys.0).min().unwrap_or(0);
    let high = zones.iter().map(|z| z.keys.1).max().unwrap_or(127);
    (low, high)
}

/// The velocity the audition strip plays zone `z` of `inst` at: the key strip's
/// [`AUDITION_VELOCITY`], or the nearest velocity to it where the zone plays alone. That is
/// its own, less those it crossfades with another layer over its keys, weighed as
/// `BakedInstrument::choose` does; where two layers only touch, the louder one plays there,
/// so the softer one goes up to just under it. A layer nested in none has some, perhaps a
/// single velocity.
pub(crate) fn audition_velocity(inst: &Instrument, z: usize) -> f32 {
    let zone = &inst.zones()[z];
    let (soft, loud) = zone.velocities;
    let (mut low, mut high) = (soft, loud);
    let mut touched = false;
    for (i, other) in inst.zones().iter().enumerate() {
        let (other_soft, other_loud) = other.velocities;
        if i == z || other.keys != zone.keys || other_loud < soft || loud < other_soft {
            continue;
        }
        // Layers are ordered as the baked key table orders them.
        let softer = other_soft
            .total_cmp(&soft)
            .then(other_loud.total_cmp(&loud))
            .then(i.cmp(&z))
            .is_lt();
        if softer {
            // From the softer layer's loud end up, this one plays alone.
            low = low.max(other_loud);
        } else {
            // Up to the louder layer's soft start, this one plays alone.
            high = high.min(other_soft);
            touched |= other_soft == loud;
        }
    }
    if touched && high == loud {
        high = high.next_down();
    }
    AUDITION_VELOCITY.clamp(low.min(high), high)
}

/// The zone the Piano roll's keys play at middle C, as hard as they play
/// ([`AUDITION_VELOCITY`]), so the audition strip starts as loud as they are: among the
/// zones over middle C, or nearest it on an instrument that doesn't reach it, the one
/// whose audition velocity is nearest theirs.
pub(crate) fn starting_zone(inst: &Instrument) -> usize {
    const MIDDLE_C: u8 = 60;
    let rank = |z: usize| {
        let (low, high) = inst.zones()[z].keys;
        let from_c = low
            .saturating_sub(MIDDLE_C)
            .max(MIDDLE_C.saturating_sub(high));
        (
            from_c,
            (audition_velocity(inst, z) - AUDITION_VELOCITY).abs(),
        )
    };
    (0..inst.zones().len())
        .min_by(|&a, &b| {
            let (a, b) = (rank(a), rank(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        })
        .unwrap_or(0)
}

/// The tone filter switching on starts as: low-pass at 2 kHz, a little resonance, half
/// key tracking, no velocity or envelope.
fn default_filter() -> ToneFilter {
    ToneFilter {
        mode: FilterMode::LowPass,
        cutoff_hz: 2_000.0,
        resonance: 0.2,
        key_track: 0.5,
        velocity_octaves: 0.0,
        envelope: None,
    }
}

/// The filter envelope switching on starts as: full at once, falling to nothing over
/// half a second.
fn default_filter_envelope() -> Envelope {
    let curve = Curve::new(
        vec![Point::new(0.0, 1.0), Point::new(0.5, 0.0)],
        vec![Interp::Linear],
    )
    .expect("a valid curve");
    Envelope::new(curve, None).expect("a valid envelope")
}

pub fn mode_name(mode: FilterMode) -> &'static str {
    match mode {
        FilterMode::LowPass => "Low-pass",
        FilterMode::BandPass => "Band-pass",
        FilterMode::HighPass => "High-pass",
    }
}

pub(crate) fn cents(value: f32) -> String {
    format!("{value:.0} ct")
}

/// An LFO's rate: "0.50 Hz" below 1 Hz, "5.0 Hz" above.
pub(crate) fn lfo_hz(hz: f32) -> String {
    if hz < 1.0 {
        format!("{hz:.2} Hz")
    } else {
        format!("{hz:.1} Hz")
    }
}

/// An LFO's dip in volume: "6.0 dB".
pub(crate) fn lfo_db(db: f32) -> String {
    format!("{db:.1} dB")
}

/// Seconds to hundredths: "0.50 s".
fn seconds(value: f32) -> String {
    format!("{value:.2} s")
}

/// A menu in `rect` named `name` for screen readers, setting `value` to one of `options`.
fn lfo_menu<T: Copy + PartialEq>(
    ui: &mut Ui,
    rect: Rect,
    name: &str,
    help: &str,
    options: &[(T, &str)],
    value: &mut T,
) {
    let shown = options.iter().find(|o| o.0 == *value).map_or("", |o| o.1);
    let menu = ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ComboBox::from_id_salt(name)
            .selected_text(shown)
            .width(rect.width())
            .show_ui(ui, |ui| {
                for &(option, text) in options {
                    ui.selectable_value(value, option, text);
                }
            })
    });
    let response = menu.inner.response;
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, name));
    actions::describe(response, name, help, Ok(()));
}

/// An LFO's rate as a note value, chosen from a menu `width` wide centred where a knob
/// would be at `centre`, with "Rate" under it as a knob's label.
fn note_value(
    ui: &mut Ui,
    centre: Pos2,
    width: f32,
    value: &mut f32,
    why: Result<(), &'static str>,
) {
    let p = theme::palette(ui.visuals());
    let field = Rect::from_center_size(centre, vec2(width - 4.0, CONTROL_HEIGHT));
    let (_, name, _) = nearest_note(*value);
    let menu = ui.scope_builder(UiBuilder::new().max_rect(field), |ui| {
        ComboBox::from_id_salt("lfo note value")
            .selected_text(name)
            .width(field.width())
            .height(f32::INFINITY)
            .show_ui(ui, |ui| {
                for (v, name, kind) in NOTE_VALUES {
                    let text = if kind.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{name}  {kind}")
                    };
                    ui.selectable_value(value, v, text);
                }
            })
    });
    let response = menu.inner.response;
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, "LFO rate"));
    let help = "How long each cycle takes, as a note value at the song's tempo.";
    actions::describe(response, "Rate", help, why);
    ui.painter().text(
        centre + vec2(0.0, RADIUS + 10.0),
        Align2::CENTER_CENTER,
        "Rate",
        FontId::proportional(SMALL_SIZE),
        p.muted,
    );
}

/// Seconds as whole milliseconds.
fn millis(value: f32) -> String {
    format!("{:.0} ms", value * 1000.0)
}

/// Octaves, as Env depth and Velocity show them: "2.0 oct".
pub(crate) fn octaves(value: f32) -> String {
    format!("{} oct", signed(value, 1, false))
}

/// A value to hundredths, as Resonance shows it: "0.20".
pub(crate) fn two_decimals(value: f32) -> String {
    format!("{value:.2}")
}

fn signed_percent(value: f32) -> String {
    format!("{} %", signed(value * 100.0, 0, false))
}

#[cfg(test)]
mod tests {
    use eframe::egui::Key;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};
    use synth_core::instrument::{InstrumentBaker, Zone};

    use super::*;
    use crate::actions::rest_on;

    struct State {
        view: SoundView,
        inst: Instrument,
        holds: NoteHolds,
        changes: usize,
        opened: usize,
        events: Vec<NoteEvent>,
        velocity: f32,
        /// Frames that asked for the Library, and the files saved.
        picks: usize,
        saved: Vec<PathBuf>,
    }

    fn harness_with(inst: Instrument) -> Harness<'static, State> {
        let mut harness = Harness::builder()
            .with_size(vec2(1440.0, 900.0))
            .with_step_dt(1.0 / 60.0)
            // The theme's menus fade in over 150 ms, about ten frames at this rate.
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, state: &mut State| {
                    let owner = Owner {
                        name: "Violin",
                        colour: theme::TRACK_COLOURS[0],
                        lfo_lanes: Default::default(),
                    };
                    let out = state.view.show(ui, &mut state.inst, &owner, &state.holds);
                    match out.change {
                        Change::Unchanged => {}
                        Change::Edited => state.changes += 1,
                        Change::Opened => state.opened += 1,
                    }
                    state.events.extend(out.audition);
                    state.velocity = out.velocity;
                    state.picks += usize::from(out.pick);
                    state.saved.extend(out.saved);
                }),
                State {
                    view: SoundView::default(),
                    inst,
                    holds: NoteHolds::default(),
                    changes: 0,
                    opened: 0,
                    events: Vec::new(),
                    velocity: 0.0,
                    picks: 0,
                    saved: Vec::new(),
                },
            );
        harness.run();
        harness
    }

    fn harness() -> Harness<'static, State> {
        harness_with(Instrument::init())
    }

    /// The sound of the zone shown.
    fn shown<'h>(h: &'h Harness<'_, State>) -> &'h Sound {
        &h.state().inst.zones()[h.state().view.zone].sound
    }

    #[test]
    fn keyframes_are_added_shaped_duplicated_and_deleted_up_to_their_limits() {
        let mut h = harness();
        h.get_by_label("Add keyframe").click();
        h.run();
        assert_eq!(shown(&h).waves().len(), 2);
        assert_eq!(shown(&h).waves()[1], Wave::Curve(Curve::sine()));
        h.get_by_label("Wave keyframe 2");
        // The first keyframe's menu makes it a square and shows it.
        h.get_by_label("Keyframe 1").click_secondary();
        h.run();
        h.get_by_label("Square").click();
        h.run();
        assert_eq!(shown(&h).waves()[0], Wave::Curve(Curve::square()));
        h.get_by_label("Wave keyframe 1");
        h.get_by_label("Keyframe 1").click_secondary();
        h.run();
        h.get_by_label("Duplicate keyframe").click();
        h.run();
        assert_eq!(shown(&h).waves().len(), 3);
        assert_eq!(shown(&h).waves()[1], Wave::Curve(Curve::square()));
        h.get_by_label("Keyframe 3").click_secondary();
        h.run();
        h.get_by_label("Delete keyframe").click();
        h.run();
        assert_eq!(shown(&h).waves().len(), 2);
        assert_eq!(h.state().changes, 4);

        while shown(&h).waves().len() < MAX_KEYFRAMES {
            h.get_by_label("Add keyframe").click();
            h.run();
        }
        assert!(
            h.query_by_label("Add keyframe").is_none(),
            "no room for more"
        );
        h.get_by_label("Keyframe 1").click_secondary();
        h.run();
        rest_on(&mut h, "Duplicate keyframe");
        h.get_by_label(FULL);
        h.state().inst.check().unwrap();
    }

    #[test]
    fn the_last_keyframe_stays() {
        let mut h = harness();
        h.get_by_label("Keyframe 1").click_secondary();
        h.run();
        rest_on(&mut h, "Delete keyframe");
        h.get_by_label("A sound keeps at least one keyframe");
        assert!(
            h.get_by_role_and_label(Role::Button, "Delete keyframe")
                .accesskit_node()
                .is_disabled()
        );
    }

    #[test]
    fn choosing_curve_or_harmonics_converts_the_keyframe() {
        let mut h = harness();
        let Wave::Curve(triangle) = shown(&h).waves()[0].clone() else {
            panic!("Init's keyframe is a curve");
        };
        let mut baker = Baker::new();
        h.get_by_role_and_label(Role::RadioButton, "Harmonics")
            .click();
        h.run();
        let harmonics = baker.curve_to_harmonics(&triangle);
        assert_eq!(shown(&h).waves()[0], Wave::Harmonics(harmonics.clone()));
        h.get_by_label("Harmonics keyframe 1");
        // Choosing what it is already changes nothing.
        h.get_by_role_and_label(Role::RadioButton, "Harmonics")
            .click();
        h.run();
        assert_eq!(h.state().changes, 1);
        h.get_by_role_and_label(Role::RadioButton, "Curve").click();
        h.run();
        let back = baker.harmonics_to_curve(&harmonics);
        assert_eq!(shown(&h).waves()[0], Wave::Curve(back));
        h.get_by_label("Wave keyframe 1");
    }

    #[test]
    fn the_header_sets_the_category_and_pick_from_library_asks_for_the_library() {
        let mut h = harness();
        h.get_by_label("Category").click();
        h.run();
        h.get_by_label("Woodwinds").click();
        h.run();
        assert_eq!(h.state().inst.category, Category::Woodwinds);
        assert_eq!(h.state().changes, 1, "an edit, which Undo takes back");
        h.get_by_label("Pick from Library").click();
        h.run();
        assert_eq!(h.state().picks, 1);
        assert_eq!(h.state().changes, 1);
    }

    #[test]
    fn a_file_chosen_in_a_dialog_is_opened_or_saved() {
        let dir = std::env::temp_dir().join(format!("synth-sound-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let kick = presets::built_in()
            .into_iter()
            .find(|p| p.name == "Kick")
            .unwrap();
        presets::save(&dir.join("kick.json"), &kick).unwrap();
        std::fs::write(dir.join("broken.json"), "{}").unwrap();
        let mut h = harness();
        let choose = |h: &mut Harness<'_, State>, dialog, path: Option<PathBuf>| {
            let (send, receive) = std::sync::mpsc::channel();
            h.state_mut().view.dialog = Some((dialog, receive));
            h.run();
            // The buttons wait for the dialog.
            assert!(h.get_by_label("Open…").accesskit_node().is_disabled());
            send.send(path).unwrap();
            h.run();
        };

        choose(&mut h, Dialog::Open, Some(dir.join("broken.json")));
        assert_eq!(h.state().inst, Instrument::init());
        h.get_by_label_contains("Could not open");
        choose(&mut h, Dialog::Open, Some(dir.join("kick.json")));
        assert_eq!(h.state().inst, kick);
        // An opened file is told apart from an edit: the app bakes it in the background.
        assert_eq!((h.state().opened, h.state().changes), (1, 0));
        choose(&mut h, Dialog::Open, None);
        assert_eq!(h.state().inst, kick);
        assert!(h.state().saved.is_empty());
        // A name typed without .json gets it, so My instruments lists the file, and the
        // path the app is told of is the one saved.
        let mine = dir.join(crate::library::MY_INSTRUMENTS);
        std::fs::create_dir_all(&mine).unwrap();
        choose(&mut h, Dialog::Save, Some(mine.join("copy")));
        let copy = mine.join("copy.json");
        assert_eq!(presets::load(&copy).unwrap(), kick);
        assert!(!mine.join("copy").exists());
        assert!(!h.get_by_label("Open…").accesskit_node().is_disabled());
        assert_eq!((h.state().opened, h.state().changes), (1, 0));
        assert_eq!(
            h.state().saved,
            std::slice::from_ref(&copy),
            "the Library reads My instruments again"
        );
        let library = crate::library::Library::new(Default::default(), Some(&dir));
        let listed = library.saved(&copy).map(|saved| (**saved).clone());
        assert_eq!(listed, Some(kick));
        h.get_by_label(&format!("Saved {}", copy.display()));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn partials_and_noise_switch_on_and_off_with_their_level_lanes() {
        let mut h = harness();
        assert!(h.query_by_label("Partials level envelope").is_none());
        h.get_by_role_and_label(Role::Switch, "Partials").click();
        h.run();
        assert_eq!(shown(&h).partials, Some(default_partials()));
        h.get_by_label("Partials level envelope");
        h.get_by_role_and_label(Role::Switch, "Noise").click();
        h.run();
        assert_eq!(shown(&h).noise, Some(default_noise()));
        h.get_by_label("Noise level envelope");
        h.get_by_role_and_label(Role::Switch, "Partials").click();
        h.get_by_role_and_label(Role::Switch, "Noise").click();
        h.run();
        assert_eq!((&shown(&h).partials, &shown(&h).noise), (&None, &None));
        h.state().inst.check().unwrap();
    }

    #[test]
    fn the_follows_amp_switch_lets_the_noise_play_at_its_own_level() {
        let mut h = harness();
        assert!(h.query_by_label("Follows amp").is_none(), "only with noise");
        h.get_by_role_and_label(Role::Switch, "Noise").click();
        h.run();
        assert!(shown(&h).noise.as_ref().unwrap().follows_amp);
        h.get_by_role_and_label(Role::Switch, "Follows amp").click();
        h.run();
        assert!(!shown(&h).noise.as_ref().unwrap().follows_amp);
        assert_eq!(h.state().changes, 2, "an edit, which Undo takes back");
        h.get_by_role_and_label(Role::Switch, "Follows amp").click();
        h.run();
        assert!(shown(&h).noise.as_ref().unwrap().follows_amp);
    }

    #[test]
    fn the_keyframes_level_boost_and_fine_tables_are_set_in_the_sound_view() {
        let mut h = harness();
        assert!(h.query_by_label("Keyframes level envelope").is_none());
        h.get_by_role_and_label(Role::Switch, "Keyframes level")
            .click();
        h.run();
        assert!(shown(&h).tone_level.is_some());
        assert!(
            h.query_by_label("Keyframes level envelope").is_some(),
            "its lane opens"
        );
        h.get_by_label("Boost").set_value_accesskit(6.0);
        h.run();
        assert!(
            (shown(&h).boost - 10.0_f32.powf(0.3)).abs() < 1e-4,
            "{}",
            shown(&h).boost
        );
        h.get_by_role_and_label(Role::Switch, "Fine tables").click();
        h.run();
        assert!(shown(&h).fine_tables);
        assert_eq!(h.state().changes, 3, "each an edit, which Undo takes back");
        h.get_by_role_and_label(Role::Switch, "Keyframes level")
            .click();
        h.run();
        assert!(shown(&h).tone_level.is_none());
    }

    #[test]
    fn a_section_folds_away_and_opens_again() {
        let mut h = harness();
        h.get_by_label("Amp envelope");
        h.get_by_label("Envelopes section").click();
        h.run();
        assert!(h.query_by_label("Amp envelope").is_none());
        // Folding is no edit.
        assert_eq!(h.state().changes, 0);
        h.get_by_label("Envelopes section").click();
        h.run();
        h.get_by_label("Amp envelope");
    }

    #[test]
    fn a_selected_band_with_its_own_level_shows_its_level_lane() {
        let mut h = harness();
        h.get_by_role_and_label(Role::Switch, "Noise").click();
        h.run();
        assert!(h.query_by_label("Noise band 1 level envelope").is_none());
        let zone = h.state().view.zone;
        let sound = &mut h.state_mut().inst.zone_mut(zone).unwrap().sound;
        sound.noise.as_mut().unwrap().bands_mut()[0].level = Some(Sound::init().amp);
        h.run();
        h.run();
        h.get_by_label("Noise band 1 level envelope");
        h.get_by_label("Noise level envelope");
    }

    #[test]
    fn the_instrument_settings_set_the_tone_filter_voice_and_gain() {
        let mut h = harness();
        // Off, the filter's controls wait.
        assert!(h.get_by_label("Cutoff").accesskit_node().is_disabled());
        h.get_by_role_and_label(Role::Switch, "Tone filter").click();
        h.run();
        assert_eq!(h.state().inst.filter, Some(default_filter()));
        h.get_by_label("Tone filter type").click();
        h.run();
        h.get_by_label("High-pass").click();
        h.run();
        h.get_by_label("Cutoff").set_value_accesskit(500.0);
        h.run();
        h.get_by_role_and_label(Role::Switch, "Tone filter envelope")
            .click();
        h.run();
        h.get_by_label("Env depth").set_value_accesskit(-3.0);
        h.run();
        let filter = h.state().inst.filter.clone().unwrap();
        assert_eq!(filter.mode, FilterMode::HighPass);
        assert_eq!(filter.cutoff_hz, 500.0);
        assert_eq!(filter.envelope.as_ref().map(|e| e.1), Some(-3.0));
        h.get_by_label("Filter envelope");

        h.get_by_label("Unison 3").click();
        h.run();
        h.get_by_label("Detune").set_value_accesskit(12.0);
        h.get_by_label("Key pan").set_value_accesskit(-0.5);
        h.get_by_label("Vel curve").set_value_accesskit(2.0);
        h.run();
        let voice = h.state().inst.voice;
        assert_eq!(
            (
                voice.unison,
                voice.detune_cents,
                voice.key_pan,
                voice.velocity_curve
            ),
            (3, 12.0, -0.5, 2.0)
        );
        // The curve goes down to 0, an organ's, and no lower.
        h.get_by_label("Vel curve").set_value_accesskit(-1.0);
        h.run();
        assert_eq!(h.state().inst.voice.velocity_curve, 0.0);
        // Glide waits for Legato.
        assert!(h.get_by_label("Glide").accesskit_node().is_disabled());
        h.get_by_role_and_label(Role::Switch, "Legato").click();
        h.run();
        h.get_by_label("Glide").set_value_accesskit(0.2);
        h.get_by_label("Attack").set_value_accesskit(0.05);
        h.run();
        let voice = h.state().inst.voice;
        assert_eq!((voice.legato, voice.glide, voice.attack), (true, 0.2, 0.05));

        h.get_by_label("Instrument gain").set_value_accesskit(0.25);
        h.run();
        assert_eq!(h.state().inst.gain, 0.25);
        h.get_by_label("Instrument gain in dB")
            .set_value_accesskit(-6.0);
        h.run();
        let db = 20.0 * h.state().inst.gain.log10();
        assert!((db + 6.0).abs() < 0.01, "{db} dB");
        h.state().inst.check().unwrap();
    }

    #[test]
    fn an_lfo_is_switched_on_and_set_under_the_voice() {
        let mut h = harness();
        // The LFO's controls show below the voice's once it is on, scrolled to.
        let click = |h: &mut Harness<'_, State>, name: &str| {
            h.get_by_label(name).scroll_to_me();
            h.run();
            h.get_by_label(name).click();
            h.run();
        };
        assert!(h.query_by_label("LFO depth").is_none());
        click(&mut h, "LFO 2");
        h.get_by_role_and_label(Role::Switch, "LFO on").click();
        h.run();
        assert_eq!(h.state().inst.voice.lfos, [None, Some(Lfo::default())]);
        // A new target brings its own depth.
        click(&mut h, "LFO target");
        click(&mut h, "Volume");
        assert_eq!(h.state().inst.voice.lfos[1].unwrap().depth, 6.0);
        click(&mut h, "LFO shape");
        click(&mut h, "Triangle");
        h.get_by_label("LFO depth").set_value_accesskit(12.0);
        h.get_by_label("Fade in").set_value_accesskit(0.5);
        h.run();
        click(&mut h, "LFO rate as a note value");
        click(&mut h, "LFO follows the beat");
        click(&mut h, "LFO rate");
        h.get_by_label("1/8").click();
        h.run();
        let lfo = Lfo {
            shape: LfoShape::Triangle,
            rate: LfoRate::Note(0.125),
            depth: 12.0,
            fade_in: 0.5,
            target: LfoTarget::Volume,
            sync: LfoSync::Beat,
        };
        assert_eq!(h.state().inst.voice.lfos, [None, Some(lfo)]);
        h.state().inst.check().unwrap();
        // LFO 1 shows its own, off; LFO 2 switches off.
        click(&mut h, "LFO 1");
        assert!(h.query_by_label("LFO depth").is_none());
        click(&mut h, "LFO 2");
        h.get_by_role_and_label(Role::Switch, "LFO on").click();
        h.run();
        assert_eq!(h.state().inst.voice.lfos, [None, None]);
    }

    #[test]
    fn the_name_is_edited_in_the_header() {
        let mut h = harness();
        h.get_by_label("Instrument name").click();
        h.run();
        h.key_press(Key::End);
        h.get_by_label("Instrument name").type_text(" lead");
        h.run();
        assert_eq!(h.state().inst.name, "Init lead");
    }

    #[test]
    fn in_a_narrow_pane_the_headers_buttons_wrap_rather_than_cover_the_name() {
        // A name as wide as its field gets in a pane as narrow as lesson 33's narrow window,
        // where the buttons take a row under it, and Init's in a narrower one, where they
        // take two.
        for (width, name) in [(444.0, "A warm evening string pad"), (260.0, "Init")] {
            let mut inst = Instrument::init();
            inst.name = name.to_owned();
            let mut h = harness_with(inst);
            h.state_mut().view.answer_dialogs_in_tests();
            h.set_size(vec2(width, 900.0));
            h.run();
            let controls = [
                (Role::TextInput, "Instrument name"),
                (Role::ComboBox, "Category"),
                (Role::Button, "Open…"),
                (Role::Button, "Save as…"),
                (Role::Button, "Pick from Library"),
                // The zone bar under the header.
                (Role::TextInput, "Keys"),
            ];
            let rects = controls.map(|(role, label)| h.get_by_role_and_label(role, label).rect());
            for (i, a) in rects.iter().enumerate() {
                let label = controls[i].1;
                let sight = Rect::from_min_size(Pos2::ZERO, vec2(width, 900.0));
                assert!(
                    sight.contains_rect(*a),
                    "{label} in sight at {width}: {a:?}"
                );
                for (other, b) in controls.iter().zip(&rects).skip(i + 1) {
                    assert!(!a.intersects(*b), "{label} and {} meet at {width}", other.1);
                }
            }
            // Each takes the mouse's click.
            h.get_by_label("Instrument name").click();
            h.run();
            assert!(h.get_by_label("Instrument name").is_focused(), "at {width}");
            h.get_by_label("Pick from Library").click();
            h.run();
            assert_eq!(h.state().picks, 1, "at {width}");
            for (button, saving) in [("Open…", false), ("Save as…", true)] {
                h.get_by_label(button).click();
                h.run();
                let dialog = h.state().view.dialog.as_ref();
                let shown = dialog.map(|(d, _)| matches!(d, Dialog::Save));
                assert_eq!(shown, Some(saving), "{button} at {width}");
                file_menu::tests::pick_in_dialog(None);
                h.run();
            }
        }
    }

    #[test]
    fn the_audition_strip_plays_the_zone_being_edited_at_its_velocity() {
        // Two layers over the same keys; the louder one is selected from the map.
        let soft = Zone {
            velocities: (0.0, 0.5),
            ..Zone::everywhere(Sound::init())
        };
        let loud = Zone {
            velocities: (0.5, 1.0),
            ..Zone::everywhere(Sound::init())
        };
        let inst = Instrument::from_zones("Layers", vec![soft, loud]).unwrap();
        let mut h = harness_with(inst);
        h.state_mut().view.zone = 1;
        h.run();
        let strip = h.get_by_label("Audition keys").rect();
        // Low on the strip, every key is a white key's: C4's middle.
        let axis = KeyAxis::new(&h.state().inst, strip.left(), strip.right());
        let c4 = pos2(axis.centre(60), strip.bottom() - 4.0);
        let d4 = pos2(axis.centre(62), strip.bottom() - 4.0);
        h.hover_at(c4);
        h.run();
        h.drag_at(c4);
        h.run();
        h.hover_at(d4);
        h.run();
        h.drop_at(d4);
        h.run();
        assert_eq!(
            h.state().events,
            [
                NoteEvent::On(60),
                NoteEvent::Off(60),
                NoteEvent::On(62),
                NoteEvent::Off(62)
            ]
        );
        assert_eq!(
            h.state().velocity,
            AUDITION_VELOCITY,
            "the key strip's velocity, where the louder layer plays alone"
        );
        assert_eq!(h.state().changes, 0, "auditioning is no edit");
    }

    #[test]
    fn the_audition_strip_plays_the_zone_being_edited_alone_and_as_near_the_key_strip_as_it_can() {
        // A wide crossfade, blending the key strip's velocity; and layers that only touch,
        // where the louder plays at the touch: (soft, loud) and each one's velocity.
        let cases = [
            ((0.0, 0.8), (0.2, 1.0), [0.2, AUDITION_VELOCITY]),
            (
                (0.0, 0.5),
                (0.5, 1.0),
                [0.5_f32.next_down(), AUDITION_VELOCITY],
            ),
        ];
        for (soft, loud, velocities) in cases {
            let layer = |velocities| Zone {
                velocities,
                ..Zone::everywhere(Sound::init())
            };
            let inst = Instrument::from_zones("Layers", vec![layer(soft), layer(loud)]).unwrap();
            let baked = InstrumentBaker::new().bake(&inst);
            let mut h = harness_with(inst);
            for zone in [0, 1] {
                h.state_mut().view.zone = zone;
                h.run();
                let velocity = h.state().velocity;
                assert_eq!(
                    velocity, velocities[zone],
                    "layer {zone} of {soft:?}, {loud:?}"
                );
                let choice = baked.choose(60, velocity).unwrap();
                assert_eq!(choice.zones(), [(zone, 1.0)], "layer {zone} alone");
            }
        }
    }

    #[test]
    fn the_view_starts_on_the_zone_the_piano_rolls_keys_play_at_middle_c() {
        let zone = |keys: (u8, u8), velocities| Zone {
            keys,
            velocities,
            root: keys.0,
            ..Zone::everywhere(Sound::init())
        };
        let started = |zones| {
            let inst = Instrument::from_zones("Zones", zones).unwrap();
            let z = &inst.zones()[starting_zone(&inst)];
            (z.keys, z.velocities)
        };
        // One layer under middle C, a soft and a loud one over it, and one above.
        let over = vec![
            zone((0, 59), (0.0, 1.0)),
            zone((60, 71), (0.0, 0.5)),
            zone((60, 71), (0.5, 1.0)),
            zone((72, 127), (0.0, 1.0)),
        ];
        assert_eq!(
            started(over),
            ((60, 71), (0.5, 1.0)),
            "the loud layer over C4"
        );
        // An instrument above middle C starts on the loud layer nearest it.
        let above = vec![
            zone((72, 83), (0.0, 0.5)),
            zone((72, 83), (0.5, 1.0)),
            zone((84, 127), (0.0, 1.0)),
        ];
        assert_eq!(
            started(above),
            ((72, 83), (0.5, 1.0)),
            "the loud layer nearest C4"
        );
    }
}
