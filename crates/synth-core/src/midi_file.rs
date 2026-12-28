//! Standard MIDI files (MVP design §4.5): a song's notes, tempo and time signatures, in
//! and out, through `midly`. Which instrument plays each part is the app's to choose.

use midly::num::{u4, u7, u15, u24, u28};
use midly::{Format, Header, MetaMessage, MidiMessage, Smf, Timing, TrackEvent, TrackEventKind};

use crate::meter::Meter;
use crate::song::{Note, PPQ, TimeSignature};
use crate::tempo::{Tempo, TempoChange};

/// General MIDI's drum channel: channel 10, counted from 0.
pub const DRUM_CHANNEL: u8 = 9;
/// The tempo of a file without one, as the MIDI standard has it.
const DEFAULT_BPM: f64 = 120.0;
const MICROS_PER_MINUTE: f64 = 60_000_000.0;
/// A 16th note in ticks: how often a tempo ramp steps in a MIDI file.
const SIXTEENTH: u32 = PPQ / 4;
/// The longest gap one event's delta time spans.
const MAX_DELTA: u32 = (1 << 28) - 1;
/// MIDI's channels and keys.
const CHANNELS: usize = 16;
const KEYS: usize = 128;

/// A MIDI file read as a song.
#[derive(Debug, PartialEq)]
pub struct MidiSong {
    /// The tempo changes, to 0.01 BPM: the first at tick 0, the file's first tempo
    /// wherever it is, or 120 without one; then each later one at its tick, the last of
    /// those on one tick.
    pub tempo: Vec<TempoChange>,
    /// The time signatures: the file's first, wherever it is, at the start, or 4/4
    /// without one; then each later one from the bar line at or after its tick, the last
    /// of those on one bar. Those a song can't have, and those from the file's end on,
    /// are left out.
    pub meter: Meter,
    /// Where the last track ends, in ticks.
    pub end: u32,
    /// The notes: a part for each channel a track plays on, by track, then channel.
    pub parts: Vec<Part>,
}

/// The notes one track of a MIDI file plays on one channel.
#[derive(Debug, PartialEq)]
pub struct Part {
    /// The track's place in the file, from 0.
    pub track: usize,
    /// The track's name, if it has one.
    pub name: Option<String>,
    /// The track's instrument name, if it has one.
    pub instrument: Option<String>,
    /// 0–15; [`DRUM_CHANNEL`] for drums.
    pub channel: u8,
    /// The channel's General MIDI program, 0–127: its first program change, or 0.
    pub program: u8,
    /// Sorted by start; notes that start together, in the order the file starts them.
    pub notes: Vec<Note>,
}

/// A note sounding while a track is read: from which file tick, how hard, and how many
/// notes the track started before it.
#[derive(Clone, Copy)]
struct Held {
    start: u64,
    vel: u8,
    order: usize,
}

/// Reads a MIDI file of type 0 or 1. Type 2 holds separate songs, and SMPTE timing has no
/// beats, so neither is read. A note still sounding where its track ends stops there, and
/// a key's note-offs end its notes in the order they started.
pub fn read(bytes: &[u8]) -> Result<MidiSong, String> {
    let smf = Smf::parse(bytes).map_err(|e| format!("not a MIDI file ({e})"))?;
    if smf.header.format == Format::Sequential {
        return Err("a type 2 MIDI file, of separate songs".to_owned());
    }
    let Timing::Metrical(per_quarter) = smf.header.timing else {
        return Err("timed in SMPTE frames rather than beats".to_owned());
    };
    let per_quarter = u64::from(per_quarter.as_int());
    if per_quarter == 0 {
        return Err("a MIDI file with no ticks to a beat".to_owned());
    }
    // A file tick as the nearest of ours, if a song reaches it.
    let tick = |at: u64| {
        let scaled = at
            .saturating_mul(2 * u64::from(PPQ))
            .saturating_add(per_quarter);
        u32::try_from(scaled / (2 * per_quarter)).ok()
    };
    // Every tempo and time signature, where and what; the first program change of each
    // channel.
    let mut tempos: Vec<(u64, u32)> = Vec::new();
    let mut signatures: Vec<(u64, (u8, u8))> = Vec::new();
    let mut programs: [Option<(u64, u8)>; CHANNELS] = [None; CHANNELS];
    let mut end = 0;
    let mut parts = Vec::new();
    for (track, events) in smf.tracks.iter().enumerate() {
        let mut at = 0_u64;
        let (mut name, mut instrument) = (None, None);
        // By channel, then key.
        let mut sounding: Vec<Vec<Held>> = vec![Vec::new(); CHANNELS * KEYS];
        let mut played: Vec<Vec<(usize, Note)>> = vec![Vec::new(); CHANNELS];
        let mut started = 0;
        for event in events {
            at += u64::from(event.delta.as_int());
            match event.kind {
                TrackEventKind::Midi { channel, message } => {
                    let channel = usize::from(channel.as_int());
                    match message {
                        MidiMessage::NoteOn { key, vel } if vel > 0 => {
                            let held = Held {
                                start: at,
                                vel: vel.as_int(),
                                order: started,
                            };
                            sounding[channel * KEYS + usize::from(key.as_int())].push(held);
                            started += 1;
                        }
                        // A note-on at velocity 0 is a note-off.
                        MidiMessage::NoteOn { key, .. } | MidiMessage::NoteOff { key, .. } => {
                            let key = key.as_int();
                            let held = &mut sounding[channel * KEYS + usize::from(key)];
                            if !held.is_empty() {
                                let first = held.remove(0);
                                played[channel].extend(note(&tick, key, first, at));
                            }
                        }
                        MidiMessage::ProgramChange { program }
                            if programs[channel].is_none_or(|(first, _)| at < first) =>
                        {
                            programs[channel] = Some((at, program.as_int()));
                        }
                        _ => {}
                    }
                }
                TrackEventKind::Meta(meta) => match meta {
                    MetaMessage::TrackName(text) if name.is_none() => name = decoded(text),
                    MetaMessage::InstrumentName(text) if instrument.is_none() => {
                        instrument = decoded(text);
                    }
                    MetaMessage::Tempo(micros) => tempos.push((at, micros.as_int())),
                    MetaMessage::TimeSignature(beats, unit_power, _, _) => {
                        signatures.push((at, (beats, unit_power)));
                    }
                    _ => {}
                },
                TrackEventKind::SysEx(_) | TrackEventKind::Escape(_) => {}
            }
        }
        for (i, held) in sounding.into_iter().enumerate() {
            let key = (i % KEYS) as u8;
            for held in held {
                played[i / KEYS].extend(note(&tick, key, held, at));
            }
        }
        end = end.max(at);
        for (channel, mut notes) in played.into_iter().enumerate() {
            if notes.is_empty() {
                continue;
            }
            notes.sort_by_key(|&(order, note)| (note.start, order));
            parts.push(Part {
                track,
                name: name.clone(),
                instrument: instrument.clone(),
                channel: channel as u8,
                program: 0,
                notes: notes.into_iter().map(|(_, note)| note).collect(),
            });
        }
    }
    for part in &mut parts {
        part.program = programs[usize::from(part.channel)].map_or(0, |(_, program)| program);
    }
    // By where they are, in file order on one tick.
    tempos.sort_by_key(|&(at, _)| at);
    let mut tempo = vec![TempoChange {
        tick: 0,
        bpm: DEFAULT_BPM,
        ramp: false,
    }];
    let ticked = tempos
        .into_iter()
        .filter(|&(_, micros)| micros > 0)
        .enumerate();
    for (i, (at, micros)) in ticked {
        let Some(tick) = (if i == 0 { Some(0) } else { tick(at) }) else {
            continue;
        };
        let bpm = (MICROS_PER_MINUTE / f64::from(micros) * 100.0).round() / 100.0;
        match tempo.last_mut() {
            Some(last) if last.tick == tick => last.bpm = bpm,
            _ => tempo.push(TempoChange {
                tick,
                bpm,
                ramp: false,
            }),
        }
    }
    let end = tick(end).unwrap_or(u32::MAX);
    Ok(MidiSong {
        tempo,
        meter: meter(signatures, &tick, end),
        end,
        parts,
    })
}

/// The time signatures of a file's, where they are in file ticks, as [`MidiSong::meter`]
/// keeps them; `tick` turns a file tick into ours, and the song ends at `end`.
fn meter(
    mut signatures: Vec<(u64, (u8, u8))>,
    tick: &impl Fn(u64) -> Option<u32>,
    end: u32,
) -> Meter {
    // By where they are, in file order on one tick.
    signatures.sort_by_key(|&(at, _)| at);
    let valid = signatures
        .into_iter()
        .filter_map(|(at, (beats, unit_power))| {
            let unit = 1_u8.checked_shl(u32::from(unit_power))?;
            let sig = TimeSignature { beats, unit };
            sig.is_valid().then_some((at, sig))
        });
    let mut meter = Meter::new(TimeSignature::FOUR_FOUR);
    for (i, (at, sig)) in valid.enumerate() {
        let Some(at) = (if i == 0 { Some(0) } else { tick(at) }) else {
            continue;
        };
        let bar = meter.bar(at) + u32::from(!meter.is_bar_line(at));
        let starts = meter.bar_tick(bar).filter(|&start| start < end || bar == 0);
        if starts.is_some_and(|start| start.checked_add(sig.bar()).is_some()) {
            meter.set(bar, sig);
        }
    }
    meter
}

/// The note a key held from file tick `held.start` to `end` plays, with its order among the
/// track's: at least a tick long, and none if it falls past what a song holds.
fn note(
    tick: &impl Fn(u64) -> Option<u32>,
    key: u8,
    held: Held,
    end: u64,
) -> Option<(usize, Note)> {
    let start = tick(held.start)?;
    let len = tick(end)?.saturating_sub(start).max(1);
    let note = Note {
        vel: f32::from(held.vel) / 127.0,
        ..Note::new(start, len, key)
    };
    note.is_valid().then_some((held.order, note))
}

/// A name from a file: UTF-8, or else Latin-1, as older files have; none if blank.
fn decoded(bytes: &[u8]) -> Option<String> {
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().copied().map(char::from).collect(),
    };
    let text = text.trim_matches(|c: char| c.is_whitespace() || c.is_control());
    (!text.is_empty()).then(|| text.to_owned())
}

/// A track to write: its name, its instrument's name, its channel and General MIDI program
/// (none for drums), and its notes.
pub struct TrackOut<'a> {
    pub name: &'a str,
    pub instrument: &'a str,
    pub channel: u8,
    pub program: Option<u8>,
    pub notes: &'a [Note],
}

/// A type 1 MIDI file at 960 ticks to a quarter note, so ticks carry over unchanged: a first
/// track with every tempo and time signature change, ending at `length`, then one for each
/// of `tracks`. Velocities become MIDI's 1–127. A note inside a longer one on its key reads
/// back with the two lengths swapped: MIDI can't say which note-off ends which, and
/// [`read`] ends a key's notes in the order they started.
pub fn write(tempo: &Tempo, meter: &Meter, length: u32, tracks: &[TrackOut]) -> Vec<u8> {
    let timing = Timing::Metrical(u15::new(PPQ as u16));
    let mut smf = Smf::new(Header::new(Format::Parallel, timing));
    let micros = |bpm: f64| u24::new((MICROS_PER_MINUTE / bpm).round() as u32);
    // MIDI has no ramps: a ramp is a step each 16th, at the 16th's mean tempo, so each 16th
    // lasts as long as it plays.
    let map = &tempo.map(1.0);
    let nexts = tempo.changes().skip(1).map(|c| Some(c.tick)).chain([None]);
    let tempos = tempo.changes().zip(nexts).flat_map(|(change, next)| {
        // A ramp always has a next change to glide to.
        let end = next.filter(|_| change.ramp).unwrap_or(change.tick + 1);
        (change.tick..end)
            .step_by(SIXTEENTH as usize)
            .map(move |tick| {
                let to = (tick + SIXTEENTH).min(end);
                let seconds = map.exact_sample(f64::from(to)) - map.exact_sample(f64::from(tick));
                let bpm = if change.ramp {
                    f64::from(to - tick) * 60.0 / (f64::from(PPQ) * seconds)
                } else {
                    change.bpm
                };
                (tick, MetaMessage::Tempo(micros(bpm)))
            })
    });
    let signatures = meter.changes().map(|change| {
        let TimeSignature { beats, unit } = change.signature;
        // MIDI clocks run at 24 to a quarter note.
        let clocks_per_beat = 96 / unit;
        let unit_power = unit.trailing_zeros() as u8;
        let signature = MetaMessage::TimeSignature(beats, unit_power, clocks_per_beat, 8);
        (change.tick, signature)
    });
    // In tick order; on one tick, the tempo first.
    let mut metas: Vec<_> = tempos.chain(signatures).collect();
    metas.sort_by_key(|&(tick, _)| tick);
    let mut conductor = Events::default();
    for (tick, meta) in metas {
        conductor.push(tick, TrackEventKind::Meta(meta));
    }
    conductor.push(length, TrackEventKind::Meta(MetaMessage::EndOfTrack));
    smf.tracks.push(conductor.events);
    for track in tracks {
        let channel = u4::new(track.channel);
        let mut events = Events::default();
        events.push(
            0,
            TrackEventKind::Meta(MetaMessage::TrackName(track.name.as_bytes())),
        );
        let instrument = MetaMessage::InstrumentName(track.instrument.as_bytes());
        events.push(0, TrackEventKind::Meta(instrument));
        if let Some(program) = track.program {
            let message = MidiMessage::ProgramChange {
                program: u7::new(program),
            };
            events.push(0, TrackEventKind::Midi { channel, message });
        }
        // Each note's start and end, in the notes' order; on one tick, the ends go first, so
        // a note can follow another on its key.
        let mut edges: Vec<(u32, bool, usize)> = track
            .notes
            .iter()
            .enumerate()
            .flat_map(|(i, note)| [(note.start, true, i), (note.end(), false, i)])
            .collect();
        edges.sort_unstable();
        for (at, starts, i) in edges {
            let note = track.notes[i];
            let key = u7::new(note.key);
            let message = if starts {
                MidiMessage::NoteOn {
                    key,
                    vel: u7::new(velocity(note.vel)),
                }
            } else {
                MidiMessage::NoteOff {
                    key,
                    vel: u7::new(64),
                }
            };
            events.push(at, TrackEventKind::Midi { channel, message });
        }
        events.push(events.at, TrackEventKind::Meta(MetaMessage::EndOfTrack));
        smf.tracks.push(events.events);
    }
    let mut bytes = Vec::new();
    smf.write_std(&mut bytes)
        .expect("writing to memory doesn't fail");
    bytes
}

/// A velocity, 0–1, as MIDI's 1–127: a note at 0 would never sound.
fn velocity(vel: f32) -> u8 {
    (vel * 127.0).round().clamp(1.0, 127.0) as u8
}

/// A track's events, with their delta times, as they are added in order.
#[derive(Default)]
struct Events<'a> {
    events: Vec<TrackEvent<'a>>,
    /// The last event's tick.
    at: u32,
}

impl<'a> Events<'a> {
    /// Adds `kind` at tick `at`, no earlier than the last event.
    fn push(&mut self, at: u32, kind: TrackEventKind<'a>) {
        let mut delta = at - self.at;
        // A gap too long for one delta time is bridged with empty text events.
        while delta > MAX_DELTA {
            self.events.push(TrackEvent {
                delta: u28::new(MAX_DELTA),
                kind: TrackEventKind::Meta(MetaMessage::Text(&[])),
            });
            delta -= MAX_DELTA;
        }
        self.events.push(TrackEvent {
            delta: u28::new(delta),
            kind,
        });
        self.at = at;
    }
}

#[cfg(test)]
mod tests {
    use midly::Fps;

    use super::*;

    /// A note at MIDI velocity `vel`, which a file keeps exactly.
    fn at(start: u32, len: u32, key: u8, vel: u8) -> Note {
        Note {
            vel: f32::from(vel) / 127.0,
            ..Note::new(start, len, key)
        }
    }

    fn part(track: usize, channel: u8, program: u8, notes: &[Note]) -> Part {
        Part {
            track,
            name: None,
            instrument: None,
            channel,
            program,
            notes: notes.to_vec(),
        }
    }

    #[test]
    fn a_written_song_reads_back_with_its_notes_tempo_and_time_signatures() {
        // Back-to-back notes on one key, then a chord whose notes start together.
        let lead = [
            at(0, 480, 60, 100),
            at(480, 480, 60, 64),
            at(960, 960, 64, 127),
            at(960, 960, 67, 1),
            at(960, 480, 60, 30),
        ];
        let drums = [at(0, 120, 36, 127), at(480, 120, 38, 90)];
        let sig = TimeSignature { beats: 6, unit: 8 };
        let track = |name, instrument, channel, program, notes| TrackOut {
            name,
            instrument,
            channel,
            program,
            notes,
        };
        let tracks = [
            track("Lead", "Organ", 0, Some(16), &lead[..]),
            track("Kick", "Kick", DRUM_CHANNEL, None, &drums[..]),
        ];
        let mut tempo = Tempo::new(96.5);
        tempo.set(sig.bar(), 133.33);
        tempo.set(2 * sig.bar() + 1, 40.0);
        // 6/8, then 3/4 from bar 2 and 7/8 from bar 4, on the tick of bar 2's tempo change.
        let mut meter = Meter::new(sig);
        meter.set(1, TimeSignature { beats: 3, unit: 4 });
        meter.set(3, TimeSignature { beats: 7, unit: 8 });
        let length = meter.bar_tick(5).unwrap();
        let bytes = write(&tempo, &meter, length, &tracks);
        let song = read(&bytes).unwrap();
        assert_eq!(song.tempo, tempo.changes().collect::<Vec<_>>());
        assert_eq!(song.meter, meter);
        assert_eq!(song.end, length);
        let named = |part: Part, name: &str, instrument: &str| Part {
            name: Some(name.to_owned()),
            instrument: Some(instrument.to_owned()),
            ..part
        };
        assert_eq!(
            song.parts,
            [
                named(part(1, 0, 16, &lead), "Lead", "Organ"),
                named(part(2, DRUM_CHANNEL, 0, &drums), "Kick", "Kick"),
            ]
        );
        // Where the second C4 takes over from the first, the first's note-off comes first,
        // so other software doesn't cut the new note short.
        let smf = Smf::parse(&bytes).unwrap();
        let c4: Vec<bool> = (smf.tracks[1].iter())
            .filter_map(|event| match event.kind {
                TrackEventKind::Midi { message, .. } => match message {
                    MidiMessage::NoteOn { key, .. } if key.as_int() == 60 => Some(true),
                    MidiMessage::NoteOff { key, .. } if key.as_int() == 60 => Some(false),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        assert_eq!(c4[..3], [true, false, true]);
    }

    #[test]
    fn a_type_0_file_splits_by_channel_and_keeps_its_time_signature_and_every_tempo() {
        use MetaMessage::{EndOfTrack, ProgramName, Tempo, TrackName};
        use TrackEventKind::{Meta, Midi};
        let event = |delta: u32, kind| TrackEvent {
            delta: u28::new(delta),
            kind,
        };
        let midi = |channel: u8, message| Midi {
            channel: u4::new(channel),
            message,
        };
        let on = |channel, key: u8, vel: u8| {
            let (key, vel) = (u7::new(key), u7::new(vel));
            midi(channel, MidiMessage::NoteOn { key, vel })
        };
        let off = |channel, key: u8| {
            let (key, vel) = (u7::new(key), u7::new(0));
            midi(channel, MidiMessage::NoteOff { key, vel })
        };
        let program = |channel, program: u8| {
            let program = u7::new(program);
            midi(channel, MidiMessage::ProgramChange { program })
        };
        let signature = |beats| Meta(MetaMessage::TimeSignature(beats, 2, 24, 8));
        // 384 ticks to a quarter note, as LilyPond writes: ours are 2.5 times as many.
        let track = vec![
            // A name in Latin-1, as older files have, ended with a NUL.
            event(0, Meta(TrackName(b"Caf\xe9\0"))),
            event(0, Meta(ProgramName(b"ignored"))),
            event(0, signature(3)),
            event(0, Meta(Tempo(u24::new(500_000)))),
            event(0, program(1, 40)),
            event(0, on(1, 67, 127)),
            event(0, on(DRUM_CHANNEL, 36, 100)),
            // 97 ticks: 242.5 of ours, rounded up.
            event(97, off(DRUM_CHANNEL, 36)),
            // G4 again while it sounds; a note-on at velocity 0 then ends the first one.
            event(95, on(1, 67, 64)),
            event(192, on(1, 67, 0)),
            // A later tempo is a change. A later time signature starts at the next bar
            // line, here past the end, so it doesn't count; nor do later programs.
            event(0, Meta(Tempo(u24::new(250_000)))),
            event(0, signature(4)),
            event(0, program(1, 0)),
            // The second G4 still sounds where the track ends.
            event(384, Meta(EndOfTrack)),
        ];
        let mut smf = Smf::new(Header::new(
            Format::SingleTrack,
            Timing::Metrical(u15::new(384)),
        ));
        smf.tracks.push(track);
        let mut bytes = Vec::new();
        smf.write_std(&mut bytes).unwrap();
        let song = read(&bytes).unwrap();
        let three_four = TimeSignature { beats: 3, unit: 4 };
        assert_eq!((song.meter, song.end), (Meter::new(three_four), 1920));
        let changes = |list: &[(u32, f64)]| -> Vec<TempoChange> {
            list.iter()
                .map(|&(tick, bpm)| TempoChange {
                    tick,
                    bpm,
                    ramp: false,
                })
                .collect()
        };
        assert_eq!(song.tempo, changes(&[(0, 120.0), (960, 240.0)]));
        let named = |part: Part| Part {
            name: Some("Café".to_owned()),
            ..part
        };
        let strings = [at(0, 960, 67, 127), at(480, 1440, 67, 64)];
        let drums = [at(0, 243, 36, 100)];
        assert_eq!(
            song.parts,
            [
                named(part(0, 1, 40, &strings)),
                named(part(0, DRUM_CHANNEL, 0, &drums)),
            ]
        );
    }

    #[test]
    fn signature_changes_start_at_bar_lines_and_end_before_the_songs_end() {
        let (three_four, six_eight) = (
            TimeSignature { beats: 3, unit: 4 },
            TimeSignature { beats: 6, unit: 8 },
        );
        let bar = |n: u64| n * u64::from(six_eight.bar());
        // File ticks as ours. The first, wherever it is, is the start's.
        let signatures = vec![
            (u64::from(PPQ), (6, 3)),
            // Inside bar 2: from bar 3, where the next one, 3/4, wins.
            (bar(1) + u64::from(PPQ), (2, 2)),
            (bar(2) - u64::from(PPQ), (3, 2)),
            // A unit a song can't have.
            (bar(3), (4, 9)),
            // At the song's end.
            (bar(4), (4, 2)),
        ];
        let meter = meter(
            signatures,
            &|at| u32::try_from(at).ok(),
            4 * six_eight.bar(),
        );
        let mut kept = Meter::new(six_eight);
        kept.set(2, three_four);
        assert_eq!(meter, kept);
    }

    #[test]
    fn a_ramp_is_written_as_a_step_each_16th_at_its_mean_tempo() {
        // 60 BPM gliding to 120 over bar 1 takes 4 · ln 2 seconds.
        let mut ramp = Tempo::new(60.0);
        ramp.set(4 * PPQ, 120.0);
        assert!(ramp.set_ramp(0, true));
        let four = Meter::new(TimeSignature::FOUR_FOUR);
        let song = read(&write(&ramp, &four, 8 * PPQ, &[])).unwrap();
        let ticks: Vec<u32> = song.tempo.iter().map(|c| c.tick).collect();
        let sixteenths: Vec<u32> = (0..16).map(|i| i * SIXTEENTH).chain([4 * PPQ]).collect();
        assert_eq!(ticks, sixteenths);
        for (i, step) in song.tempo[..16].iter().enumerate() {
            let (from, to) = (60.0 + 3.75 * i as f64, 63.75 + 3.75 * i as f64);
            assert!(from < step.bpm && step.bpm < to, "{i}: {}", step.bpm);
        }
        assert_eq!(song.tempo[16].bpm, 120.0);
        // A 16th at each step's tempo: together, the ramp's length.
        let seconds: f64 = song.tempo[..16].iter().map(|c| 15.0 / c.bpm).sum();
        assert!((seconds - 4.0 * 2_f64.ln()).abs() < 1e-3, "{seconds}");
    }

    #[test]
    fn a_note_further_than_one_delta_time_reaches_keeps_its_place() {
        let far = [at(3 << 28, 960, 60, 100)];
        let track = TrackOut {
            name: "Far",
            instrument: "Init",
            channel: 0,
            program: Some(0),
            notes: &far,
        };
        let one = Tempo::new(120.0);
        let four = Meter::new(TimeSignature::FOUR_FOUR);
        let song = read(&write(&one, &four, 3840, &[track])).unwrap();
        assert_eq!(song.parts[0].notes, far);
    }

    #[test]
    fn files_of_separate_songs_or_timed_without_beats_are_refused() {
        let file = |format, timing| {
            let mut bytes = Vec::new();
            Smf::new(Header::new(format, timing))
                .write_std(&mut bytes)
                .unwrap();
            bytes
        };
        let beats = Timing::Metrical(u15::new(96));
        assert!(read(&file(Format::Sequential, beats)).is_err());
        let frames = Timing::Timecode(Fps::Fps25, 40);
        assert!(read(&file(Format::Parallel, frames)).is_err());
        assert!(read(b"MThd, but not a MIDI file").is_err());
        assert!(read(&file(Format::Parallel, beats)).is_ok());
    }
}
