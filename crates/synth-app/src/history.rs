//! Undo and redo (MVP design §2.13, §3.3): whole-project snapshots, cheap because tracks
//! share their instrument and notes until changed. The history watches the project after
//! each frame, so every edit is caught wherever it was made, and the changes of one drag,
//! slider move or bout of typing make one step.

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::VecDeque;
use std::sync::Arc;

use synth_core::automation::{Automation, BusAutomation, BusParam, Param, Point};
use synth_core::instrument::{Instrument, NoiseLayer, Sound, ToneFilter, VoiceSettings, Zone};
use synth_core::lfo::{Lfo, LfoSync};
use synth_core::meter::Meter;
use synth_core::mix::{MasterBus, Returns};
use synth_core::partials::Partials;
use synth_core::scales::Scales;
use synth_core::song::{Note, Project, Track, moved_place};
use synth_core::tempo::Tempo;
use synth_core::wave::Wave;

use crate::mixer::return_name;
use crate::widgets::automation::{bus_param_name, in_sentence, param_name};

/// Steps kept for undo.
pub const MAX_STEPS: usize = 200;

/// A change, and the project to go back to: as it was before the change on the undo
/// stack, as it was after on the redo stack.
struct Step {
    name: Cow<'static, str>,
    project: Project,
}

pub struct History {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    /// The project as of the last recorded change, to tell the next one by.
    current: Project,
    /// A gesture's changes are joining the last step.
    in_gesture: bool,
    /// What a command run this frame named its change, for the step it makes.
    label: Option<Cow<'static, str>>,
}

impl History {
    /// An empty history for `project`.
    pub fn new(project: &Project) -> Self {
        Self {
            undo: VecDeque::new(),
            redo: Vec::new(),
            current: project.clone(),
            in_gesture: false,
            label: None,
        }
    }

    /// Names the step this frame's change makes, for a command whose change says more than
    /// what it did to the notes: "Insert bars" rather than "Move 12 notes". A frame without
    /// a change forgets it.
    pub fn label(&mut self, name: impl Into<Cow<'static, str>>) {
        self.label = Some(name.into());
    }

    /// After a frame: a change to `project` becomes a step, and so does the rest of the
    /// gesture it starts, named for all the gesture has done so far (or as a command
    /// labelled it). `gesture` says whether one is under way: a button held down, a text
    /// field with focus, a knob or fader the arrows turn while it keeps the focus, or the
    /// wheel turning a noise band's Q. A new step leaves nothing to redo.
    pub fn record(&mut self, project: &Project, gesture: bool) {
        let label = self.label.take();
        if *project != self.current {
            if self.in_gesture {
                self.current = project.clone();
                if let Some(step) = self.undo.back_mut() {
                    step.name = step_name(&step.project, project);
                }
            } else {
                let name = label.unwrap_or_else(|| step_name(&self.current, project));
                let before = std::mem::replace(&mut self.current, project.clone());
                self.undo.push_back(Step {
                    name,
                    project: before,
                });
                if self.undo.len() > MAX_STEPS {
                    self.undo.pop_front();
                }
                self.redo.clear();
            }
            self.in_gesture = gesture;
        }
        if !gesture {
            self.in_gesture = false;
        }
    }

    /// The change Undo would take back.
    pub fn undo_name(&self) -> Option<&str> {
        self.undo.back().map(|step| step.name.as_ref())
    }

    /// The change Redo would make again.
    pub fn redo_name(&self) -> Option<&str> {
        self.redo.last().map(|step| step.name.as_ref())
    }

    /// Takes back the last change to `project`; `false` if there is none.
    pub fn undo(&mut self, project: &mut Project) -> bool {
        let Some(step) = self.undo.pop_back() else {
            return false;
        };
        let step = self.go_to(project, step);
        self.redo.push(step);
        true
    }

    /// Makes the last change taken back again; `false` if there is none.
    pub fn redo(&mut self, project: &mut Project) -> bool {
        let Some(step) = self.redo.pop() else {
            return false;
        };
        let step = self.go_to(project, step);
        self.undo.push_back(step);
        true
    }

    /// Puts `step`'s project in place of `project`, and returns the step back to it.
    fn go_to(&mut self, project: &mut Project, step: Step) -> Step {
        self.current = step.project.clone();
        self.in_gesture = false;
        Step {
            name: step.name,
            project: std::mem::replace(project, step.project),
        }
    }

    /// Forgets every step: `project` is new or opened.
    pub fn clear(&mut self, project: &Project) {
        *self = Self::new(project);
    }
}

/// What a change did, in a few words for Edit → Undo: the first difference found, from
/// the song's settings through the tracks to their notes and sounds.
fn step_name(before: &Project, after: &Project) -> Cow<'static, str> {
    let (old, new) = (before.tracks(), after.tracks());
    let name = match new.len().cmp(&old.len()) {
        Ordering::Greater => "Add track",
        Ordering::Less => "Delete track",
        Ordering::Equal if before.tempo() != after.tempo() => {
            tempo_step(before.tempo(), after.tempo())
        }
        Ordering::Equal if before.meter() != after.meter() => {
            meter_step(before.meter(), after.meter())
        }
        Ordering::Equal if before.swing() != after.swing() => "Change the swing",
        Ordering::Equal if before.loop_range() != after.loop_range() => {
            match (before.loop_range(), after.loop_range()) {
                (None, Some(_)) => "Switch looping on",
                (Some(_), None) => "Switch looping off",
                _ => "Set the loop",
            }
        }
        Ordering::Equal if before.scales() != after.scales() => {
            scales_step(before.scales(), after.scales())
        }
        Ordering::Equal if before.dismissed_hints() != after.dismissed_hints() => {
            if after.dismissed_hints().len() > before.dismissed_hints().len() {
                "Dismiss hint"
            } else {
                "Show dismissed hints"
            }
        }
        Ordering::Equal if before.bus_automation() != after.bus_automation() => {
            return bus_step(
                before.bus_automation(),
                after.bus_automation(),
                after.returns(),
            );
        }
        Ordering::Equal if before.master_gain_db() != after.master_gain_db() => {
            "Change the master gain"
        }
        Ordering::Equal if before.master_bus() != after.master_bus() => {
            master_step(before.master_bus(), after.master_bus())
        }
        Ordering::Equal if before.returns().reverb != after.returns().reverb => "Change the reverb",
        Ordering::Equal if before.returns().delay != after.returns().delay => "Change the delay",
        Ordering::Equal if before.returns() != after.returns() => {
            return Cow::Owned(returns_step(before.returns(), after.returns()));
        }
        Ordering::Equal if moved_track(old, new).is_some() => "Move track",
        Ordering::Equal => {
            return old
                .iter()
                .zip(new)
                .find(|(a, b)| a != b)
                // A note placed past the end grows the length in the same step: named for
                // the note.
                .map(|(a, b)| track_step(a, b, after.returns()))
                .unwrap_or(Cow::Borrowed(if before.length() != after.length() {
                    "Change the song length"
                } else {
                    "Edit the song"
                }));
        }
    };
    Cow::Borrowed(name)
}

/// The one track move, from a place to another, that turns `old`'s tracks into `new`'s, if
/// there is one.
pub fn moved_track(old: &[Track], new: &[Track]) -> Option<(usize, usize)> {
    let count = old.len();
    if count != new.len() || old == new {
        return None;
    }
    let moves = (0..count).flat_map(|from| (0..count).map(move |to| (from, to)));
    moves
        .filter(|(from, to)| from != to)
        .find(|&(from, to)| (0..count).all(|i| new[moved_place(from, to, i)] == old[i]))
}

/// What an edit did to the tempo: a change added, deleted or moved, a glide set or
/// cleared, or a tempo changed.
fn tempo_step(old: &Tempo, new: &Tempo) -> &'static str {
    let glides = |tempo: &Tempo| tempo.changes().filter(|c| c.ramp).count();
    let glide = glides(new).cmp(&glides(old));
    let ticks = |tempo: &Tempo| tempo.changes().map(|c| c.tick).collect::<Vec<_>>();
    let (old, new) = (ticks(old), ticks(new));
    match new.len().cmp(&old.len()) {
        Ordering::Greater => "Add tempo change",
        Ordering::Less => "Delete tempo change",
        Ordering::Equal if old != new => "Move tempo change",
        Ordering::Equal if glide == Ordering::Greater => "Glide to the next tempo",
        Ordering::Equal if glide == Ordering::Less => "Step to the next tempo",
        Ordering::Equal => "Change tempo",
    }
}

/// What an edit did to the time signatures: a change added, deleted or moved, or a time
/// signature changed.
fn meter_step(old: &Meter, new: &Meter) -> &'static str {
    let bars = |meter: &Meter| meter.changes().map(|c| c.bar).collect::<Vec<_>>();
    let (old, new) = (bars(old), bars(new));
    match new.len().cmp(&old.len()) {
        Ordering::Greater => "Add time signature change",
        Ordering::Less => "Delete time signature change",
        Ordering::Equal if old != new => "Move time signature change",
        Ordering::Equal => "Change the time signature",
    }
}

/// What an edit did to the returns after the reverb and the delay: "Change Reverb 2", as
/// the Mixer names it. A return added or removed is named by the Mixer, which knows which
/// was clicked (`MixerOutput::step`); two alike leave the same song whichever goes.
fn returns_step(old: &Returns, new: &Returns) -> String {
    match new.count().cmp(&old.count()) {
        Ordering::Greater => "Add return".to_owned(),
        Ordering::Less => "Remove return".to_owned(),
        Ordering::Equal => {
            let bus = (0..new.extra().len())
                .find(|&i| old.extra()[i] != new.extra()[i])
                .unwrap_or(0);
            format!("Change {}", return_name(new, bus + 2))
        }
    }
}

/// What an edit did to the scales: a change added, deleted or moved, or a scale changed.
fn scales_step(old: &Scales, new: &Scales) -> &'static str {
    let bars = |scales: &Scales| scales.changes().map(|c| c.bar).collect::<Vec<_>>();
    let (old, new) = (bars(old), bars(new));
    match new.len().cmp(&old.len()) {
        Ordering::Greater => "Add scale change",
        Ordering::Less => "Delete scale change",
        Ordering::Equal if old != new => "Move scale change",
        Ordering::Equal => "Change the scale",
    }
}

/// What an edit did to a track; `returns` name its sends past the first two.
fn track_step(old: &Track, new: &Track, returns: &Returns) -> Cow<'static, str> {
    Cow::Borrowed(if old.name != new.name {
        "Rename track"
    } else if old.mute != new.mute {
        if new.mute { "Mute" } else { "Unmute" }
    } else if old.solo != new.solo {
        if new.solo { "Solo" } else { "Unsolo" }
    } else if old.gain_db != new.gain_db {
        "Change track gain"
    } else if old.pan != new.pan {
        "Change pan"
    } else if old.rotary.on != new.rotary.on {
        if new.rotary.on {
            "Switch the rotary speaker on"
        } else {
            "Switch the rotary speaker off"
        }
    } else if old.rotary != new.rotary {
        if new.rotary.fast {
            "Speed up the rotary speaker"
        } else {
            "Slow down the rotary speaker"
        }
    } else if old.eq.on != new.eq.on {
        if new.eq.on {
            "Switch the EQ on"
        } else {
            "Switch the EQ off"
        }
    } else if old.eq != new.eq {
        "Change track EQ"
    } else if old.compressor.on != new.compressor.on {
        if new.compressor.on {
            "Switch the compressor on"
        } else {
            "Switch the compressor off"
        }
    } else if old.compressor != new.compressor {
        "Change track compressor"
    } else if old.sends_db[0] != new.sends_db[0] {
        "Change reverb send"
    } else if old.sends_db[1] != new.sends_db[1] {
        "Change delay send"
    } else if old.extra_sends_db != new.extra_sends_db {
        let (old_sends, new_sends) = (old.all_sends_db(), new.all_sends_db());
        let bus = (2..old_sends.len())
            .find(|&bus| old_sends[bus] != new_sends[bus])
            .unwrap_or(2);
        let name = return_name(returns, bus).to_lowercase();
        return Cow::Owned(format!("Change {name} send"));
    } else if old.automation() != new.automation() {
        return automation_step(old.automation(), new.automation(), returns);
    } else if old.notes() != new.notes() {
        return note_step(old.notes(), new.notes());
    } else {
        instrument_step(&old.instrument, &new.instrument)
    })
}

/// "Add volume point", "Move pan point", "Clear volume automation" and the like: what
/// happened to the first line that changed.
fn automation_step(old: &Automation, new: &Automation, returns: &Returns) -> Cow<'static, str> {
    let changed = Param::ALL.into_iter().find(|&p| old.line(p) != new.line(p));
    let param = changed.unwrap_or(Param::Gain);
    let what = in_sentence(&param_name(param, returns));
    line_step(&what, old.line(param).points(), new.line(param).points())
}

/// "Add master volume point" and the like, as [`automation_step`] for the master's lanes.
fn bus_step(old: &BusAutomation, new: &BusAutomation, returns: &Returns) -> Cow<'static, str> {
    let changed = BusParam::ALL
        .into_iter()
        .find(|&p| old.line(p) != new.line(p));
    let param = changed.unwrap_or(BusParam::MasterGain);
    let name = in_sentence(&bus_param_name(param, returns));
    // A return's lanes are under the Master row, but named for the return.
    let what = match param {
        BusParam::Return(..) => name,
        _ => format!("master {name}"),
    };
    line_step(&what, old.line(param).points(), new.line(param).points())
}

/// What happened to a line called `what`, from `old` points to `new`.
fn line_step(what: &str, old: &[Point], new: &[Point]) -> Cow<'static, str> {
    let moved = old.iter().map(|p| p.tick).ne(new.iter().map(|p| p.tick));
    Cow::Owned(match new.len().cmp(&old.len()) {
        Ordering::Less if new.is_empty() && old.len() > 1 => format!("Clear {what} automation"),
        Ordering::Greater => format!("Add {what} point"),
        Ordering::Less => format!("Delete {what} point"),
        Ordering::Equal if moved => format!("Move {what} point"),
        Ordering::Equal => format!("Change {what} point"),
    })
}

fn master_step(old: &MasterBus, new: &MasterBus) -> &'static str {
    if old.eq.on != new.eq.on {
        if new.eq.on {
            "Switch the master EQ on"
        } else {
            "Switch the master EQ off"
        }
    } else if old.eq != new.eq {
        "Change master EQ"
    } else if old.compressor.on != new.compressor.on {
        if new.compressor.on {
            "Switch the master compressor on"
        } else {
            "Switch the master compressor off"
        }
    } else if old.compressor != new.compressor {
        "Change master compressor"
    } else {
        "Change the limiter ceiling"
    }
}

/// "Add note", "Move 4 notes", "Change 3 velocities" and the like: what happened to how
/// many notes.
fn note_step(old: &[Note], new: &[Note]) -> Cow<'static, str> {
    let same_but_velocity = old.len() == new.len()
        && old
            .iter()
            .zip(new)
            .all(|(a, b)| (a.start, a.len, a.key) == (b.start, b.len, b.key));
    if same_but_velocity {
        let count = old.iter().zip(new).filter(|(a, b)| a.vel != b.vel).count();
        return Cow::Owned(if count == 1 {
            "Change velocity".to_owned()
        } else {
            format!("Change {count} velocities")
        });
    }
    let (verb, count) = match new.len().cmp(&old.len()) {
        Ordering::Greater => ("Add", new.len() - old.len()),
        Ordering::Less => ("Delete", old.len() - new.len()),
        Ordering::Equal => {
            let lengths = |notes: &[Note]| {
                let mut lengths: Vec<u32> = notes.iter().map(|n| n.len).collect();
                lengths.sort_unstable();
                lengths
            };
            let verb = if lengths(old) == lengths(new) {
                "Move"
            } else {
                "Resize"
            };
            (verb, changed_notes(old, new))
        }
    };
    if count == 1 {
        Cow::Owned(format!("{verb} note"))
    } else {
        Cow::Owned(format!("{verb} {count} notes"))
    }
}

/// How many of `old`'s notes `new` doesn't have, however they are ordered.
fn changed_notes(old: &[Note], new: &[Note]) -> usize {
    let sorted = |notes: &[Note]| {
        let mut keys: Vec<_> = notes
            .iter()
            .map(|n| (n.start, n.key, n.len, n.vel.to_bits()))
            .collect();
        keys.sort_unstable();
        keys
    };
    let (a, b) = (sorted(old), sorted(new));
    let (mut i, mut j, mut same) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            Ordering::Less => i += 1,
            Ordering::Greater => j += 1,
            Ordering::Equal => {
                same += 1;
                i += 1;
                j += 1;
            }
        }
    }
    old.len() - same
}

/// What happened to an instrument: its name, category or gain, its tone filter or voice
/// settings, its zone map, or the sound of the first zone that changed.
fn instrument_step(old: &Instrument, new: &Instrument) -> &'static str {
    let sound_changed = old.zones() != new.zones();
    if old.name != new.name {
        return if sound_changed {
            "Change sound"
        } else {
            "Rename instrument"
        };
    }
    if old.category != new.category {
        "Change category"
    } else if old.gain != new.gain {
        "Change instrument gain"
    } else if old.filter != new.filter {
        filter_step(old.filter.as_ref(), new.filter.as_ref())
    } else if old.voice != new.voice {
        voice_step(&old.voice, &new.voice)
    } else {
        zones_step(old.zones(), new.zones())
    }
}

fn filter_step(old: Option<&ToneFilter>, new: Option<&ToneFilter>) -> &'static str {
    let (Some(a), Some(b)) = (old, new) else {
        return if new.is_some() {
            "Switch the tone filter on"
        } else {
            "Switch the tone filter off"
        };
    };
    if a.mode != b.mode {
        "Change the filter type"
    } else if a.cutoff_hz != b.cutoff_hz {
        "Change the filter cutoff"
    } else if a.resonance != b.resonance {
        "Change the filter resonance"
    } else if a.key_track != b.key_track {
        "Change the filter key tracking"
    } else if a.velocity_octaves != b.velocity_octaves {
        "Change the filter velocity"
    } else {
        match (&a.envelope, &b.envelope) {
            (None, Some(_)) => "Switch the filter envelope on",
            (Some(_), None) => "Switch the filter envelope off",
            (Some((x, _)), Some((y, _))) if x != y => "Edit the filter envelope",
            _ => "Change the filter envelope depth",
        }
    }
}

fn voice_step(old: &VoiceSettings, new: &VoiceSettings) -> &'static str {
    if old.unison != new.unison {
        "Change unison"
    } else if old.detune_cents != new.detune_cents {
        "Change detune"
    } else if old.spread != new.spread {
        "Change stereo spread"
    } else if old.key_pan != new.key_pan {
        "Change key-to-pan"
    } else if old.velocity_curve != new.velocity_curve {
        "Change the velocity curve"
    } else if old.legato != new.legato {
        if new.legato {
            "Switch legato on"
        } else {
            "Switch legato off"
        }
    } else if old.glide != new.glide {
        "Change glide"
    } else if old.attack != new.attack {
        "Change attack"
    } else if old.lfos != new.lfos {
        let (a, b) = (old.lfos.iter().zip(&new.lfos))
            .find(|(a, b)| a != b)
            .expect("an LFO changed");
        lfo_step(*a, *b)
    } else {
        "Change variation"
    }
}

fn lfo_step(old: Option<Lfo>, new: Option<Lfo>) -> &'static str {
    let (Some(a), Some(b)) = (old, new) else {
        return if new.is_some() {
            "Switch an LFO on"
        } else {
            "Switch an LFO off"
        };
    };
    if a.target != b.target {
        "Change an LFO's target"
    } else if a.shape != b.shape {
        "Change an LFO's shape"
    } else if a.rate != b.rate {
        "Change an LFO's rate"
    } else if a.depth != b.depth {
        "Change an LFO's depth"
    } else if a.fade_in != b.fade_in {
        "Change an LFO's fade-in"
    } else if b.sync == LfoSync::Beat {
        "Make an LFO follow the beat"
    } else {
        "Make an LFO start with each note"
    }
}

/// A split or a merge, a zone moved or set up afresh, or what changed in the first zone
/// whose sound changed.
fn zones_step(old: &[Zone], new: &[Zone]) -> &'static str {
    // The different key ranges: a split at a key makes more of them.
    let ranges = |zones: &[Zone]| {
        let mut keys: Vec<(u8, u8)> = zones.iter().map(|z| z.keys).collect();
        keys.sort_unstable();
        keys.dedup();
        keys.len()
    };
    match new.len().cmp(&old.len()) {
        Ordering::Greater if ranges(new) > ranges(old) => return "Split zone at a key",
        Ordering::Greater => return "Split zone at a velocity",
        Ordering::Less => return "Merge zones",
        Ordering::Equal => {}
    }
    if old.iter().zip(new).any(|(a, b)| a.keys != b.keys) {
        return "Change zone keys";
    }
    if old
        .iter()
        .zip(new)
        .any(|(a, b)| a.velocities != b.velocities)
    {
        return "Change zone velocities";
    }
    let Some((a, b)) = old.iter().zip(new).find(|(a, b)| a != b) else {
        return "Edit sound";
    };
    if a.root != b.root {
        "Set root key"
    } else if a.fixed_pitch != b.fixed_pitch {
        if b.fixed_pitch {
            "Switch fixed pitch on"
        } else {
            "Switch fixed pitch off"
        }
    } else if a.choke != b.choke {
        "Set choke group"
    } else {
        sound_step(&a.sound, &b.sound)
    }
}

fn sound_step(a: &Sound, b: &Sound) -> &'static str {
    if a.waves().len() != b.waves().len() {
        return if b.waves().len() > a.waves().len() {
            "Add keyframe"
        } else {
            "Delete keyframe"
        };
    }
    if a.waves() != b.waves() {
        wave_step(a.waves(), b.waves())
    } else if a.amp != b.amp {
        "Edit amp envelope"
    } else if a.pitch != b.pitch {
        "Edit pitch envelope"
    } else if a.morph != b.morph {
        "Edit morph envelope"
    } else if a.tone_gain != b.tone_gain {
        "Change tone"
    } else if a.tone_level != b.tone_level {
        match (&a.tone_level, &b.tone_level) {
            (None, Some(_)) => "Switch keyframes level on",
            (Some(_), None) => "Switch keyframes level off",
            _ => "Edit keyframes level",
        }
    } else if a.boost != b.boost {
        "Change boost"
    } else if a.fine_tables != b.fine_tables {
        if b.fine_tables {
            "Switch fine tables on"
        } else {
            "Switch fine tables off"
        }
    } else if a.partials != b.partials {
        partials_step(a.partials.as_ref(), b.partials.as_ref())
    } else if a.noise != b.noise {
        noise_step(a.noise.as_ref(), b.noise.as_ref())
    } else {
        "Edit sound"
    }
}

fn partials_step(old: Option<&Partials>, new: Option<&Partials>) -> &'static str {
    let (Some(a), Some(b)) = (old, new) else {
        return if new.is_some() {
            "Add partials"
        } else {
            "Remove partials"
        };
    };
    match b.partials().len().cmp(&a.partials().len()) {
        Ordering::Greater => "Add partial",
        Ordering::Less => "Delete partial",
        Ordering::Equal if a.level != b.level => "Edit partials level",
        Ordering::Equal => "Edit partial",
    }
}

fn noise_step(old: Option<&NoiseLayer>, new: Option<&NoiseLayer>) -> &'static str {
    let (Some(a), Some(b)) = (old, new) else {
        return if new.is_some() {
            "Add noise"
        } else {
            "Remove noise"
        };
    };
    match b.bands().len().cmp(&a.bands().len()) {
        Ordering::Greater => "Add noise band",
        Ordering::Less => "Delete noise band",
        Ordering::Equal if a.level != b.level => "Edit noise level",
        Ordering::Equal if a.follows_amp != b.follows_amp => {
            if b.follows_amp {
                "Switch noise follows amp on"
            } else {
                "Switch noise follows amp off"
            }
        }
        Ordering::Equal => {
            let own = |x: &NoiseLayer| {
                x.bands()
                    .iter()
                    .map(|b| b.level.clone())
                    .collect::<Vec<_>>()
            };
            let (from, to) = (own(a), own(b));
            match from.iter().zip(&to).find(|(x, y)| x != y) {
                Some((None, Some(_))) => "Give noise band its own level",
                Some((Some(_), None)) => "Remove noise band's own level",
                Some(_) => "Edit noise band level",
                None => "Edit noise band",
            }
        }
    }
}

/// "Edit wave", "Edit harmonics", or a conversion between the two: what happened to the
/// first keyframe that changed.
fn wave_step(old: &[Wave], new: &[Wave]) -> &'static str {
    match old.iter().zip(new).find(|(a, b)| a != b) {
        Some((Wave::Curve(_), Wave::Harmonics(_))) => "Convert keyframe to harmonics",
        Some((Wave::Harmonics(_), Wave::Curve(_))) => "Convert keyframe to a curve",
        Some((Wave::Harmonics(_), Wave::Harmonics(_))) => "Edit harmonics",
        _ => "Edit wave",
    }
}

/// What a jump through the history changed, so only that goes to the engine again.
#[derive(Debug, Default, PartialEq)]
pub struct Changes {
    /// The tracks differ in number: every track's instrument, song and mix go again.
    pub tracks: bool,
    /// The tracks whose instruments changed.
    pub instruments: Vec<usize>,
    /// The song the engine plays changed: notes, the length it stops at, the time
    /// signature it counts beats and bars in, the swing, or a track's automation, whose
    /// lines it carries.
    pub song: bool,
    /// A track's gain, pan, mute, solo, rotary speaker, EQ, compressor, sends or
    /// automation, which takes over its gain or pan; or the master's automation, which
    /// takes over its fader, and goes with the song as the strips do.
    pub mix: bool,
    /// The reverb's or the delay's settings or level.
    pub returns: bool,
    /// The master's gain, EQ, compressor or limiter.
    pub master: bool,
    /// The tempo changed: the engine keeps the playhead on its tick.
    pub tempo: bool,
    pub loop_range: bool,
}

/// What differs between `old` and `new`. Shared instruments and notes are equal without a
/// look inside.
pub fn changes(old: &Project, new: &Project) -> Changes {
    let (a, b) = (old.tracks(), new.tracks());
    let pairs = || a.iter().zip(b);
    let same_instrument = |x: &Track, y: &Track| {
        Arc::ptr_eq(&x.instrument, &y.instrument) || x.instrument == y.instrument
    };
    Changes {
        tracks: a.len() != b.len(),
        instruments: pairs()
            .enumerate()
            .filter(|(_, (x, y))| !same_instrument(x, y))
            .map(|(i, _)| i)
            .collect(),
        song: old.length() != new.length()
            || old.meter() != new.meter()
            || old.swing() != new.swing()
            || pairs().any(|(x, y)| x.notes() != y.notes() || x.automation() != y.automation())
            || old.bus_automation() != new.bus_automation(),
        mix: pairs().any(|(x, y)| {
            (
                x.gain_db,
                x.pan,
                x.mute,
                x.solo,
                x.rotary,
                x.eq,
                x.compressor,
                x.all_sends_db(),
            ) != (
                y.gain_db,
                y.pan,
                y.mute,
                y.solo,
                y.rotary,
                y.eq,
                y.compressor,
                y.all_sends_db(),
            ) || x.automation() != y.automation()
        }) || old.bus_automation() != new.bus_automation(),
        returns: old.returns() != new.returns(),
        master: old.master_gain_db() != new.master_gain_db()
            || old.master_bus() != new.master_bus()
            || old.bus_automation() != new.bus_automation(),
        tempo: old.tempo() != new.tempo(),
        loop_range: old.loop_range() != new.loop_range(),
    }
}

#[cfg(test)]
mod tests {
    use synth_core::song::{BAR, PPQ, Scale, ScaleKind, TimeSignature};
    use synth_core::swing::{Swing, SwingUnit};

    use super::*;

    fn with_note(project: &Project, note: Note) -> Project {
        let mut p = project.clone();
        p.track_mut(0).unwrap().add_note(note);
        p
    }

    #[test]
    fn a_gestures_changes_make_one_step_and_a_new_step_leaves_nothing_to_redo() {
        let start = Project::default();
        let mut history = History::new(&start);
        let mut p = start.clone();
        // A drag over three frames, then its release.
        for bpm in [100.0, 90.0, 80.0] {
            assert!(p.set_tempo(0, bpm));
            history.record(&p, true);
        }
        history.record(&p, false);
        assert_eq!(history.undo_name(), Some("Change tempo"));
        assert!(history.undo(&mut p));
        assert_eq!(p, start, "one undo takes back the whole drag");
        assert_eq!(history.redo_name(), Some("Change tempo"));
        assert!(!history.undo(&mut p), "nothing more to undo");
        let note = Note::new(0, PPQ, 60);
        p = with_note(&p, note);
        history.record(&p, false);
        assert_eq!(history.redo_name(), None);
        assert_eq!(history.undo_name(), Some("Add note"));
    }

    #[test]
    fn signature_change_edits_are_named_for_what_they_did() {
        let start = Project::default();
        let three_four = TimeSignature { beats: 3, unit: 4 };
        let mut added = start.clone();
        assert!(added.add_signature_change(BAR));
        let mut moved = added.clone();
        assert!(moved.move_signature_change(BAR, 2 * BAR));
        let mut changed = added.clone();
        assert!(changed.set_time_signature(BAR, three_four));
        let mut at_start = start.clone();
        assert!(at_start.set_time_signature(0, three_four));
        for (before, after, name) in [
            (&start, &added, "Add time signature change"),
            (&added, &moved, "Move time signature change"),
            (&added, &changed, "Change the time signature"),
            (&added, &start, "Delete time signature change"),
            (&start, &at_start, "Change the time signature"),
        ] {
            assert_eq!(step_name(before, after), name);
        }
    }

    #[test]
    fn scale_change_edits_are_named_for_what_they_did_and_undo() {
        let start = Project::default();
        let scale = Some(Scale {
            root: 2,
            kind: ScaleKind::Major,
        });
        let mut added = start.clone();
        assert!(added.add_scale_change(1));
        let mut moved = added.clone();
        assert!(moved.move_scale_change(1, 2));
        let mut changed = added.clone();
        assert!(changed.set_scale(1, scale));
        let mut at_start = start.clone();
        assert!(at_start.set_scale(0, scale));
        for (before, after, name) in [
            (&start, &added, "Add scale change"),
            (&added, &moved, "Move scale change"),
            (&added, &changed, "Change the scale"),
            (&added, &start, "Delete scale change"),
            (&start, &at_start, "Change the scale"),
        ] {
            assert_eq!(step_name(before, after), name);
        }
        let mut history = History::new(&start);
        let mut p = changed.clone();
        history.record(&p, false);
        assert!(history.undo(&mut p));
        assert_eq!(p, start);
        assert!(history.redo(&mut p));
        assert_eq!(p.scale_at(BAR), scale);
    }

    #[test]
    fn tempo_change_edits_are_named_for_what_they_did() {
        let start = Project::default();
        let tempo = |edit: fn(&mut Project) -> bool| {
            let mut p = start.clone();
            assert!(edit(&mut p));
            p
        };
        let added = tempo(|p| p.set_tempo(BAR, 90.0));
        let mut moved = added.clone();
        assert!(moved.move_tempo_change(BAR, 2 * BAR));
        let mut changed = added.clone();
        assert!(changed.set_tempo(BAR, 100.0));
        for (before, after, name) in [
            (&start, &added, "Add tempo change"),
            (&added, &moved, "Move tempo change"),
            (&added, &changed, "Change tempo"),
            (&added, &start, "Delete tempo change"),
            (&start, &tempo(|p| p.set_tempo(0, 90.0)), "Change tempo"),
        ] {
            assert_eq!(step_name(before, after), name);
        }
    }

    #[test]
    fn automation_edits_are_named_for_what_they_did_and_reach_the_engine() {
        let start = Project::default();
        let edit = |p: &Project, edit: &dyn Fn(&mut Project) -> bool| {
            let mut p = p.clone();
            assert!(edit(&mut p));
            p
        };
        let added = edit(&start, &|p| p.set_point(0, Param::Gain, BAR, -6.0));
        let two = edit(&added, &|p| p.set_point(0, Param::Gain, 2 * BAR, 0.0));
        let to = synth_core::automation::Point {
            tick: 2 * BAR,
            value: -6.0,
        };
        let moved = edit(&added, &|p| p.move_point(0, Param::Gain, BAR, to));
        let changed = edit(&added, &|p| p.set_point(0, Param::Gain, BAR, -12.0));
        let pan = edit(&start, &|p| p.set_point(0, Param::Pan, 0, 0.5));
        for (before, after, name) in [
            (&start, &added, "Add volume point"),
            (&added, &moved, "Move volume point"),
            (&added, &changed, "Change volume point"),
            (&added, &start, "Delete volume point"),
            (&two, &start, "Clear volume automation"),
            (&start, &pan, "Add pan point"),
        ] {
            assert_eq!(step_name(before, after), name);
            // The engine gets the song, which carries the lines, and the strips.
            let changes = changes(before, after);
            assert!(changes.song && changes.mix, "{name}");
        }
    }

    #[test]
    fn a_gesture_is_named_for_all_it_did() {
        let two = with_note(
            &with_note(&Project::default(), Note::new(0, PPQ, 60)),
            Note::new(PPQ, PPQ, 62),
        );
        let mut history = History::new(&two);
        let mut p = two.clone();
        // An eraser drag takes one note, then the other.
        p.track_mut(0).unwrap().remove_note(0);
        history.record(&p, true);
        assert_eq!(history.undo_name(), Some("Delete note"));
        p.track_mut(0).unwrap().remove_note(0);
        history.record(&p, true);
        history.record(&p, false);
        assert_eq!(history.undo_name(), Some("Delete 2 notes"));
    }

    #[test]
    fn undo_and_redo_go_back_and_forth_between_the_snapshots() {
        let start = Project::default();
        let mut history = History::new(&start);
        let one = with_note(&start, Note::new(0, PPQ, 60));
        history.record(&one, false);
        let two = with_note(&one, Note::new(BAR, PPQ, 62));
        history.record(&two, false);
        let mut p = two.clone();
        assert!(history.undo(&mut p) && history.undo(&mut p));
        assert_eq!(p, start);
        assert!(history.redo(&mut p));
        assert_eq!(p, one);
        assert!(history.redo(&mut p));
        assert_eq!(p, two);
        assert!(!history.redo(&mut p));
        // The history watches from where it jumped to: no step for the jump itself.
        history.record(&p, false);
        assert_eq!(history.undo_name(), Some("Add note"));
        assert!(history.undo(&mut p));
        assert_eq!(p, one);
    }

    #[test]
    fn the_history_keeps_the_last_200_steps() {
        let mut p = Project::default();
        let mut history = History::new(&p);
        for i in 0..=MAX_STEPS as u32 {
            p = with_note(&p, Note::new(i * PPQ, PPQ, 60));
            history.record(&p, false);
        }
        let mut undone = 0;
        while history.undo(&mut p) {
            undone += 1;
        }
        assert_eq!(undone, MAX_STEPS);
        assert_eq!(p.tracks()[0].notes().len(), 1, "the oldest step is gone");
    }

    #[test]
    fn a_jump_names_what_changed_for_the_engine() {
        let old = Project::default();
        let mut new = with_note(&old, Note::new(0, PPQ, 60));
        assert!(new.set_tempo(0, 90.0));
        Arc::make_mut(&mut new.track_mut(0).unwrap().instrument).gain = 0.25;
        let changes = changes(&old, &new);
        assert_eq!(
            changes,
            Changes {
                instruments: vec![0],
                song: true,
                tempo: true,
                ..Changes::default()
            }
        );
        // A copied but equal instrument needs no new bake.
        let mut copy = old.clone();
        let _ = Arc::make_mut(&mut copy.track_mut(0).unwrap().instrument);
        assert_eq!(super::changes(&old, &copy), Changes::default());
        // 3/4 and 6/8 bars are as long, but the beat the song counts differs.
        let mut three_four = old.clone();
        assert!(three_four.set_time_signature(0, TimeSignature { beats: 3, unit: 4 }));
        let mut six_eight = three_four.clone();
        assert!(six_eight.set_time_signature(0, TimeSignature { beats: 6, unit: 8 }));
        assert_eq!(six_eight.length(), three_four.length());
        assert!(super::changes(&three_four, &six_eight).song);
        // Swing moves the notes the engine plays.
        let mut swung = old.clone();
        swung.set_swing(Some(Swing {
            unit: SwingUnit::Eighths,
            amount: 0.6,
        }));
        let to_swing = super::changes(&old, &swung);
        assert_eq!(
            to_swing,
            Changes {
                song: true,
                ..Changes::default()
            }
        );
        assert_eq!(step_name(&old, &swung), "Change the swing");
    }

    #[test]
    fn effect_edits_are_named_and_go_to_the_engine_as_mix_returns_or_master() {
        let old = Project::default();
        let track_edit = |edit: fn(&mut Track)| {
            let mut p = old.clone();
            edit(p.track_mut(0).unwrap());
            p
        };
        let eq = track_edit(|t| t.eq.peak.gain_db = 3.0);
        let eq_off = track_edit(|t| t.eq.on = false);
        let on = track_edit(|t| t.compressor.on = true);
        let rotary_on = track_edit(|t| t.rotary.on = true);
        let rotary_fast = track_edit(|t| t.rotary.fast = true);
        let send = track_edit(|t| t.sends_db[1] = -12.0);
        let mut returns = *old.returns();
        returns.reverb.params.decay_s = 3.0;
        let mut reverb = old.clone();
        assert!(reverb.set_returns(returns));
        let mut master = *old.master_bus();
        master.limiter.ceiling_db = -3.0;
        let mut limiter = old.clone();
        assert!(limiter.set_master_bus(master));
        let mut master = *old.master_bus();
        master.eq.on = false;
        let mut master_eq_off = old.clone();
        assert!(master_eq_off.set_master_bus(master));
        let to_master = Changes {
            master: true,
            ..Changes::default()
        };
        let mix = Changes {
            mix: true,
            ..Changes::default()
        };
        for (new, name, expected) in [
            (&eq, "Change track EQ", &mix),
            (&eq_off, "Switch the EQ off", &mix),
            (&on, "Switch the compressor on", &mix),
            (&rotary_on, "Switch the rotary speaker on", &mix),
            (&rotary_fast, "Speed up the rotary speaker", &mix),
            (&send, "Change delay send", &mix),
            (
                &reverb,
                "Change the reverb",
                &Changes {
                    returns: true,
                    ..Changes::default()
                },
            ),
            (&limiter, "Change the limiter ceiling", &to_master),
            (&master_eq_off, "Switch the master EQ off", &to_master),
        ] {
            let mut history = History::new(&old);
            history.record(new, false);
            assert_eq!(history.undo_name(), Some(name));
            assert_eq!(changes(&old, new), *expected, "{name}");
            let mut p = new.clone();
            assert!(history.undo(&mut p));
            assert_eq!(p, old, "{name} undone");
        }
    }

    #[test]
    fn zone_map_and_instrument_settings_edits_are_named_for_what_they_did() {
        use synth_core::instrument::{FilterMode, NoiseBand, NoiseFilter};
        use synth_core::partials::Partial;

        // Init split into two zones at middle C, the upper one in two velocity layers.
        let mut base = Instrument::init();
        base.set_places(&[((0, 59), (0.0, 1.0))]).unwrap();
        let mut upper = base.zones()[0].clone();
        upper.keys = (60, 127);
        upper.velocities = (0.0, 0.5);
        base.insert_zone(1, upper.clone()).unwrap();
        upper.velocities = (0.5, 1.0);
        base.insert_zone(2, upper).unwrap();
        let level = || Sound::init().amp;
        let partial = Partial {
            ratio: 2.0,
            gain: 0.5,
            attack: 0.0,
            decay: 1.0,
            knee: None,
            decay2: None,
            beat: None,
        };
        let band = NoiseBand {
            filter: NoiseFilter {
                mode: FilterMode::BandPass,
                cutoff_hz: 2_000.0,
                q: 1.0,
            },
            gain: 1.0,
            level: None,
        };
        let mut with_extras = base.clone();
        with_extras.filter = Some(low_pass());
        let sound = &mut with_extras.zone_mut(1).unwrap().sound;
        sound.partials = Some(Partials::new(level(), vec![partial]).unwrap());
        sound.noise = Some(NoiseLayer::new(level(), vec![band]).unwrap());
        sound.tone_level = Some(level());
        let mut with_band_level = with_extras.clone();
        let noise = with_band_level.zone_mut(1).unwrap().sound.noise.as_mut();
        noise.unwrap().bands_mut()[0].level = Some(level());

        type InstrumentEdit = fn(&mut Instrument);
        let cases: [(&Instrument, InstrumentEdit, &str); 32] = [
            (
                &base,
                |i| i.category = synth_core::instrument::Category::Strings,
                "Change category",
            ),
            (
                &base,
                |i| {
                    i.set_places(&[
                        ((0, 29), (0.0, 1.0)),
                        ((60, 127), (0.0, 0.5)),
                        ((60, 127), (0.5, 1.0)),
                    ])
                    .unwrap();
                    let mut half = i.zones()[0].clone();
                    half.keys = (30, 59);
                    i.insert_zone(1, half).unwrap();
                },
                "Split zone at a key",
            ),
            (
                &base,
                |i| {
                    i.set_places(&[
                        ((0, 59), (0.0, 0.5)),
                        ((60, 127), (0.0, 0.5)),
                        ((60, 127), (0.5, 1.0)),
                    ])
                    .unwrap();
                    let mut loud = i.zones()[0].clone();
                    loud.velocities = (0.5, 1.0);
                    i.insert_zone(1, loud).unwrap();
                },
                "Split zone at a velocity",
            ),
            (
                &base,
                |i| {
                    i.remove_zone(2).unwrap();
                    i.set_places(&[((0, 59), (0.0, 1.0)), ((60, 127), (0.0, 1.0))])
                        .unwrap();
                },
                "Merge zones",
            ),
            (
                &base,
                |i| {
                    i.set_places(&[
                        ((0, 63), (0.0, 1.0)),
                        ((64, 127), (0.0, 0.5)),
                        ((64, 127), (0.5, 1.0)),
                    ])
                    .unwrap();
                },
                "Change zone keys",
            ),
            (
                &base,
                |i| {
                    i.set_places(&[
                        ((0, 59), (0.0, 1.0)),
                        ((60, 127), (0.0, 0.6)),
                        ((60, 127), (0.5, 1.0)),
                    ])
                    .unwrap();
                },
                "Change zone velocities",
            ),
            (&base, |i| i.zone_mut(1).unwrap().root = 72, "Set root key"),
            (
                &base,
                |i| i.zone_mut(0).unwrap().fixed_pitch = true,
                "Switch fixed pitch on",
            ),
            (
                &base,
                |i| i.zone_mut(2).unwrap().choke = Some(1),
                "Set choke group",
            ),
            (
                &base,
                |i| i.zone_mut(2).unwrap().sound.tone_gain = 0.5,
                "Change tone",
            ),
            (
                &base,
                |i| {
                    let amp = i.zones()[2].sound.amp.clone();
                    i.zone_mut(2).unwrap().sound.tone_level = Some(amp);
                },
                "Switch keyframes level on",
            ),
            (
                &with_extras,
                |i| i.zone_mut(1).unwrap().sound.tone_level = None,
                "Switch keyframes level off",
            ),
            (
                &with_extras,
                |i| {
                    let flat = i.zones()[0].sound.morph.clone();
                    i.zone_mut(1).unwrap().sound.tone_level = Some(flat);
                },
                "Edit keyframes level",
            ),
            (
                &base,
                |i| i.zone_mut(2).unwrap().sound.boost = 2.0,
                "Change boost",
            ),
            (
                &base,
                |i| i.zone_mut(2).unwrap().sound.fine_tables = true,
                "Switch fine tables on",
            ),
            (
                &base,
                |i| i.filter = Some(low_pass()),
                "Switch the tone filter on",
            ),
            (
                &with_extras,
                |i| i.filter = None,
                "Switch the tone filter off",
            ),
            (
                &with_extras,
                |i| i.filter.as_mut().unwrap().cutoff_hz = 500.0,
                "Change the filter cutoff",
            ),
            (
                &with_extras,
                |i| {
                    let amp = i.zones()[0].sound.amp.clone();
                    i.filter.as_mut().unwrap().envelope = Some((amp, 1.0));
                },
                "Switch the filter envelope on",
            ),
            (&base, |i| i.voice.unison = 2, "Change unison"),
            (&base, |i| i.voice.key_pan = 0.5, "Change key-to-pan"),
            (&base, |i| i.voice.variation = 0.5, "Change variation"),
            (
                &base,
                |i| {
                    let level = i.zones()[0].sound.amp.clone();
                    let partial = Partial {
                        ratio: 3.0,
                        gain: 0.5,
                        attack: 0.0,
                        decay: 1.0,
                        knee: None,
                        decay2: None,
                        beat: None,
                    };
                    let partials = Partials::new(level, vec![partial]).unwrap();
                    i.zone_mut(1).unwrap().sound.partials = Some(partials);
                },
                "Add partials",
            ),
            (
                &with_extras,
                |i| {
                    let partials = i.zone_mut(1).unwrap().sound.partials.as_mut().unwrap();
                    partials.push(partials.partials()[0]).unwrap();
                },
                "Add partial",
            ),
            (
                &with_extras,
                |i| {
                    let partials = i.zone_mut(1).unwrap().sound.partials.as_mut().unwrap();
                    let mut p = partials.partials()[0];
                    p.decay = 3.0;
                    partials.set(0, p).unwrap();
                },
                "Edit partial",
            ),
            (
                &with_extras,
                |i| {
                    let noise = i.zone_mut(1).unwrap().sound.noise.as_mut().unwrap();
                    noise.push_band(noise.bands()[0].clone()).unwrap();
                },
                "Add noise band",
            ),
            (
                &with_extras,
                |i| {
                    let noise = i.zone_mut(1).unwrap().sound.noise.as_mut().unwrap();
                    noise.bands_mut()[0].filter.q = 4.0;
                },
                "Edit noise band",
            ),
            (
                &with_extras,
                |i| {
                    let flat = i.zones()[0].sound.morph.clone();
                    i.zone_mut(1).unwrap().sound.noise.as_mut().unwrap().level = flat;
                },
                "Edit noise level",
            ),
            (
                &with_extras,
                |i| {
                    i.zone_mut(1)
                        .unwrap()
                        .sound
                        .noise
                        .as_mut()
                        .unwrap()
                        .follows_amp = false
                },
                "Switch noise follows amp off",
            ),
            (
                &with_extras,
                |i| {
                    let noise = i.zone_mut(1).unwrap().sound.noise.as_mut().unwrap();
                    noise.bands_mut()[0].level = Some(Sound::init().amp);
                },
                "Give noise band its own level",
            ),
            (
                &with_band_level,
                |i| {
                    let flat = i.zones()[0].sound.morph.clone();
                    let noise = i.zone_mut(1).unwrap().sound.noise.as_mut().unwrap();
                    noise.bands_mut()[0].level = Some(flat);
                },
                "Edit noise band level",
            ),
            (
                &with_band_level,
                |i| {
                    let noise = i.zone_mut(1).unwrap().sound.noise.as_mut().unwrap();
                    noise.bands_mut()[0].level = None;
                },
                "Remove noise band's own level",
            ),
        ];
        for (start, edit, name) in cases {
            let mut old = Project::default();
            *Arc::make_mut(&mut old.track_mut(0).unwrap().instrument) = start.clone();
            let mut new = old.clone();
            let instrument = Arc::make_mut(&mut new.track_mut(0).unwrap().instrument);
            edit(instrument);
            instrument.check().unwrap();
            let mut history = History::new(&old);
            history.record(&new, false);
            assert_eq!(history.undo_name(), Some(name));
        }
    }

    fn low_pass() -> ToneFilter {
        ToneFilter {
            mode: synth_core::instrument::FilterMode::LowPass,
            cutoff_hz: 2_000.0,
            resonance: 0.2,
            key_track: 0.5,
            velocity_octaves: 0.0,
            envelope: None,
        }
    }
}
