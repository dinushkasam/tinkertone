//! The track list (design §9): each track's name and instrument, mute, solo, record arm
//! and level meter, the selected track's name, gain and pan, adding and deleting tracks,
//! dragging a track's row to move it (MVP design §2.5), and dropping an instrument from
//! the Library on a track.

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    Align, Button, Color32, FontId, Layout, Rect, RichText, Role, Sense, Slider, Stroke, TextEdit,
    Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use synth_core::engine::MAX_TRACKS;
use synth_core::instrument::Instrument;
use synth_core::song::{GAIN_DB_RANGE, PAN_RANGE, Project, Track, moved_place};

use crate::actions::{self, Action, Availability, INSTRUMENT_DIALOG_OPEN, IconButton, RECORDING};
use crate::library;
use crate::theme;
use crate::widgets::meter::Meter;

/// Why Add track waits.
const FULL: &str = "A song has at most 16 tracks";
const _: () = assert!(MAX_TRACKS == 16, "FULL names the limit");
/// The record arm's dot, as in the mockups.
const ARM_RADIUS: f32 = 6.0;
/// A row's height: the name over the instrument's name.
const ROW_HEIGHT: f32 = 36.0;

/// The track list's own state: the meters and the record arm.
#[derive(Default)]
pub struct TrackList {
    meters: [Meter; MAX_TRACKS],
    /// The track Record records into, if one is armed. It follows its track as tracks
    /// move, and a deleted track takes it along.
    pub armed: Option<usize>,
    /// A recording is under way: the arm stays where it is, and its track stays, until it
    /// ends.
    pub recording: bool,
}

/// What changed in the track list this frame.
#[derive(Debug, Default, PartialEq)]
pub struct TrackListOutput {
    /// A track was added at the end: the engine needs its instrument, the song and the
    /// mix.
    pub added: bool,
    /// This track was deleted.
    pub removed: Option<usize>,
    /// A gain, pan, mute or solo changed.
    pub mix_changed: bool,
    /// Another track was selected.
    pub selected_changed: bool,
    /// Track `.0` was dragged to place `.1`: the engine moves it, sounding notes and all.
    pub moved: Option<(usize, usize)>,
}

impl TrackList {
    /// Shows the tracks of `project`, with `selected` the one being edited. `peaks` gives
    /// each track's latest peak level, and `dt` the time since the last frame, for the
    /// meters. While `locked` (a preset file dialog is open for the selected track), the
    /// selection, Add track and Delete track wait.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        project: &mut Project,
        selected: &mut usize,
        peaks: impl Fn(usize) -> f32,
        dt: f32,
        locked: bool,
    ) -> TrackListOutput {
        let mut out = TrackListOutput::default();
        let count = project.tracks().len();
        let waiting = if locked {
            Err(INSTRUMENT_DIALOG_OPEN)
        } else {
            Ok(())
        };
        let add: Availability = if count >= MAX_TRACKS {
            Err(FULL)
        } else {
            waiting
        };
        ui.horizontal(|ui| {
            ui.heading("Tracks");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if IconButton::new(Action::AddTrack).show(ui, add) {
                    let name = format!("Track {}", count + 1);
                    if let Some(added) = project.add_track(Track::new(name, Instrument::init())) {
                        *selected = added;
                        out.added = true;
                        out.selected_changed = true;
                    }
                }
            });
        });
        let count = project.tracks().len();
        // Meters past the last track stay down, so a deleted or replaced track's level
        // doesn't keep the window repainting.
        for meter in &mut self.meters[count..] {
            *meter = Meter::default();
        }
        let palette = theme::palette(ui.visuals());
        let drag_id = ui.make_persistent_id("dragged track");
        let mut rows: Vec<Rect> = Vec::with_capacity(count);
        let mut dropped = false;
        for (i, meter) in self.meters.iter_mut().enumerate().take(count) {
            meter.update(peaks(i), dt);
            let track = project.track_mut(i).expect("an existing track");
            // The whole row selects the track and drags it; M, S and the arm sit on top.
            let (row, response, painter) = ui
                .add_enabled_ui(!locked, |ui| {
                    let size = vec2(ui.available_width(), ROW_HEIGHT);
                    let (row, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
                    (row, response, ui.painter().clone())
                })
                .inner;
            let on = *selected == i;
            if on {
                painter.rect_filled(
                    row,
                    theme::CONTROL_RADIUS,
                    theme::mix(palette.panel, palette.accent, theme::PICKED),
                );
            } else if response.hovered() {
                painter.rect_filled(row, theme::CONTROL_RADIUS, palette.raised);
            }
            let mut controls = ui.new_child(
                UiBuilder::new()
                    .max_rect(row.shrink2(vec2(4.0, 0.0)))
                    .layout(Layout::right_to_left(Align::Center)),
            );
            let arm = if self.recording {
                Err(RECORDING)
            } else {
                Ok(())
            };
            let armed = self.armed == Some(i);
            if arm_toggle(&mut controls, armed, arm) {
                self.armed = (!armed).then_some(i);
            }
            let solo = (Action::Solo, "S", &mut track.solo, palette.accent);
            let mute = (Action::Mute, "M", &mut track.mute, theme::WARNING);
            for (action, letter, on, colour) in [solo, mute] {
                out.mix_changed |= chip_toggle(&mut controls, action, letter, on, colour);
            }
            // A blank name shows its stand-in, muted, and is read out as it.
            let stand_in = name_stand_in(&track.name, i);
            let shown = stand_in.as_deref().unwrap_or(&track.name);
            let instrument = &track.instrument.name;
            // The track's colour as a chip down the row's left edge, as Arrange's headers
            // show it.
            let chip = Rect::from_center_size(
                pos2(row.left() + 8.0, row.center().y),
                vec2(4.0, ROW_HEIGHT - 12.0),
            );
            painter.rect_filled(chip, theme::CHIP_RADIUS, theme::track_colour(track.colour));
            let left = chip.right() + 8.0;
            let width = controls.min_rect().left() - 8.0 - left;
            let name_colour = if stand_in.is_some() {
                palette.muted
            } else {
                palette.text
            };
            let lines = [
                (shown, theme::TEXT_SIZE, name_colour, 11.0),
                (instrument.as_str(), theme::SMALL_SIZE, palette.muted, 26.0),
            ];
            for (text, size, colour, y) in lines {
                let mut job = LayoutJob::simple_singleline(
                    text.to_owned(),
                    FontId::proportional(size),
                    colour,
                );
                job.wrap = TextWrapping::truncate_at_width(width);
                let galley = painter.layout_job(job);
                let top = row.top() + y - galley.size().y / 2.0;
                painter.galley(pos2(left, top), galley, colour);
            }
            response.widget_info(|| WidgetInfo::selected(Role::Button, !locked, on, shown));
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_description(instrument.as_str())
            });
            if response.drag_started() {
                ui.data_mut(|d| d.insert_temp(drag_id, i));
            }
            dropped |= response.drag_stopped();
            let help = "Selects the track: Sound and the Piano roll show it, and the \
                        keyboard plays it. Drag it to move the track.";
            if actions::describe(response, shown, help, waiting).clicked() && !on {
                *selected = i;
                out.selected_changed = true;
            }
            rows.push(row);
            library::drop_target(ui, row, i);
            meter.paint(ui, vec2(ui.available_width(), 4.0));
        }
        if let Some(from) = ui.data(|d| d.get_temp::<usize>(drag_id)) {
            // Where the track would go: between the rows on either side of the pointer.
            let pointer = ui.input(|i| i.pointer.interact_pos());
            let slot = pointer.map(|p| rows.iter().filter(|r| r.center().y < p.y).count());
            if let Some(slot) = slot {
                let y = match rows.get(slot) {
                    Some(row) => row.top() - 1.0,
                    None => rows.last().map_or(0.0, |row| row.bottom() + 6.0),
                };
                let line = Stroke::new(2.0, palette.accent);
                ui.painter().hline(ui.max_rect().x_range(), y, line);
            }
            if dropped {
                ui.data_mut(|d| d.remove::<usize>(drag_id));
                let to = slot.map(|slot| if slot > from { slot - 1 } else { slot });
                if let Some(to) = to.filter(|&to| to != from)
                    && project.move_track(from, to)
                {
                    self.track_moved(from, to);
                    *selected = moved_place(from, to, *selected);
                    out.moved = Some((from, to));
                    out.selected_changed = true;
                }
            }
        }

        ui.separator();
        let Some(track) = project.track_mut(*selected) else {
            return out;
        };
        let name = ui.label("Name");
        let field = ui
            .add(TextEdit::singleline(&mut track.name).desired_width(f32::INFINITY))
            .labelled_by(name.id);
        actions::describe(field, "Name", "The selected track's name.", Ok(()));
        let gain = Slider::new(&mut track.gain_db, GAIN_DB_RANGE)
            .suffix(" dB")
            .text("gain");
        let help = "The track's volume, −60 to +12 dB.";
        out.mix_changed |= actions::describe(ui.add(gain), "Gain", help, Ok(())).changed();
        let pan = Slider::new(&mut track.pan, PAN_RANGE)
            .custom_formatter(|pan, _| pan_label(pan as f32))
            .text("pan");
        let help = "Where the track sits, from left to right.";
        out.mix_changed |= actions::describe(ui.add(pan), "Pan", help, Ok(())).changed();
        let delete = if count <= 1 {
            Err("A song keeps at least one track")
        } else if self.recording && self.armed == Some(*selected) {
            // The recording's notes go to it when it stops.
            Err(RECORDING)
        } else {
            waiting
        };
        if actions::button(ui, Action::DeleteTrack, delete)
            && project.remove_track(*selected).is_some()
        {
            out.removed = Some(*selected);
            // The meters below move up with their tracks, and so does the arm.
            self.meters[*selected..].rotate_left(1);
            self.meters[MAX_TRACKS - 1] = Meter::default();
            self.armed = match self.armed {
                Some(armed) if armed == *selected => None,
                Some(armed) if armed > *selected => Some(armed - 1),
                armed => armed,
            };
            *selected = selected.saturating_sub(1);
            out.selected_changed = true;
        }
        out
    }

    /// Track `from` went to place `to`, dragged or undone: its meter and the arm go with it,
    /// the ones between shifting a place.
    pub fn track_moved(&mut self, from: usize, to: usize) {
        if from < to {
            self.meters[from..=to].rotate_left(1);
        } else {
            self.meters[to..=from].rotate_right(1);
        }
        self.armed = self.armed.map(|armed| moved_place(from, to, armed));
    }

    /// Whether a meter is still falling, so the panel needs drawing again.
    pub fn meters_moving(&self) -> bool {
        self.meters.iter().any(Meter::is_moving)
    }
}

/// A small square toggle showing `letter`, such as M for Mute (as in the mockups): filled
/// with `colour` while on. Its command names it for screen readers and tests. True when
/// it changed.
fn chip_toggle(ui: &mut Ui, action: Action, letter: &str, on: &mut bool, colour: Color32) -> bool {
    let palette = theme::palette(ui.visuals());
    let (fill, text, stroke) = if *on {
        (colour, theme::text_on(colour), Stroke::NONE)
    } else {
        (
            palette.raised,
            palette.muted,
            Stroke::new(1.0, palette.border),
        )
    };
    let chip = Button::new(RichText::new(letter).size(theme::SMALL_SIZE).color(text))
        .min_size(vec2(20.0, 20.0))
        .corner_radius(theme::CHIP_RADIUS)
        .fill(fill)
        .stroke(stroke);
    let response = ui.add(chip);
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, *on, action.label()));
    let clicked = actions::tooltip(response, action, Ok(())).clicked();
    if clicked {
        *on = !*on;
    }
    clicked
}

/// The record arm (as in the mockups): a dot, red while armed. Its command names it for
/// screen readers and tests. True when clicked.
fn arm_toggle(ui: &mut Ui, on: bool, availability: Availability) -> bool {
    let enabled = availability.is_ok();
    // A disabled `Ui` dims what its painter draws, the dot included.
    let response = ui.add_enabled_ui(enabled, |ui| {
        let button = Button::new("")
            .min_size(vec2(20.0, 20.0))
            .corner_radius(theme::CHIP_RADIUS)
            .frame_when_inactive(false);
        let response = ui.add(button);
        let colour = if on {
            ui.visuals().error_fg_color
        } else {
            theme::palette(ui.visuals()).border
        };
        ui.painter()
            .circle_filled(response.rect.center(), ARM_RADIUS, colour);
        response
    });
    let label = Action::Arm.label();
    let response = response.inner;
    response.widget_info(|| WidgetInfo::selected(Role::Button, enabled, on, label));
    actions::tooltip(response, Action::Arm, availability).clicked()
}

/// What the views show for track `place` (from 0) while its name is empty or only spaces:
/// "Track N", N its place from 1, drawn muted, and read out as its name. `None` while it
/// has a name. The track's name itself stays as it is.
pub fn name_stand_in(name: &str, place: usize) -> Option<String> {
    name.trim()
        .is_empty()
        .then(|| format!("Track {}", place + 1))
}

/// "C" for the centre, else how far left or right, in percent.
pub fn pan_label(pan: f32) -> String {
    match (pan * 100.0).round() as i32 {
        0 => "C".to_owned(),
        p if p < 0 => format!("L{}", -p),
        p => format!("R{p}"),
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Key, Modifiers, vec2};
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;
    use crate::actions::rest_on;

    struct State {
        list: TrackList,
        project: Project,
        selected: usize,
        outputs: Vec<TrackListOutput>,
        /// Every track's peak, and the time since the last frame, for the meters.
        peak: f32,
        dt: f32,
        /// A preset file dialog is open.
        locked: bool,
    }

    fn harness() -> Harness<'static, State> {
        let mut harness = Harness::builder()
            .with_size(vec2(240.0, 600.0))
            .build_ui_state(
                theme::themed(|ui, state: &mut State| {
                    let (peak, dt, locked) = (state.peak, state.dt, state.locked);
                    let project = &mut state.project;
                    let out =
                        state
                            .list
                            .show(ui, project, &mut state.selected, |_| peak, dt, locked);
                    state.outputs.push(out);
                }),
                State {
                    list: TrackList::default(),
                    project: Project::default(),
                    selected: 0,
                    outputs: Vec::new(),
                    peak: 0.0,
                    dt: 0.0,
                    locked: false,
                },
            );
        harness.run();
        harness
    }

    fn any(h: &Harness<'_, State>, f: impl Fn(&TrackListOutput) -> bool) -> bool {
        h.state().outputs.iter().any(f)
    }

    #[test]
    fn tracks_are_added_selected_renamed_and_deleted() {
        let mut h = harness();
        h.get_by_label("Add track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 2);
        assert_eq!(h.state().selected, 1, "the new track is selected");
        assert!(any(&h, |o| o.added));
        assert_eq!(h.state().project.tracks()[1].name, "Track 2");
        // Picking the first track again.
        h.get_by_label("Track 1").click();
        h.run();
        assert_eq!(h.state().selected, 0);
        // Renaming it.
        h.get_by_label("Name").click();
        h.run();
        h.get_by_label("Name").type_text(" lead");
        h.run();
        assert_eq!(h.state().project.tracks()[0].name, "Track 1 lead");
        // Deleting it selects the one before (or the first).
        h.get_by_label("Delete track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 1);
        assert_eq!(h.state().project.tracks()[0].name, "Track 2");
        assert_eq!(h.state().selected, 0);
        assert!(any(&h, |o| o.removed == Some(0)));
    }

    #[test]
    fn a_track_whose_name_is_cleared_is_listed_as_its_place() {
        let mut h = harness();
        h.state_mut().project.track_mut(0).unwrap().name = "Bass".to_owned();
        h.state_mut()
            .project
            .add_track(Track::new("Lead", Instrument::init()));
        h.state_mut().selected = 1;
        h.run();
        // Clearing Lead's name: its row is named for its place, which screen readers
        // read (every control keeps a name), and the name stays empty.
        h.get_by_label("Name").click();
        h.run();
        h.key_press_modifiers(Modifiers::COMMAND, Key::A);
        h.key_press(Key::Backspace);
        h.run();
        assert_eq!(h.state().project.tracks()[1].name, "");
        assert_eq!(h.get_by_label("Name").value().as_deref(), Some(""));
        h.get_by_label("Track 2").click();
        h.run();
        assert_eq!(h.state().selected, 1);
        // Only spaces are no name either.
        h.get_by_label("Name").click();
        h.run();
        h.get_by_label("Name").type_text("  ");
        h.run();
        h.get_by_label("Track 2");
        h.get_by_label("Bass");
    }

    #[test]
    fn a_row_names_its_instrument_and_a_click_anywhere_on_it_selects_the_track() {
        let mut h = harness();
        let mut organ = Instrument::init();
        organ.name = "Organ".to_owned();
        h.state_mut().project.add_track(Track::new("Lead", organ));
        h.run();
        let description = |h: &Harness<'_, State>, name: &str| {
            h.get_by_label(name).accesskit_node().description()
        };
        assert_eq!(description(&h, "Track 1").as_deref(), Some("Init"));
        assert_eq!(description(&h, "Lead").as_deref(), Some("Organ"));
        // A click on Lead's instrument line, below its name, level with its M's bottom
        // edge.
        let row = h.get_by_label("Lead").rect();
        let mute = h.get_all_by_label("Mute").nth(1).unwrap().rect();
        let at = eframe::egui::pos2(row.left() + 12.0, mute.bottom() - 1.0);
        h.hover_at(at);
        h.run();
        h.drag_at(at);
        h.run();
        h.drop_at(at);
        h.run();
        assert_eq!(h.state().selected, 1);
        let toggled =
            |h: &Harness<'_, State>, name: &str| h.get_by_label(name).accesskit_node().toggled();
        use eframe::egui::accesskit::Toggled;
        assert_eq!(toggled(&h, "Lead"), Some(Toggled::True));
        assert_eq!(toggled(&h, "Track 1"), Some(Toggled::False));
    }

    /// Presses at `from`, moves to `to` in steps, and lets go.
    fn drag(h: &mut Harness<'_, State>, from: eframe::egui::Pos2, to: eframe::egui::Pos2) {
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        for k in 1..=4 {
            h.hover_at(from + (to - from) * (k as f32 / 4.0));
            h.run();
        }
        h.drop_at(to);
        h.run();
    }

    #[test]
    fn dragging_a_tracks_name_moves_it_and_the_selection_follows() {
        let mut h = harness();
        for name in ["B", "C"] {
            let track = Track::new(name, Instrument::init());
            h.state_mut().project.add_track(track);
        }
        h.state_mut().project.track_mut(0).unwrap().name = "A".to_owned();
        h.run();
        // A, selected, dragged below C.
        let (a, c) = (h.get_by_label("A").rect(), h.get_by_label("C").rect());
        drag(&mut h, a.center(), c.center() + vec2(0.0, c.height()));
        let names: Vec<_> = h
            .state()
            .project
            .tracks()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        assert_eq!(names, ["B", "C", "A"]);
        assert_eq!(h.state().selected, 2, "A is still selected");
        assert!(any(&h, |o| o.moved == Some((0, 2))));
        // C dragged above B: B, which was between, moves down a place.
        let (b, c) = (h.get_by_label("B").rect(), h.get_by_label("C").rect());
        drag(&mut h, c.center(), b.center() - vec2(0.0, b.height()));
        let names: Vec<_> = h
            .state()
            .project
            .tracks()
            .iter()
            .map(|t| t.name.clone())
            .collect();
        assert_eq!(names, ["C", "B", "A"]);
    }

    #[test]
    fn one_track_is_armed_at_a_time_and_the_arm_follows_moves_and_deletions() {
        let mut h = harness();
        for name in ["B", "C", "D"] {
            let track = Track::new(name, Instrument::init());
            h.state_mut().project.add_track(track);
        }
        h.state_mut().project.track_mut(0).unwrap().name = "A".to_owned();
        h.run();
        let arm = |h: &mut Harness<'_, State>, row: usize| {
            h.get_all_by_label("Record arm").nth(row).unwrap().click();
            h.run();
        };
        let delete = |h: &mut Harness<'_, State>, name: &str| {
            h.get_by_label(name).click();
            h.run();
            h.get_by_label("Delete track").click();
            h.run();
        };
        arm(&mut h, 1);
        assert_eq!(h.state().list.armed, Some(1));
        arm(&mut h, 2);
        assert_eq!(h.state().list.armed, Some(2), "arming C disarms B");
        arm(&mut h, 2);
        assert_eq!(h.state().list.armed, None, "clicked again");
        // B armed, then A dragged below C: B moves up a place, armed.
        arm(&mut h, 1);
        let (a, c) = (h.get_by_label("A").rect(), h.get_by_label("C").rect());
        drag(&mut h, a.center(), c.center() + vec2(0.0, c.height()));
        assert_eq!(h.state().list.armed, Some(0));
        // While recording, the arm stays.
        h.state_mut().list.recording = true;
        arm(&mut h, 1);
        assert_eq!(h.state().list.armed, Some(0));
        h.state_mut().list.recording = false;
        // B, C, A, D. A track after the armed one goes: the arm stays.
        delete(&mut h, "D");
        assert_eq!(h.state().list.armed, Some(0));
        // C armed, then B before it deleted: C moves up a place, armed.
        arm(&mut h, 1);
        delete(&mut h, "B");
        assert_eq!(h.state().list.armed, Some(0));
        // The armed track deleted takes the arm along.
        delete(&mut h, "C");
        assert_eq!(h.state().list.armed, None);
    }

    #[test]
    fn mute_and_solo_change_the_mix() {
        let mut h = harness();
        h.get_by_label("Mute").click();
        h.run();
        assert!(h.state().project.tracks()[0].mute);
        h.get_by_label("Solo").click();
        h.run();
        assert!(h.state().project.tracks()[0].solo);
        assert!(any(&h, |o| o.mix_changed));
    }

    #[test]
    fn the_last_track_cannot_be_deleted_and_the_sixteenth_is_the_last_added() {
        let mut h = harness();
        h.get_by_label("Delete track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 1);
        rest_on(&mut h, "Delete track");
        h.get_by_label("A song keeps at least one track");
        for _ in 1..MAX_TRACKS {
            h.get_by_label("Add track").click();
            h.run();
        }
        assert_eq!(h.state().project.tracks().len(), MAX_TRACKS);
        h.get_by_label("Add track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), MAX_TRACKS);
        rest_on(&mut h, "Add track");
        h.get_by_label(FULL);
    }

    #[test]
    fn while_a_preset_dialog_is_open_the_selected_track_stays() {
        let mut h = harness();
        h.get_by_label("Add track").click();
        h.run();
        h.state_mut().locked = true;
        h.run();
        // Track 2 is selected; picking track 1, adding or deleting does nothing.
        h.get_by_label("Track 1").click();
        h.run();
        assert_eq!(h.state().selected, 1);
        h.get_by_label("Add track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 2);
        h.get_by_label("Delete track").click();
        h.run();
        assert_eq!(h.state().project.tracks().len(), 2);
        rest_on(&mut h, "Delete track");
        h.get_by_label(INSTRUMENT_DIALOG_OPEN);
        // The mix stays live.
        h.get_all_by_label("Solo").next().unwrap().click();
        h.run();
        assert!(h.state().project.tracks()[0].solo);
        h.state_mut().locked = false;
        h.run();
        h.get_by_label("Track 1").click();
        h.run();
        assert_eq!(h.state().selected, 0);
    }

    #[test]
    fn a_moved_tracks_meter_goes_with_it() {
        let mut list = TrackList::default();
        // The third track's meter shows a level; the track moves to the top.
        list.meters[2].update(0.5, 0.0);
        list.track_moved(2, 0);
        let moving: Vec<bool> = list.meters[..3].iter().map(Meter::is_moving).collect();
        assert_eq!(moving, [true, false, false]);
        // And back down, as Undo takes it.
        list.track_moved(0, 2);
        let moving: Vec<bool> = list.meters[..3].iter().map(Meter::is_moving).collect();
        assert_eq!(moving, [false, false, true]);
    }

    #[test]
    fn meters_of_deleted_or_replaced_tracks_stop_moving() {
        let mut h = harness();
        for _ in 0..2 {
            h.get_by_label("Add track").click();
            h.run();
        }
        // All three tracks peak at −6 dB, then fall silent, with time standing still.
        h.state_mut().peak = 0.5;
        h.run();
        h.state_mut().peak = 0.0;
        assert!(h.state().list.meters_moving());
        // Delete the selected last track, then open a project with one track.
        h.get_by_label("Delete track").click();
        h.run();
        h.state_mut().project = Project::default();
        h.state_mut().selected = 0;
        h.run();
        // One long frame lets the meter still shown fall to the floor; none may stay up.
        h.state_mut().dt = 10.0;
        h.run();
        assert!(!h.state().list.meters_moving());
    }

    #[test]
    fn pan_reads_as_left_centre_or_right() {
        assert_eq!(pan_label(0.0), "C");
        assert_eq!(pan_label(-0.5), "L50");
        assert_eq!(pan_label(1.0), "R100");
    }
}
