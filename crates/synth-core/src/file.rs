//! Project and instrument files (MVP design §3.4): JSON on one line that starts with a
//! format name and a version, so the app can tell its own files and refuse versions it
//! doesn't know. A file is written as version 3 only when it uses one of 0.5's features,
//! and as version 2, as 0.4 wrote it, otherwise; the POC's version 1 files open upgraded.
//! Versions 2 and 3 are read with the same structs: 0.5 reads all its fields at either.
//! The app saves the JSON gzipped, and opens gzipped and plain files alike. Bytes in and
//! bytes out: the app reads and writes the files.

use std::borrow::Cow;
use std::fmt::Display;
use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::instrument::{Instrument, InstrumentV1};
use crate::song::{Project, ProjectV1};

/// The `format` of project files.
pub const PROJECT_FORMAT: &str = "audio-synth/project";
/// The `format` of instrument files.
pub const INSTRUMENT_FORMAT: &str = "audio-synth/instrument";
/// The newest version this app opens and writes.
pub const VERSION: u64 = 3;
/// The version 0.4 wrote and opens, which this app writes unless a file needs 0.5's.
const V0_4: u64 = 2;
/// The format of the POC's project files, all version 1. Its preset files, version 1
/// too, have no format.
const POC_PROJECT_FORMAT: &str = "audio-synth-poc/project";

#[derive(Serialize)]
struct File<'a, T> {
    format: &'a str,
    version: u64,
    #[serde(flatten)]
    body: &'a T,
}

/// The format and the version, then `body`, on one line, with every number written
/// exactly.
fn to_json(format: &str, needs_version_3: bool, body: &impl Serialize) -> String {
    let file = File {
        format,
        version: if needs_version_3 { VERSION } else { V0_4 },
        body,
    };
    serde_json::to_string(&file).expect("the model serialises") + "\n"
}

/// A project file's text.
pub fn project_to_json(project: &Project) -> String {
    to_json(PROJECT_FORMAT, project.needs_version_3(), project)
}

/// An instrument file's text.
pub fn instrument_to_json(instrument: &Instrument) -> String {
    to_json(INSTRUMENT_FORMAT, instrument.needs_version_3(), instrument)
}

/// A project file as the app saves it: its text, gzipped.
pub fn project_to_bytes(project: &Project) -> Vec<u8> {
    gzip(&project_to_json(project))
}

/// An instrument file as the app saves it: its text, gzipped.
pub fn instrument_to_bytes(instrument: &Instrument) -> Vec<u8> {
    gzip(&instrument_to_json(instrument))
}

/// A project from a file's bytes, gzipped or plain, read by [`project_from_json`].
pub fn project_from_bytes(bytes: &[u8]) -> Result<Project, String> {
    project_from_json(&text(bytes)?)
}

/// An instrument from a file's bytes, gzipped or plain, read by [`instrument_from_json`].
pub fn instrument_from_bytes(bytes: &[u8]) -> Result<Instrument, String> {
    instrument_from_json(&text(bytes)?)
}

fn gzip(text: &str) -> Vec<u8> {
    let mut out = GzEncoder::new(Vec::new(), Compression::default());
    out.write_all(text.as_bytes())
        .expect("memory takes any write");
    out.finish().expect("memory takes any write")
}

/// A file's text: unzipped if it starts as gzip does (`1f 8b`), else as it is.
fn text(bytes: &[u8]) -> Result<Cow<'_, str>, String> {
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return std::str::from_utf8(bytes)
            .map(Cow::Borrowed)
            .map_err(|e| e.to_string());
    }
    let mut text = String::new();
    GzDecoder::new(bytes)
        .read_to_string(&mut text)
        .map_err(|e| format!("the gzipped file is damaged: {e}"))?;
    Ok(Cow::Owned(text))
}

/// A project from a file's text, checked like any other: version 2 or 3, or a POC
/// project (version 1), upgraded.
pub fn project_from_json(text: &str) -> Result<Project, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let format = value.get("format").and_then(Value::as_str);
    match (format, value.get("version").and_then(Value::as_u64)) {
        (Some(PROJECT_FORMAT), Some(V0_4..=VERSION)) => parse::<Project>(value),
        (Some(POC_PROJECT_FORMAT), Some(1)) => upgrade::<ProjectV1, Project>(value),
        (Some(PROJECT_FORMAT | POC_PROJECT_FORMAT), Some(other)) => {
            Err(unsupported("project", other))
        }
        (Some(PROJECT_FORMAT | POC_PROJECT_FORMAT), None) => {
            Err("the project has no version".to_owned())
        }
        _ => Err("not a TinkerTone song".to_owned()),
    }
}

/// An instrument from a file's text, checked like any other: version 2 or 3, or a POC
/// preset file (version 1, with neither a format nor a version), upgraded.
pub fn instrument_from_json(text: &str) -> Result<Instrument, String> {
    let value: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let Some(format) = value.get("format") else {
        if value.get("version").is_some() {
            return Err("not a TinkerTone instrument".to_owned());
        }
        return upgrade::<InstrumentV1, Instrument>(value);
    };
    if format.as_str() != Some(INSTRUMENT_FORMAT) {
        return Err("not a TinkerTone instrument".to_owned());
    }
    match value.get("version").and_then(Value::as_u64) {
        Some(V0_4..=VERSION) => parse::<Instrument>(value),
        Some(other) => Err(unsupported("instrument", other)),
        None => Err("the instrument has no version".to_owned()),
    }
}

fn parse<T: DeserializeOwned>(value: Value) -> Result<T, String> {
    serde_json::from_value(value).map_err(|e| e.to_string())
}

/// Reads `value` as the older `Old`, then upgrades it to `New`.
fn upgrade<Old, New>(value: Value) -> Result<New, String>
where
    Old: DeserializeOwned,
    New: TryFrom<Old>,
    New::Error: Display,
{
    New::try_from(parse::<Old>(value)?).map_err(|e| e.to_string())
}

fn unsupported(what: &str, version: u64) -> String {
    format!("{what} version {version} is not supported; this app opens versions 1 to {VERSION}")
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use proptest::prelude::*;

    use super::*;
    use crate::effects::{
        CompressorParams, DelayParams, DelayTime, EqParams, LimiterParams, LowCut, ReverbParams,
    };
    use crate::envelope::Envelope;
    use crate::instrument::{
        ATTACK_RANGE, CUTOFF_RANGE, Category, DETUNE_CENTS_RANGE, FilterMode, GLIDE_RANGE,
        MAX_BOOST, MAX_KEYFRAMES, MAX_NOISE_BANDS, MAX_NOISE_GAIN, MAX_UNISON, NoiseBand,
        NoiseFilter, NoiseLayer, Q_RANGE, Sound, ToneFilter, VELOCITY_CURVE_RANGE, VoiceSettings,
        Zone,
    };
    use crate::lfo::{
        LFO_FADE_RANGE, LFO_HZ_RANGE, LFO_NOTE_RANGE, Lfo, LfoRate, LfoShape, LfoSync, LfoTarget,
    };
    use crate::meter::Meter;
    use crate::mix::{
        ATTACK_MS_RANGE, CEILING_DB_RANGE, CompressorSettings, DECAY_S_RANGE, DELAY_MS_RANGE,
        DELAY_NOTE_RANGE, EQ_GAIN_DB_RANGE, ExtraReturn, FEEDBACK_RANGE, FREQ_HZ_RANGE,
        KNEE_DB_RANGE, LOW_CUT_HZ_RANGE, MAKEUP_DB_RANGE, MasterBus, NO_SENDS, PEAK_Q_RANGE,
        PRE_DELAY_MS_RANGE, RATIO_RANGE, RELEASE_MS_RANGE, RETURN_DB_RANGE, ReturnBus, Returns,
        SEND_DB_RANGE, THRESHOLD_DB_RANGE,
    };
    use crate::partials::{Beat, MAX_PARTIALS, Partial, Partials};
    use crate::scales::Scales;
    use crate::song::{
        BAR, DEFAULT_BARS, Note, PPQ, Scale, ScaleKind, TRACK_COLOURS, TimeSignature, Track,
    };
    use crate::swing::{Swing, SwingUnit};
    use crate::tempo::Tempo;
    use crate::wave::{Harmonics, MAX_HARMONICS, Wave};

    /// The POC's demo songs, as the POC saved them (version 1).
    const DEMOS: [&str; 2] = [
        include_str!("../../synth-app/testdata/poc-projects/canon-in-d.synth.json"),
        include_str!("../../synth-app/testdata/poc-projects/the-lantern-road.synth.json"),
    ];
    /// A small song and instrument as 0.4 saved them (the JSON inside its gzip), with
    /// tempo and signature changes, a scale, a loop, automation, track and master effects,
    /// sends and returns.
    const SONG_V0_4: &str = include_str!("../../synth-app/testdata/v0.4/song.synth.json");
    const INSTRUMENT_V0_4: &str = include_str!("../../synth-app/testdata/v0.4/organ.json");
    const PRESETS: [&str; 9] = [
        include_str!("../../../presets/organ.json"),
        include_str!("../../../presets/chip-square.json"),
        include_str!("../../../presets/piano-ish.json"),
        include_str!("../../../presets/bowed-string.json"),
        include_str!("../../../presets/flute.json"),
        include_str!("../../../presets/bass.json"),
        include_str!("../../../presets/kick.json"),
        include_str!("../../../presets/snare.json"),
        include_str!("../../../presets/hi-hat.json"),
    ];

    /// A POC instrument's JSON as an upgrade must keep it: its name, gain and sound.
    fn assert_upgraded(v1: &Value, instrument: &Instrument) {
        assert_eq!(instrument.name, v1["name"].as_str().unwrap());
        assert_eq!(instrument.gain, v1["gain"].as_f64().unwrap() as f32);
        let sound: Sound = serde_json::from_value(v1.clone()).unwrap();
        assert_eq!(instrument.zones(), [Zone::everywhere(sound)]);
    }

    #[test]
    fn poc_demo_songs_open_upgraded() {
        for demo in DEMOS {
            let v1: Value = serde_json::from_str(demo).unwrap();
            let project = project_from_json(demo).unwrap();
            assert_eq!(project.meter(), &Meter::new(TimeSignature::FOUR_FOUR));
            assert_eq!(project.scales(), &Scales::default());
            assert_eq!(project.tempo(), &Tempo::new(v1["bpm"].as_f64().unwrap()));
            let last_end = project
                .tracks()
                .iter()
                .flat_map(|t| t.notes())
                .map(Note::end)
                .max()
                .unwrap();
            assert_eq!(
                project.length(),
                last_end.div_ceil(BAR).max(DEFAULT_BARS) * BAR
            );
            for (i, (track, old)) in project
                .tracks()
                .iter()
                .zip(v1["tracks"].as_array().unwrap())
                .enumerate()
            {
                assert_eq!(usize::from(track.colour), i % usize::from(TRACK_COLOURS));
                assert_eq!(track.notes().len(), old["notes"].as_array().unwrap().len());
                assert_upgraded(&old["instrument"], &track.instrument);
            }
        }
    }

    #[test]
    fn poc_presets_open_upgraded() {
        for preset in PRESETS {
            let v1: Value = serde_json::from_str(preset).unwrap();
            assert_upgraded(&v1, &instrument_from_json(preset).unwrap());
        }
    }

    #[test]
    fn an_upgraded_song_runs_to_the_bar_of_its_last_note_and_at_least_4_bars() {
        let v1 = |notes: Value| {
            let mut init = serde_json::to_value(Sound::init()).unwrap();
            init["name"] = "Init".into();
            init["gain"] = 0.5.into();
            serde_json::json!({
                "format": POC_PROJECT_FORMAT,
                "version": 1,
                "bpm": 120.0,
                "loop_range": null,
                "master_gain_db": 0.0,
                "tracks": [{
                    "name": "Lead", "instrument": init, "notes": notes,
                    "gain_db": 0.0, "pan": 0.0, "mute": false, "solo": false,
                }],
            })
            .to_string()
        };
        let length = |notes| project_from_json(&v1(notes)).unwrap().length() / BAR;
        let note = |start: u32, len: u32| serde_json::json!({"start": start, "len": len, "key": 60, "vel": 0.8});
        assert_eq!(length(serde_json::json!([])), 4);
        assert_eq!(length(serde_json::json!([note(0, PPQ)])), 4);
        // Ending exactly at the end of bar 6, or just into bar 6.
        assert_eq!(length(serde_json::json!([note(5 * BAR, BAR)])), 6);
        assert_eq!(
            length(serde_json::json!([note(0, 5 * BAR + 1), note(0, PPQ)])),
            6
        );
    }

    #[test]
    fn files_save_as_version_2_and_open_equal() {
        for demo in DEMOS {
            let project = project_from_json(demo).unwrap();
            let saved = project_to_json(&project);
            let value: Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(value["format"], PROJECT_FORMAT);
            assert_eq!(value["version"], 2);
            assert_eq!(project_from_json(&saved).unwrap(), project);
            for track in project.tracks() {
                let saved = instrument_to_json(&track.instrument);
                let value: Value = serde_json::from_str(&saved).unwrap();
                assert_eq!(value["format"], INSTRUMENT_FORMAT);
                assert_eq!(value["version"], 2);
                assert_eq!(instrument_from_json(&saved).unwrap(), *track.instrument);
            }
        }
    }

    #[test]
    fn files_0_4_saved_open_and_save_again_byte_for_byte() {
        let song = project_from_json(SONG_V0_4).unwrap();
        assert_eq!(project_to_json(&song), SONG_V0_4);
        let instrument = instrument_from_json(INSTRUMENT_V0_4).unwrap();
        assert_eq!(instrument_to_json(&instrument), INSTRUMENT_V0_4);
    }

    #[test]
    fn a_song_with_a_rotary_speaker_saves_as_version_3_and_opens_again() {
        let mut song = project_from_json(SONG_V0_4).unwrap();
        song.track_mut(0).unwrap().rotary.on = true;
        let saved = project_to_json(&song);
        let value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["version"], 3);
        assert_eq!(project_from_json(&saved).unwrap(), song);
    }

    #[test]
    fn a_song_with_a_scale_change_saves_as_version_3_and_opens_again() {
        let mut song = project_from_json(SONG_V0_4).unwrap();
        let d_major = Scale {
            root: 2,
            kind: ScaleKind::Major,
        };
        assert!(song.set_scale(1, Some(d_major)));
        let saved = project_to_json(&song);
        let value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["version"], 3);
        assert_eq!(project_from_json(&saved).unwrap(), song);
    }

    #[test]
    fn version_3_files_open_with_the_same_fields() {
        let mut song: Value = serde_json::from_str(SONG_V0_4).unwrap();
        song["version"] = 3.into();
        assert_eq!(
            project_from_json(&song.to_string()).unwrap(),
            project_from_json(SONG_V0_4).unwrap()
        );
        let mut instrument: Value = serde_json::from_str(INSTRUMENT_V0_4).unwrap();
        instrument["version"] = 3.into();
        assert_eq!(
            instrument_from_json(&instrument.to_string()).unwrap(),
            instrument_from_json(INSTRUMENT_V0_4).unwrap()
        );
    }

    #[test]
    fn a_song_with_a_third_return_saves_as_version_3_and_opens_again() {
        let mut song = project_from_json(SONG_V0_4).unwrap();
        let mut returns = *song.returns();
        let mut delay = returns.delay;
        delay.params.time = DelayTime::Ms(125.0);
        assert!(returns.add(ExtraReturn::Delay(delay)));
        assert!(song.set_returns(returns));
        song.track_mut(0).unwrap().extra_sends_db[0] = -9.0;
        let saved = project_to_json(&song);
        let value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["version"], 3);
        let extra = &value["returns"]["extra"];
        assert_eq!(extra[0]["Delay"]["params"]["time"]["Ms"], 125.0);
        let sends = &value["tracks"][0]["extra_sends_db"];
        assert_eq!(*sends, serde_json::json!([-9.0, -60.0]));
        assert_eq!(project_from_json(&saved).unwrap(), song);
        // Removed, its send with it, the song saves as 0.4 did.
        assert!(song.remove_return(2));
        assert_eq!(project_to_json(&song), SONG_V0_4);
    }

    #[test]
    fn an_instrument_with_tones_and_a_song_carrying_it_save_as_version_3() {
        use crate::tones::{Tone, ToneGroup, Tones};
        let mut song = project_from_json(SONG_V0_4).unwrap();
        let mut instrument = instrument_from_json(INSTRUMENT_V0_4).unwrap();
        let mut zone = instrument.zones()[0].clone();
        let level = zone.sound.amp.clone();
        let tone = Tone {
            ratio: 3.7,
            gain: 0.5,
            decay: 2.0,
        };
        let groups = vec![ToneGroup {
            level,
            tones: vec![tone],
        }];
        zone.sound.tones = Some(Tones::new(groups).unwrap());
        *instrument.zone_mut(0).unwrap() = zone;
        let version = |json: &str| serde_json::from_str::<Value>(json).unwrap()["version"].clone();
        let saved = instrument_to_json(&instrument);
        assert_eq!(version(&saved), 3);
        assert_eq!(instrument_from_json(&saved).unwrap(), instrument);
        song.track_mut(0).unwrap().instrument = Arc::new(instrument);
        let saved = project_to_json(&song);
        assert_eq!(version(&saved), 3);
        assert_eq!(project_from_json(&saved).unwrap(), song);
    }

    #[test]
    fn an_instrument_with_an_lfo_saves_as_version_3_alone_and_in_a_song() {
        let mut instrument = instrument_from_json(INSTRUMENT_V0_4).unwrap();
        instrument.voice.lfos[1] = Some(Lfo {
            target: LfoTarget::Volume,
            depth: 6.0,
            ..Lfo::default()
        });
        let saved = instrument_to_json(&instrument);
        let value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["version"], 3);
        assert_eq!(instrument_from_json(&saved).unwrap(), instrument);

        let mut song = project_from_json(SONG_V0_4).unwrap();
        song.track_mut(0).unwrap().instrument = Arc::new(instrument.clone());
        let saved = project_to_json(&song);
        let value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["version"], 3);
        assert_eq!(project_from_json(&saved).unwrap(), song);

        // A depth past its target's range is refused, naming the LFO.
        let mut value: Value = serde_json::from_str(&instrument_to_json(&instrument)).unwrap();
        value["voice"]["lfos"][1]["depth"] = 25.0.into();
        let error = instrument_from_json(&value.to_string()).unwrap_err();
        assert!(error.contains("LFO 2 is out of range"), "{error}");
    }

    #[test]
    fn a_song_with_swing_saves_as_version_3_and_opens_again() {
        let mut song = project_from_json(SONG_V0_4).unwrap();
        song.set_swing(Some(Swing {
            unit: SwingUnit::Sixteenths,
            amount: 0.58,
        }));
        let saved = project_to_json(&song);
        let value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["version"], 3);
        assert_eq!(
            value["swing"],
            serde_json::json!({"unit": "Sixteenths", "amount": 0.58})
        );
        assert_eq!(project_from_json(&saved).unwrap(), song);
        // Switched off, it saves as 0.4 did.
        song.set_swing(None);
        assert_eq!(project_to_json(&song), SONG_V0_4);
    }

    #[test]
    fn a_song_with_a_tempo_ramp_saves_as_version_3_and_without_as_0_4_did() {
        // The song glides from 120 BPM at the start to 96.5 at bar 5, then on to 140.
        let mut song = project_from_json(SONG_V0_4).unwrap();
        assert!(song.set_tempo(8 * BAR, 140.0));
        assert!(song.set_tempo_ramp(0, true) && song.set_tempo_ramp(4 * BAR, true));
        let saved = project_to_json(&song);
        let value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["version"], 3);
        assert_eq!(value["tempo_ramp"], true);
        assert_eq!(value["tempo_changes"][0]["ramp"], true);
        assert_eq!(
            value["tempo_changes"][1].get("ramp"),
            None,
            "the last steps"
        );
        assert_eq!(project_from_json(&saved).unwrap(), song);
        // Back to steps, it saves as 0.4 did.
        assert!(song.remove_tempo_change(8 * BAR) && song.set_tempo_ramp(0, false));
        assert!(
            !song.tempo().has_ramps(),
            "the change left last stops gliding"
        );
        assert_eq!(project_to_json(&song), SONG_V0_4);
    }

    #[test]
    fn a_song_with_an_effect_lane_saves_as_version_3_and_without_as_0_4_did() {
        use crate::automation::{BusParam, EffectParam, Param};
        for e in &EffectParam::ALL[..EffectParam::TRACK] {
            let param = Param::Effect(*e);
            let range = param.range();
            // Exact in a file: a quarter near the middle.
            let value = (2.0 * (range.start() + range.end())).round() / 4.0;
            let mut song = project_from_json(SONG_V0_4).unwrap();
            assert!(song.set_point(0, param, BAR, value));
            let saved = project_to_json(&song);
            let json: Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(json["version"], 3, "{e:?}");
            let line = &json["tracks"][0]["automation"]["effects"][e.key()];
            let point = serde_json::json!([{"tick": BAR, "value": value}]);
            assert_eq!(*line, point, "{e:?}");
            assert_eq!(project_from_json(&saved).unwrap(), song, "{e:?}");
            // Its point deleted, it saves as 0.4 did.
            assert!(song.remove_point(0, param, BAR));
            assert_eq!(project_to_json(&song), SONG_V0_4, "{e:?}");
        }
        // The master's and the returns' too, under `bus_automation`.
        for param in BusParam::ALL {
            let mut song = project_from_json(SONG_V0_4).unwrap();
            let (BusParam::Master(e) | BusParam::Return(_, e)) = param else {
                continue;
            };
            let range = param.range();
            let value = (2.0 * (range.start() + range.end())).round() / 4.0;
            if !song.set_bus_point(param, BAR, value) {
                assert!(!song.has_bus_param(param), "{param:?}");
                continue;
            }
            let saved = project_to_json(&song);
            let json: Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(json["version"], 3, "{param:?}");
            let point = serde_json::json!([{"tick": BAR, "value": value}]);
            assert_eq!(json["bus_automation"][param.key()], point, "{e:?}");
            assert_eq!(project_from_json(&saved).unwrap(), song, "{param:?}");
            assert!(song.remove_bus_point(param, BAR));
            assert_eq!(project_to_json(&song), SONG_V0_4, "{param:?}");
        }
        // A return's lane needs a return of its kind: the delay has no decay, and the
        // fixture has no third return.
        let mut value: Value = serde_json::from_str(SONG_V0_4).unwrap();
        for key in ["return2_decay_s", "return3_feedback"] {
            value["bus_automation"] = serde_json::json!({ key: [{"tick": 0, "value": 0.5}] });
            assert!(project_from_json(&value.to_string()).is_err(), "{key}");
        }
        value["bus_automation"] = serde_json::json!({});
        // A track can't hold a return's setting, an unknown one, or a value out of range.
        let mut value: Value = serde_json::from_str(SONG_V0_4).unwrap();
        let point = serde_json::json!([{"tick": 0, "value": 1.0}]);
        for effects in [
            serde_json::json!({"decay_s": point}),
            serde_json::json!({"wobble": point}),
            serde_json::json!({"peak_db": [{"tick": 0, "value": 30.0}]}),
        ] {
            value["tracks"][0]["automation"] = serde_json::json!({ "effects": effects });
            assert!(project_from_json(&value.to_string()).is_err(), "{effects}");
        }
    }

    #[test]
    fn a_song_with_a_send_or_brightness_lane_saves_as_version_3_and_without_as_0_4_did() {
        use crate::automation::Param;
        for (param, value, saved_as) in [
            (Param::Send(1), -9.0, ("sends_db", 1)),
            (Param::Brightness, 1.5, ("brightness", usize::MAX)),
        ] {
            let mut song = project_from_json(SONG_V0_4).unwrap();
            assert!(song.set_point(0, param, BAR, value));
            let saved = project_to_json(&song);
            let value_json: Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(value_json["version"], 3, "{param:?}");
            let line = &value_json["tracks"][0]["automation"][saved_as.0];
            let line = if saved_as.1 == usize::MAX {
                line
            } else {
                assert_eq!(line[0], serde_json::json!([]), "the other sends, empty");
                &line[saved_as.1]
            };
            let point = serde_json::json!([{"tick": BAR, "value": value}]);
            assert_eq!(*line, point, "{param:?}");
            assert_eq!(project_from_json(&saved).unwrap(), song);
            // Its point deleted, it saves as 0.4 did.
            assert!(song.remove_point(0, param, BAR));
            assert_eq!(project_to_json(&song), SONG_V0_4, "{param:?}");
        }
        // A send lane to a return the song lacks, or a value out of range, is refused.
        let mut value: Value = serde_json::from_str(SONG_V0_4).unwrap();
        let point = serde_json::json!([{"tick": 0, "value": -6.0}]);
        value["tracks"][0]["automation"] = serde_json::json!({"sends_db": [[], [], point, []]});
        assert!(project_from_json(&value.to_string()).is_err());
        let point = serde_json::json!([{"tick": 0, "value": 5.0}]);
        value["tracks"][0]["automation"] = serde_json::json!({"brightness": point});
        let error = project_from_json(&value.to_string()).unwrap_err();
        assert!(error.contains("brightness automation"), "{error}");
    }

    #[test]
    fn a_song_with_an_lfo_rate_or_depth_lane_saves_as_version_3_and_without_as_0_4_did() {
        use crate::automation::Param;
        for (param, key) in [
            (Param::LfoRate(1), "lfo_rates"),
            (Param::LfoDepth(0), "lfo_depths"),
        ] {
            let mut song = project_from_json(SONG_V0_4).unwrap();
            assert!(song.set_point(0, param, BAR, 0.5));
            let saved = project_to_json(&song);
            let value: Value = serde_json::from_str(&saved).unwrap();
            assert_eq!(value["version"], 3, "{param:?}");
            let lines = &value["tracks"][0]["automation"][key];
            let point = serde_json::json!([{"tick": BAR, "value": 0.5}]);
            let n = match param {
                Param::LfoRate(n) | Param::LfoDepth(n) => usize::from(n),
                _ => unreachable!(),
            };
            assert_eq!(lines[n], point, "{param:?}");
            assert_eq!(
                lines[1 - n],
                serde_json::json!([]),
                "the other LFO's, empty"
            );
            assert_eq!(project_from_json(&saved).unwrap(), song);
            assert!(song.remove_point(0, param, BAR));
            assert_eq!(project_to_json(&song), SONG_V0_4, "{param:?}");
        }
        // A place past the travel's end is refused.
        let mut value: Value = serde_json::from_str(SONG_V0_4).unwrap();
        let point = serde_json::json!([{"tick": 0, "value": 1.5}]);
        value["tracks"][0]["automation"] = serde_json::json!({"lfo_depths": [point, []]});
        let error = project_from_json(&value.to_string()).unwrap_err();
        assert!(error.contains("LFO 1 depth automation"), "{error}");
    }

    #[test]
    fn an_empty_lane_for_a_return_the_song_lacks_is_refused_without_a_panic() {
        // Return 2 is the delay, which has no decay; return 3 isn't there.
        for key in ["return2_decay_s", "return3_decay_s"] {
            let mut value: Value = serde_json::from_str(SONG_V0_4).unwrap();
            value["bus_automation"] = serde_json::json!({key: []});
            let error = project_from_json(&value.to_string()).unwrap_err();
            assert!(error.contains(&format!("{key} automation")), "{error}");
        }
    }

    #[test]
    fn a_song_with_a_master_volume_lane_saves_as_version_3_and_without_as_0_4_did() {
        use crate::automation::BusParam;
        let mut song = project_from_json(SONG_V0_4).unwrap();
        assert!(song.set_bus_point(BusParam::MasterGain, BAR, -6.0));
        let saved = project_to_json(&song);
        let value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["version"], 3);
        let point = serde_json::json!({"master_gain": [{"tick": BAR, "value": -6.0}]});
        assert_eq!(value["bus_automation"], point);
        assert_eq!(project_from_json(&saved).unwrap(), song);
        // Its point deleted, it saves as 0.4 did.
        assert!(song.remove_bus_point(BusParam::MasterGain, BAR));
        assert_eq!(project_to_json(&song), SONG_V0_4);
        // An unknown line, one out of range and one saved empty are refused.
        let mut value: Value = serde_json::from_str(SONG_V0_4).unwrap();
        for (lines, refused) in [
            (
                serde_json::json!({"master_pan": [{"tick": 0, "value": 0.0}]}),
                "master_pan",
            ),
            (
                serde_json::json!({"master_gain": [{"tick": 0, "value": 13.0}]}),
                "13 at tick 0",
            ),
            (
                serde_json::json!({"master_gain": []}),
                "master_gain automation",
            ),
        ] {
            value["bus_automation"] = lines;
            let error = project_from_json(&value.to_string()).unwrap_err();
            assert!(error.contains(refused), "{error}");
        }
    }

    #[test]
    fn an_instrument_keeps_its_category_and_one_without_is_my_own() {
        for category in Category::ALL {
            let mut instrument = Instrument::init();
            instrument.category = category;
            let saved = instrument_to_json(&instrument);
            assert_eq!(instrument_from_json(&saved).unwrap(), instrument);
        }
        // Files from before categories, and POC presets, are the user's own.
        let mut value: Value =
            serde_json::from_str(&instrument_to_json(&Instrument::init())).unwrap();
        assert!(value.get("category").is_none(), "my own is the default");
        value["category"] = "Woodwinds".into();
        let woodwind = instrument_from_json(&value.to_string()).unwrap();
        assert_eq!(woodwind.category, Category::Woodwinds);
        let preset = instrument_from_json(PRESETS[0]).unwrap();
        assert_eq!(preset.category, Category::Mine);
    }

    #[test]
    fn other_files_and_unknown_versions_are_refused() {
        let project = project_from_json(DEMOS[0]).unwrap();
        let mut value: Value = serde_json::from_str(&project_to_json(&project)).unwrap();
        value["version"] = 4.into();
        assert_eq!(
            project_from_json(&value.to_string()).unwrap_err(),
            "project version 4 is not supported; this app opens versions 1 to 3"
        );
        value.as_object_mut().unwrap().remove("version");
        assert_eq!(
            project_from_json(&value.to_string()).unwrap_err(),
            "the project has no version"
        );
        assert_eq!(
            project_from_json(PRESETS[0]).unwrap_err(),
            "not a TinkerTone song"
        );
        assert!(project_from_json("not json").is_err());
        // A file of a known version, with an invalid project, is refused like any other.
        let mut broken: Value = serde_json::from_str(&project_to_json(&project)).unwrap();
        broken["bpm"] = 500.0.into();
        assert!(project_from_json(&broken.to_string()).is_err());

        let instrument = instrument_to_json(&project.tracks()[0].instrument);
        let mut value: Value = serde_json::from_str(&instrument).unwrap();
        value["version"] = 4.into();
        assert_eq!(
            instrument_from_json(&value.to_string()).unwrap_err(),
            "instrument version 4 is not supported; this app opens versions 1 to 3"
        );
        assert_eq!(
            instrument_from_json(DEMOS[0]).unwrap_err(),
            "not a TinkerTone instrument"
        );
        assert!(instrument_from_json("{}").is_err());
        // A version without a format is no POC preset, whatever else it holds.
        let mut preset: Value = serde_json::from_str(PRESETS[0]).unwrap();
        preset["version"] = 3.into();
        assert_eq!(
            instrument_from_json(&preset.to_string()).unwrap_err(),
            "not a TinkerTone instrument"
        );
    }

    #[test]
    fn a_file_whose_notes_run_past_its_length_opens_with_the_length_grown() {
        let mut project = Project::default();
        project
            .track_mut(0)
            .unwrap()
            .add_note(Note::new(2 * BAR, PPQ, 60));
        // Saved before the length followed the notes: one bar.
        let mut value: Value = serde_json::from_str(&project_to_json(&project)).unwrap();
        value["length"] = BAR.into();
        let opened = project_from_json(&value.to_string()).unwrap();
        assert_eq!(opened.length(), 3 * BAR);
    }

    #[test]
    fn a_noise_layer_saved_before_bands_opens_as_one_band_and_saves_with_bands() {
        let snare = PRESETS[7];
        let v1: Value = serde_json::from_str(snare).unwrap();
        let old = &v1["noise"];
        let filter: NoiseFilter = serde_json::from_value(old["filter"].clone()).unwrap();
        let level: Envelope = serde_json::from_value(old["level"].clone()).unwrap();
        let instrument = instrument_from_json(snare).unwrap();
        let noise = instrument.zones()[0].sound.noise.as_ref().unwrap();
        assert_eq!(*noise, NoiseLayer::single(level, filter));
        assert_eq!(noise.bands(), [NoiseBand::new(filter, 1.0)]);
        let saved: Value = serde_json::from_str(&instrument_to_json(&instrument)).unwrap();
        let saved_noise = &saved["zones"][0]["sound"]["noise"];
        assert!(saved_noise.get("filter").is_none());
        assert_eq!(saved_noise["bands"].as_array().unwrap().len(), 1);
        // No tone filter and default voice settings are left out, as before T6.5.
        assert!(saved.get("filter").is_none() && saved.get("voice").is_none());
        // A layer with both shapes is refused.
        let mut both = saved.clone();
        both["zones"][0]["sound"]["noise"]["filter"] = old["filter"].clone();
        assert!(instrument_from_json(&both.to_string()).is_err());
    }

    #[test]
    fn noise_at_its_own_level_saves_the_switch_and_noise_following_the_amp_leaves_it_out() {
        let mut instrument = instrument_from_json(PRESETS[7]).unwrap();
        let saved = |instrument: &Instrument| -> Value {
            let saved: Value = serde_json::from_str(&instrument_to_json(instrument)).unwrap();
            saved["zones"][0]["sound"]["noise"].clone()
        };
        assert!(saved(&instrument).get("follows_amp").is_none());
        let noise = instrument
            .zone_mut(0)
            .unwrap()
            .sound
            .noise
            .as_mut()
            .unwrap();
        noise.follows_amp = false;
        assert_eq!(saved(&instrument)["follows_amp"], false);
        let opened = instrument_from_json(&instrument_to_json(&instrument)).unwrap();
        assert_eq!(opened, instrument);
    }

    #[test]
    fn a_bands_own_level_saves_and_a_band_without_one_leaves_it_out() {
        let mut instrument = instrument_from_json(PRESETS[7]).unwrap();
        let saved = |instrument: &Instrument| -> Value {
            let saved: Value = serde_json::from_str(&instrument_to_json(instrument)).unwrap();
            saved["zones"][0]["sound"]["noise"]["bands"][0].clone()
        };
        assert!(saved(&instrument).get("level").is_none());
        let noise = (instrument.zone_mut(0).unwrap().sound.noise.as_mut()).unwrap();
        noise.bands_mut()[0].level = Some(Sound::init().amp);
        assert!(saved(&instrument)["level"].is_object());
        let opened = instrument_from_json(&instrument_to_json(&instrument)).unwrap();
        assert_eq!(opened, instrument);
    }

    #[test]
    fn the_keyframes_level_boost_and_fine_tables_save_and_a_sound_without_them_leaves_them_out() {
        let mut instrument = instrument_from_json(PRESETS[7]).unwrap();
        let saved = |instrument: &Instrument| -> Value {
            let saved: Value = serde_json::from_str(&instrument_to_json(instrument)).unwrap();
            saved["zones"][0]["sound"].clone()
        };
        for field in ["tone_level", "boost", "fine_tables"] {
            assert!(saved(&instrument).get(field).is_none(), "{field}");
        }
        let sound = &mut instrument.zone_mut(0).unwrap().sound;
        sound.tone_level = Some(sound.amp.clone());
        sound.boost = 2.0;
        sound.fine_tables = true;
        let s = saved(&instrument);
        assert!(s["boost"] == 2.0 && s["fine_tables"] == true && s.get("tone_level").is_some());
        let opened = instrument_from_json(&instrument_to_json(&instrument)).unwrap();
        assert_eq!(opened, instrument);
    }

    #[test]
    fn a_file_without_effects_opens_with_them_off_and_saves_without_them() {
        let mut project = project_from_json(DEMOS[0]).unwrap();
        let plain = project_to_json(&project);
        let value: Value = serde_json::from_str(&plain).unwrap();
        for key in ["master", "returns"] {
            assert!(value.get(key).is_none(), "{key}");
        }
        for track in value["tracks"].as_array().unwrap() {
            for key in ["eq", "compressor", "sends_db"] {
                assert!(track.get(key).is_none(), "{key}");
            }
        }
        let opened = project_from_json(&plain).unwrap();
        assert_eq!(*opened.master_bus(), MasterBus::default());
        assert_eq!(*opened.returns(), Returns::default());
        for track in opened.tracks() {
            assert_eq!(
                (track.eq, track.compressor, track.sends_db),
                (EqParams::default(), CompressorSettings::default(), NO_SENDS)
            );
        }
        // With effects on, they are saved; taken out again, the file is as before.
        project.track_mut(1).unwrap().sends_db = [-12.0, -60.0];
        project.track_mut(2).unwrap().compressor.on = true;
        let mut returns = Returns::default();
        returns.delay.params.time = DelayTime::Ms(375.0);
        assert!(project.set_returns(returns));
        let mut master = MasterBus::default();
        master.limiter.ceiling_db = -0.5;
        assert!(project.set_master_bus(master));
        let saved = project_to_json(&project);
        assert_eq!(project_from_json(&saved).unwrap(), project);
        let mut value: Value = serde_json::from_str(&saved).unwrap();
        assert_eq!(value["returns"]["delay"]["params"]["time"]["Ms"], 375.0);
        let body = value.as_object_mut().unwrap();
        body.remove("master");
        body.remove("returns");
        for track in value["tracks"].as_array_mut().unwrap() {
            let track = track.as_object_mut().unwrap();
            track.remove("sends_db");
            track.remove("compressor");
        }
        assert_eq!(value, serde_json::from_str::<Value>(&plain).unwrap());
    }

    #[test]
    fn effect_settings_out_of_range_are_refused() {
        let mut project = Project::default();
        project.track_mut(0).unwrap().compressor.on = true;
        let mut saved: Value = serde_json::from_str(&project_to_json(&project)).unwrap();
        saved["returns"] = serde_json::to_value(Returns::default()).unwrap();
        saved["master"] = serde_json::to_value(MasterBus::default()).unwrap();
        assert!(project_from_json(&saved.to_string()).is_ok());
        let refused = |edit: &dyn Fn(&mut Value)| {
            let mut value = saved.clone();
            edit(&mut value);
            project_from_json(&value.to_string()).unwrap_err()
        };
        assert_eq!(
            refused(&|v| v["returns"]["reverb"]["params"]["decay_s"] = 30.0.into()),
            "reverb decay 30 s is outside 0.1 to 10 s"
        );
        assert_eq!(
            refused(&|v| v["master"]["limiter"]["ceiling_db"] = 3.0.into()),
            "master limiter ceiling 3 dB is outside -12 to 0 dB"
        );
        assert_eq!(
            refused(&|v| v["tracks"][0]["compressor"]["params"]["ratio"] = 0.5.into()),
            "track compressor ratio 0.5 is outside 1 to 20"
        );
        assert_eq!(
            refused(&|v| v["tracks"][0]["sends_db"] = serde_json::json!([0.0, 20.0])),
            "track delay send 20 dB is outside -60 to 12 dB"
        );
        assert_eq!(
            refused(&|v| v["tracks"][0]["extra_sends_db"] = serde_json::json!([-6.0, -60.0])),
            "a track sends to return 3, which the song doesn't have"
        );
        let mut long = ReturnBus::<ReverbParams>::default();
        long.params.decay_s = 30.0;
        let long = serde_json::to_value(ExtraReturn::Reverb(long)).unwrap();
        assert_eq!(
            refused(&|v| v["returns"]["extra"] = serde_json::json!([long])),
            "return 3 decay 30 s is outside 0.1 to 10 s"
        );
        let reverb = serde_json::to_value(ExtraReturn::default()).unwrap();
        let three = serde_json::json!([reverb, reverb, reverb]);
        let error = refused(&|v| v["returns"]["extra"] = three.clone());
        assert!(error.contains("a song has at most 4 returns"), "{error}");
    }

    #[test]
    fn tone_filters_voice_settings_and_noise_bands_out_of_range_are_refused() {
        let mut instrument = Instrument::init();
        instrument.filter = Some(tone_filter());
        assert_eq!(instrument.check(), Ok(()));
        let saved: Value = serde_json::from_str(&instrument_to_json(&instrument)).unwrap();
        let refused = |edit: &dyn Fn(&mut Value)| {
            let mut value = saved.clone();
            edit(&mut value);
            instrument_from_json(&value.to_string()).unwrap_err()
        };
        assert!(refused(&|v| v["filter"]["resonance"] = 1.5.into()).contains("tone filter"));
        assert!(refused(&|v| v["filter"]["cutoff_hz"] = 5.0.into()).contains("tone filter"));
        assert!(refused(&|v| v["filter"]["key_track"] = (-0.1).into()).contains("tone filter"));
        assert!(
            refused(&|v| v["voice"] = serde_json::json!({"velocity_curve": 8.0}))
                .contains("velocity curve")
        );
        assert!(
            refused(&|v| v["voice"] = serde_json::json!({"velocity_curve": -0.1}))
                .contains("velocity curve 0 to 4")
        );
        // At curve 0, an organ's, every note plays at full level.
        let mut even = saved.clone();
        even["voice"] = serde_json::json!({"velocity_curve": 0.0});
        assert_eq!(
            instrument_from_json(&even.to_string()).map(|i| i.voice.velocity_curve),
            Ok(0.0)
        );
        for (field, value) in [
            ("unison", Value::from(0)),
            ("unison", 4.into()),
            ("detune_cents", 150.0.into()),
            ("spread", 1.5.into()),
            ("key_pan", (-2.0).into()),
            ("variation", (-0.1).into()),
            ("glide", 1.5.into()),
            ("attack", (-0.1).into()),
            ("attack", 0.6.into()),
        ] {
            let edit = |v: &mut Value| v["voice"] = serde_json::json!({ field: value.clone() });
            let message = refused(&edit);
            assert!(message.contains("voice settings"), "{field}: {message}");
        }
        // Voice settings saved before unison, key-to-pan and variation open with them off.
        let mut curved = saved.clone();
        curved["voice"] = serde_json::json!({"velocity_curve": 2.0});
        let opened = instrument_from_json(&curved.to_string()).unwrap();
        let expected = VoiceSettings {
            velocity_curve: 2.0,
            ..VoiceSettings::default()
        };
        assert_eq!(opened.voice, expected);
        // Legato, glide and attack save only when they are on, so files without them read
        // as before, and an instrument that uses them opens with them.
        let mut legato = instrument.clone();
        legato.voice.velocity_curve = 2.0;
        let off: Value = serde_json::from_str(&instrument_to_json(&legato)).unwrap();
        let keys: Vec<&String> = off["voice"].as_object().unwrap().keys().collect();
        assert!(
            !keys
                .iter()
                .any(|k| ["legato", "glide", "attack"].contains(&k.as_str())),
            "{keys:?}"
        );
        legato.voice.legato = true;
        legato.voice.glide = 0.1;
        legato.voice.attack = 0.05;
        let opened = instrument_from_json(&instrument_to_json(&legato)).unwrap();
        assert_eq!(opened.voice, legato.voice);
        let band = serde_json::json!({
            "filter": {"mode": "LowPass", "cutoff_hz": 500.0, "q": 1.0},
            "gain": 1.0,
        });
        let noise = |bands: Vec<Value>| {
            move |v: &mut Value| {
                v["zones"][0]["sound"]["noise"] = serde_json::json!({
                    "level": serde_json::to_value(&Sound::init().amp).unwrap(),
                    "bands": bands.clone(),
                });
            }
        };
        assert!(refused(&noise(vec![])).contains("1 to 8 bands"));
        assert!(refused(&noise(vec![band.clone(); 9])).contains("1 to 8 bands"));
        let mut loud = band.clone();
        loud["gain"] = 17.0.into();
        assert!(refused(&noise(vec![band, loud])).contains("noise band 2"));
    }

    /// A tone filter away from every default, with an envelope.
    fn tone_filter() -> ToneFilter {
        ToneFilter {
            mode: FilterMode::BandPass,
            cutoff_hz: 800.0,
            resonance: 0.25,
            key_track: 0.5,
            velocity_octaves: -1.5,
            envelope: Some((Sound::init().amp, 2.0)),
        }
    }

    /// A sound away from Init's, for random projects: its keyframes are `waves`, Init's
    /// curve where they have no harmonics.
    fn sound(tone_gain: f32, waves: Vec<Option<Harmonics>>) -> Sound {
        let mut sound = Sound::init();
        sound.tone_gain = tone_gain;
        let curve = sound.waves()[0].clone();
        let mut waves = waves
            .into_iter()
            .map(|wave| wave.map_or_else(|| curve.clone(), Wave::Harmonics));
        *sound.wave_mut(0).unwrap() = waves.next().unwrap();
        for wave in waves {
            sound.push_wave(wave).unwrap();
        }
        sound
    }

    prop_compose! {
        fn harmonics()(
            bars in proptest::collection::vec(
                (0.0_f32..=1.0, -std::f32::consts::PI..=std::f32::consts::PI),
                1..=MAX_HARMONICS,
            ),
        ) -> Harmonics {
            let (amps, phases) = bars.into_iter().unzip();
            Harmonics::new(amps, phases).unwrap()
        }
    }

    prop_compose! {
        /// Partials under Init's amp envelope as their level, some with a second stage,
        /// some beating.
        fn partials()(
            settings in proptest::collection::vec(
                (
                    (0.01_f32..=64.0, 0.0_f32..=1.0, 0.0_f32..=2.0, 0.001_f32..=30.0),
                    proptest::option::of((0.01_f32..=90.0, 0.001_f32..=60.0)),
                    proptest::option::of((0.01_f32..=40.0, 0.0_f32..=1.0, 0.001_f32..=60.0, 0.0_f32..360.0)),
                ),
                1..=MAX_PARTIALS,
            ),
        ) -> Partials {
            let partials = settings
                .into_iter()
                .map(|((ratio, gain, attack, decay), second, beat)| Partial {
                    ratio,
                    gain,
                    attack,
                    decay,
                    knee: second.map(|s| s.0),
                    decay2: second.map(|s| s.1),
                    beat: beat.map(|(hz, depth, decay, phase)| Beat { hz, depth, decay, phase }),
                })
                .collect();
            Partials::new(Sound::init().amp, partials).unwrap()
        }
    }

    prop_compose! {
        /// A band, with Init's amp envelope as its own level or none.
        fn noise_band()(
            mode in 0_usize..3,
            cutoff_hz in CUTOFF_RANGE,
            q in Q_RANGE,
            gain in 0.0_f32..=MAX_NOISE_GAIN,
            own_level: bool,
        ) -> NoiseBand {
            let mode = [FilterMode::LowPass, FilterMode::BandPass, FilterMode::HighPass][mode];
            NoiseBand {
                level: own_level.then(|| Sound::init().amp),
                ..NoiseBand::new(NoiseFilter { mode, cutoff_hz, q }, gain)
            }
        }
    }

    prop_compose! {
        /// Noise bands under Init's amp envelope as their level, following the amp or not.
        fn noise()(
            bands in proptest::collection::vec(noise_band(), 1..=MAX_NOISE_BANDS),
            follows_amp: bool,
        ) -> NoiseLayer {
            let mut noise = NoiseLayer::new(Sound::init().amp, bands).unwrap();
            noise.follows_amp = follows_amp;
            noise
        }
    }

    prop_compose! {
        fn filter()(
            mode in 0_usize..3,
            cutoff_hz in CUTOFF_RANGE,
            resonance in 0.0_f32..=1.0,
            key_track in 0.0_f32..=1.0,
            velocity_octaves in -8.0_f32..=8.0,
            depth in proptest::option::of(-8.0_f32..=8.0),
        ) -> ToneFilter {
            let mode = [FilterMode::LowPass, FilterMode::BandPass, FilterMode::HighPass][mode];
            let envelope = depth.map(|depth| (Sound::init().amp, depth));
            ToneFilter { mode, cutoff_hz, resonance, key_track, velocity_octaves, envelope }
        }
    }

    prop_compose! {
        fn lfo()(
            shape in 0..5_usize,
            hz in LFO_HZ_RANGE,
            note in proptest::option::of(LFO_NOTE_RANGE),
            fade_in in LFO_FADE_RANGE,
            target in 0..4_usize,
            depth in 0.0_f32..=1.0,
            beat: bool,
        ) -> Lfo {
            use LfoShape::*;
            let shape = [Sine, Triangle, Square, Saw, Random][shape];
            let target =
                [LfoTarget::Pitch, LfoTarget::Volume, LfoTarget::Filter, LfoTarget::Pan][target];
            Lfo {
                shape,
                rate: note.map_or(LfoRate::Hz(hz), LfoRate::Note),
                depth: depth * target.depth_range().end(),
                fade_in,
                target,
                sync: if beat { LfoSync::Beat } else { LfoSync::Note },
            }
        }
    }

    prop_compose! {
        fn voice()(
            unison in 1..=MAX_UNISON,
            detune_cents in DETUNE_CENTS_RANGE,
            spread in 0.0_f32..=1.0,
            key_pan in -1.0_f32..=1.0,
            velocity_curve in VELOCITY_CURVE_RANGE,
            variation in 0.0_f32..=1.0,
            legato: bool,
            glide in GLIDE_RANGE,
            attack in ATTACK_RANGE,
            lfos in [proptest::option::of(lfo()), proptest::option::of(lfo())],
        ) -> VoiceSettings {
            VoiceSettings {
                unison, detune_cents, spread, key_pan, velocity_curve, variation, legato, glide,
                attack, lfos,
            }
        }
    }

    prop_compose! {
        /// A zone's settings; the zone map sets its keys and velocities.
        fn zone()(
            soft in 0.0_f32..=1.0,
            spread in 0.0_f32..=1.0,
            root in 0_u8..=127,
            fixed_pitch: bool,
            choke in proptest::option::of(any::<u8>()),
            tone_gain in 0.0_f32..=1.0,
            waves in proptest::collection::vec(
                proptest::option::of(harmonics()),
                1..=MAX_KEYFRAMES,
            ),
            tone_level: bool,
            partials in proptest::option::of(partials()),
            noise in proptest::option::of(noise()),
            boost in 1.0_f32..=MAX_BOOST,
            fine_tables: bool,
        ) -> Zone {
            let mut sound = sound(tone_gain, waves);
            sound.tone_level = tone_level.then(|| Sound::init().amp);
            sound.partials = partials;
            sound.noise = noise;
            sound.boost = boost;
            sound.fine_tables = fine_tables;
            Zone {
                keys: (0, 127),
                velocities: (soft, (soft + spread).min(1.0)),
                root,
                fixed_pitch,
                choke,
                sound,
            }
        }
    }

    prop_compose! {
        /// One to three zones that keep the zone map's rules: key ranges apart, gaps
        /// allowed, or, when `layered`, the last two as velocity layers over the same keys
        /// that may overlap to crossfade.
        fn zones()(
            mut zones in proptest::collection::vec(zone(), 1..4),
            keys in proptest::collection::btree_set(0_u8..=127, 6),
            layered: bool,
            split in 0.0_f32..=1.0,
            overlap in 0.0_f32..=0.5,
        ) -> Vec<Zone> {
            let keys: Vec<u8> = keys.into_iter().collect();
            for (i, zone) in zones.iter_mut().enumerate() {
                zone.keys = (keys[2 * i], keys[2 * i + 1]);
            }
            let n = zones.len();
            if layered && n > 1 {
                zones[n - 1].keys = zones[n - 2].keys;
                zones[n - 2].velocities = (0.0, (split + overlap).min(1.0));
                zones[n - 1].velocities = (split, 1.0);
            }
            zones
        }
    }

    prop_compose! {
        fn eq()(
            on: bool,
            low_cut in (any::<bool>(), LOW_CUT_HZ_RANGE),
            freqs in (FREQ_HZ_RANGE, FREQ_HZ_RANGE, FREQ_HZ_RANGE),
            gains in (EQ_GAIN_DB_RANGE, EQ_GAIN_DB_RANGE, EQ_GAIN_DB_RANGE),
            q in PEAK_Q_RANGE,
        ) -> EqParams {
            let mut eq = EqParams {
                on,
                low_cut: LowCut { on: low_cut.0, freq_hz: low_cut.1 },
                ..EqParams::default()
            };
            (eq.low_shelf.freq_hz, eq.peak.freq_hz, eq.high_shelf.freq_hz) = freqs;
            (eq.low_shelf.gain_db, eq.peak.gain_db, eq.high_shelf.gain_db) = gains;
            eq.peak.q = q;
            eq
        }
    }

    prop_compose! {
        fn compressor()(
            on: bool,
            threshold_db in THRESHOLD_DB_RANGE,
            ratio in RATIO_RANGE,
            knee_db in KNEE_DB_RANGE,
            attack_ms in ATTACK_MS_RANGE,
            release_ms in RELEASE_MS_RANGE,
            makeup_db in MAKEUP_DB_RANGE,
        ) -> CompressorSettings {
            let params =
                CompressorParams { threshold_db, ratio, knee_db, attack_ms, release_ms, makeup_db };
            CompressorSettings { on, params }
        }
    }

    prop_compose! {
        fn returns()(
            reverb in (0.0_f32..=1.0, DECAY_S_RANGE, 0.0_f32..=1.0, PRE_DELAY_MS_RANGE, 0.0_f32..=1.0),
            reverb_level in RETURN_DB_RANGE,
            time in prop_oneof![
                DELAY_MS_RANGE.prop_map(DelayTime::Ms),
                DELAY_NOTE_RANGE.prop_map(DelayTime::Note),
            ],
            feedback in FEEDBACK_RANGE,
            high_cut_hz in FREQ_HZ_RANGE,
            ping_pong: bool,
            delay_level in RETURN_DB_RANGE,
        ) -> Returns {
            let mut returns = Returns::default();
            let params = &mut returns.reverb.params;
            (params.size, params.decay_s, params.damping, params.pre_delay_ms, params.width) =
                reverb;
            returns.reverb.level_db = reverb_level;
            returns.delay.params = DelayParams {
                time,
                feedback,
                high_cut_hz,
                ping_pong,
            };
            returns.delay.level_db = delay_level;
            returns
        }
    }

    prop_compose! {
        fn master_bus()(
            eq in eq(),
            compressor in compressor(),
            ceiling_db in CEILING_DB_RANGE,
        ) -> MasterBus {
            MasterBus { eq, compressor, limiter: LimiterParams { ceiling_db } }
        }
    }

    prop_compose! {
        fn track()(
            name in "[a-zA-Z ]{0,12}",
            zones in zones(),
            instrument_gain in 0.0_f32..=1.0,
            filter in proptest::option::of(filter()),
            voice in voice(),
            notes in proptest::collection::vec(
                (0_u32..64 * BAR, 1_u32..4 * BAR, 0_u8..=127, 0.0_f32..=1.0),
                0..12,
            ),
            gain in -60.0_f32..=12.0,
            pan in -1.0_f32..=1.0,
            mute: bool,
            solo: bool,
            effects in (
                proptest::option::of(eq()),
                proptest::option::of(compressor()),
                (SEND_DB_RANGE, SEND_DB_RANGE),
            ),
        ) -> Track {
            let mut instrument = Instrument::init();
            instrument.gain = instrument_gain;
            instrument.filter = filter;
            instrument.voice = voice;
            let mut track = Track::new(name, instrument);
            // More zones come in through the file format, as an analysed instrument's do.
            let mut value = serde_json::to_value(&*track.instrument).unwrap();
            value["zones"] = serde_json::to_value(&zones).unwrap();
            track.instrument = Arc::new(serde_json::from_value(value).unwrap());
            for (start, len, key, vel) in notes {
                track.add_note(Note { vel, ..Note::new(start, len, key) });
            }
            track.gain_db = gain;
            track.pan = pan;
            track.mute = mute;
            track.solo = solo;
            let (eq, compressor, sends) = effects;
            track.eq = eq.unwrap_or_default();
            track.compressor = compressor.unwrap_or_default();
            track.sends_db = sends.into();
            track
        }
    }

    proptest! {
        #[test]
        fn any_project_survives_a_save(
            bpm in 20.0_f64..=300.0,
            changes in proptest::collection::vec((1_u32..BAR, 20.0_f64..=300.0), 0..4),
            bars in 1_u32..=64,
            loop_range in proptest::option::of((0_u32..BAR, 1_u32..8 * BAR)),
            scale in proptest::option::of((0_u8..12, 0_usize..10)),
            master in -60.0_f32..=12.0,
            tracks in proptest::collection::vec(track(), 1..=4),
            mix in (proptest::option::of(master_bus()), proptest::option::of(returns())),
        ) {
            let kinds = [
                ScaleKind::Major, ScaleKind::Minor, ScaleKind::Dorian, ScaleKind::Phrygian,
                ScaleKind::Lydian, ScaleKind::Mixolydian, ScaleKind::Locrian,
                ScaleKind::MajorPentatonic, ScaleKind::MinorPentatonic, ScaleKind::Blues,
            ];
            let mut p = Project::default();
            prop_assert!(p.set_tempo(0, bpm));
            for (tick, bpm) in changes {
                prop_assert!(p.set_tempo(tick, bpm));
            }
            prop_assert!(p.set_length(bars * BAR));
            prop_assert!(p.set_loop_range(loop_range.map(|(start, len)| (start, start + len))));
            let scale = scale.map(|(root, kind)| Scale { root, kind: kinds[kind] });
            prop_assert!(p.set_scale(0, scale));
            p.set_master_gain_db(master);
            let (master_bus, returns) = mix;
            prop_assert!(p.set_master_bus(master_bus.unwrap_or_default()));
            prop_assert!(p.set_returns(returns.unwrap_or_default()));
            let mut tracks = tracks.into_iter();
            *p.track_mut(0).unwrap() = tracks.next().unwrap();
            for track in tracks {
                p.add_track(track).unwrap();
            }
            // As the app keeps it: the length reaches the last note's bar.
            p.fit_length();
            prop_assert_eq!(project_from_json(&project_to_json(&p)).unwrap(), p);
        }
    }
}
