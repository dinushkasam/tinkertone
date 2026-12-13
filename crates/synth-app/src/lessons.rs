//! Lessons (beta design §6.2): short lessons in music on top of the real app, run by the
//! guided tours' engine (`tours.rs`). A lesson is data: its chapter, its own built-in song,
//! and its steps, of four kinds:
//! - *explain:* a short text, with Listen buttons that play little example songs;
//! - *do:* a task in the real app, checked against the song, spotlit as a tour's step is;
//! - *question:* a choice of answers, often by ear;
//! - *recap:* what the lesson covered, with a link to its Learn page once it has one.
//!
//! The Learn tab lists the lessons by chapter, each with how far you got in it. The
//! lessons themselves are in a module per chapter: [`first_music`] (tier 1, §6.8),
//! [`songwriting`] (tier 2), and [`making_sounds`] and [`mixing`] (tier 3, v0.3 design
//! §4); [`checks`] has helpers for checks that read sounds and mixes.

pub mod checks;
mod first_music;
mod making_sounds;
mod mixing;
mod songwriting;

use std::borrow::Cow;
use std::sync::LazyLock;

use eframe::egui::{Id, RichText, Ui};
use egui_material_icons::icons::ICON_SCHOOL;
use synth_core::song::Project;

use crate::dock::{Layout, Tab};
use crate::explain::Explanation;
use crate::start;
use crate::theme;
use crate::tours::{Seen, Target, Tours};

/// The lessons' progress's key in eframe's storage.
pub const STORAGE_KEY: &str = "lessons";

/// What a do step's check says: done, or what to try next.
pub type Check = fn(&Seen, &Seen) -> Result<(), Cow<'static, str>>;

/// A lesson.
pub struct Lesson {
    /// The chapter it is in: its tier (§6.1), as "First music".
    pub chapter: &'static str,
    pub name: &'static str,
    /// What it covers, in a line.
    pub about: &'static str,
    /// The song it starts on, which replaces the one open under the lesson's name.
    pub song: fn() -> Project,
    /// Its Learn page's name on the site (§6.9): the page is `site/src/learn/<slug>/`, at
    /// [`address`], and its Listen examples are files beside it ([`example_file`]).
    pub slug: &'static str,
    /// The page the recap links, at [`address`]: none for a lesson whose page isn't on
    /// the site yet, so no recap links a page that doesn't open.
    pub page: Option<String>,
    /// How the app is set up for it as it starts.
    pub view: View,
    pub steps: Vec<Step>,
}

/// How the app is set up as a lesson starts, so its steps' words fit what is shown at the
/// default window: the Piano roll from bar 1, `top` its top edge's key (half a row above
/// the highest key a lesson's notes are meant to reach), `bars` bars across, new notes
/// `note_len` long, the snap 1/16, and the chord helper's row shown when the lesson needs
/// its strip or its inversions, whatever the assist level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub top: f32,
    pub bars: u32,
    pub note_len: u32,
    pub chord_helper: bool,
}

impl View {
    /// Tier 1's: C4 to C5, where the computer keyboard's A to K play, over two bars,
    /// new notes a 16th.
    pub const FIRST_MUSIC: View = View {
        top: 72.5,
        bars: 2,
        note_len: synth_core::song::PPQ / 4,
        chord_helper: false,
    };

    /// The Piano roll's points per tick: `bars` bars of 4/4 fit the 559-point grid of the
    /// default window, two bars at 0.07, a 16th 16.8 points wide.
    pub fn zoom(self) -> f32 {
        0.14 / self.bars.max(1) as f32
    }
}

/// One step of a lesson.
pub struct Step {
    pub heading: &'static str,
    /// What to read or do, every term explained where it first appears.
    pub text: String,
    pub kind: Kind,
}

/// What a step asks for, and how it ends.
pub enum Kind {
    /// Read, and listen; Next moves on.
    Explain { examples: Vec<Example> },
    /// Do something in the app: done once `check`, of what the app sees now and saw as
    /// the step began, says so as an edit finishes. Until then the card says what to try,
    /// as `check` does; once done, it says `done`, or else that it's done, and waits for
    /// Next. `target` is spotlit as a tour's step's is, in `tab`, brought forward as it
    /// begins; it, the controls in `open` and the commands acting on them are the controls
    /// that work. With no target, as a checklist over the whole song, every control works.
    Do {
        target: Option<Target>,
        tab: Option<Tab>,
        check: Check,
        done: Option<&'static str>,
        /// Other controls that work during the step, which its task needs: the track
        /// list to change another track's notes, the whole of Arrange for its automation,
        /// the grid whose notes a velocity lane plays.
        open: &'static [Target],
    },
    /// Listen, and pick an answer: the right one says so and why, then waits for Next; a
    /// wrong one says what to try.
    Question {
        examples: Vec<Example>,
        answers: Vec<Answer>,
    },
    /// What the lesson covered, with its Learn page; Finish ends the lesson.
    Recap,
}

/// A Listen button's example: a small song, played from the engine's preview slot with
/// its first track's instrument, past the song open (design §9's *Lessons*).
#[derive(Clone, Copy)]
pub struct Example {
    /// What the button says after "Listen: ".
    pub label: &'static str,
    pub song: fn() -> Project,
    /// Whether it plays through its song's mix, as its export renders it: its track's
    /// gain, pan, EQ, compressor and sends, then the song's returns and master. Otherwise
    /// its notes play at the centre at 0 dB, through the master of the song open.
    pub mixed: bool,
}

/// An answer to a question.
pub struct Answer {
    pub text: &'static str,
    pub right: bool,
    /// Said when this answer is picked: why it's right, after "Right.", or, for a wrong
    /// one, what to try.
    pub why: &'static str,
}

/// The lessons the Learn tab lists, in order, each linking its Learn page but Mixing's,
/// which link none until their pages are written (T17.2).
pub fn lessons() -> Vec<Lesson> {
    let mut lessons = first_music::lessons();
    lessons.extend(songwriting::lessons());
    lessons.extend(making_sounds::lessons());
    for lesson in &mut lessons {
        lesson.page = Some(address(lesson.slug));
    }
    lessons.extend(mixing::lessons());
    lessons
}

/// The explanation of the lesson's song named `name` (Explain this song, beta design §6.7):
/// its sections and its tracks' roles, as a demo's, for the lessons about them.
pub fn explanation(name: &str) -> Option<&'static Explanation> {
    static EXPLAINED: LazyLock<Vec<(&str, Explanation)>> = LazyLock::new(|| {
        (songwriting::EXPLAINED.iter())
            .map(|(name, json)| {
                let explanation = serde_json::from_str(json).expect("the explanations are valid");
                (*name, explanation)
            })
            .collect()
    });
    EXPLAINED.iter().find(|(n, _)| *n == name).map(|(_, e)| e)
}

/// Each explained lesson's name and its song, as it starts.
#[cfg(test)]
pub fn explained() -> Vec<(&'static str, Project)> {
    (lessons().into_iter())
        .filter(|lesson| explanation(lesson.name).is_some())
        .map(|lesson| (lesson.name, (lesson.song)()))
        .collect()
}

/// The address of the Learn page named `slug`.
pub fn address(slug: &str) -> String {
    format!("{}/learn/{slug}/", crate::update::SITE)
}

/// The name of the file an example labelled `label` is exported to, beside its lesson's
/// page: its letters and digits, lower case, each run of anything else a hyphen ("slow,
/// 70 BPM" is `slow-70-bpm.ogg`).
#[cfg(test)]
pub fn example_file(label: &str) -> String {
    let mut name = String::new();
    for c in label.chars() {
        if c.is_ascii_alphanumeric() {
            name.push(c.to_ascii_lowercase());
        } else if !name.is_empty() && !name.ends_with('-') {
            name.push('-');
        }
    }
    format!("{}.ogg", name.trim_end_matches('-'))
}

impl Lesson {
    pub fn steps(&self) -> usize {
        self.steps.len()
    }

    /// The layout the dock takes while it runs, if its chapter wants one: Making sounds
    /// works in the Sound tab, which Sound design gives the most room, and Mixing in the
    /// Mixer, which Mix does.
    pub fn layout(&self) -> Option<Layout> {
        match self.chapter {
            making_sounds::CHAPTER => Some(Layout::SoundDesign),
            mixing::CHAPTER => Some(Layout::Mix),
            _ => None,
        }
    }
}

/// The chapters of `lessons`, in order, each with its lessons by their place.
pub fn chapters(lessons: &[Lesson]) -> Vec<(&'static str, Vec<usize>)> {
    let mut chapters: Vec<(&str, Vec<usize>)> = Vec::new();
    for (i, lesson) in lessons.iter().enumerate() {
        match chapters
            .iter_mut()
            .find(|(chapter, _)| *chapter == lesson.chapter)
        {
            Some((_, list)) => list.push(i),
            None => chapters.push((lesson.chapter, vec![i])),
        }
    }
    chapters
}

/// The Learn tab: the lessons by chapter, each a row with what it covers and how far you
/// got in it. Returns the lesson clicked.
pub fn learn(ui: &mut Ui, tours: &Tours) -> Option<usize> {
    let p = theme::palette(ui.visuals());
    let mut chosen = None;
    ui.add_space(8.0);
    for (chapter, list) in chapters(&tours.lessons) {
        ui.label(
            RichText::new(chapter)
                .font(theme::heading_font())
                .color(p.text),
        );
        ui.add_space(8.0);
        if let Some(i) = rows(ui, &p, tours, &list, "learn lesson", false) {
            chosen = Some(list[i]);
        }
        ui.add_space(16.0);
    }
    chosen
}

/// Rows for the lessons `list`, as the start screen's tours have, each lesson's id made
/// from `salt` and its place in the lessons. With `reveal`, a focused row scrolls into
/// view. Returns the row clicked.
pub fn rows(
    ui: &mut Ui,
    p: &theme::Palette,
    tours: &Tours,
    list: &[usize],
    salt: &str,
    reveal: bool,
) -> Option<usize> {
    let rows: Vec<_> = (list.iter())
        .map(|&i| {
            let lesson = &tours.lessons[i];
            let (done, steps) = (tours.lesson_done(i), lesson.steps());
            start::Row {
                id: Id::unique((salt, i)),
                icon: ICON_SCHOOL,
                name: lesson.name,
                about: lesson.about,
                done,
                steps,
                help: format!(
                    "{}. Starts the lesson on its own song; {done} of its {steps} steps passed \
                     so far.",
                    lesson.about
                ),
            }
        })
        .collect();
    start::course_list(ui, p, &rows, reveal)
}

#[cfg(test)]
pub mod tests {
    use synth_core::file::{project_from_bytes, project_to_bytes};
    use synth_core::song::{BAR, Note};
    use synth_core::theory::{self, Quality};

    use super::*;
    use crate::tours::Spot;

    /// A song of one Init track holding `keys` together for a bar, at 120 BPM.
    fn chord(keys: &[u8]) -> Project {
        let mut song = Project::default();
        let track = song.track_mut(0).expect("a song has a track");
        for &key in keys {
            track.add_note(Note::new(0, BAR, key));
        }
        song
    }

    /// The test lesson: a step of each kind, and a do step for what is played, on a song
    /// of one empty Init track at 90 BPM. The real lessons come in M14.
    pub fn sample() -> Lesson {
        let major = || chord(&[60, 64, 67]);
        let minor = || chord(&[60, 63, 67]);
        Lesson {
            chapter: "Sample chapter",
            name: "Major and minor",
            about: "Hear the two kinds of chord, then write one",
            song: || {
                let mut song = Project::default();
                assert!(song.set_tempo(0, 90.0));
                song
            },
            slug: "major-and-minor",
            view: View::FIRST_MUSIC,
            page: Some("https://learn.example/major-and-minor".to_owned()),
            steps: vec![
                Step {
                    heading: "Two kinds of chord",
                    text: "A chord is three or more notes played together. A major chord \
                           sounds bright, a minor one darker."
                        .to_owned(),
                    kind: Kind::Explain {
                        examples: vec![
                            Example {
                                mixed: false,
                                label: "C major",
                                song: major,
                            },
                            Example {
                                mixed: false,
                                label: "C minor",
                                song: minor,
                            },
                        ],
                    },
                },
                Step {
                    heading: "Which is minor?",
                    text: "Listen to both, then pick the darker one.".to_owned(),
                    kind: Kind::Question {
                        examples: vec![
                            Example {
                                mixed: false,
                                label: "first",
                                song: major,
                            },
                            Example {
                                mixed: false,
                                label: "second",
                                song: minor,
                            },
                        ],
                        answers: vec![
                            Answer {
                                text: "The first",
                                right: false,
                                why: "Listen again: the first is the brighter one.",
                            },
                            Answer {
                                text: "The second",
                                right: true,
                                why: "Its middle note is a semitone lower, which makes it \
                                      minor and darker.",
                            },
                        ],
                    },
                },
                Step {
                    heading: "Write C major",
                    text: "Write C, E and G at the same time in the Piano roll.".to_owned(),
                    kind: Kind::Do {
                        target: Some(Target::Spot(Spot::RollGrid)),
                        tab: Some(Tab::PianoRoll),
                        check: |now, _| {
                            let notes = now.project.tracks()[now.selected].notes();
                            let keys: Vec<u8> = notes.iter().map(|n| n.key).collect();
                            match theory::name_chord(&keys).first() {
                                Some(c) if c.root == 0 && c.quality == Quality::Major => Ok(()),
                                _ if keys.is_empty() => {
                                    Err("Click in the Piano roll to write a note.".into())
                                }
                                Some(c) => Err(format!(
                                    "Those notes make {}. Try C, E and G.",
                                    c.name(None)
                                )
                                .into()),
                                None => {
                                    Err("Those notes make no chord yet. Try C, E and G.".into())
                                }
                            }
                        },
                        done: Some("C, E and G together: that's C major."),
                        open: &[],
                    },
                },
                Step {
                    heading: "Play C major",
                    text: "Hold C, E and G down together: A, D and G on your computer \
                           keyboard."
                        .to_owned(),
                    kind: Kind::Do {
                        target: Some(Target::Spot(Spot::RollKeys)),
                        tab: Some(Tab::PianoRoll),
                        check: |now, base| {
                            let mut last = None;
                            for keys in now.heard.together(base.played()) {
                                if theory::name_chord(&keys)
                                    .first()
                                    .is_some_and(|c| c.root == 0 && c.quality == Quality::Major)
                                {
                                    return Ok(());
                                }
                                last = Some(keys);
                            }
                            let Some(keys) = last else {
                                return Err("Moves on once C, E and G sound together.".into());
                            };
                            let names: Vec<_> = (keys.iter())
                                .map(|&key| theory::spell(theory::pitch_class(key), None))
                                .collect();
                            Err(format!(
                                "Only {} sounded at once. Hold C, E and G down together.",
                                names.join(" and ")
                            )
                            .into())
                        },
                        done: None,
                        open: &[],
                    },
                },
                Step {
                    heading: "What you learnt",
                    text: "Major chords sound bright and minor ones darker, and C, E and G \
                           make C major."
                        .to_owned(),
                    kind: Kind::Recap,
                },
            ],
        }
    }

    /// The second test lesson: a do step pointing at each of the Sound tab's and the
    /// Mixer's spots tier 3 needs, its check one of [`checks`]' helpers, on a song of a
    /// Lead track, whose sound's one keyframe is harmonic 1 of three, a Bass track and a
    /// Drums track.
    pub fn sounds_and_mixes() -> Lesson {
        use super::checks::{self, CENTS, DB, HZ, PERCENT, PLAIN};
        let step = |heading, text: &str, spot, tab, check: Check| Step {
            heading,
            text: text.to_owned(),
            kind: Kind::Do {
                target: Some(Target::Spot(spot)),
                tab: Some(tab),
                check,
                done: None,
                open: &[],
            },
        };
        let (sound, mixer) = (Tab::Sound, Tab::Mixer);
        Lesson {
            chapter: "Sample chapter",
            name: "Sounds and mixes",
            about: "Every control a sound or a mix lesson points at",
            song: || {
                use synth_core::instrument::{Instrument, Sound};
                use synth_core::song::Track;
                use synth_core::wave::{Harmonics, Wave};
                let mut plain = Sound::init();
                let harmonics = Harmonics::new(vec![1.0, 0.0, 0.0], vec![0.0; 3]).unwrap();
                *plain.wave_mut(0).unwrap() = Wave::Harmonics(harmonics);
                let mut song = Project::default();
                let lead = song.track_mut(0).expect("a song has a track");
                lead.name = "Lead".to_owned();
                lead.instrument = std::sync::Arc::new(Instrument::new("Plain", plain));
                for name in ["Bass", "Drums"] {
                    song.add_track(Track::new(name, Instrument::init()));
                }
                song
            },
            slug: "sounds-and-mixes",
            view: View::FIRST_MUSIC,
            page: None,
            steps: vec![
                step(
                    "Harmonics",
                    "Drag harmonic 3's bar up.",
                    Spot::Harmonics,
                    sound,
                    |now, _| checks::sounding(checks::harmonics(now, 0)?, &[1, 3], &[2], -40.0),
                ),
                step(
                    "Keyframes",
                    "Choose Curve, then add a keyframe.",
                    Spot::Keyframes,
                    sound,
                    |now, _| {
                        checks::curve(now, 0)?;
                        if checks::sound(now).waves().len() < 2 {
                            return Err("Click + to add a second keyframe.".into());
                        }
                        Ok(())
                    },
                ),
                step(
                    "Morph",
                    "Add a point to the Morph envelope.",
                    Spot::Morph,
                    sound,
                    |now, base| {
                        if checks::sound(now).morph == checks::sound(base).morph {
                            return Err("Double-click the Morph envelope to add a point.".into());
                        }
                        Ok(())
                    },
                ),
                step(
                    "Pitch",
                    "Add a point to the Pitch envelope.",
                    Spot::PitchEnvelope,
                    sound,
                    |now, base| {
                        if checks::sound(now).pitch == checks::sound(base).pitch {
                            return Err("Double-click the Pitch envelope to add a point.".into());
                        }
                        Ok(())
                    },
                ),
                step("Noise", "Switch Noise on.", Spot::Noise, sound, |now, _| {
                    checks::noise(now).map(|_| ())
                }),
                step(
                    "Partials",
                    "Switch Partials on.",
                    Spot::Partials,
                    sound,
                    |now, _| checks::partials(now).map(|_| ()),
                ),
                step(
                    "Tone filter",
                    "Switch the Tone filter on, and turn its Cutoff down.",
                    Spot::ToneFilter,
                    sound,
                    |now, _| {
                        let cutoff = checks::filter(now)?.cutoff_hz;
                        checks::under("Cutoff", cutoff, 1_000.0, 10.0, HZ)
                    },
                ),
                step(
                    "Voice",
                    "Set Unison to 3, and turn Detune up.",
                    Spot::Voice,
                    sound,
                    |now, _| {
                        let voice = &now.instrument().expect("a track is selected").voice;
                        checks::near("Unison", f32::from(voice.unison), 3.0, 0.0, PLAIN)?;
                        checks::over("Detune", voice.detune_cents, 10.0, 0.5, CENTS)
                    },
                ),
                step(
                    "Keep it",
                    "Save it as… into My instruments.",
                    Spot::SoundName,
                    sound,
                    |now, base| checks::saved(now, base).map(|_| ()),
                ),
                step("EQ", "Cut the Bass's lows.", Spot::Eq, mixer, |now, _| {
                    let low_cut = checks::low_cut(checks::track(now, "Bass")?)?;
                    checks::over("Bass Low cut", low_cut, 150.0, 1.0, HZ)
                }),
                step(
                    "Compressor",
                    "Compress the Lead.",
                    Spot::Compressor,
                    mixer,
                    |now, _| {
                        let lead = checks::compressor(checks::track(now, "Lead")?)?;
                        checks::under("Lead's Threshold", lead.threshold_db, -30.0, 0.05, DB)
                    },
                ),
                step(
                    "Reverb",
                    "Make the room bigger.",
                    Spot::Reverb,
                    mixer,
                    |now, _| {
                        let size = now.project.returns().reverb.params.size;
                        checks::over("Reverb's Size", size, 0.8, 0.01, PERCENT)
                    },
                ),
                step("Delay", "Echo every beat.", Spot::Delay, mixer, |now, _| {
                    checks::delay_note(now, 0.25, 0.001)
                }),
                step(
                    "Master",
                    "Turn the mix down.",
                    Spot::Master,
                    mixer,
                    |now, _| {
                        let gain = now.project.master_gain_db();
                        checks::under("Master gain", gain, -3.0, 0.05, DB)
                    },
                ),
                step(
                    "Limiter",
                    "Bring the Ceiling down.",
                    Spot::Limiter,
                    mixer,
                    |now, _| {
                        let ceiling = now.project.master_bus().limiter.ceiling_db;
                        checks::under("Limiter's Ceiling", ceiling, -3.0, 0.05, DB)
                    },
                ),
                step(
                    "Faders",
                    "Turn the Bass and the Drums down.",
                    Spot::Fader,
                    mixer,
                    |now, _| {
                        for name in ["Bass", "Drums"] {
                            let gain = checks::track(now, name)?.gain_db;
                            checks::under(&format!("{name} gain"), gain, -3.0, 0.05, DB)?;
                        }
                        Ok(())
                    },
                ),
                step(
                    "Pan",
                    "Pan the Bass and the Drums right.",
                    Spot::Pan,
                    mixer,
                    |now, _| {
                        for name in ["Bass", "Drums"] {
                            let pan = checks::track(now, name)?.pan;
                            checks::over(&format!("{name} pan"), pan, 0.3, 0.01, PERCENT)?;
                        }
                        Ok(())
                    },
                ),
            ],
        }
    }

    #[test]
    fn every_question_has_one_right_answer_and_every_answer_says_why() {
        for lesson in lessons().iter().chain([&sample(), &sounds_and_mixes()]) {
            for step in &lesson.steps {
                let Kind::Question { answers, .. } = &step.kind else {
                    continue;
                };
                let at = format!("{}: {}", lesson.name, step.heading);
                assert_eq!(answers.iter().filter(|a| a.right).count(), 1, "{at}");
                for answer in answers {
                    assert!(!answer.why.is_empty(), "{at}: {}", answer.text);
                }
            }
        }
    }

    #[test]
    fn the_chapters_keep_their_lessons_in_order() {
        let lesson = |chapter| Lesson {
            chapter,
            ..sample()
        };
        let lessons = [lesson("A"), lesson("B"), lesson("A")];
        assert_eq!(chapters(&lessons), [("A", vec![0, 2]), ("B", vec![1])]);
    }

    #[test]
    fn every_lessons_songs_open_as_saved_and_its_examples_play_one_instrument() {
        let opens = |song: Project| project_from_bytes(&project_to_bytes(&song)) == Ok(song);
        for lesson in lessons().iter().chain([&sample(), &sounds_and_mixes()]) {
            assert!(opens((lesson.song)()), "{}", lesson.name);
            for step in &lesson.steps {
                let examples = match &step.kind {
                    Kind::Explain { examples } | Kind::Question { examples, .. } => examples,
                    _ => continue,
                };
                for example in examples {
                    let song = (example.song)();
                    let at = format!("{}: {}", lesson.name, example.label);
                    assert_eq!(song.tracks().len(), 1, "{at}");
                    let track = &song.tracks()[0];
                    assert!(!track.notes().is_empty(), "{at}");
                    // Every note is one its instrument plays: a kit's drum, a key in range.
                    for note in track.notes() {
                        let played = track.instrument.zones().iter().any(|z| {
                            (z.keys.0..=z.keys.1).contains(&note.key)
                                && (z.velocities.0..=z.velocities.1).contains(&note.vel)
                        });
                        assert!(played, "{at}: {note:?}");
                    }
                    assert!(opens(song), "{at}");
                }
            }
        }
    }

    /// The Learn pages' folder, `site/src/learn/`.
    fn learn_pages() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../site/src/learn")
    }

    /// Each lesson's examples to read about on its page: its explanations' (a question's
    /// would give its answer away), with the file each is exported to.
    fn page_examples(lesson: &Lesson) -> Vec<(std::path::PathBuf, &Example)> {
        let folder = learn_pages().join(lesson.slug);
        (lesson.steps.iter())
            .filter_map(|step| match &step.kind {
                Kind::Explain { examples } => Some(examples),
                _ => None,
            })
            .flatten()
            .map(|example| (folder.join(example_file(example.label)), example))
            .collect()
    }

    #[test]
    fn every_lesson_links_its_learn_page() {
        let lessons = lessons();
        let mut slugs: Vec<&str> = lessons.iter().map(|l| l.slug).collect();
        slugs.sort_unstable();
        slugs.dedup();
        assert_eq!(slugs.len(), lessons.len(), "each slug names one page");
        for lesson in &lessons {
            let slug = lesson.slug;
            let page = learn_pages().join(slug).join("index.md");
            // Chapter 4, Mixing, is let off until T17.2 writes its pages: a lesson whose
            // page isn't there links none; once written, it's held to the rest.
            if lesson.chapter == mixing::CHAPTER && !page.exists() {
                assert_eq!(lesson.page, None, "{}: no page to link yet", lesson.name);
                continue;
            }
            let text = std::fs::read_to_string(&page)
                .unwrap_or_else(|e| panic!("{}: no page at {}: {e}", lesson.name, page.display()));
            assert!(
                text.starts_with(&format!("# {}\n", lesson.name)),
                "{} names its lesson first",
                page.display()
            );
            assert_eq!(
                address(slug),
                format!("https://tinkertone.moonlitmedow.com/learn/{slug}/")
            );
            assert_eq!(lesson.page, Some(address(slug)), "the recap links its page");
            for (file, example) in page_examples(lesson) {
                assert!(
                    file.is_file(),
                    "{}: {} isn't exported to {}",
                    lesson.name,
                    example.label,
                    file.display()
                );
            }
        }
        assert_eq!(example_file("slow, 70 BPM"), "slow-70-bpm.ogg");
        assert_eq!(example_file("C4, then C5"), "c4-then-c5.ogg");
    }

    /// Writes each lesson's page examples, as Export audio… writes an OGG file, beside its
    /// page. Run twice, it writes the same bytes.
    #[test]
    #[ignore = "writes site/src/learn's examples: cargo test -p synth-app learn_examples -- --ignored"]
    fn learn_examples_export_beside_their_pages() {
        use std::sync::atomic::AtomicU32;

        use crate::export::{self, Format};

        for lesson in lessons().iter().filter(|lesson| lesson.page.is_some()) {
            for (file, example) in page_examples(lesson) {
                let out = std::io::BufWriter::new(std::fs::File::create(&file).unwrap());
                export::render(&(example.song)(), out, Format::Ogg, &AtomicU32::new(0))
                    .unwrap_or_else(|e| panic!("{}: {e}", file.display()));
            }
        }
    }
}
