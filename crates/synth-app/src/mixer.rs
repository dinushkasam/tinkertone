//! The Mixer (MVP design §2.10): a strip per track, the Reverb and Delay returns and up to
//! two more (v0.5 design §3), and the master, as in the approved mockup. Every control
//! edits the project, so each change is one undo step and the app sends it to the engine;
//! the meters show what the engine measured in its last buffer.

use eframe::egui::Popup;
use eframe::egui::{
    self, Align2, Color32, ComboBox, CornerRadius, DragValue, FontId, Grid, Id, Mesh, Painter,
    PopupCloseBehavior, Pos2, Rect, RectAlign, Response, RichText, Role, ScrollArea, Sense, Shape,
    Slider, Stroke, StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, text::LayoutJob, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{ICON_ADD, ICON_DELETE, ICON_POWER_SETTINGS_NEW};
use rtrb::Consumer;
use synth_core::automation::{BusParam, EffectParam, Param};
use synth_core::effects::{
    CompressorParams, DelayParams, DelayTime, EqCoefficients, EqParams, ReverbParams, RotaryParams,
};
use synth_core::engine::{MAX_TRACKS, RETURNS, Shared, Tap};
use synth_core::loudness::{FullPlay, Tracker};
use synth_core::mix::{
    ATTACK_MS_RANGE, CEILING_DB_RANGE, CompressorSettings, DECAY_S_RANGE, DELAY_MS_RANGE,
    DELAY_NOTE_RANGE, EQ_GAIN_DB_RANGE, ExtraReturn, FEEDBACK_RANGE, FREQ_HZ_RANGE, KNEE_DB_RANGE,
    LOW_CUT_HZ_RANGE, MAKEUP_DB_RANGE, PEAK_Q_RANGE, PRE_DELAY_MS_RANGE, RATIO_RANGE,
    RELEASE_MS_RANGE, RETURN_DB_RANGE, ReturnBus, Returns, SEND_DB_RANGE, SEND_OFF_DB,
    THRESHOLD_DB_RANGE,
};
use synth_core::song::{GAIN_DB_RANGE, PAN_RANGE, Project, Track};

use crate::actions::{self, Action, INSTRUMENT_DIALOG_OPEN};
use crate::library;
use crate::theme::{self, Palette};
use crate::tours::{self, Spot};
use crate::tracks::{name_stand_in, pan_label};
use crate::widgets::knob::{self, Knob, Readout, Travel};
use crate::widgets::meter::{FLOOR_DB, Meter};
use crate::widgets::spectrum::{Spectrum, axis_hz};

/// Why an automated track's fader or pan can't be moved, in its tooltip.
pub const GAIN_AUTOMATED: &str =
    "It follows the track's volume automation in Arrange. Clear it there to set it here.";
pub const PAN_AUTOMATED: &str =
    "It follows the track's pan automation in Arrange. Clear it there to set it here.";
pub const MASTER_AUTOMATED: &str =
    "It follows the master's volume automation in Arrange. Clear it there to set it here.";
pub const SEND_AUTOMATED: &str =
    "It follows the track's send automation in Arrange. Clear it there to set it here.";
pub const EFFECT_AUTOMATED: &str =
    "It follows its automation lane in Arrange. Clear the lane there to set it here.";

/// An effect setting's lane's value at the playhead, in its own units, if a lane moves it.
type LaneAt<'a> = &'a dyn Fn(EffectParam) -> Option<f32>;

/// Heights of a strip's sections, top to bottom, px. The fader takes the rest. The sends
/// take a row for each two returns.
const HEADER: f32 = 52.0;
const ROTARY: f32 = 56.0;
const EQ: f32 = 80.0;
const COMP: f32 = 56.0;
const SENDS: f32 = 80.0;
const PAN: f32 = 80.0;
/// The least the fader section gets; a shorter pane scrolls.
const FADER_MIN: f32 = 200.0;
/// Space around the strips, inside the tab's own margin, px.
const PAD: f32 = 4.0;
/// Gaps between strips in a group, and between the tracks, the returns and the master.
const STRIP_GAP: f32 = 8.0;
const GROUP_GAP: f32 = 20.0;
/// How much wider the master strip is than the others, px.
const MASTER_EXTRA: f32 = 24.0;
/// The width of the column after the returns holding Add return, px: room for its label,
/// and for its menu under it, clear of the master strip.
const ADD_WIDTH: f32 = 112.0;
/// The narrowest and the widest a strip gets; with more tracks than fit, the pane
/// scrolls. The narrowest keeps a strip's two knobs' labels and readouts apart.
const MIN_WIDTH: f32 = 124.0;
const MAX_WIDTH: f32 = 148.0;
/// Inner padding of a strip, px.
const INSET: f32 = 8.0;
/// The ticks of the fader's scale, dB.
const SCALE: [f32; 9] = [12.0, 6.0, 0.0, -6.0, -12.0, -24.0, -36.0, -48.0, -60.0];
/// A compressor's gain-reduction bar is full at this many dB.
const GR_FULL_DB: f32 = 12.0;
/// How fast a gain-reduction readout falls back, in dB per second.
const GR_FALL_DB_PER_S: f32 = 24.0;
/// The response curves span 20 Hz to 20 kHz, ±15 dB, drawn at this rate.
const CURVE_RATE: f32 = 48_000.0;
const CURVE_DB: f32 = 15.0;
/// The reverb's size, damping and width run from 0 to 1.
const UNIT: std::ops::RangeInclusive<f32> = 0.0..=1.0;

/// What the engine measured in its last buffer, for the meters.
#[derive(Clone, Debug, Default)]
pub struct Levels {
    /// Each track's left and right peaks, and its compressor's gain reduction in dB.
    tracks: [[f32; 2]; MAX_TRACKS],
    track_reductions: [f32; MAX_TRACKS],
    returns: [[f32; 2]; RETURNS],
    master: [f32; 2],
    master_reduction: f32,
    limiter_reduction: f32,
    /// What the Loudness readout shows: while playing, the last 3 s's loudness and the
    /// limiter's largest reduction since the play began; else the last full play's.
    loudness: Option<FullPlay>,
}

impl Levels {
    pub fn read(shared: &Shared, loudness: &Tracker) -> Self {
        Self {
            tracks: std::array::from_fn(|i| shared.track_peaks(i)),
            track_reductions: std::array::from_fn(|i| shared.track_gain_reduction_db(i)),
            returns: std::array::from_fn(|i| shared.return_peaks(i)),
            master: shared.master_peaks(),
            master_reduction: shared.master_gain_reduction_db(),
            limiter_reduction: shared.limiter_gain_reduction_db(),
            loudness: if shared.is_playing() {
                Some(FullPlay {
                    lufs: loudness.short_term(),
                    limiter_db: loudness.largest(),
                })
            } else {
                loudness.last()
            },
        }
    }
}

/// A gain reduction as a readout shows it, in dB (0 or more): it follows a deeper
/// reduction at once and falls back at [`GR_FALL_DB_PER_S`].
#[derive(Clone, Copy, Debug, Default)]
struct Reduction {
    db: f32,
}

impl Reduction {
    fn update(&mut self, db: f32, dt: f32) {
        self.db = db.max(self.db - GR_FALL_DB_PER_S * dt).max(0.0);
    }
}

/// A strip's meters: its level, a side each, and its compressor's gain reduction.
#[derive(Default)]
struct StripMeters {
    sides: [Meter; 2],
    reduction: Reduction,
}

impl StripMeters {
    fn update(&mut self, peaks: [f32; 2], reduction: f32, dt: f32) {
        for (meter, peak) in self.sides.iter_mut().zip(peaks) {
            meter.update(peak, dt);
        }
        self.reduction.update(reduction, dt);
    }

    fn level_db(&self) -> f32 {
        self.sides[0].level_db().max(self.sides[1].level_db())
    }

    fn clipped(&self) -> bool {
        self.sides.iter().any(Meter::clipped)
    }

    fn is_moving(&self) -> bool {
        self.sides.iter().any(Meter::is_moving) || self.reduction.db > 0.0
    }
}

/// The Mixer's own state: its meters, the spectrum of the strip it shows one for, how far
/// down a control of the pinned master strip asked to be scrolled into view, for the
/// strips to scroll to in the next frame, and where the strips last showed.
#[derive(Default)]
pub struct Mixer {
    tracks: [StripMeters; MAX_TRACKS],
    returns: [StripMeters; RETURNS],
    master: StripMeters,
    limiter: Reduction,
    master_scroll: Option<f32>,
    /// The strips' view, as last drawn: what of the strips is in sight. The layout tests
    /// read it, as a strip's controls past it, under the master's strip or past the pane,
    /// are hidden.
    #[cfg(test)]
    strips_view: Option<Rect>,
    spectrum: Spectrum,
    /// The strip the spectrum shows, since it was first drawn: the one whose EQ settings
    /// are open, else the selected track.
    tap: Option<Tap>,
    /// Whether a track's EQ settings, if open, are still the track's at their place. A
    /// popup is named by its place, so once tracks move or go (or for a new Mixer, which
    /// the app makes when tracks change otherwise) the next frame closes it, and the
    /// spectrum falls back to the selected track.
    eq_in_place: bool,
}

/// What the Mixer changed this frame, for the app to send to the engine.
#[derive(Debug, Default, PartialEq)]
pub struct MixerOutput {
    /// A track's gain, pan, mute, solo, sends, rotary speaker, EQ or compressor.
    pub mix: bool,
    /// A return's settings or level, or a return added or removed (which changes `mix` too:
    /// its sends go with it).
    pub returns: bool,
    /// The undo step a return added or removed makes, named for the one clicked: two
    /// returns alike leave the same song whichever goes, so the change can't tell.
    pub step: Option<String>,
    /// The master's EQ, compressor, gain or limiter.
    pub master: bool,
    /// Another track was selected.
    pub selected: bool,
}

/// Where the strips go: their width, the size of everything they cover, and how wide the
/// tracks' and returns' strips are together, which scroll beside the master's.
struct Geometry {
    width: f32,
    size: egui::Vec2,
    strips: f32,
    /// Whether the master's strip stays at the pane's right edge, the others scrolling
    /// beside it; else it scrolls with them, after the returns.
    pinned: bool,
    /// The least height that takes every section, padding included.
    least: f32,
}

impl Geometry {
    /// Strips for `tracks` tracks and `returns` returns in a pane `available` big: as wide
    /// as fit, within [`MIN_WIDTH`] and [`MAX_WIDTH`], and as tall as the pane, but at
    /// least tall enough for every section. The master's stays at the pane's right edge
    /// if two strips fit beside it: with fewer, a tour's step, which wants a whole strip
    /// in sight, would pull the strips back as they scroll past.
    fn new(available: egui::Vec2, tracks: usize, returns: usize) -> Self {
        let strips = tracks + returns;
        let add = if returns < RETURNS {
            ADD_WIDTH + STRIP_GAP
        } else {
            0.0
        };
        let gaps = (strips - 2) as f32 * STRIP_GAP + GROUP_GAP + add;
        let room = available.x - 2.0 * PAD - gaps - GROUP_GAP - MASTER_EXTRA;
        let width = (room / (strips + 1) as f32)
            .clamp(MIN_WIDTH, MAX_WIDTH)
            .floor();
        let height =
            HEADER + ROTARY + EQ + COMP + sends_height(returns) + PAN + FADER_MIN + 2.0 * PAD;
        let beside = available.x - 2.0 * PAD - GROUP_GAP - (width + MASTER_EXTRA);
        Self {
            width,
            size: vec2(available.x, available.y.max(height)),
            strips: strips as f32 * width + gaps,
            pinned: beside >= 2.0 * width + STRIP_GAP,
            least: height,
        }
    }

    /// The master strip's width.
    fn master(&self) -> f32 {
        self.width + MASTER_EXTRA
    }

    /// How wide the view the strips scroll in is, inside the pane's padding: beside the
    /// master's while it is pinned, else the pane's.
    fn view(&self) -> f32 {
        if self.pinned {
            self.size.x - 2.0 * PAD - GROUP_GAP - self.master()
        } else {
            self.size.x - 2.0 * PAD
        }
    }

    /// How wide what scrolls is, inside the pane's padding: the tracks' and returns'
    /// strips, and the master's after them unless it is pinned.
    fn scrolled(&self) -> f32 {
        if self.pinned {
            self.strips
        } else {
            self.strips + GROUP_GAP + self.master()
        }
    }
}

impl Mixer {
    /// Whether a meter or a gain-reduction readout is still falling, so the Mixer needs
    /// drawing again.
    pub fn meters_moving(&self) -> bool {
        (self.tracks.iter())
            .chain(&self.returns)
            .chain([&self.master])
            .any(StripMeters::is_moving)
            || self.limiter.db > 0.0
            || self.spectrum.is_moving()
    }

    /// The strip the spectrum shows, whose sound the engine is to send while the Mixer
    /// is in sight.
    pub fn tap(&self) -> Option<Tap> {
        self.tap
    }

    /// Takes the sound the engine sent of the strip shown, at `sample_rate`; none while
    /// the engine hasn't yet taken the strip shown ([`crate::audio::Audio::spectrum`]),
    /// so what it heard before is forgotten.
    pub fn hear(&mut self, queue: Option<&mut Consumer<f32>>, sample_rate: f32) {
        match queue {
            Some(queue) => self.spectrum.hear(queue, sample_rate),
            None => self.spectrum.clear(),
        }
    }

    /// A new output: the spectrum forgets the old one's sound. The new output starts
    /// with no tap, so the next frame sends it the strip shown.
    pub fn output_changed(&mut self) {
        self.spectrum.clear();
    }

    /// The strips' view, as last drawn.
    #[cfg(test)]
    pub fn strips_view(&self) -> Rect {
        self.strips_view.expect("the Mixer drawn")
    }

    /// Whether the spectrum shows anything.
    #[cfg(test)]
    pub fn spectrum_shown(&self) -> bool {
        self.spectrum.is_moving()
    }

    /// Track `from` went to place `to`: its meters and the spectrum's tap go with it.
    pub fn track_moved(&mut self, from: usize, to: usize) {
        if from < to {
            self.tracks[from..=to].rotate_left(1);
        } else {
            self.tracks[to..=from].rotate_right(1);
        }
        self.tap = self.tap.map(|tap| tap.moved(from, to));
        self.eq_in_place = false;
    }

    /// Track `track` is gone: the meters after it move up, and the spectrum's tap with
    /// them. A tap of the track removed is none, so the next frame's tap is another and
    /// the spectrum starts afresh: the track now in its place never shows its sound.
    pub fn track_removed(&mut self, track: usize) {
        self.tracks[track..].rotate_left(1);
        self.tracks[MAX_TRACKS - 1] = StripMeters::default();
        self.tap = self.tap.and_then(|tap| tap.removed(track));
        self.eq_in_place = false;
    }

    /// Shows the strips of `project`, `selected` the selected track's raised, with the
    /// meters at `levels`; `dt` is the time since the last frame, and `bpm` the tempo at
    /// the playhead, at which the delay's time switches between a note value and ms. An
    /// automated gain or pan shows its line's value at `playhead` (a tick), locked.
    /// While `locked` (an instrument file dialog is open for the selected track),
    /// selecting another strip waits; the mix stays live.
    #[expect(clippy::too_many_arguments)]
    pub fn show(
        &mut self,
        ui: &mut Ui,
        project: &mut Project,
        selected: &mut usize,
        levels: &Levels,
        dt: f32,
        bpm: f64,
        playhead: f64,
        locked: bool,
    ) -> MixerOutput {
        let count = project.tracks().len();
        for (i, meters) in self.tracks.iter_mut().enumerate() {
            if i < count {
                meters.update(levels.tracks[i], levels.track_reductions[i], dt);
            } else {
                *meters = StripMeters::default();
            }
        }
        for (meters, peaks) in self.returns.iter_mut().zip(levels.returns) {
            meters.update(peaks, 0.0, dt);
        }
        (self.master).update(levels.master, levels.master_reduction, dt);
        self.limiter.update(levels.limiter_reduction, dt);

        let names: Vec<String> = (0..project.returns().count())
            .map(|bus| return_name(project.returns(), bus))
            .collect();
        let sends = sends_height(names.len());
        let geometry = Geometry::new(ui.available_size(), count, names.len());
        let (pane, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
        let width = geometry.width;
        let base = ui.make_persistent_id("mixer");
        let mut out = MixerOutput::default();

        let track_eq = |i: usize| eq_popup(base.with(("track", i)).with("eq"));
        if !std::mem::replace(&mut self.eq_in_place, true) {
            for i in 0..MAX_TRACKS {
                Popup::close_id(ui.ctx(), track_eq(i));
            }
        }
        let master_eq = eq_popup(base.with("master").with("eq"));
        let tap = if Popup::is_id_open(ui.ctx(), master_eq) {
            Tap::Master
        } else {
            let open_track = (0..count).find(|&i| Popup::is_id_open(ui.ctx(), track_eq(i)));
            Tap::Track(open_track.unwrap_or(*selected))
        };
        if self.tap != Some(tap) {
            self.spectrum.clear();
            self.tap = Some(tap);
        }
        self.spectrum.update(dt);

        let mut returns = *project.returns();
        let mut removed = None;
        // The master's and the returns' effect lanes at the playhead, in their own units,
        // which their controls show, locked.
        let bus_lane = |param: BusParam| {
            let (BusParam::Master(e) | BusParam::Return(_, e)) = param else {
                return None;
            };
            (project.bus_automation().line(param))
                .value(playhead)
                .map(|v| e.from_line(v))
        };
        let master_lanes: [Option<f32>; EffectParam::MASTER] =
            std::array::from_fn(|e| bus_lane(BusParam::Master(EffectParam::ALL[e])));
        let return_lanes: [[Option<f32>; RETURN_LANES]; RETURNS] = std::array::from_fn(|n| {
            std::array::from_fn(|e| {
                bus_lane(BusParam::Return(
                    n as u8,
                    EffectParam::ALL[EffectParam::TRACK + e],
                ))
            })
        });

        let mut bus = *project.master_bus();
        let mut gain = project.master_gain_db();
        let mut master = Some(MasterStrip {
            id: base.with("master"),
            bus: &mut bus,
            gain: &mut gain,
            line: (project.bus_automation().line(BusParam::MasterGain)).value(playhead),
            lanes: master_lanes,
            meters: &mut self.master,
            spectrum: (tap == Tap::Master).then_some(&self.spectrum),
            limiter: self.limiter.db,
            loudness: levels.loudness,
            sends,
        });

        // The strips scroll either way in a view of their own, which alone keeps how far
        // they are scrolled. While pinned, the master's strip, beside it at the pane's
        // right edge, is drawn as far down as the strips are drawn in the same frame, so
        // the two never fall out of step. The wheel over it scrolls the strips' view, as
        // if over them; and a scroll its controls ask for (a tour's spot, a control given
        // the focus), which its own column catches, is the strips' in the next frame. One
        // scroll area holding both wouldn't do: a scroll area takes every scroll asked
        // inside it, on both axes, so the strips' view, scrolling sideways in it, would
        // swallow their controls' scrolls up and down.
        // The view's scroll bars are solid, shown while the strips overflow and taking
        // room of their own, so a user sees there are more strips, and the bar never
        // covers the faders' scales or the meters; the strips fill the height left.
        let view = Rect::from_min_size(pane.min, vec2(PAD + geometry.view(), pane.height()));
        let master_x = view.right() + GROUP_GAP;
        let column = Rect::from_min_max(pos2(master_x, pane.top()), pane.max - vec2(PAD, 0.0));
        if geometry.pinned && ui.rect_contains_pointer(column) {
            let wheel = ui.input(|i| i.smooth_scroll_delta().y);
            if wheel != 0.0 {
                ui.scroll_with_delta(vec2(0.0, wheel));
            }
        }
        let mut view_ui = ui.new_child(UiBuilder::new().max_rect(view));
        view_ui.spacing_mut().scroll = egui::style::ScrollStyle::solid();
        let mut area = ScrollArea::both()
            .id_salt(base.with("strips"))
            .auto_shrink(false);
        if let Some(y) = self.master_scroll.take() {
            area = area.vertical_scroll_offset(y);
        }
        let scrolled = area.show(&mut view_ui, |ui| {
            let height = ui.available_height().max(geometry.least);
            let size = vec2(PAD + geometry.scrolled() + PAD, height);
            let (content, _) = ui.allocate_exact_size(size, Sense::hover());
            let strips =
                Rect::from_min_max(content.min + vec2(PAD, PAD), content.max - vec2(0.0, PAD));
            let strip_at = |x: f32, w: f32| {
                Rect::from_min_max(pos2(x, strips.top()), pos2(x + w, strips.bottom()))
            };
            let mut x = strips.left();
            let mut spots = Vec::with_capacity(count);
            for (i, meters) in self.tracks.iter_mut().enumerate().take(count) {
                let rect = strip_at(x, width);
                let is_selected = *selected == i;
                let track = project.track_mut(i).expect("an existing track");
                let strip = TrackStrip {
                    id: base.with(("track", i)),
                    track,
                    place: i,
                    meters,
                    spectrum: (tap == Tap::Track(i)).then_some(&self.spectrum),
                    selected: is_selected,
                    locked,
                    playhead,
                    returns: &names,
                    sends,
                };
                let (changed, clicked, places) = strip.show(ui, rect);
                spots.push(places);
                // The strip takes an instrument dragged from the Library.
                library::drop_target(ui, rect, i);
                out.mix |= changed;
                if clicked && !is_selected {
                    *selected = i;
                    out.selected = true;
                }
                x += width + STRIP_GAP;
            }
            // Every strip's controls work in the tours' steps, the first strip's spotlit; it
            // is scrolled to only while no strip's is in sight, so a later one stays.
            for (k, spot) in STRIP_SPOTS.into_iter().enumerate() {
                tours::spots(ui, spot, spots.iter().map(|places| places[k]));
            }
            x += GROUP_GAP - STRIP_GAP;
            for (bus, meters) in self.returns.iter_mut().enumerate().take(names.len()) {
                let rect = strip_at(x, width);
                let strip = ReturnStrip {
                    id: base.with(("return", bus)),
                    name: &names[bus],
                    meters,
                    sends,
                    lanes: return_lanes[bus],
                };
                match bus {
                    0 => strip.reverb(ui, rect, Some(Spot::Reverb), &mut returns.reverb),
                    1 => strip.delay(ui, rect, Some(Spot::Delay), &mut returns.delay, bpm),
                    _ => {
                        match &mut returns.extra_mut()[bus - 2] {
                            ExtraReturn::Reverb(params) => strip.reverb(ui, rect, None, params),
                            ExtraReturn::Delay(params) => strip.delay(ui, rect, None, params, bpm),
                        }
                        let at = pos2(rect.right() - INSET - 10.0, rect.top() + 22.0);
                        let help = "Removes the return, and every track's send to it.";
                        let name = format!("Remove {}", names[bus]);
                        let id = base.with(("remove return", bus));
                        if icon_button(ui, at, id, &name, "Remove return", help, ICON_DELETE)
                            .clicked()
                        {
                            removed = Some(bus);
                        }
                    }
                }
                x += width + STRIP_GAP;
            }
            if names.len() < RETURNS {
                let rect = Rect::from_min_size(pos2(x, strips.top()), vec2(ADD_WIDTH, 40.0));
                if let Some(bus) = add_return(ui, rect, base.with("add return"))
                    && returns.add(bus)
                {
                    out.step = Some(format!("Add {}", return_name(&returns, names.len())));
                }
            }
            if !geometry.pinned
                && let Some(master) = master.take()
            {
                let left = strips.left() + geometry.strips + GROUP_GAP;
                master.show(ui, strip_at(left, geometry.master()));
            }
            scroll_to_focus(ui);
            content
        });
        #[cfg(test)]
        {
            self.strips_view = Some(scrolled.inner_rect);
        }
        if returns != *project.returns() && project.set_returns(returns) {
            out.returns = true;
        }
        if let Some(bus) = removed
            && project.remove_return(bus)
        {
            out.returns = true;
            out.mix = true;
            out.step = Some(format!("Remove {}", names[bus]));
        }

        if let Some(master) = master {
            // As tall as the strips' view and their content, drawn as far down as they
            // were; its own column takes no input, only the scrolls its controls ask for.
            let content = scrolled.inner;
            let drawn = scrolled.inner_rect.top() - content.top();
            let most = (content.height() - scrolled.inner_rect.height()).max(0.0);
            let column = Rect::from_min_max(
                column.min,
                pos2(column.right(), scrolled.inner_rect.bottom()),
            );
            let mut column_ui = ui.new_child(UiBuilder::new().max_rect(column));
            let followed = ScrollArea::vertical()
                .id_salt(base.with("master column"))
                .auto_shrink(false)
                .scroll_source(egui::scroll_area::ScrollSource::NONE)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .vertical_scroll_offset(drawn)
                .show(&mut column_ui, |ui| {
                    let size = vec2(geometry.master(), content.height());
                    let (content, _) = ui.allocate_exact_size(size, Sense::hover());
                    master.show(ui, content.shrink2(vec2(0.0, PAD)));
                    scroll_to_focus(ui);
                });
            let asked = followed.state.clamped_offset().y;
            if (asked - drawn.clamp(0.0, most)).abs() >= 0.5 {
                self.master_scroll = Some(asked);
            }
        }
        if gain != project.master_gain_db() {
            project.set_master_gain_db(gain);
            out.master = true;
        }
        if bus != *project.master_bus() && project.set_master_bus(bus) {
            out.master = true;
        }
        out
    }
}

/// Scrolls the view `ui` is in to the control that has just taken the keyboard focus, if
/// `ui` drew it and hides all of it. egui doesn't, and a control the view hides, under the
/// master's strip or past an edge, would take keys out of sight. One partly in sight stays
/// put, its focus ring round the part shown: a tall fader would otherwise pull the view
/// away from what the user was at, and a control clicked is always partly in sight.
/// A control is `ui`'s if it is in `ui`'s layer and clipped as `ui` clips: egui clips each
/// control's interactive part to its `Ui`'s clip, and the strips' view and the master's
/// column don't overlap.
fn scroll_to_focus(ui: &Ui) {
    let Some(control) = (ui.memory(|m| m.focused())).and_then(|id| ui.ctx().read_response(id))
    else {
        return;
    };
    let drawn_here = control.layer_id == ui.layer_id()
        && control.interact_rect == control.rect.intersect(ui.clip_rect());
    let hidden = !control.interact_rect.is_positive();
    if control.gained_focus() && drawn_here && hidden {
        ui.scroll_to_rect(control.rect, None);
    }
}

// ---------------------------------------------------------------------------------------
// The strips

/// The tours' spots each track strip has, in the order [`TrackStrip::show`] gives their
/// places.
const STRIP_SPOTS: [Spot; 5] = [
    Spot::Eq,
    Spot::Compressor,
    Spot::Sends,
    Spot::Pan,
    Spot::Fader,
];

/// A track's strip (MVP design §2.10): name and colour, rotary speaker, EQ, compressor,
/// sends, pan, M and S, and the fader beside its meter.
struct TrackStrip<'a> {
    id: Id,
    track: &'a mut Track,
    /// Its track's place, which names it while the track's name is blank.
    place: usize,
    meters: &'a mut StripMeters,
    /// The spectrum to draw behind its EQ curve, if it is the strip shown.
    spectrum: Option<&'a Spectrum>,
    selected: bool,
    /// Selecting it waits for an instrument file dialog.
    locked: bool,
    /// The playhead's tick, where an automated gain or pan shows its line's value.
    playhead: f64,
    /// The returns' names, a send to each.
    returns: &'a [String],
    /// The sends section's height.
    sends: f32,
}

impl TrackStrip<'_> {
    /// Returns whether the mix changed, whether the strip's header was clicked, and where
    /// its [`STRIP_SPOTS`] are.
    fn show(self, ui: &mut Ui, rect: Rect) -> (bool, bool, [Rect; 5]) {
        let p = theme::palette(ui.visuals());
        let Self {
            id,
            track,
            place,
            meters,
            spectrum,
            selected,
            locked,
            playhead,
            returns,
            sends,
        } = self;
        let colour = theme::track_colour(track.colour);
        card(ui.painter(), &p, rect, colour, selected);
        let mut s = Sections::new(rect);
        // A blank name shows its stand-in, muted, and names the strip's controls.
        let stand_in = name_stand_in(&track.name, place);
        let name = stand_in.clone().unwrap_or_else(|| track.name.clone());
        let header_rect = s.next(HEADER);
        // Waiting, it can't be clicked, and says why.
        let mut header_ui = ui.new_child(UiBuilder::new().max_rect(header_rect));
        if locked {
            header_ui.disable();
        }
        let header = header_ui.interact(header_rect, id.with("header"), Sense::click());
        header.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &name));
        let dim = track.mute || stand_in.is_some();
        paint_header(ui, &p, header_rect, &name, &track.instrument.name, dim);
        let help = "Selects the track: Sound and the Piano roll show it, and the keyboard \
                    plays it.";
        let waiting = if locked {
            Err(INSTRUMENT_DIALOG_OPEN)
        } else {
            Ok(())
        };
        let clicked = actions::describe(header, &name, help, waiting).clicked();

        // The effects' lanes at the playhead, in their own units, which their controls show.
        let lanes: [Option<f32>; EffectParam::TRACK] = std::array::from_fn(|i| {
            let e = EffectParam::ALL[i];
            (track.automation().line(Param::Effect(e)))
                .value(playhead)
                .map(|v| e.from_line(v))
        });
        let lane = |e: EffectParam| lanes.get(e.index()).copied().flatten();
        let rotary = s.next(ROTARY);
        let mut changed = rotary_section(
            ui,
            rotary,
            id.with("rotary"),
            &name,
            &mut track.rotary,
            lane(EffectParam::RotarySpeed),
        );
        let (eq, compressor) = (s.next(EQ), s.next(COMP));
        changed |= eq_section(
            ui,
            eq,
            id.with("eq"),
            &name,
            &mut track.eq,
            colour,
            spectrum,
            &lane,
        );
        changed |= compressor_section(
            ui,
            compressor,
            id.with("compressor"),
            &name,
            &mut track.compressor,
            meters.reduction.db,
            &lane,
        );

        let sends = s.next(sends);
        separator(ui.painter(), &p, sends);
        let (left, right) = knob_columns(sends);
        for (bus, label) in returns.iter().enumerate() {
            let x = if bus % 2 == 0 { left } else { right };
            let y = sends.top() + 10.0 + knob::RADIUS + SENDS * (bus / 2) as f32;
            // The first two read "the reverb" and "the delay", as they always have.
            let to = match bus {
                0 | 1 => format!("the {}", label.to_lowercase()),
                _ => label.clone(),
            };
            let help =
                format!("How much of the track goes to {to}, after its fader; none at the bottom.");
            let what = format!("{} send", label.to_lowercase());
            let travel = Travel::linear(SEND_DB_RANGE, SEND_OFF_DB);
            let name = format!("{name} {what}");
            // While automated, it shows the line's value at the playhead, locked.
            let line = (track.automation().line(Param::Send(bus as u8))).value(playhead);
            let mut value = line.unwrap_or(track.all_sends_db()[bus]);
            let mut send_ui = ui.new_child(UiBuilder::new().max_rect(sends));
            if line.is_some() {
                send_ui.disable();
            }
            let knob = Knob::new(&mut value, travel, label, send_text, &help)
                .name(&name)
                .why_disabled(SEND_AUTOMATED);
            if knob
                .show(&mut send_ui, pos2(x, y), id.with(&what))
                .changed()
                && line.is_none()
            {
                *track.send_db_mut(bus) = value;
                changed = true;
            }
        }

        let pan = s.next(PAN);
        separator(ui.painter(), &p, pan);
        let y = pan.top() + 10.0 + knob::RADIUS;
        let travel = Travel::linear(PAN_RANGE, 0.0);
        let pan_name = format!("{name} pan");
        // While automated, the pan and the fader show the line's value at the playhead,
        // locked.
        let automated = |param| track.automation().line(param).value(playhead);
        let (gain_line, pan_line) = (automated(Param::Gain), automated(Param::Pan));
        let mut pan_value = pan_line.unwrap_or(track.pan);
        let mut pan_ui = ui.new_child(UiBuilder::new().max_rect(pan));
        if pan_line.is_some() {
            pan_ui.disable();
        }
        let knob = Knob::new(
            &mut pan_value,
            travel,
            "Pan",
            pan_label,
            "Where the track sits.",
        )
        .bipolar()
        .name(&pan_name)
        .why_disabled(PAN_AUTOMATED);
        if knob
            .show(&mut pan_ui, pos2(left, y), id.with("pan"))
            .changed()
            && pan_line.is_none()
        {
            track.pan = pan_value;
            changed = true;
        }
        let chip = vec2(22.0, 22.0);
        let mute = Rect::from_center_size(pos2(right - 13.0, y), chip);
        let solo = Rect::from_center_size(pos2(right + 13.0, y), chip);
        changed |= chip_toggle(
            ui,
            mute,
            id,
            &name,
            Action::Mute,
            "M",
            &mut track.mute,
            theme::WARNING,
        );
        changed |= chip_toggle(
            ui,
            solo,
            id,
            &name,
            Action::Solo,
            "S",
            &mut track.solo,
            p.accent,
        );

        let fader_rect = s.rest();
        let mut gain = gain_line.unwrap_or(track.gain_db);
        let fader = Fader {
            id: id.with("fader"),
            name: &name,
            what: "gain",
            help: "The track's volume, −60 to +12 dB.",
            db: &mut gain,
            range: GAIN_DB_RANGE,
            meters,
            limiter: None,
            locked: gain_line.map(|_| GAIN_AUTOMATED),
        };
        if fader.show(ui, fader_rect) && gain_line.is_none() {
            track.gain_db = gain;
            changed = true;
        }
        let spots = [eq, compressor, sends, pan, fader_rect];
        (changed, clicked, spots)
    }
}

/// A return's strip (MVP design §2.10), named `name`: its effect's settings and its
/// level.
struct ReturnStrip<'a> {
    id: Id,
    name: &'a str,
    meters: &'a mut StripMeters,
    /// The sends section's height, which its rows of knobs share with the EQ's,
    /// compressor's and pan's.
    sends: f32,
    /// Its effect's lanes at the playhead, in their own units, in [`EffectParam::ALL`]'s
    /// order from the reverb's decay: a knob a lane moves shows it, locked.
    lanes: [Option<f32>; RETURN_LANES],
}

/// A reverb knob: its value, travel, label, readout, help, centre, and its lane's value
/// at the playhead, if a lane moves it.
type ReverbKnob<'a> = (
    &'a mut f32,
    Travel,
    &'static str,
    Readout,
    &'static str,
    Pos2,
    Option<f32>,
);

/// The effect settings a return's lanes can move: the reverb's, then the delay's.
const RETURN_LANES: usize = EffectParam::COUNT - EffectParam::TRACK;

/// A knob for an effect setting that `lane` (its lane's value at the playhead) may move:
/// while it does, the knob shows the lane's value, locked, saying why.
#[expect(clippy::too_many_arguments)]
fn lane_knob(
    ui: &mut Ui,
    value: &mut f32,
    lane: Option<f32>,
    travel: Travel,
    label: &str,
    readout: Readout,
    help: &str,
    name: &str,
    centre: Pos2,
    id: Id,
) {
    let mut shown = lane.unwrap_or(*value);
    let mut knob_ui = ui.new_child(UiBuilder::new().max_rect(ui.max_rect()));
    if lane.is_some() {
        knob_ui.disable();
    }
    let knob = Knob::new(&mut shown, travel, label, readout, help)
        .name(name)
        .why_disabled(EFFECT_AUTOMATED);
    if knob.show(&mut knob_ui, centre, id).changed() && lane.is_none() {
        *value = shown;
    }
}

impl ReturnStrip<'_> {
    /// Its card, at `spot` for the tours, and header; the sections under it.
    fn frame(&self, ui: &mut Ui, rect: Rect, spot: Option<Spot>) -> Sections {
        let p = theme::palette(ui.visuals());
        if let Some(spot) = spot {
            tours::spot(ui, spot, rect);
        }
        card(ui.painter(), &p, rect, p.muted, false);
        let mut s = Sections::new(rect);
        paint_header(ui, &p, s.next(HEADER), self.name, "Return", false);
        s
    }

    /// Its fader in `rect`, for `level_db`; `what` says what comes back.
    fn fader(self, ui: &mut Ui, rect: Rect, what: &str, level_db: &mut f32) {
        let help = format!("How loud {what} comes back into the mix, −60 to +12 dB.");
        let fader = Fader {
            id: self.id.with("fader"),
            name: self.name,
            what: "level",
            help: &help,
            db: level_db,
            range: RETURN_DB_RANGE,
            meters: self.meters,
            limiter: None,
            locked: None,
        };
        fader.show(ui, rect);
    }

    /// A reverb: size, decay, damping, pre-delay and width, and its level.
    fn reverb(
        self,
        ui: &mut Ui,
        rect: Rect,
        spot: Option<Spot>,
        bus: &mut ReturnBus<ReverbParams>,
    ) {
        let p = theme::palette(ui.visuals());
        let (id, name, lanes) = (self.id, self.name, self.lanes);
        let mut s = self.frame(ui, rect, spot);
        let rows = return_rows(&mut s, self.sends);
        separator(ui.painter(), &p, rows[0]);
        let (left, right) = knob_columns(rows[0]);
        let y = |row: Rect| row.top() + 14.0 + knob::RADIUS;
        let defaults = ReverbParams::default();
        let r = &mut bus.params;
        // Size and pre-delay move the delay lines, so no lane moves them.
        let lane = |e: EffectParam| lanes[e.index() - EffectParam::TRACK];
        let knobs: [ReverbKnob; 5] = [
            (
                &mut r.size,
                Travel::linear(UNIT, defaults.size),
                "Size",
                percent,
                "How big the room sounds.",
                pos2(left, y(rows[0])),
                None,
            ),
            (
                &mut r.decay_s,
                Travel::log(DECAY_S_RANGE, defaults.decay_s),
                "Decay",
                seconds,
                "How long the tail takes to die away by 60 dB.",
                pos2(right, y(rows[0])),
                lane(EffectParam::DecayS),
            ),
            (
                &mut r.damping,
                Travel::linear(UNIT, defaults.damping),
                "Damping",
                percent,
                "How much sooner the highs die away than the lows.",
                pos2(left, y(rows[1])),
                lane(EffectParam::Damping),
            ),
            (
                &mut r.pre_delay_ms,
                Travel::linear(PRE_DELAY_MS_RANGE, defaults.pre_delay_ms),
                "Pre-delay",
                ms_text,
                "How long before the reverb starts.",
                pos2(right, y(rows[1])),
                None,
            ),
            (
                &mut r.width,
                Travel::linear(UNIT, defaults.width),
                "Width",
                percent,
                "How wide the reverb spreads, from mono to full stereo.",
                pos2(rows[2].center().x, y(rows[2])),
                lane(EffectParam::Width),
            ),
        ];
        for (value, travel, label, readout, help, centre, lane) in knobs {
            let name = format!("{name} {}", label.to_lowercase());
            let id = id.with(label);
            lane_knob(
                ui, value, lane, travel, label, readout, help, &name, centre, id,
            );
        }
        self.fader(ui, s.rest(), "the reverb", &mut bus.level_db);
    }

    /// A delay: its time in note values or ms, feedback, high cut and ping-pong, and its
    /// level. `bpm` turns note values into ms and back.
    fn delay(
        self,
        ui: &mut Ui,
        rect: Rect,
        spot: Option<Spot>,
        bus: &mut ReturnBus<DelayParams>,
        bpm: f64,
    ) {
        let p = theme::palette(ui.visuals());
        let (id, name, lanes) = (self.id, self.name, self.lanes);
        let lane = |e: EffectParam| lanes[e.index() - EffectParam::TRACK];
        let mut s = self.frame(ui, rect, spot);
        let rows = return_rows(&mut s, self.sends);
        separator(ui.painter(), &p, rows[0]);
        let d = &mut bus.params;
        delay_time(ui, rows[0], id, name, &mut d.time, bpm);

        let (left, right) = knob_columns(rows[1]);
        let y = rows[1].top() + 14.0 + knob::RADIUS;
        let defaults = DelayParams::default();
        let help = "How loud each repeat is against the one before.";
        let travel = Travel::linear(FEEDBACK_RANGE, defaults.feedback);
        let (lane_value, knob) = (lane(EffectParam::Feedback), format!("{name} feedback"));
        let at = (pos2(left, y), id.with("feedback"));
        let (label, readout) = ("Feedback", percent as Readout);
        lane_knob(
            ui,
            &mut d.feedback,
            lane_value,
            travel,
            label,
            readout,
            help,
            &knob,
            at.0,
            at.1,
        );
        let help = "Each repeat loses the highs above this.";
        let travel = Travel::log(FREQ_HZ_RANGE, defaults.high_cut_hz);
        let (lane_value, knob) = (lane(EffectParam::HighCutHz), format!("{name} high cut"));
        let at = (pos2(right, y), id.with("high cut"));
        let (label, readout) = ("High cut", hz_text as Readout);
        lane_knob(
            ui,
            &mut d.high_cut_hz,
            lane_value,
            travel,
            label,
            readout,
            help,
            &knob,
            at.0,
            at.1,
        );

        let row = rows[2].shrink2(vec2(INSET, 0.0));
        let switch = Rect::from_min_size(pos2(row.left(), row.top() + 22.0), vec2(30.0, 16.0));
        let text_width = 72.0;
        let hit = Rect::from_min_max(
            switch.min,
            pos2(switch.right() + 8.0 + text_width, switch.bottom()),
        );
        let response = ui.interact(hit.expand(4.0), id.with("ping-pong"), Sense::click());
        let on = d.ping_pong;
        let switch_name = format!("{name} ping-pong");
        response.widget_info(|| WidgetInfo::selected(Role::Switch, true, on, &switch_name));
        let help = "The repeats bounce between left and right.";
        if actions::describe(response, "Ping-pong", help, Ok(())).clicked() {
            d.ping_pong = !d.ping_pong;
        }
        let painter = ui.painter();
        let on = d.ping_pong;
        painter.rect_filled(switch, 8.0, if on { p.accent } else { p.border });
        let x = if on {
            switch.right() - 8.0
        } else {
            switch.left() + 8.0
        };
        let dot = if on { Color32::WHITE } else { p.panel };
        painter.circle_filled(pos2(x, switch.center().y), 5.5, dot);
        painter.text(
            pos2(switch.right() + 8.0, switch.center().y),
            Align2::LEFT_CENTER,
            "Ping-pong",
            FontId::proportional(theme::TEXT_SIZE),
            p.text,
        );
        self.fader(ui, s.rest(), "the delay", &mut bus.level_db);
    }
}

/// Return `bus`'s name: the Reverb and the Delay, then each after them numbered among
/// those of its kind, as "Reverb 2" or "Delay 2".
pub fn return_name(returns: &Returns, bus: usize) -> String {
    let is_delay = |b: usize| match b {
        0 => false,
        1 => true,
        _ => matches!(returns.extra()[b - 2], ExtraReturn::Delay(_)),
    };
    let kind = is_delay(bus);
    let word = if kind { "Delay" } else { "Reverb" };
    match (0..=bus).filter(|&b| is_delay(b) == kind).count() {
        1 => word.to_owned(),
        n => format!("{word} {n}"),
    }
}

/// The sends section's height for `returns` returns: a row of two knobs for each two.
fn sends_height(returns: usize) -> f32 {
    SENDS * returns.div_ceil(2) as f32
}

/// Add return, a button in `rect` carded as a strip is, with a menu of the two effects
/// under it, as wide as it, so the menu stays clear of the master strip; the return
/// chosen, if one was.
fn add_return(ui: &mut Ui, rect: Rect, id: Id) -> Option<ExtraReturn> {
    let p = theme::palette(ui.visuals());
    let help = "Adds a return, a reverb or a delay of its own, with a send on every track. \
                A song has up to four.";
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Add return"));
    let response = actions::describe(response, "Add return", help, Ok(()));
    let painter = ui.painter();
    let fill = if response.hovered() {
        p.raised
    } else {
        p.panel
    };
    let stroke = Stroke::new(1.0, p.border);
    painter.rect(rect, theme::PANEL_RADIUS, fill, stroke, StrokeKind::Inside);
    let icon = pos2(rect.left() + INSET + 8.0, rect.center().y);
    painter.text(
        icon,
        Align2::CENTER_CENTER,
        ICON_ADD.codepoint,
        FontId::new(16.0, ICON_ADD.font_family()),
        p.text,
    );
    painter.text(
        pos2(icon.x + 14.0, rect.center().y),
        Align2::LEFT_CENTER,
        "Add return",
        FontId::proportional(theme::TEXT_SIZE),
        p.text,
    );
    let mut added = None;
    Popup::from_toggle_button_response(&response)
        .align(RectAlign::BOTTOM_START)
        .align_alternatives(&[])
        .width(rect.width())
        .close_behavior(PopupCloseBehavior::CloseOnClick)
        .show(|ui| {
            if ui.button("Reverb").clicked() {
                added = Some(ExtraReturn::Reverb(ReturnBus::default()));
            }
            if ui.button("Delay").clicked() {
                added = Some(ExtraReturn::Delay(ReturnBus::default()));
            }
        });
    added
}

/// A small button at `centre` showing `icon`, named `name` for screen readers and
/// explained by `label` and `help`.
fn icon_button(
    ui: &mut Ui,
    centre: Pos2,
    id: Id,
    name: &str,
    label: &str,
    help: &str,
    icon: MaterialIcon,
) -> Response {
    let p = theme::palette(ui.visuals());
    let rect = Rect::from_center_size(centre, vec2(20.0, 20.0));
    let response = ui.interact(rect, id, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let response = actions::describe(response, label, help, Ok(()));
    let fill = if response.hovered() {
        p.raised
    } else {
        p.background
    };
    let painter = ui.painter();
    painter.rect_filled(rect, theme::CHIP_RADIUS, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icon.codepoint,
        FontId::new(14.0, icon.font_family()),
        p.muted,
    );
    response
}

/// The note values the delay offers, as fractions of a whole note, with their names:
/// from a whole note to a 64th, each straight, dotted and as a triplet, within
/// [`DELAY_NOTE_RANGE`].
pub(crate) const NOTE_VALUES: [(f32, &str, &str); 19] = [
    (1.0, "1/1", ""),
    (2.0 / 3.0, "1/1T", "triplet"),
    (3.0 / 4.0, "1/2.", "dotted"),
    (1.0 / 2.0, "1/2", ""),
    (1.0 / 3.0, "1/2T", "triplet"),
    (3.0 / 8.0, "1/4.", "dotted"),
    (1.0 / 4.0, "1/4", ""),
    (1.0 / 6.0, "1/4T", "triplet"),
    (3.0 / 16.0, "1/8.", "dotted"),
    (1.0 / 8.0, "1/8", ""),
    (1.0 / 12.0, "1/8T", "triplet"),
    (3.0 / 32.0, "1/16.", "dotted"),
    (1.0 / 16.0, "1/16", ""),
    (1.0 / 24.0, "1/16T", "triplet"),
    (3.0 / 64.0, "1/32.", "dotted"),
    (1.0 / 32.0, "1/32", ""),
    (1.0 / 48.0, "1/32T", "triplet"),
    (3.0 / 128.0, "1/64.", "dotted"),
    (1.0 / 64.0, "1/64", ""),
];

/// The note value in [`NOTE_VALUES`] nearest `value` (a fraction of a whole note), by
/// ratio.
pub fn nearest_note(value: f32) -> (f32, &'static str, &'static str) {
    let distance = |v: f32| (v / value).ln().abs();
    NOTE_VALUES
        .into_iter()
        .min_by(|a, b| distance(a.0).total_cmp(&distance(b.0)))
        .expect("note values")
}

/// A note value (a fraction of a whole note) at `bpm`, in ms.
fn note_ms(value: f32, bpm: f64) -> f32 {
    (f64::from(value) * 4.0 * 60_000.0 / bpm) as f32
}

/// `time` in the other unit at `bpm`, keeping the echo where it was: ms within
/// [`DELAY_MS_RANGE`], or the nearest note value offered.
fn switched(time: DelayTime, bpm: f64) -> DelayTime {
    match time {
        DelayTime::Note(value) => {
            let ms = note_ms(value, bpm);
            DelayTime::Ms(
                ms.round()
                    .clamp(*DELAY_MS_RANGE.start(), *DELAY_MS_RANGE.end()),
            )
        }
        DelayTime::Ms(ms) => {
            let value = (f64::from(ms) * bpm / (4.0 * 60_000.0)) as f32;
            let value = value.clamp(*DELAY_NOTE_RANGE.start(), *DELAY_NOTE_RANGE.end());
            DelayTime::Note(nearest_note(value).0)
        }
    }
}

/// The delay's time: Note or ms, then a note value to pick or a number of ms. `strip`
/// names its controls.
fn delay_time(ui: &mut Ui, row: Rect, id: Id, strip: &str, time: &mut DelayTime, bpm: f64) {
    let p = theme::palette(ui.visuals());
    let inner = row.shrink2(vec2(INSET, 0.0));
    let label_y = inner.top() + 22.0;
    ui.painter().text(
        pos2(inner.left(), label_y),
        Align2::LEFT_CENTER,
        "Time",
        FontId::proportional(theme::SMALL_SIZE),
        p.muted,
    );
    let ms_rect = Rect::from_min_size(pos2(inner.right() - 28.0, label_y - 9.0), vec2(28.0, 18.0));
    let note_rect =
        Rect::from_min_size(pos2(ms_rect.left() - 40.0, ms_rect.top()), vec2(38.0, 18.0));
    let in_notes = matches!(time, DelayTime::Note(_));
    let segments = [
        (
            note_rect,
            "Note",
            format!("{strip} time as a note value"),
            "The time follows the tempo, as a note value.",
            true,
        ),
        (
            ms_rect,
            "ms",
            format!("{strip} time in ms"),
            "The time is a number of milliseconds, whatever the tempo.",
            false,
        ),
    ];
    let time_name = format!("{strip} time");
    for (rect, text, segment_name, help, notes) in segments {
        let on = in_notes == notes;
        let response = ui.interact(rect, id.with(text), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, &segment_name));
        if actions::describe(response, text, help, Ok(())).clicked() && !on {
            *time = switched(*time, bpm);
        }
        segment(ui.painter(), &p, rect, text, on, true);
    }

    let field = Rect::from_min_size(
        pos2(inner.left(), label_y + 16.0),
        vec2(inner.width(), theme::CONTROL_HEIGHT),
    );
    let help = "How long until each repeat.";
    match time {
        DelayTime::Note(value) => {
            let (_, name, kind) = nearest_note(*value);
            let exact = NOTE_VALUES.iter().any(|&(v, ..)| v == *value);
            let shown = if exact {
                name.to_owned()
            } else {
                format!("≈{name}")
            };
            let mut job = LayoutJob::default();
            job.append(
                &shown,
                0.0,
                egui::TextFormat::simple(theme::number_font(), p.text),
            );
            job.append(
                kind,
                6.0,
                egui::TextFormat::simple(FontId::proportional(theme::SMALL_SIZE), p.muted),
            );
            let mut chosen = *value;
            let menu = ui.scope_builder(UiBuilder::new().max_rect(field), |ui| {
                ComboBox::from_id_salt(id.with("note value"))
                    .selected_text(job)
                    .width(field.width())
                    .height(f32::INFINITY)
                    .show_ui(ui, |ui| {
                        for (v, name, kind) in NOTE_VALUES {
                            let text = if kind.is_empty() {
                                name.to_owned()
                            } else {
                                format!("{name}  {kind}")
                            };
                            ui.selectable_value(&mut chosen, v, text);
                        }
                    })
            });
            let response = menu.inner.response;
            response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, &time_name));
            actions::describe(response, "Time", help, Ok(()));
            if chosen != *value {
                *time = DelayTime::Note(chosen);
            }
        }
        DelayTime::Ms(ms) => {
            let drag = DragValue::new(ms)
                .range(DELAY_MS_RANGE)
                .speed(1.0)
                .fixed_decimals(0)
                .suffix(" ms");
            let response = ui.put(field, drag);
            response.widget_info(|| WidgetInfo {
                label: Some(time_name.clone()),
                ..WidgetInfo::drag_value(true, f64::from(*ms))
            });
            actions::describe(response, "Time", help, Ok(()));
        }
    }
}

/// The master strip (MVP design §2.10): EQ, compressor, the limiter's ceiling, and the
/// fader beside a meter that also shows the limiter's gain reduction.
struct MasterStrip<'a> {
    id: Id,
    bus: &'a mut synth_core::mix::MasterBus,
    gain: &'a mut f32,
    /// Its volume line's value at the playhead, which the fader shows, locked, while the
    /// master's volume is automated.
    line: Option<f32>,
    /// Its EQ's and compressor's lanes at the playhead, in their own units, which their
    /// settings show, locked.
    lanes: [Option<f32>; EffectParam::MASTER],
    meters: &'a mut StripMeters,
    /// The spectrum to draw behind its EQ curve, if it is the strip shown.
    spectrum: Option<&'a Spectrum>,
    /// The limiter's gain reduction, dB.
    limiter: f32,
    loudness: Option<FullPlay>,
    /// The track strips' sends section's height, which the limiter's section grows by.
    sends: f32,
}

impl MasterStrip<'_> {
    fn show(self, ui: &mut Ui, rect: Rect) {
        let p = theme::palette(ui.visuals());
        let Self {
            id,
            bus,
            gain,
            line,
            lanes,
            meters,
            spectrum,
            limiter,
            loudness,
            sends,
        } = self;
        let lane = |e: EffectParam| lanes.get(e.index()).copied().flatten();
        tours::spot(ui, Spot::Master, rect);
        card(ui.painter(), &p, rect, p.muted, false);
        let mut s = Sections::new(rect);
        paint_header(ui, &p, s.next(HEADER), "Master", "Output", false);
        // The master has no rotary speaker: a blank band in its place lines its rows up
        // with the tracks'.
        s.next(ROTARY);
        let eq = s.next(EQ);
        eq_section(
            ui,
            eq,
            id.with("eq"),
            "Master",
            &mut bus.eq,
            p.text,
            spectrum,
            &lane,
        );
        compressor_section(
            ui,
            s.next(COMP),
            id.with("compressor"),
            "Master",
            &mut bus.compressor,
            meters.reduction.db,
            &lane,
        );

        let section = s.next(sends + PAN);
        tours::spot(ui, Spot::Limiter, section);
        separator(ui.painter(), &p, section);
        section_label(ui.painter(), &p, section, "Limiter", true);
        // Close under the label, so the readouts below have room.
        let centre = pos2(section.center().x, section.top() + 24.0 + knob::RADIUS);
        let ceiling = &mut bus.limiter.ceiling_db;
        let help = "The loudest the output gets: the limiter turns peaks down to it.";
        let travel = Travel::linear(CEILING_DB_RANGE, -1.0);
        Knob::new(ceiling, travel, "Ceiling", db_text, help)
            .name("Limiter ceiling")
            .show(ui, centre, id.with("ceiling"));
        let row = |y: f32, label: &str, value: String| {
            let painter = ui.painter();
            painter.text(
                pos2(section.left() + INSET + 2.0, y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(theme::SMALL_SIZE),
                p.muted,
            );
            painter.text(
                pos2(section.right() - INSET - 2.0, y),
                Align2::RIGHT_CENTER,
                value,
                theme::number_font(),
                p.text,
            );
            let x = section.x_range().shrink(INSET);
            Rect::from_x_y_ranges(x, y - 9.0..=y + 9.0)
        };
        row(section.bottom() - 56.0, "Reduction", db_text(-limiter));
        let (lufs, largest) = match loudness {
            Some(play) => (lufs_text(play.lufs), db_text(-play.limiter_db)),
            None => ("—".to_owned(), "—".to_owned()),
        };
        let readout = row(section.bottom() - 37.0, "Loudness", lufs.clone()).union(row(
            section.bottom() - 18.0,
            "Largest",
            largest.clone(),
        ));
        let help = "Loudness: how loud the song sounds to the ear, in LUFS (loudness units \
            relative to full scale; many streaming services play songs at about −14). While the \
            song plays, its last 3 seconds; after a full play, from the song's start to its \
            end or once round the loop, that whole play. Largest: the most the limiter \
            turned the song down in it.";
        ui.interact(readout, id.with("loudness"), Sense::hover())
            .on_hover_text(help)
            .widget_info(|| WidgetInfo {
                label: Some(format!(
                    "Loudness {lufs}, largest limiter reduction {largest}"
                )),
                ..WidgetInfo::new(Role::Label)
            });
        tours::spot(ui, Spot::Loudness, readout);

        let mut shown = line.unwrap_or(*gain);
        let fader = Fader {
            id: id.with("fader"),
            name: "Master",
            what: "gain",
            help: "The volume of the whole mix, −60 to +12 dB.",
            db: &mut shown,
            range: GAIN_DB_RANGE,
            meters,
            limiter: Some(limiter),
            locked: line.map(|_| MASTER_AUTOMATED),
        };
        if fader.show(ui, s.rest()) && line.is_none() {
            *gain = shown;
        }
    }
}

// ---------------------------------------------------------------------------------------
// Sections

/// Cuts a strip into its sections, top to bottom.
struct Sections {
    rect: Rect,
    y: f32,
}

impl Sections {
    fn new(rect: Rect) -> Self {
        Self {
            rect,
            y: rect.top(),
        }
    }

    /// The next section, `height` high.
    fn next(&mut self, height: f32) -> Rect {
        let r = Rect::from_min_max(
            pos2(self.rect.left(), self.y),
            pos2(self.rect.right(), self.y + height),
        );
        self.y += height;
        r
    }

    /// The rest of the strip.
    fn rest(&self) -> Rect {
        Rect::from_min_max(pos2(self.rect.left(), self.y), self.rect.max)
    }
}

/// The three rows of knobs a return strip shows where a track strip has its rotary
/// speaker, EQ, compressor, sends and pan, packed at the top as for two returns; the
/// height a `sends` high sends section adds is left empty under them, so the fader lines
/// up.
fn return_rows(s: &mut Sections, sends: f32) -> [Rect; 3] {
    let total = ROTARY + EQ + COMP + SENDS + PAN;
    let row = (total / 3.0).floor();
    let rows = [s.next(row), s.next(row), s.next(total - 2.0 * row)];
    s.next(sends - SENDS);
    rows
}

/// The x of the left and right knob columns in `rect`.
fn knob_columns(rect: Rect) -> (f32, f32) {
    let inner = rect.shrink2(vec2(INSET, 0.0));
    let quarter = inner.width() / 4.0;
    (inner.left() + quarter, inner.right() - quarter)
}

/// The popup of the EQ settings whose section is `eq`.
fn eq_popup(eq: Id) -> Id {
    eq.with("settings")
}

/// The rotary speaker (v0.5 design §3): its label and on/off switch, and its speed, Slow
/// or Fast. `strip` names the strip. True if it changed.
/// While `lane` (its speed's lane's value at the playhead, 0 slow to 1 fast) moves it, its
/// speed shows the lane's value, locked.
fn rotary_section(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    strip: &str,
    rotary: &mut RotaryParams,
    lane: Option<f32>,
) -> bool {
    let p = theme::palette(ui.visuals());
    let before = *rotary;
    separator(ui.painter(), &p, rect);
    section_label(ui.painter(), &p, rect, "Rotary", rotary.on);
    let help = "Switches the rotary speaker on or off: a horn and a drum turning, as in an \
                organ's cabinet, moving the sound's level, pitch and place. Off, it leaves \
                the sound alone and keeps its speed.";
    power_toggle(
        ui,
        rect,
        id.with("on"),
        &format!("{strip} rotary speaker"),
        "Rotary",
        help,
        &mut rotary.on,
    );

    let inner = rect.shrink2(vec2(INSET, 0.0));
    let y = rect.top() + 40.0;
    let width = (inner.width() - 4.0) / 2.0;
    let slow = Rect::from_min_size(pos2(inner.left(), y - 9.0), vec2(width, 18.0));
    let fast = slow.translate(vec2(width + 4.0, 0.0));
    let segments = [
        (
            slow,
            "Slow",
            "slow",
            "The rotors turn slowly, a gentle swirl. Switching, they slow down over a few \
             seconds.",
            false,
        ),
        (
            fast,
            "Fast",
            "fast",
            "The rotors turn fast, a quick shimmer. Switching, they speed up over a few \
             seconds, the horn first.",
            true,
        ),
    ];
    // While a lane holds the speed, the two switches give way to its value, locked: a bar
    // from slow to fast, filled as far as the lane is, so any speed between shows.
    if let Some(speed) = lane {
        let bar = slow.union(fast);
        let mut speed_ui = ui.new_child(UiBuilder::new().max_rect(rect));
        speed_ui.disable();
        let name = format!("{strip} rotary speed");
        let response = speed_ui.interact(bar, id.with("speed"), Sense::hover());
        response.widget_info(|| WidgetInfo {
            label: Some(name.clone()),
            ..WidgetInfo::slider(false, f64::from(speed), "")
        });
        let help = "How fast the rotors turn, from slow to fast: its automation lane sets it.";
        actions::describe(response, "Speed", help, Err(EFFECT_AUTOMATED));
        let painter = ui.painter();
        let fill = if rotary.on { p.accent } else { p.muted };
        painter.rect(
            bar,
            theme::CHIP_RADIUS,
            p.background,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        let filled = Rect::from_min_size(
            bar.min,
            vec2(bar.width() * speed.clamp(0.0, 1.0), bar.height()),
        );
        painter.rect_filled(filled, theme::CHIP_RADIUS, theme::mix(p.panel, fill, 0.28));
        let text = match speed {
            0.0 => "Slow".to_owned(),
            1.0 => "Fast".to_owned(),
            _ => percent(speed),
        };
        painter.text(
            bar.center(),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(theme::SMALL_SIZE),
            p.muted,
        );
        return *rotary != before;
    }
    for (rect, text, what, help, speed) in segments {
        let on = rotary.fast == speed;
        let name = format!("{strip} rotary speaker {what}");
        let response = ui.interact(rect, id.with(what), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, &name));
        if actions::describe(response, text, help, Ok(())).clicked() {
            rotary.fast = speed;
        }
        // The speed chosen greys while it is off, as the label does.
        segment(ui.painter(), &p, rect, text, on, rotary.on);
    }
    *rotary != before
}

/// The EQ (MVP design §2.10): its label and on/off switch, and its response curve in
/// `colour`, over `spectrum` if given, which opens its settings. `strip` names the strip.
/// A setting a lane moves shows the lane's value at the playhead (`lane`), locked, and the
/// curve follows it. True if it changed.
#[expect(clippy::too_many_arguments)]
fn eq_section(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    strip: &str,
    eq: &mut EqParams,
    colour: Color32,
    spectrum: Option<&Spectrum>,
    lane: LaneAt,
) -> bool {
    let p = theme::palette(ui.visuals());
    let before = *eq;
    let mut shown = *eq;
    for e in EffectParam::EQ {
        if let Some(value) = lane(e) {
            e.set_eq(&mut shown, value);
        }
    }
    separator(ui.painter(), &p, rect);
    section_label(ui.painter(), &p, rect, "EQ", eq.on);
    let help = "Switches the EQ on or off. Off, it leaves the sound alone and keeps its \
                settings.";
    power_toggle(
        ui,
        rect,
        id.with("on"),
        &format!("{strip} EQ"),
        "EQ",
        help,
        &mut eq.on,
    );

    let plot = Rect::from_min_max(
        pos2(rect.left() + INSET, rect.top() + 32.0),
        pos2(rect.right() - INSET, rect.bottom() - 8.0),
    );
    let response = ui.interact(plot, id.with("curve"), Sense::click());
    let name = format!("{strip} EQ settings");
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    paint_curve(
        ui.painter(),
        &p,
        plot,
        &shown,
        colour,
        spectrum,
        response.hovered(),
    );
    let help = "Low cut, low shelf, peak and high shelf, drawn as the response. Click to \
                set them.";
    let response = actions::describe(response, "EQ settings", help, Ok(()));
    Popup::from_toggle_button_response(&response)
        .id(eq_popup(id))
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| eq_settings(ui, strip, &mut shown, lane));
    // What a lane moves stays as set.
    for e in EffectParam::EQ {
        if lane(e).is_some()
            && let Some(value) = e.eq_value(eq)
        {
            e.set_eq(&mut shown, value);
        }
    }
    shown.on = eq.on;
    *eq = shown;
    *eq != before
}

/// The EQ's response, from 20 Hz to 20 kHz on a log scale and ±15 dB, in `plot`: filled
/// in `colour` while on, dashed and muted while off; over `spectrum`, if given.
fn paint_curve(
    painter: &Painter,
    p: &Palette,
    plot: Rect,
    eq: &EqParams,
    colour: Color32,
    spectrum: Option<&Spectrum>,
    hovered: bool,
) {
    let fill = if hovered {
        theme::mix(p.background, p.raised, 0.6)
    } else {
        p.background
    };
    painter.rect_filled(plot, theme::CONTROL_RADIUS, fill);
    let grid = Stroke::new(1.0, theme::mix(p.background, p.border, 0.6));
    // 100 Hz, 1 kHz and 10 kHz.
    for f in [1.0 / 3.0, 2.0 / 3.0] {
        painter.vline(plot.left() + plot.width() * f, plot.y_range(), grid);
    }
    let zero = plot.center().y;
    painter.hline(plot.x_range(), zero, Stroke::new(1.0, p.border));
    if let Some(spectrum) = spectrum {
        spectrum.paint(painter, plot, colour);
    }
    let coefficients = EqCoefficients::new(EqParams { on: true, ..*eq }, CURVE_RATE);
    let half = plot.height() / 2.0 - 3.0;
    let points: Vec<Pos2> = (0..=64)
        .map(|i| {
            let t = i as f32 / 64.0;
            let hz = axis_hz(t);
            let db = coefficients
                .gain_db(hz, CURVE_RATE)
                .clamp(-CURVE_DB, CURVE_DB);
            pos2(
                plot.left() + 2.0 + (plot.width() - 4.0) * t,
                zero - db / CURVE_DB * half,
            )
        })
        .collect();
    if eq.on {
        let mut mesh = Mesh::default();
        // See-through, so the spectrum shows under it; on the bare background it looks
        // as the opaque mix did.
        let fill = colour.gamma_multiply(0.22);
        for (i, point) in points.iter().enumerate() {
            mesh.colored_vertex(*point, fill);
            mesh.colored_vertex(pos2(point.x, zero), fill);
            if i > 0 {
                let k = 2 * i as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
        }
        painter.add(Shape::mesh(mesh));
        painter.add(Shape::line(points, Stroke::new(1.5, colour)));
    } else {
        painter.add(Shape::dashed_line(
            &points,
            Stroke::new(1.0, p.muted),
            3.0,
            3.0,
        ));
    }
}

/// The EQ's settings, in a popup under its curve; one a lane moves (`lane`) is locked.
fn eq_settings(ui: &mut Ui, strip: &str, eq: &mut EqParams, lane: LaneAt) {
    ui.label(RichText::new(format!("{strip} EQ")).font(theme::heading_font()));
    ui.spacing_mut().slider_width = 150.0;
    let locked = |e: EffectParam| lane(e).is_some();
    Grid::new("eq settings")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            let help = "Takes out the lows below its frequency, 12 dB an octave.";
            labelled(ui, "Low cut", help, |ui| {
                ui.checkbox(&mut eq.low_cut.on, "")
            });
            let help = "Where the low cut is 3 dB down.";
            lane_row(
                ui,
                "Low cut frequency",
                help,
                locked(EffectParam::LowCutHz),
                |ui| ui.add(hz_slider(&mut eq.low_cut.freq_hz, LOW_CUT_HZ_RANGE)),
            );
            let help = "Where the low shelf has half its gain.";
            lane_row(
                ui,
                "Low shelf frequency",
                help,
                locked(EffectParam::LowShelfHz),
                |ui| ui.add(hz_slider(&mut eq.low_shelf.freq_hz, FREQ_HZ_RANGE)),
            );
            let help = "Turns the lows up or down.";
            lane_row(
                ui,
                "Low shelf gain",
                help,
                locked(EffectParam::LowShelfDb),
                |ui| ui.add(db_slider(&mut eq.low_shelf.gain_db, EQ_GAIN_DB_RANGE)),
            );
            let help = "The middle of the peak.";
            lane_row(
                ui,
                "Peak frequency",
                help,
                locked(EffectParam::PeakHz),
                |ui| ui.add(hz_slider(&mut eq.peak.freq_hz, FREQ_HZ_RANGE)),
            );
            let help = "Turns the band around the peak's frequency up or down.";
            lane_row(ui, "Peak gain", help, locked(EffectParam::PeakDb), |ui| {
                ui.add(db_slider(&mut eq.peak.gain_db, EQ_GAIN_DB_RANGE))
            });
            let help = "How narrow the peak is: higher is narrower.";
            lane_row(ui, "Peak Q", help, locked(EffectParam::PeakQ), |ui| {
                ui.add(Slider::new(&mut eq.peak.q, PEAK_Q_RANGE).logarithmic(true))
            });
            let help = "Where the high shelf has half its gain.";
            lane_row(
                ui,
                "High shelf frequency",
                help,
                locked(EffectParam::HighShelfHz),
                |ui| ui.add(hz_slider(&mut eq.high_shelf.freq_hz, FREQ_HZ_RANGE)),
            );
            let help = "Turns the highs up or down.";
            lane_row(
                ui,
                "High shelf gain",
                help,
                locked(EffectParam::HighShelfDb),
                |ui| ui.add(db_slider(&mut eq.high_shelf.gain_db, EQ_GAIN_DB_RANGE)),
            );
        });
}

/// The compressor (MVP design §2.10): its label and on/off switch, and its gain-reduction
/// meter at `reduction` dB, which opens its settings. `strip` names the strip. A setting a
/// lane moves shows the lane's value at the playhead (`lane`), locked. True if it changed.
fn compressor_section(
    ui: &mut Ui,
    rect: Rect,
    id: Id,
    strip: &str,
    compressor: &mut CompressorSettings,
    reduction: f32,
    lane: LaneAt,
) -> bool {
    let p = theme::palette(ui.visuals());
    let before = *compressor;
    separator(ui.painter(), &p, rect);
    section_label(ui.painter(), &p, rect, "Compressor", compressor.on);
    let help = "Switches the compressor on or off. Off, it leaves the sound alone and keeps \
                its settings.";
    let name = format!("{strip} compressor");
    power_toggle(
        ui,
        rect,
        id.with("on"),
        &name,
        "Compressor",
        help,
        &mut compressor.on,
    );

    let row = Rect::from_min_max(pos2(rect.left(), rect.top() + 30.0), rect.max);
    let response = ui.interact(row, id.with("settings"), Sense::click());
    let settings = format!("{strip} compressor settings");
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &settings));
    if response.hovered() {
        let hover = row.shrink2(vec2(INSET / 2.0, 2.0));
        ui.painter().rect_filled(
            hover,
            theme::CONTROL_RADIUS,
            theme::mix(p.panel, p.raised, 0.8),
        );
    }
    let y = rect.top() + 40.0;
    let left = rect.left() + INSET + 2.0;
    let painter = ui.painter();
    painter.text(
        pos2(left, y),
        Align2::LEFT_CENTER,
        "GR",
        FontId::proportional(theme::SMALL_SIZE),
        p.muted,
    );
    let on = compressor.on;
    let readout = if on {
        signed(-reduction, 1, false)
    } else {
        "off".to_owned()
    };
    painter.text(
        pos2(rect.right() - INSET - 2.0, y),
        Align2::RIGHT_CENTER,
        readout,
        theme::number_font(),
        if on { p.text } else { p.muted },
    );
    // Gain reduction grows from the left over 0 to −12 dB.
    let bar = Rect::from_min_max(
        pos2(left + 22.0, y - 3.0),
        pos2(rect.right() - INSET - 40.0, y + 3.0),
    );
    painter.rect_filled(bar, 2.0, p.background);
    if on && reduction > 0.0 {
        let filled = Rect::from_min_size(
            bar.min,
            vec2(
                bar.width() * (reduction / GR_FULL_DB).min(1.0),
                bar.height(),
            ),
        );
        painter.rect_filled(filled, 2.0, p.accent);
    }
    meter_node(
        ui,
        bar,
        id.with("gr"),
        &format!("{strip} gain reduction"),
        -reduction,
    );

    let help = "Threshold, ratio, knee, attack, release and make-up gain. Click to set them.";
    let response = actions::describe(response, "Compressor settings", help, Ok(()));
    Popup::from_toggle_button_response(&response)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            let mut shown = *compressor;
            for e in EffectParam::COMPRESSOR {
                if let Some(value) = lane(e) {
                    e.set_compressor(&mut shown, value);
                }
            }
            compressor_settings(ui, strip, &mut shown.params, lane);
            // What a lane moves stays as set.
            for e in EffectParam::COMPRESSOR {
                if lane(e).is_some()
                    && let Some(value) = e.compressor_value(compressor)
                {
                    e.set_compressor(&mut shown, value);
                }
            }
            compressor.params = shown.params;
        });
    *compressor != before
}

/// The compressor's settings, in a popup under its meter; one a lane moves (`lane`) is
/// locked.
fn compressor_settings(ui: &mut Ui, strip: &str, c: &mut CompressorParams, lane: LaneAt) {
    ui.label(RichText::new(format!("{strip} compressor")).font(theme::heading_font()));
    ui.spacing_mut().slider_width = 150.0;
    let locked = |e: EffectParam| lane(e).is_some();
    Grid::new("compressor settings")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            let help = "The level where it starts turning the sound down.";
            lane_row(
                ui,
                "Threshold",
                help,
                locked(EffectParam::ThresholdDb),
                |ui| ui.add(db_slider(&mut c.threshold_db, THRESHOLD_DB_RANGE)),
            );
            let help = "How many dB over the threshold go in for each that comes out.";
            lane_row(ui, "Ratio", help, locked(EffectParam::Ratio), |ui| {
                let ratio = Slider::new(&mut c.ratio, RATIO_RANGE)
                    .logarithmic(true)
                    .fixed_decimals(1)
                    .suffix(":1");
                ui.add(ratio)
            });
            let help = "How gently it starts: the width of the bend around the threshold.";
            labelled(ui, "Knee", help, |ui| {
                ui.add(db_slider(&mut c.knee_db, KNEE_DB_RANGE))
            });
            let help = "How fast it turns down a louder sound.";
            lane_row(ui, "Attack", help, locked(EffectParam::AttackMs), |ui| {
                ui.add(ms_slider(&mut c.attack_ms, ATTACK_MS_RANGE))
            });
            let help = "How fast it lets go again.";
            lane_row(ui, "Release", help, locked(EffectParam::ReleaseMs), |ui| {
                ui.add(ms_slider(&mut c.release_ms, RELEASE_MS_RANGE))
            });
            let help = "Turns the compressed sound back up.";
            lane_row(
                ui,
                "Make-up gain",
                help,
                locked(EffectParam::MakeupDb),
                |ui| ui.add(db_slider(&mut c.makeup_db, MAKEUP_DB_RANGE)),
            );
        });
}

/// A grid row: `label`, then the control `add` puts beside it, named by the label and
/// explained by `help`.
fn labelled(ui: &mut Ui, label: &str, help: &str, add: impl FnOnce(&mut Ui) -> Response) {
    let caption = ui.label(label);
    let response = add(ui).labelled_by(caption.id);
    actions::describe(response, label, help, Ok(()));
    ui.end_row();
}

/// A grid row as [`labelled`] makes, its control disabled while `locked` by an automation
/// lane, its tooltip saying so.
fn lane_row(
    ui: &mut Ui,
    label: &str,
    help: &str,
    locked: bool,
    add: impl FnOnce(&mut Ui) -> Response,
) {
    let caption = ui.label(label);
    let response = ui
        .add_enabled_ui(!locked, add)
        .inner
        .labelled_by(caption.id);
    let why = if locked {
        Err(EFFECT_AUTOMATED)
    } else {
        Ok(())
    };
    actions::describe(response, label, help, why);
    ui.end_row();
}

fn hz_slider(value: &mut f32, range: std::ops::RangeInclusive<f32>) -> Slider<'_> {
    Slider::new(value, range)
        .logarithmic(true)
        .fixed_decimals(0)
        .suffix(" Hz")
}

fn db_slider(value: &mut f32, range: std::ops::RangeInclusive<f32>) -> Slider<'_> {
    Slider::new(value, range).fixed_decimals(1).suffix(" dB")
}

fn ms_slider(value: &mut f32, range: std::ops::RangeInclusive<f32>) -> Slider<'_> {
    Slider::new(value, range)
        .logarithmic(true)
        .fixed_decimals(1)
        .suffix(" ms")
}

/// A strip's fader section: its readout, then the fader with its scale beside the
/// meters, a side each, with their clip light; on the master, also the limiter's gain
/// reduction.
struct Fader<'a> {
    id: Id,
    /// The strip's name, and what the fader sets, which together name the fader.
    name: &'a str,
    what: &'a str,
    help: &'a str,
    db: &'a mut f32,
    range: std::ops::RangeInclusive<f32>,
    meters: &'a mut StripMeters,
    /// The limiter's gain reduction, dB, on the master.
    limiter: Option<f32>,
    /// Why it can't be moved, for its tooltip: an automated gain follows its line.
    locked: Option<&'static str>,
}

impl Fader<'_> {
    /// True if the fader moved.
    fn show(self, ui: &mut Ui, rect: Rect) -> bool {
        let p = theme::palette(ui.visuals());
        separator(ui.painter(), &p, rect);
        let inner = rect.shrink(INSET);
        let fader_w = 26.0;
        let scale_w = 30.0;
        let bar_w = 6.0;
        let extra = if self.limiter.is_some() {
            bar_w + 6.0
        } else {
            0.0
        };
        let meters_w = 2.0 * bar_w + 3.0 + extra;
        let group = fader_w + 6.0 + scale_w + 6.0 + meters_w;
        let left = (inner.center().x - group / 2.0).round();

        let readout = Rect::from_center_size(
            pos2(
                inner.center().x,
                inner.top() + 4.0 + theme::CONTROL_HEIGHT / 2.0,
            ),
            vec2(group.max(72.0), theme::CONTROL_HEIGHT),
        );
        let labels = if self.limiter.is_some() { 18.0 } else { 0.0 };
        let top = readout.bottom() + 24.0;
        let bottom = inner.bottom() - 8.0 - labels;
        let travel = Travel::linear(self.range.clone(), 0.0);
        let y_of = |db: f32| bottom - travel.position(db) * (bottom - top);

        // The fader: dragging it moves the cap with the pointer.
        let fader = Rect::from_min_max(pos2(left, top), pos2(left + fader_w, bottom));
        let mut cap_ui = ui.new_child(UiBuilder::new().max_rect(rect));
        if self.locked.is_some() {
            cap_ui.disable();
        }
        let mut response = cap_ui.interact(
            fader.expand2(vec2(0.0, 7.0)),
            self.id,
            Sense::click_and_drag(),
        );
        if travel.adjust(ui, &response, self.db, vec2(0.0, -1.0), bottom - top) {
            response.mark_changed();
        }
        let name = format!("{} {}", self.name, self.what);
        travel.declare(ui, &response, *self.db, &name);
        let help = format!("{} Double-click for 0 dB.", self.help);
        let label = capitalised(self.what);
        let availability = self.locked.map_or(Ok(()), Err);
        let response = actions::describe(response, &label, &help, availability);
        let changed = response.changed();

        let painter = ui.painter();
        painter.rect(
            readout,
            theme::CONTROL_RADIUS,
            p.background,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        painter.text(
            readout.center(),
            Align2::CENTER_CENTER,
            db_text(*self.db),
            theme::number_font(),
            p.text,
        );
        let scale_x = left + fader_w + 6.0 + scale_w / 2.0;
        for db in SCALE {
            let text = signed(db, 0, true);
            let colour = if db == 0.0 { p.text } else { p.muted };
            painter.text(
                pos2(scale_x, y_of(db)),
                Align2::CENTER_CENTER,
                text,
                theme::number_font(),
                colour,
            );
        }
        paint_fader(
            // A locked fader's painter dims it.
            cap_ui.painter(),
            &p,
            fader,
            travel.position(*self.db),
            response.hovered() || response.dragged(),
        );

        // The meters span −60 to 0 dB, level with the scale; the clip light sits above.
        let meter_top = y_of(0.0);
        let meter_bottom = y_of(FLOOR_DB);
        let first = left + fader_w + 6.0 + scale_w + 6.0;
        let mut x = first;
        for meter in &self.meters.sides {
            let bar = Rect::from_min_max(pos2(x, meter_top), pos2(x + bar_w, meter_bottom));
            meter.paint_vertical(painter, bar, p.background);
            x += bar_w + 3.0;
        }
        let sides = Rect::from_min_max(pos2(first, meter_top), pos2(x - 3.0, meter_bottom));
        let level = self.meters.level_db();
        meter_node(
            ui,
            sides,
            self.id.with("level"),
            &format!("{} level", self.name),
            level,
        );
        let clip = Rect::from_min_max(
            pos2(first, meter_top - 12.0),
            pos2(x - 3.0, meter_top - 5.0),
        );
        let clipped = self.meters.clipped();
        let response = ui.interact(clip.expand(4.0), self.id.with("clip"), Sense::click());
        let clip_name = format!("{} clip", self.name);
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, clipped, &clip_name));
        let help = "Lights when the level goes over 0 dB, and stays lit until you click it.";
        if actions::describe(response, "Clip", help, Ok(())).clicked() {
            for side in &mut self.meters.sides {
                side.clear_clip();
            }
        }
        let painter = ui.painter();
        if clipped {
            painter.rect_filled(clip, 2.0, theme::ERROR);
        } else {
            painter.rect(
                clip,
                2.0,
                p.background,
                Stroke::new(1.0, p.border),
                StrokeKind::Inside,
            );
        }

        if let Some(reduction) = self.limiter {
            // The limiter's gain reduction hangs down from 0 dB, in the accent.
            let gx = x + 3.0;
            let track = Rect::from_min_max(pos2(gx, meter_top), pos2(gx + bar_w, meter_bottom));
            painter.rect_filled(track, 2.0, p.background);
            if reduction > 0.0 {
                let reduced = Rect::from_min_max(track.min, pos2(track.right(), y_of(-reduction)));
                painter.rect_filled(reduced, 2.0, p.accent);
            }
            painter.text(
                pos2(track.center().x, meter_bottom + 16.0),
                Align2::CENTER_CENTER,
                "GR",
                FontId::proportional(theme::SMALL_SIZE),
                p.muted,
            );
            meter_node(
                ui,
                track,
                self.id.with("limiter"),
                "Limiter gain reduction",
                -reduction,
            );
        }
        changed
    }
}

// ---------------------------------------------------------------------------------------
// Small parts

/// A strip's card, with a band of `colour` along its top. The selected track's is raised.
fn card(painter: &Painter, p: &Palette, rect: Rect, colour: Color32, selected: bool) {
    let fill = if selected { p.raised } else { p.panel };
    painter.rect(
        rect,
        theme::PANEL_RADIUS,
        fill,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let band = Rect::from_min_size(rect.min, vec2(rect.width(), 4.0));
    let radius = CornerRadius {
        nw: theme::PANEL_RADIUS,
        ne: theme::PANEL_RADIUS,
        sw: 0,
        se: 0,
    };
    painter.rect_filled(band, radius, colour);
}

/// The strip's name and, under it, what it holds; muted when `dim`, as for a muted track.
fn paint_header(ui: &Ui, p: &Palette, rect: Rect, name: &str, sub: &str, dim: bool) {
    let painter = ui.painter().with_clip_rect(rect.shrink2(vec2(INSET, 0.0)));
    let left = rect.left() + INSET + 2.0;
    painter.text(
        pos2(left, rect.top() + 22.0),
        Align2::LEFT_CENTER,
        name,
        theme::heading_font(),
        if dim { p.muted } else { p.text },
    );
    painter.text(
        pos2(left, rect.top() + 39.0),
        Align2::LEFT_CENTER,
        sub,
        FontId::proportional(theme::SMALL_SIZE),
        p.muted,
    );
}

/// A thin line across the top of a section.
fn separator(painter: &Painter, p: &Palette, section: Rect) {
    painter.hline(
        section.x_range().shrink(1.0),
        section.top(),
        Stroke::new(1.0, p.border),
    );
}

/// A section's label, muted while it is switched off.
fn section_label(painter: &Painter, p: &Palette, section: Rect, label: &str, on: bool) {
    painter.text(
        pos2(section.left() + INSET + 2.0, section.top() + 18.0),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(theme::SMALL_SIZE),
        if on { p.text } else { p.muted },
    );
}

/// A section's on/off switch at its top right: the accent while on, muted while off.
/// `name` names it for screen readers; `label` and `help` make its tooltip.
fn power_toggle(
    ui: &mut Ui,
    section: Rect,
    id: Id,
    name: &str,
    label: &str,
    help: &str,
    on: &mut bool,
) {
    let p = theme::palette(ui.visuals());
    let rect = Rect::from_center_size(
        pos2(section.right() - INSET - 10.0, section.top() + 18.0),
        vec2(20.0, 20.0),
    );
    let response = ui.interact(rect, id, Sense::click());
    let state = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, state, name));
    if actions::describe(response, label, help, Ok(())).clicked() {
        *on = !*on;
    }
    let (fill, colour) = if *on {
        (theme::mix(p.panel, p.accent, 0.2), p.accent)
    } else {
        (p.background, p.muted)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, theme::CHIP_RADIUS, fill);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        ICON_POWER_SETTINGS_NEW.codepoint,
        FontId::new(14.0, ICON_POWER_SETTINGS_NEW.font_family()),
        colour,
    );
}

/// A small square toggle at `rect` showing `letter`, M or S: filled with `colour` while
/// on. Named for its strip and explained by `action`'s tooltip. True when it changed.
#[expect(clippy::too_many_arguments)]
fn chip_toggle(
    ui: &mut Ui,
    rect: Rect,
    strip: Id,
    name: &str,
    action: Action,
    letter: &str,
    on: &mut bool,
    colour: Color32,
) -> bool {
    let p = theme::palette(ui.visuals());
    let response = ui.interact(rect, strip.with(letter), Sense::click());
    let state = *on;
    let name = format!("{name} {}", action.label().to_lowercase());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, state, &name));
    let clicked = actions::tooltip(response, action, Ok(())).clicked();
    if clicked {
        *on = !*on;
    }
    let (fill, text, stroke) = if *on {
        (colour, theme::text_on(colour), Stroke::NONE)
    } else {
        (p.raised, p.muted, Stroke::new(1.0, p.border))
    };
    let painter = ui.painter();
    painter.rect(rect, theme::CHIP_RADIUS, fill, stroke, StrokeKind::Inside);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        letter,
        FontId::proportional(theme::SMALL_SIZE),
        text,
    );
    clicked
}

/// One half of a two-way choice, such as Note or ms: filled while chosen (`on`), and
/// greyed unless `active`.
fn segment(painter: &Painter, p: &Palette, rect: Rect, text: &str, on: bool, active: bool) {
    let (fill, colour, stroke) = if on && active {
        (theme::mix(p.panel, p.accent, 0.28), p.text, Stroke::NONE)
    } else if on {
        (theme::mix(p.panel, p.muted, 0.28), p.muted, Stroke::NONE)
    } else {
        (p.background, p.muted, Stroke::new(1.0, p.border))
    };
    painter.rect(rect, theme::CHIP_RADIUS, fill, stroke, StrokeKind::Inside);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(theme::SMALL_SIZE),
        colour,
    );
}

/// A vertical fader in `rect`: its slot, filled below the cap, and the cap at `value`
/// (0 bottom, 1 top), lighter while `active`.
fn paint_fader(painter: &Painter, p: &Palette, rect: Rect, value: f32, active: bool) {
    let slot = Rect::from_center_size(rect.center(), vec2(4.0, rect.height()));
    painter.rect_filled(slot, 2.0, p.background);
    let y = rect.bottom() - rect.height() * value;
    let filled = Rect::from_min_max(pos2(slot.left(), y), slot.max);
    painter.rect_filled(filled, 2.0, theme::mix(p.panel, p.accent, 0.6));
    let cap = Rect::from_center_size(pos2(rect.center().x, y), vec2(rect.width(), 14.0));
    let fill = if active {
        theme::mix(p.raised, p.text, 0.12)
    } else {
        p.raised
    };
    painter.rect(cap, 4, fill, Stroke::new(1.0, p.border), StrokeKind::Inside);
    painter.hline(cap.x_range().shrink(5.0), y, Stroke::new(2.0, p.text));
}

/// A meter for screen readers: `name`, showing `db`.
fn meter_node(ui: &Ui, rect: Rect, id: Id, name: &str, db: f32) {
    let response = ui.interact(rect, id, Sense::hover());
    response.widget_info(|| WidgetInfo {
        label: Some(name.to_owned()),
        value: Some(f64::from(db)),
        ..WidgetInfo::new(Role::Meter)
    });
}

// ---------------------------------------------------------------------------------------
// Readouts

/// `value` with `decimals` decimals, the typographic minus below 0 and, if `plus`, a plus
/// above it; never "−0".
pub fn signed(value: impl Into<f64>, decimals: usize, plus: bool) -> String {
    // An f32 widens exactly, so it shows as it did.
    let value: f64 = value.into();
    let text = format!("{:.decimals$}", value.abs());
    let zero = text.chars().all(|c| matches!(c, '0' | '.'));
    if zero {
        text
    } else if value < 0.0 {
        format!("−{text}")
    } else if plus {
        format!("+{text}")
    } else {
        text
    }
}

/// A level in dB, with a decimal: "−2.0 dB", "0.0 dB", "+3.5 dB".
pub fn db_text(db: f32) -> String {
    format!("{} dB", signed(db, 1, true))
}

/// A loudness, with a decimal: "−14.2 LUFS", or "−∞ LUFS" for silence.
pub fn lufs_text(lufs: f64) -> String {
    if lufs.is_finite() {
        format!("{} LUFS", signed(lufs, 1, false))
    } else {
        "−∞ LUFS".to_owned()
    }
}

/// A send's level, in whole dB, or −∞ dB when it is off.
pub(crate) fn send_text(db: f32) -> String {
    if db <= SEND_OFF_DB {
        "−∞ dB".to_owned()
    } else {
        format!("{} dB", signed(db, 0, true))
    }
}

/// A fraction 0 to 1 as a percentage.
pub fn percent(value: f32) -> String {
    format!("{:.0} %", value * 100.0)
}

/// Milliseconds, whole.
pub(crate) fn ms_text(ms: f32) -> String {
    format!("{ms:.0} ms")
}

/// Seconds, with a decimal below 10.
pub(crate) fn seconds(s: f32) -> String {
    if s < 10.0 {
        format!("{s:.1} s")
    } else {
        format!("{s:.0} s")
    }
}

/// A frequency: Hz below 1 kHz, else kHz with a decimal.
pub fn hz_text(hz: f32) -> String {
    if hz < 1_000.0 {
        format!("{hz:.0} Hz")
    } else {
        format!("{:.1} kHz", hz / 1_000.0)
    }
}

/// `text` with its first letter a capital.
pub fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switching_the_delay_between_note_values_and_ms_keeps_the_echo_where_it_was() {
        // A dotted eighth at 120 BPM is 375 ms, a dotted sixteenth 187.5 ms.
        assert_eq!(
            switched(DelayTime::Note(3.0 / 16.0), 120.0),
            DelayTime::Ms(375.0)
        );
        assert_eq!(
            switched(DelayTime::Note(3.0 / 32.0), 120.0),
            DelayTime::Ms(188.0)
        );
        assert_eq!(
            switched(DelayTime::Ms(250.0), 120.0),
            DelayTime::Note(1.0 / 8.0)
        );
        // Between note values, the nearest; past the longest, the longest.
        assert_eq!(
            switched(DelayTime::Ms(240.0), 120.0),
            DelayTime::Note(1.0 / 8.0)
        );
        assert_eq!(
            switched(DelayTime::Ms(2_000.0), 300.0),
            DelayTime::Note(1.0)
        );
        // A whole note at 20 BPM is longer than the delay goes.
        assert_eq!(switched(DelayTime::Note(1.0), 20.0), DelayTime::Ms(2_000.0));
    }

    #[test]
    fn with_more_strips_than_fit_the_mixer_scrolls_rather_than_squeeze_them() {
        let pane = vec2(1_000.0, 400.0);
        let few = Geometry::new(pane, 2, 2);
        assert_eq!(few.width, MAX_WIDTH);
        assert!(few.pinned && few.strips <= few.view(), "two tracks fit");
        let many = Geometry::new(pane, MAX_TRACKS, RETURNS);
        assert_eq!(many.width, MIN_WIDTH);
        assert!(many.pinned, "the master stays in the pane");
        assert!(many.strips > many.view(), "the others scroll beside it");
        assert!(many.size.y > pane.y, "too short for a fader");
        // Too narrow for two strips beside the master: it scrolls with them.
        let narrow = Geometry::new(vec2(400.0, 400.0), 2, 2);
        assert!(!narrow.pinned);
        assert!(narrow.scrolled() > narrow.view(), "the master too scrolls");
    }

    #[test]
    fn readouts_use_the_minus_sign_and_never_show_minus_zero() {
        assert_eq!(db_text(-2.04), "−2.0 dB");
        assert_eq!(db_text(-0.01), "0.0 dB");
        assert_eq!(db_text(3.5), "+3.5 dB");
        assert_eq!(send_text(SEND_OFF_DB), "−∞ dB");
        assert_eq!(send_text(-9.2), "−9 dB");
    }

    #[test]
    fn loudness_shows_a_decimal_rounded_from_the_measure_itself() {
        assert_eq!(lufs_text(-13.8), "−13.8 LUFS");
        assert_eq!(lufs_text(-0.04), "0.0 LUFS");
        assert_eq!(lufs_text(f64::NEG_INFINITY), "−∞ LUFS");
        // Just under a tenth's midpoint, which as an f32 would round up to −13.9.
        assert_eq!(lufs_text(-13.849_999_9), "−13.8 LUFS");
        assert_eq!(lufs_text(-13.85), "−13.8 LUFS");
    }
}
