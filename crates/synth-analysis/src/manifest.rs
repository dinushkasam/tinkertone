//! Manifests (MVP design §5.5): which recordings an instrument is built from, how each
//! file's key and velocity layer are read from its name, how the zones are spaced and
//! the layers mapped to velocities, and the instrument's own settings.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use synth_core::instrument::{Category, MAX_KEYFRAMES, MAX_NOISE_BANDS, VoiceSettings};
use synth_core::partials::MAX_PARTIALS;
use synth_core::tones::MAX_TONES;

use crate::sound::Hold;

/// The most a manifest's [`Manifest::layer_step_db`] may be, dB.
pub const MAX_LAYER_STEP_DB: f32 = 30.0;

/// What an instrument is built from, and how. Read from JSON; fields left out take the
/// defaults given.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// The instrument's name.
    pub name: String,
    /// The recordings, in order of preference: where two give the same key and layer,
    /// the first is used.
    pub sources: Vec<Source>,
    /// Pieces designed rather than recorded, for an unpitched manifest, each on a key of
    /// its own. Default none.
    #[serde(default)]
    pub designed: Vec<Designed>,
    /// The instrument model (T19.6, #56): with it, the build fits one model of a pitched
    /// instrument's overtones from every note its recordings give, and lays a zone on
    /// every key, each the fitted zone there moved to the model's overtones at that key
    /// (`model::lay`). Default none.
    #[serde(default)]
    pub model: Option<ModelSettings>,
    /// Every key's zone made from smooth curves over the keys alone (T19.10, T19.11): the
    /// build measures every note the recordings give, fits one curve per layer for each
    /// measure, and makes a zone on every key and layer from them (`ring::made`), nothing
    /// of a recording's own detail left in it. For a ringing instrument, as the guitar:
    /// its zones jumped every three keys, a zone's width. A looping one (`hold: loop`)
    /// makes a held note on every key instead (T20.5, T20.7), as the organ, cello and
    /// violin, which changed sound every three keys too. Default off.
    #[serde(default)]
    pub made: bool,
    /// With `made`, whether its zones play an attack noise, and for a looping manifest
    /// (`hold: loop`) whether its held notes play any noise at all. Off, none does: the made
    /// piano's lowest notes' noise, 16–18 dB louder than today's, distorted them, and you
    /// heard them clear without it (T19.13). Default on.
    #[serde(default = "Manifest::on")]
    pub made_noise: bool,
    /// The velocity layers, softest first. Default: one layer over every velocity. A
    /// source may have its own instead ([`Source::layers`]).
    #[serde(default = "Manifest::one_layer")]
    pub layers: Vec<Layer>,
    /// Zone roots this many semitones apart, from the lowest key recorded, each the
    /// recording nearest it. 0, the default: one zone per key recorded.
    #[serde(default)]
    pub zone_spacing: u8,
    /// The lowest and highest key analysed, such as `["B3", "C7"]`. Default: every key.
    #[serde(default)]
    pub keys: Option<[String; 2]>,
    /// Most keyframes per zone at first; a zone that misses its overtone target is fitted
    /// again with more, up to 8. Default 4 (analysis spike: 3–4 meet the target).
    #[serde(default = "Manifest::default_keyframes")]
    pub keyframes: usize,
    /// Most partials for stretched or inharmonic notes at first, doubled on a miss and then
    /// [`synth_core::partials::MAX_PARTIALS`]; 0 keeps every overtone in the keyframes.
    /// Default 16. A drum's modes are measured as many.
    #[serde(default = "Manifest::default_partials")]
    pub partials: usize,
    /// Its notes are strings, all stretched however little a note measures, as a piano's
    /// or a guitar's: every note is fitted as a stretched one, its lasting overtones
    /// partials, each with its own fall and beating. Otherwise only a note measured
    /// stretched is
    /// ([`crate::sound::PARTIAL_CENTS`]), and any other is keyframes alone, a different
    /// kind of sound beside its neighbours (T19.7: 22 of the piano's 126 zones, 17 of the
    /// guitar's 44). Default off.
    #[serde(default)]
    pub stretched: bool,
    /// Noise bands, 0 to 3. Default 3.
    #[serde(default = "Manifest::default_noise_bands")]
    pub noise_bands: usize,
    /// How notes hold while the key is down. Default: chosen per note.
    #[serde(default)]
    pub hold: Hold,
    /// How long a ringing or looping note takes to fade once its key is let go, seconds.
    /// Default 0.15.
    #[serde(default = "Manifest::default_release")]
    pub release: f32,
    /// Unpitched notes, such as drums: measured at their modes, one zone per key, each
    /// playing at its root whatever the key.
    #[serde(default)]
    pub unpitched: bool,
    /// High-passes each recording an octave under the lowest key it may hold (its key,
    /// its run's lowest, or the lowest of `keys`), for recordings that carry rumble
    /// under their notes, as the Iowa guitar's do. Default off.
    #[serde(default)]
    pub high_pass: bool,
    /// Tunes each zone to its key: its pitch envelope is shifted so the median pitch over
    /// its note's sustain sits on its root, keeping the vibrato and drift around it, as a
    /// sample library plays in tune. Default: each zone keeps its player's intonation.
    #[serde(default)]
    pub tune: bool,
    /// How the instrument's voices play its notes.
    #[serde(default)]
    pub voice: VoiceSettings,
    /// Takes the steps between velocity layers from the recordings, for a library whose
    /// layers were recorded at one gain and show the instrument's dynamics. Default:
    /// [`Manifest::layer_step_db`].
    #[serde(default)]
    pub recorded_dynamics: bool,
    /// Unless the dynamics are recorded, how far each velocity layer plays under the next
    /// louder one at the same velocity, on top of the velocity curve, dB. Default 6.
    #[serde(default = "Manifest::default_layer_step_db")]
    pub layer_step_db: f32,
    /// The Library's category for the instrument, such as `"Woodwinds"`. Default
    /// `"Mine"`.
    #[serde(default)]
    pub category: Category,
}

/// Recordings matched by a file pattern.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// A path under the recordings folder. Its file name may hold `{layer}` (a layer's
    /// name or alias), `{key}` (a key such as `A4`, `Bb4` or `C#5`: the file holds that
    /// one note), `{range}` (a run's lowest and highest key, such as `B3B4`: the file is
    /// cut into its notes) and `*` (anything). A file whose name gives no key is cut
    /// into notes like a run.
    pub files: String,
    /// The key of every file, for names that don't give one (a drum's).
    #[serde(default)]
    pub key: Option<String>,
    /// The layer of every file, for names that don't give one.
    #[serde(default)]
    pub layer: Option<String>,
    /// The lowest and highest key taken from its files, such as `["G3", "Gb4"]`: for an
    /// instrument whose notes were recorded on several strings, each key from the string
    /// chosen for it. Default: every key the manifest's `keys` allow.
    #[serde(default)]
    pub keys: Option<[String; 2]>,
    /// The choke group of its zones: a new note in the group fades the others.
    #[serde(default)]
    pub choke: Option<u8>,
    /// Its own velocity layers, softest first, in place of the manifest's: for a drum
    /// kit, whose pieces were recorded at different dynamics. Only an unpitched
    /// manifest's sources may have them, as each of its keys is a zone of its own.
    #[serde(default)]
    pub layers: Option<Vec<Layer>>,
    /// For an unpitched manifest, where its top layer peaks against the instrument's
    /// reference level, dB: a kit's mix, its pieces having been recorded apart. Default 0.
    #[serde(default)]
    pub level_db: f32,
    /// For an unpitched manifest, its zones play this many tones at most, picked from
    /// each recording, in place of partials (T24.7): a cymbal's modes. Default none.
    #[serde(default)]
    pub tones: Option<usize>,
}

/// A kit piece designed rather than recorded, such as a kick from a sine (#49): its sound,
/// made by hand, plays on its key over every velocity, which the velocity curve scales.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Designed {
    /// Its sound's file, a [`synth_core::instrument::Sound`] in JSON, from the manifest's
    /// folder.
    pub sound: String,
    /// Its key, such as `B1`.
    pub key: String,
    /// Where it peaks against the instrument's reference level, dB, as a source's
    /// [`Source::level_db`]. Default 0.
    #[serde(default)]
    pub level_db: f32,
    /// The choke group of its zones, as a source's [`Source::choke`].
    #[serde(default)]
    pub choke: Option<u8>,
}

/// A velocity layer.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    /// Its name in file names, such as `pp`.
    pub name: String,
    /// Other names for it in file names, such as `vl1`.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// The softest and loudest velocity it plays, 0 to 1. Neighbouring layers may
    /// overlap, and crossfade there.
    pub velocities: [f32; 2],
    /// The velocity its notes are checked at. Default: the middle of `velocities`.
    #[serde(default)]
    pub velocity: Option<f32>,
}

impl Layer {
    /// The velocity its notes are checked at.
    pub fn check_velocity(&self) -> f32 {
        self.velocity
            .unwrap_or(0.5 * (self.velocities[0] + self.velocities[1]))
    }

    fn named(&self, name: &str) -> bool {
        self.name == name || self.aliases.iter().any(|a| a == name)
    }
}

impl Manifest {
    fn one_layer() -> Vec<Layer> {
        vec![Layer {
            name: "all".to_owned(),
            aliases: Vec::new(),
            velocities: [0.0, 1.0],
            velocity: Some(0.8),
        }]
    }

    fn on() -> bool {
        true
    }

    fn default_keyframes() -> usize {
        4
    }

    fn default_partials() -> usize {
        16
    }

    fn default_noise_bands() -> usize {
        MAX_NOISE_BANDS
    }

    fn default_release() -> f32 {
        0.15
    }

    fn default_layer_step_db() -> f32 {
        6.0
    }

    /// Reads and checks a manifest.
    pub fn read(path: &Path) -> Result<Manifest, String> {
        let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let manifest: Manifest =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        manifest
            .check()
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(manifest)
    }

    /// Checks the settings are in range and every key and layer named exists.
    pub fn check(&self) -> Result<(), String> {
        if self.sources.is_empty() {
            return Err("a manifest needs at least one source".to_owned());
        }
        check_layers(&self.layers)?;
        if !(1..=MAX_KEYFRAMES).contains(&self.keyframes) {
            return Err(format!("keyframes must be 1 to {MAX_KEYFRAMES}"));
        }
        if self.partials > MAX_PARTIALS {
            return Err(format!("partials must be 0 to {MAX_PARTIALS}"));
        }
        if self.noise_bands > MAX_NOISE_BANDS {
            return Err(format!("noise bands must be 0 to {MAX_NOISE_BANDS}"));
        }
        if self.release.is_nan() || self.release <= 0.0 {
            return Err("the release must be above 0 seconds".to_owned());
        }
        if !(0.0..=MAX_LAYER_STEP_DB).contains(&self.layer_step_db) {
            return Err(format!(
                "the layer step must be 0 to {MAX_LAYER_STEP_DB} dB"
            ));
        }
        key_range(&self.keys)?;
        for source in &self.sources {
            key_range(&source.keys)?;
            if let Some(key) = &source.key {
                parse_key(key).ok_or_else(|| format!("{key} is not a key"))?;
            }
            if let Some(layers) = &source.layers {
                if !self.unpitched {
                    return Err(format!(
                        "`{}` has layers of its own, which only an unpitched manifest's \
                         sources may have",
                        source.files
                    ));
                }
                check_layers(layers)?;
            }
            if let Some(layer) = &source.layer {
                layer_named(self.layers_of(source), layer)
                    .ok_or_else(|| format!("{layer} is not a layer"))?;
            }
            if source.level_db != 0.0 && !self.unpitched {
                return Err(format!(
                    "`{}` has a level of its own, which only an unpitched manifest's sources \
                     may have",
                    source.files
                ));
            }
            if !(-MAX_LAYER_STEP_DB..=0.0).contains(&source.level_db) {
                return Err(format!(
                    "`{}`'s level must be -{MAX_LAYER_STEP_DB} to 0 dB",
                    source.files
                ));
            }
            if let Some(tones) = source.tones {
                if !self.unpitched {
                    return Err(format!(
                        "`{}` has tones, which only an unpitched manifest's sources may have",
                        source.files
                    ));
                }
                if !(1..=MAX_TONES).contains(&tones) {
                    return Err(format!(
                        "`{}`'s tones must be 1 to {MAX_TONES}",
                        source.files
                    ));
                }
            }
        }
        if let Some(model) = &self.model {
            if self.unpitched {
                return Err("only a pitched instrument may have a model".to_owned());
            }
            model.starts()?;
        }
        if self.made && (self.unpitched || self.model.is_some()) {
            return Err("only a pitched instrument without a model may be made".to_owned());
        }
        if !self.made_noise && !self.made {
            return Err("only a made instrument may leave out its attack noise".to_owned());
        }
        for designed in &self.designed {
            if !self.unpitched {
                return Err(format!(
                    "`{}` is designed, which only an unpitched manifest's pieces may be",
                    designed.sound
                ));
            }
            parse_key(&designed.key).ok_or_else(|| format!("{} is not a key", designed.key))?;
            if !(-MAX_LAYER_STEP_DB..=0.0).contains(&designed.level_db) {
                return Err(format!(
                    "`{}`'s level must be -{MAX_LAYER_STEP_DB} to 0 dB",
                    designed.sound
                ));
            }
        }
        Ok(())
    }

    /// The keys analysed: the manifest's, or every MIDI key.
    pub fn key_range(&self) -> Result<(u8, u8), String> {
        key_range(&self.keys)
    }

    /// The layers of `source`'s files: its own, or the manifest's.
    pub fn layers_of<'a>(&'a self, source: &'a Source) -> &'a [Layer] {
        source.layers.as_deref().unwrap_or(&self.layers)
    }
}

/// How an instrument's model is fitted ([`Manifest::model`]).
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelSettings {
    /// Where each string or register after the first starts, lowest first, such as `Gb4`:
    /// the player's part of the model is fitted for each apart. Default none: one group.
    #[serde(default)]
    pub groups: Vec<String>,
}

impl ModelSettings {
    /// The keys [`ModelSettings::groups`] start at, in order.
    pub fn starts(&self) -> Result<Vec<u8>, String> {
        let keys = (self.groups.iter())
            .map(|k| parse_key(k).ok_or_else(|| format!("{k} is not a key")))
            .collect::<Result<Vec<u8>, String>>()?;
        if keys.windows(2).any(|w| w[0] >= w[1]) {
            return Err("the model's groups must start lowest first".to_owned());
        }
        Ok(keys)
    }
}

/// The keys `keys` names, lowest and highest, or every MIDI key.
pub fn key_range(keys: &Option<[String; 2]>) -> Result<(u8, u8), String> {
    let Some([lo, hi]) = keys else {
        return Ok((0, 127));
    };
    let parse = |k: &String| parse_key(k).ok_or_else(|| format!("{k} is not a key"));
    let (lo, hi) = (parse(lo)?, parse(hi)?);
    if lo > hi {
        return Err("the keys are out of order".to_owned());
    }
    Ok((lo, hi))
}

/// Checks layers are there, with their velocities in order.
fn check_layers(layers: &[Layer]) -> Result<(), String> {
    if layers.is_empty() {
        return Err("a manifest needs at least one layer".to_owned());
    }
    for layer in layers {
        let [soft, loud] = layer.velocities;
        if !(0.0..=1.0).contains(&soft) || !(soft..=1.0).contains(&loud) {
            return Err(format!(
                "layer {}'s velocities are out of order",
                layer.name
            ));
        }
        if !(layer.check_velocity() > 0.0 && layer.check_velocity() <= 1.0) {
            return Err(format!("layer {}'s velocity must be above 0", layer.name));
        }
    }
    Ok(())
}

/// The layer of `layers` named `name` (or by an alias), by its place.
pub fn layer_named(layers: &[Layer], name: &str) -> Option<usize> {
    layers.iter().position(|l| l.named(name))
}

/// What a file's name says about it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Named {
    pub layer: Option<usize>,
    pub key: Option<u8>,
    pub range: Option<(u8, u8)>,
}

/// The files under `recordings` that `pattern` (a [`Source::files`]) matches, sorted by
/// name, with what their names say, `{layer}` naming one of `layers`.
pub fn expand(
    recordings: &Path,
    pattern: &str,
    layers: &[Layer],
) -> Result<Vec<(PathBuf, Named)>, String> {
    let pattern_path = Path::new(pattern);
    let file_pattern = pattern_path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("{pattern} names no file"))?;
    let dir = recordings.join(pattern_path.parent().unwrap_or(Path::new("")));
    let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();
    let tokens = tokens(file_pattern);
    Ok(names
        .into_iter()
        .filter_map(|name| {
            let named = match_tokens(&tokens, &name, Named::default(), layers)?;
            Some((dir.join(name), named))
        })
        .collect())
}

/// A piece of a file pattern.
#[derive(Clone, Debug, PartialEq)]
enum Token {
    Text(String),
    Any,
    Layer,
    Key,
    Range,
}

fn tokens(pattern: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut rest = pattern;
    while let Some(c) = rest.chars().next() {
        let placeholder = [
            ("{layer}", Token::Layer),
            ("{key}", Token::Key),
            ("{range}", Token::Range),
            ("*", Token::Any),
        ]
        .into_iter()
        .find(|(p, _)| rest.starts_with(p));
        if let Some((p, token)) = placeholder {
            if !text.is_empty() {
                out.push(Token::Text(std::mem::take(&mut text)));
            }
            out.push(token);
            rest = &rest[p.len()..];
        } else {
            text.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    if !text.is_empty() {
        out.push(Token::Text(text));
    }
    out
}

/// Matches `name` against `tokens`, trying the shortest text for each placeholder first.
fn match_tokens(tokens: &[Token], name: &str, named: Named, layers: &[Layer]) -> Option<Named> {
    let Some((token, rest)) = tokens.split_first() else {
        return name.is_empty().then_some(named);
    };
    if let Token::Text(text) = token {
        return match_tokens(rest, name.strip_prefix(text.as_str())?, named, layers);
    }
    let ends = name
        .char_indices()
        .map(|(i, _)| i)
        .skip(1)
        .chain([name.len()]);
    for end in ends {
        let part = &name[..end];
        let found = match token {
            Token::Any => Some(named),
            Token::Layer => layer_named(layers, part).map(|layer| Named {
                layer: Some(layer),
                ..named
            }),
            Token::Key => parse_key(part).map(|key| Named {
                key: Some(key),
                ..named
            }),
            Token::Range => parse_range(part).map(|range| Named {
                range: Some(range),
                ..named
            }),
            Token::Text(_) => unreachable!("text is matched above"),
        };
        if let Some(found) = found
            && let Some(done) = match_tokens(rest, &name[end..], found, layers)
        {
            return Some(done);
        }
    }
    None
}

/// A key's MIDI number from its name: a letter, an optional `b`, `#` or `s` (sharp), and
/// an octave, as in `A4` (69), `Bb4`, `C#5`, `Fs2` or `C-1` (0).
pub fn parse_key(name: &str) -> Option<u8> {
    let mut chars = name.chars();
    let step: i32 = match chars.next()? {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (shift, octave) = match rest.chars().next()? {
        'b' => (-1, &rest[1..]),
        '#' | 's' => (1, &rest[1..]),
        _ => (0, rest),
    };
    if octave.is_empty() || octave.starts_with('+') {
        return None;
    }
    let octave: i32 = octave.parse().ok()?;
    u8::try_from((octave + 1) * 12 + step + shift)
        .ok()
        .filter(|&k| k <= 127)
}

/// A run's lowest and highest key from two key names written together, as in `B3B4`.
pub fn parse_range(name: &str) -> Option<(u8, u8)> {
    (2..name.len()).find_map(|split| {
        let (lo, hi) = (
            parse_key(name.get(..split)?)?,
            parse_key(name.get(split..)?)?,
        );
        (lo <= hi).then_some((lo, hi))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flute() -> Manifest {
        serde_json::from_str(
            r#"{
                "name": "Flute",
                "sources": [{ "files": "iowa/Flute.vib.{layer}.{range}.aiff" }],
                "layers": [
                    { "name": "pp", "velocities": [0.0, 0.45] },
                    { "name": "mf", "velocities": [0.3, 0.8] },
                    { "name": "ff", "aliases": ["vl3"], "velocities": [0.65, 1.0] }
                ],
                "zone_spacing": 3
            }"#,
        )
        .unwrap()
    }

    #[test]
    fn keys_are_read_with_flats_and_sharps() {
        assert_eq!(parse_key("A4"), Some(69));
        assert_eq!(parse_key("Bb4"), Some(70));
        assert_eq!(parse_key("A#0"), Some(22));
        assert_eq!(parse_key("Cs5"), Some(73));
        assert_eq!(parse_key("C-1"), Some(0));
        assert_eq!(parse_key("H4"), None);
        assert_eq!(parse_key("A"), None);
        assert_eq!(parse_range("B3B4"), Some((59, 71)));
        assert_eq!(parse_range("C7Db7"), Some((96, 97)));
        assert_eq!(parse_range("B4B3"), None);
    }

    #[test]
    fn a_file_name_gives_its_layer_and_keys() {
        let manifest = flute();
        let run = tokens("Flute.vib.{layer}.{range}.aiff");
        let named = |pattern: &[Token], name: &str| {
            match_tokens(pattern, name, Named::default(), &manifest.layers)
        };
        assert_eq!(
            named(&run, "Flute.vib.ff.B3B4.aiff"),
            Some(Named {
                layer: Some(2),
                key: None,
                range: Some((59, 71)),
            })
        );
        let by_alias = named(&run, "Flute.vib.vl3.C4B4.aiff");
        assert_eq!(by_alias.and_then(|n| n.layer), Some(2));
        // A layer the manifest doesn't have, or another instrument, doesn't match.
        assert_eq!(named(&run, "Flute.vib.p.B3B4.aiff"), None);
        assert_eq!(named(&run, "Oboe.vib.ff.B3B4.aiff"), None);
        let single = tokens("Violin.arco.{layer}.*.{key}.stereo.aif");
        let note = named(&single, "Violin.arco.mf.sulD.Bb4.stereo.aif");
        assert_eq!(note.map(|n| (n.layer, n.key)), Some((Some(1), Some(70))));
    }

    #[test]
    fn a_manifest_takes_defaults_and_refuses_what_is_out_of_range() {
        let manifest = flute();
        assert_eq!(manifest.keyframes, 4);
        assert_eq!(manifest.noise_bands, MAX_NOISE_BANDS);
        assert_eq!(manifest.hold, Hold::Auto);
        assert!(!manifest.tune);
        assert!(!manifest.recorded_dynamics);
        assert_eq!(manifest.layer_step_db, 6.0);
        assert!(manifest.check().is_ok());
        assert!((manifest.layers[0].check_velocity() - 0.225).abs() < 1e-6);
        let mut bad = manifest.clone();
        bad.keyframes = MAX_KEYFRAMES + 1;
        assert!(bad.check().is_err());
        let mut bad = manifest.clone();
        bad.layer_step_db = -1.0;
        assert!(bad.check().is_err());
        bad.layer_step_db = f32::NAN;
        assert!(bad.check().is_err());
        let mut bad = manifest.clone();
        bad.layers[1].velocities = [0.8, 0.3];
        assert!(bad.check().is_err());
        let unknown: Result<Manifest, _> =
            serde_json::from_str(r#"{ "name": "X", "sources": [], "zones": 3 }"#);
        assert!(unknown.is_err());
    }

    #[test]
    fn an_unpitched_manifests_sources_may_have_their_own_layers() {
        let kit: Manifest = serde_json::from_str(
            r#"{
                "name": "Kit",
                "unpitched": true,
                "sources": [
                    {
                        "files": "kit/Kick_{layer}.wav", "key": "C2",
                        "layers": [
                            { "name": "v2", "velocities": [0.0, 0.55] },
                            { "name": "v7", "velocities": [0.45, 1.0] }
                        ]
                    },
                    { "files": "kit/Pedal.wav", "key": "G#2", "choke": 1 }
                ]
            }"#,
        )
        .unwrap();
        assert!(kit.check().is_ok());
        // The kick's files are named for its own layers; the pedal's use the manifest's.
        let kick = &kit.sources[0];
        assert_eq!(kit.layers_of(kick)[1].name, "v7");
        assert_eq!(kit.layers_of(&kit.sources[1]), kit.layers.as_slice());
        let named = match_tokens(
            &tokens("Kick_{layer}.wav"),
            "Kick_v7.wav",
            Named::default(),
            kit.layers_of(kick),
        );
        assert_eq!(named.and_then(|n| n.layer), Some(1));
        // A source's layer must be one of its own.
        let mut bad = kit.clone();
        bad.sources[0].layer = Some("all".to_owned());
        assert!(bad.check().is_err());
        bad.sources[0].layer = Some("v2".to_owned());
        assert!(bad.check().is_ok());
        // Its layers are checked as the manifest's are.
        let mut bad = kit.clone();
        bad.sources[0].layers.as_mut().unwrap()[0].velocities = [0.6, 0.2];
        assert!(bad.check().is_err());
        // A pitched manifest's zones span several keys, whose layers must agree.
        let mut pitched = kit.clone();
        pitched.unpitched = false;
        assert!(pitched.check().is_err());
        // A piece's level in the kit's mix is under its reference, and a kit's alone.
        let mut mixed = kit.clone();
        mixed.sources[1].level_db = -6.0;
        assert!(mixed.check().is_ok());
        mixed.sources[1].level_db = 1.0;
        assert!(mixed.check().is_err());
        mixed.sources[1].level_db = -6.0;
        mixed.sources[0].layers = None;
        mixed.unpitched = false;
        assert!(mixed.check().is_err());
    }

    #[test]
    fn only_a_kit_has_designed_pieces_each_on_a_key_and_under_its_reference() {
        let kit: Manifest = serde_json::from_str(
            r#"{
                "name": "Kit",
                "unpitched": true,
                "sources": [{ "files": "kit/Kick.wav", "key": "C2" }],
                "designed": [{ "sound": "designed/boom.json", "key": "B1", "level_db": -3 }]
            }"#,
        )
        .unwrap();
        assert!(kit.check().is_ok());
        let mut bad = kit.clone();
        bad.designed[0].key = "H1".to_owned();
        assert!(bad.check().is_err());
        let mut bad = kit.clone();
        bad.designed[0].level_db = 1.0;
        assert!(bad.check().is_err());
        let mut pitched = kit.clone();
        pitched.unpitched = false;
        assert!(pitched.check().is_err());
    }

    #[test]
    fn only_a_pitched_instrument_has_a_model_its_groups_lowest_first() {
        let groups = |keys: &[&str]| ModelSettings {
            groups: keys.iter().map(|&k| k.to_owned()).collect(),
        };
        let mut violin = flute();
        violin.model = Some(groups(&["Gb4", "C6", "A6"]));
        assert!(violin.check().is_ok());
        assert_eq!(
            violin.model.as_ref().unwrap().starts(),
            Ok(vec![66, 84, 93])
        );
        let mut bad = violin.clone();
        bad.model = Some(groups(&["C6", "Gb4"]));
        assert!(bad.check().is_err());
        bad.model = Some(groups(&["H4"]));
        assert!(bad.check().is_err());
        let mut kit = violin.clone();
        kit.unpitched = true;
        assert!(kit.check().is_err());
    }

    #[test]
    fn only_a_pitched_instrument_without_a_model_is_made() {
        let mut guitar = flute();
        guitar.made = true;
        assert!(guitar.check().is_ok());
        // A looping one too, its zones held notes (T20.7): the violin, once modelled.
        let mut violin = guitar.clone();
        violin.hold = Hold::Loop;
        assert!(violin.check().is_ok());
        let mut modelled = guitar.clone();
        modelled.model = Some(ModelSettings::default());
        assert!(modelled.check().is_err());
        let mut kit = guitar.clone();
        kit.unpitched = true;
        assert!(kit.check().is_err());
    }

    #[test]
    fn only_a_made_instrument_leaves_out_its_attack_noise() {
        let mut piano = flute();
        piano.made_noise = false;
        assert!(piano.check().is_err());
        piano.made = true;
        assert!(piano.check().is_ok());
    }
}
