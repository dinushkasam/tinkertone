//! MIDI files (MVP design §4.5): File → Import MIDI… makes a song of one, with a built-in
//! instrument for each part, and Export MIDI… writes one. `synth_core::midi_file` reads and
//! writes the notes; this chooses the instruments.

use std::io::Write;
use std::path::Path;

use synth_core::engine::MAX_TRACKS;
use synth_core::instrument::Instrument;
use synth_core::midi_file::{self, DRUM_CHANNEL, Part, TrackOut};
use synth_core::song::{Note, Project, Track};

use crate::{presets, replace_file};

/// MIDI file names end with this, or with ".midi".
pub const EXTENSION: &str = ".mid";
/// The built-in drums, which play on General MIDI's drum channel, in the order an imported
/// drum part's tracks come.
const DRUMS: [&str; 3] = ["Kick", "Snare", "Hi-hat"];

/// A song made of a MIDI file.
#[derive(Debug)]
pub struct Imported {
    pub project: Project,
    /// The tracks past a song's 16 that were left out, by name.
    pub left_out: Vec<String>,
}

/// Reads the MIDI file at `path` as a song.
pub fn load(path: &Path) -> Result<Imported, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    import(&bytes)
}

/// Writes `project` to `path` as a MIDI file, through a temporary file, so an error leaves
/// an existing file at `path` as it was.
pub fn save(path: &Path, project: &Project) -> Result<(), String> {
    let bytes = export(project);
    replace_file::write(path, |mut out| {
        out.write_all(&bytes).map_err(|e| e.to_string())
    })
}

/// A song of a MIDI file's notes, with its tempo and time signature changes, as long as
/// the file in whole bars, up to the last whole bar a song can hold, past which its notes
/// are left out, as are tempo changes at or past its end. Each part becomes a track, up
/// to 16; [`tracks_of`] says how.
pub fn import(bytes: &[u8]) -> Result<Imported, String> {
    let song = midi_file::read(bytes)?;
    let last = song.meter.max_length();
    let presets = presets::built_in();
    let mut tracks = Vec::new();
    let mut left_out = Vec::new();
    for part in &song.parts {
        for (name, instrument, mut notes) in tracks_of(part, &song.parts, &presets) {
            notes.retain(|note| note.end() <= last);
            if tracks.len() < MAX_TRACKS {
                let mut track = Track::new(name, instrument);
                track
                    .add_notes(&notes)
                    .expect("notes read from a file are valid");
                tracks.push(track);
            } else {
                left_out.push(name);
            }
        }
    }
    let mut tracks = tracks.into_iter();
    let first = tracks.next().ok_or("a MIDI file without notes")?;
    let mut project = Project::default();
    // A new song's empty track and 4 bars fit any time signatures a file has.
    assert!(
        project.set_meter(song.meter),
        "the file's time signatures fit"
    );
    *project.track_mut(0).expect("a new song has a track") = first;
    for track in tracks {
        project.add_track(track);
    }
    let meter = project.meter();
    let bars = meter.bar(song.end.saturating_sub(1)) + 1;
    let length = meter.bar_tick(bars).unwrap_or(last);
    if !project.set_length(length.max(project.min_length())) {
        project.fit_length();
    }
    for change in &song.tempo {
        project.set_tempo(change.tick, change.bpm);
    }
    Ok(Imported { project, left_out })
}

/// The tracks a part becomes, each with its name, instrument and notes:
/// - one with the built-in instrument the file names for it, as exported songs do;
/// - on the drum channel, one for each built-in drum that plays its keys ([`drum_for`]);
/// - otherwise one with the built-in instrument nearest its program ([`preset_for`]).
fn tracks_of(
    part: &Part,
    parts: &[Part],
    presets: &[Instrument],
) -> Vec<(String, Instrument, Vec<Note>)> {
    let preset = |name: &str| presets.iter().find(|preset| preset.name == name).cloned();
    let name = part_name(part, parts);
    if let Some(instrument) = part.instrument.as_deref().and_then(preset) {
        return vec![(name, instrument, part.notes.clone())];
    }
    if part.channel == DRUM_CHANNEL {
        return DRUMS
            .into_iter()
            .filter_map(|drum| {
                let notes: Vec<Note> = (part.notes.iter())
                    .filter(|note| drum_for(note.key) == drum)
                    .copied()
                    .collect();
                let instrument = preset(drum).expect("the drums are built in");
                (!notes.is_empty()).then(|| (format!("{name}: {drum}"), instrument, notes))
            })
            .collect();
    }
    let instrument = preset(preset_for(part.program)).expect("the presets are built in");
    vec![(name, instrument, part.notes.clone())]
}

/// A part's track name: its MIDI track's, with the channel if the track plays on more than
/// one; or else "Drums" on the drum channel, or the channel.
fn part_name(part: &Part, parts: &[Part]) -> String {
    let channels = parts.iter().filter(|p| p.track == part.track).count();
    let channel = part.channel + 1;
    match &part.name {
        Some(name) if channels > 1 => format!("{name} (channel {channel})"),
        Some(name) => name.clone(),
        None if part.channel == DRUM_CHANNEL => "Drums".to_owned(),
        None => format!("Channel {channel}"),
    }
}

/// The built-in instrument nearest a General MIDI program (0–127), mostly by its family of
/// eight: sounds that die away (pianos, bells, guitars, harps, plucked folk instruments) the
/// piano, held strings, brass and pads the bowed string, reeds and pipes the flute, synth
/// leads and effects the chip square, drum-like programs the kick, and noises the hi-hat.
fn preset_for(program: u8) -> &'static str {
    match program {
        0..=15 | 24..=31 | 45 | 46 | 104..=115 => "Piano-ish",
        16..=23 => "Organ",
        32..=39 => "Bass",
        40..=44 | 48..=63 | 88..=95 => "Bowed string",
        47 | 116..=118 => "Kick",
        64..=79 => "Flute",
        80..=87 | 96..=103 => "Chip square",
        _ => "Hi-hat",
    }
}

/// The built-in drum for a General MIDI drum key: bass drums, toms, bongos, congas and
/// timbales the kick; hi-hats, cymbals, the tambourine, cowbell, shakers and triangles the
/// hi-hat; the rest (snares, claps, wood) the snare.
fn drum_for(key: u8) -> &'static str {
    match key {
        35 | 36 | 41 | 43 | 45 | 47 | 48 | 50 | 60..=66 => "Kick",
        42 | 44 | 46 | 49 | 51..=57 | 59 | 69 | 70 | 80 | 81 => "Hi-hat",
        _ => "Snare",
    }
}

/// The General MIDI program for a built-in instrument, for other software to play the
/// track with; the piano for any other.
fn program_for(instrument: &str) -> u8 {
    match instrument {
        "Organ" => 16,
        "Init" | "Chip square" => 80,
        "Bowed string" => 40,
        "Flute" => 73,
        "Bass" => 38,
        _ => 0,
    }
}

/// The song as a MIDI file: its notes as they play (swung if the song swings), tempo and
/// time signatures, each track with its name and its instrument's. The built-in drums play
/// on the drum channel; every other track has a channel of its own (shared past the 15
/// there are), with the program nearest its instrument.
pub fn export(project: &Project) -> Vec<u8> {
    let mut channels = (0..16).filter(|&channel| channel != DRUM_CHANNEL).cycle();
    let notes: Vec<_> = (0..project.tracks().len())
        .map(|i| project.played_notes(i))
        .collect();
    let tracks: Vec<TrackOut> = project
        .tracks()
        .iter()
        .zip(&notes)
        .map(|(track, notes)| {
            let instrument = track.instrument.name.as_str();
            let drums = DRUMS.contains(&instrument);
            TrackOut {
                name: &track.name,
                instrument,
                channel: if drums {
                    DRUM_CHANNEL
                } else {
                    channels.next().expect("the channels cycle")
                },
                program: (!drums).then(|| program_for(instrument)),
                notes,
            }
        })
        .collect();
    midi_file::write(project.tempo(), project.meter(), project.length(), &tracks)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use synth_core::engine::{Command, Strip};
    use synth_core::instrument::InstrumentBaker;
    use synth_core::meter::Meter;
    use synth_core::offline::Offline;
    use synth_core::song::{BAR, PPQ, TimeSignature};
    use synth_core::swing::{Swing, SwingUnit};
    use synth_core::tempo::Tempo;

    use super::*;

    fn preset(name: &str) -> Instrument {
        let presets = presets::built_in();
        presets
            .into_iter()
            .find(|preset| preset.name == name)
            .unwrap()
    }

    fn track(name: &str, instrument: &str, notes: &[Note]) -> Track {
        let mut track = Track::new(name, preset(instrument));
        track.add_notes(notes).unwrap();
        track
    }

    /// Notes as a MIDI file keeps them: velocities in MIDI's 127 steps.
    fn as_midi(notes: &[Note]) -> Vec<(u32, u32, u8, u8)> {
        let vel = |note: &Note| (note.vel * 127.0).round() as u8;
        notes
            .iter()
            .map(|n| (n.start, n.len, n.key, vel(n)))
            .collect()
    }

    #[test]
    fn an_exported_song_imports_with_its_notes_tempo_time_signatures_and_sounds() {
        let sig = TimeSignature { beats: 7, unit: 8 };
        let mut project = Project::default();
        assert!(project.set_tempo(0, 132.5));
        assert!(project.set_time_signature(0, sig));
        // New notes' velocity, 0.8, becomes MIDI's 102; a chord's notes start together.
        let melody = [
            Note::new(0, 480, 72),
            Note {
                vel: 0.33,
                ..Note::new(480, 240, 74)
            },
            Note::new(720, 240, 72),
        ];
        project.track_mut(0).unwrap().add_notes(&melody).unwrap();
        let chord = [
            Note::new(0, 1440, 48),
            Note::new(0, 1440, 55),
            Note::new(0, 960, 64),
        ];
        project.add_track(track("Chords", "Organ", &chord));
        // Kicks on A1, where the POC kick is tuned, though General MIDI has no drum there.
        let kicks = [Note::new(0, 120, 33), Note::new(1440, 120, 33)];
        project.add_track(track("Kick", "Kick", &kicks));
        project.add_track(track("Hats", "Hi-hat", &[Note::new(240, 60, 42)]));
        assert!(project.set_length(6 * sig.bar()));
        assert!(project.set_tempo(sig.bar(), 90.0));
        assert!(project.set_tempo(2 * sig.bar() + 240, 150.25));
        // 3/4 from bar 3, and 6/8 from bar 5.
        let six_eight = TimeSignature { beats: 6, unit: 8 };
        assert!(project.set_time_signature(2 * sig.bar(), TimeSignature { beats: 3, unit: 4 }));
        assert!(project.set_time_signature(project.meter().bar_tick(4).unwrap(), six_eight));
        let file = export(&project);
        // The drums play on General MIDI's drum channel, and the rest each on its own.
        let channels: Vec<u8> = midi_file::read(&file)
            .unwrap()
            .parts
            .iter()
            .map(|p| p.channel)
            .collect();
        assert_eq!(channels, [0, 1, DRUM_CHANNEL, DRUM_CHANNEL]);
        let imported = import(&file).unwrap();
        assert!(imported.left_out.is_empty());
        let song = imported.project;
        assert_eq!(song.tempo(), project.tempo(), "every tempo change");
        assert_eq!(song.meter(), project.meter(), "every time signature change");
        assert_eq!(song.meter().changes().count(), 3);
        assert_eq!(song.length(), project.length());
        assert_eq!(song.tracks().len(), 4);
        for (before, after) in project.tracks().iter().zip(song.tracks()) {
            assert_eq!(after.name, before.name);
            assert_eq!(after.instrument, before.instrument, "{}", before.name);
            assert_eq!(
                as_midi(after.notes()),
                as_midi(before.notes()),
                "{}",
                before.name
            );
        }
    }

    #[test]
    fn a_swung_song_exports_its_notes_on_the_ticks_they_play() {
        // In 8ths at 62.5 %, each beat's pair plays 600 ticks then 360: an 8th on the beat,
        // an 8th from beat 1's last 16th into beat 2, and beat 2's second 8th.
        let notes = [(0, 60), (3 * PPQ / 4, 62), (3 * PPQ / 2, 64)]
            .map(|(start, key)| Note::new(start, PPQ / 2, key));
        let mut project = Project::default();
        *project.track_mut(0).unwrap() = track("Lead", "Flute", &notes);
        project.set_swing(Some(Swing {
            unit: SwingUnit::Eighths,
            amount: 0.625,
        }));
        let song = import(&export(&project)).unwrap().project;
        let ticks: Vec<_> = (song.tracks()[0].notes().iter())
            .map(|n| (n.start, n.len, n.key))
            .collect();
        // The note across the beat starts 3/4 into the short 8th (600 + 180) and ends a
        // quarter into the next long one (960 + 300).
        assert_eq!(ticks, [(0, 600, 60), (780, 480, 62), (1560, 360, 64)]);
        assert_eq!(
            project.tracks()[0].notes(),
            notes,
            "the song keeps them as written"
        );
    }

    #[test]
    fn a_file_from_elsewhere_gets_the_nearest_sounds_and_its_drums_split_by_kind() {
        let notes = |keys: &[u8]| -> Vec<Note> {
            let at = |i: usize| i as u32 * PPQ / 2;
            keys.iter()
                .enumerate()
                .map(|(i, &key)| Note::new(at(i), 120, key))
                .collect()
        };
        let (strings, kit, bass) = (
            notes(&[60, 64]),
            notes(&[36, 38, 42, 45, 49, 75]),
            notes(&[40]),
        );
        let part = |name, channel, program, notes| TrackOut {
            name,
            instrument: "",
            channel,
            program,
            notes,
        };
        let file = midi_file::write(
            &Tempo::new(100.0),
            &Meter::new(TimeSignature::FOUR_FOUR),
            BAR,
            &[
                // A string ensemble, a kit, and a fingered bass in an unnamed track.
                part("Violins", 0, Some(48), &strings),
                part("Kit", DRUM_CHANNEL, None, &kit),
                part("", 1, Some(33), &bass),
            ],
        );
        let song = import(&file).unwrap().project;
        let tracks: Vec<(&str, &str, Vec<u8>)> = (song.tracks().iter())
            .map(|t| {
                let keys = t.notes().iter().map(|n| n.key).collect();
                (t.name.as_str(), t.instrument.name.as_str(), keys)
            })
            .collect();
        assert_eq!(
            tracks,
            [
                ("Violins", "Bowed string", vec![60, 64]),
                ("Kit: Kick", "Kick", vec![36, 45]),
                ("Kit: Snare", "Snare", vec![38, 75]),
                ("Kit: Hi-hat", "Hi-hat", vec![42, 49]),
                ("Channel 2", "Bass", vec![40]),
            ]
        );
    }

    #[test]
    fn parts_past_16_tracks_are_left_out_by_name() {
        let note = [Note::new(0, 120, 60)];
        let names: Vec<String> = (1..=18).map(|i| format!("Part {i}")).collect();
        let parts: Vec<TrackOut> = (names.iter())
            .map(|name| TrackOut {
                name,
                instrument: "",
                channel: 0,
                program: Some(0),
                notes: &note,
            })
            .collect();
        let at_120 = Tempo::new(120.0);
        let four = Meter::new(TimeSignature::FOUR_FOUR);
        let file = midi_file::write(&at_120, &four, BAR, &parts);
        let imported = import(&file).unwrap();
        assert_eq!(imported.project.tracks().len(), MAX_TRACKS);
        assert_eq!(imported.left_out, ["Part 17", "Part 18"]);
    }

    #[test]
    fn a_file_ending_past_the_last_whole_bar_imports_to_that_bar() {
        // A crafted file whose track ends at the last tick a song can count to, with a note
        // at the start and one after the last whole bar, which no song can reach.
        let last = u32::MAX / BAR * BAR;
        let notes = [Note::new(0, PPQ, 60), Note::new(last, 100, 62)];
        let part = TrackOut {
            name: "Far",
            instrument: "",
            channel: 0,
            program: Some(0),
            notes: &notes,
        };
        let at_120 = Tempo::new(120.0);
        let four = Meter::new(TimeSignature::FOUR_FOUR);
        let file = midi_file::write(&at_120, &four, u32::MAX, &[part]);
        let song = import(&file).unwrap().project;
        assert_eq!(song.length(), last, "the file's end, at the last whole bar");
        assert_eq!(as_midi(song.tracks()[0].notes()), as_midi(&notes[..1]));
        // Saved, it opens again.
        let saved = serde_json::to_string(&song).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&saved).unwrap(), song);
    }

    /// The peak of `project`'s first two seconds, played with only track `heard` audible.
    fn peak(project: &Project, heard: usize) -> f32 {
        let mut offline = Offline::new(48_000.0);
        let mut baker = InstrumentBaker::new();
        for (slot, track) in project.tracks().iter().enumerate() {
            let inst = Arc::new(baker.bake(&track.instrument));
            offline.send(Command::SetInstrument { slot, inst });
            let gain = if slot == heard { 1.0 } else { 0.0 };
            let strip = Strip::new(gain, gain, 48_000.0);
            offline.send(Command::SetStrip { track: slot, strip });
        }
        offline.send(Command::SetSong(Arc::new(project.compile(48_000.0))));
        offline.send(Command::Play);
        let out = offline.render(96_000);
        out.iter().fold(0.0, |peak: f32, s| peak.max(s.abs()))
    }

    #[test]
    fn a_public_domain_type_1_file_imports_into_tracks_that_play() {
        // J. S. Bach's Menuet in G, BWV Anh. 114, as LilyPond wrote it for the Mutopia
        // Project: a track per hand, at 384 ticks to a beat.
        let imported = import(include_bytes!("../../../examples/menuet-in-g.mid")).unwrap();
        let song = imported.project;
        let three_four = TimeSignature { beats: 3, unit: 4 };
        assert_eq!(song.tempo(), &Tempo::new(140.0));
        assert_eq!(song.meter(), &Meter::new(three_four));
        assert_eq!(song.length(), 32 * three_four.bar());
        let tracks: Vec<(&str, &str, usize)> = (song.tracks().iter())
            .map(|t| (t.name.as_str(), t.instrument.name.as_str(), t.notes().len()))
            .collect();
        assert_eq!(
            tracks,
            [("one:", "Piano-ish", 129), ("two:", "Piano-ish", 75)]
        );
        // The tune opens D5, G4, A4, B4, C5, D5: a quarter note, then eighths.
        let opening = &song.tracks()[0].notes()[..6];
        let keys: Vec<u8> = opening.iter().map(|n| n.key).collect();
        assert_eq!(keys, [74, 67, 69, 71, 72, 74]);
        assert_eq!((opening[0].len, opening[1].len), (PPQ, PPQ / 2));
        for track in 0..2 {
            assert!(peak(&song, track) > 0.05, "track {track} sounds");
        }
    }
}
