//! Explain this song (beta design §6.7): the demo songs' explanations, written by hand and
//! kept beside each demo in `examples/<demo>.explain.json`, and how Arrange shows them: the
//! sections over the ruler, the chords bar by bar under it, each track's role beside its
//! name, and a card about the section under the playhead or picked.
//!
//! A file holds `roles`, each track's by its name, and `sections` in order, each with its
//! `name`, its card's text (`about`) and its `bars`, one string per bar: the bar's chords,
//! which share it equally ("D A Bm F#m" is a chord a beat in 4/4), each as the theory core
//! names what sounds there, or `-` for no chord. The notes outside a chord that sound with
//! it, such as passing notes, a drone or a note ringing on over the bar line, follow it in
//! brackets, "F(E)"; only the test reads them, to account for every note. A bar left empty,
//! `""`, shows no chord at all: a lesson's song whose chords the lesson has you change.
//!
//! The card also names the section's key from the song's scales (v0.5 design §4): "Key: D
//! major", or where a scale change falls inside it, "Keys: C major, D major from bar 9".

use std::collections::BTreeMap;
use std::ops::Range;

use eframe::egui::{
    Align, Align2, FontId, Frame, Id, Layout, Painter, Rect, RichText, Role as AccessRole,
    ScrollArea, Sense, Stroke, Ui, WidgetInfo, pos2, vec2,
};
use serde::Deserialize;
use synth_core::meter::Meter;
use synth_core::scales::Scales;
use synth_core::theory;

use crate::actions;
use crate::theme;
use crate::widgets::POINTER_ONLY;
use crate::widgets::arrange::ArrangeView;
use crate::widgets::timeline::TimeAxis;

/// What the card's Hide button says it does.
const HIDE_HELP: &str = "Hides the song's explanation. View → Song explanation shows it again.";
/// What the card's tooltip says it is.
const CARD_HELP: &str = "What goes on in this section. Click a section above the ruler to read \
                         another; while the song plays, the card follows it.";
const SECTION_HELP: &str = "Shows what goes on in this section";
/// How to read the chords' row, for the status bar while the pointer is over it.
const CHORDS_HINT: &str = "N.C.: no chord, fewer than three different notes · a chord with … \
                           has more after it in its bar than fit: zoom in with Ctrl+wheel";
/// What a bar with no chord shows.
const NO_CHORD: &str = "N.C.";

/// What a track does in the song.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Melody,
    Harmony,
    Bass,
    Rhythm,
}

impl Role {
    fn name(self) -> &'static str {
        match self {
            Role::Melody => "melody",
            Role::Harmony => "harmony",
            Role::Bass => "bass",
            Role::Rhythm => "rhythm",
        }
    }

    /// The role explained, for its tooltip.
    fn meaning(self) -> &'static str {
        match self {
            Role::Melody => "Melody: the tune, the part you would hum.",
            Role::Harmony => "Harmony: the chords, notes sounding together under the tune.",
            Role::Bass => "Bass: the lowest part, which the chords stand on.",
            Role::Rhythm => "Rhythm: the beat, from drums and other sounds without a set note.",
        }
    }
}

/// A demo song's explanation, as its file holds it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Explanation {
    roles: BTreeMap<String, Vec<Role>>,
    sections: Vec<Section>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Section {
    name: String,
    bars: Vec<String>,
    about: String,
}

impl Explanation {
    /// Section `i`'s bars, counted from 0: its first to past its last.
    fn bars(&self, i: usize) -> Range<u32> {
        let len = |s: &Section| s.bars.len() as u32;
        let first = self.sections[..i].iter().map(len).sum();
        first..first + len(&self.sections[i])
    }

    /// The section bar `bar` (counted from 0) is in, if any.
    pub fn section_at(&self, bar: u32) -> Option<usize> {
        (0..self.sections.len()).find(|&i| self.bars(i).contains(&bar))
    }

    /// Section `i`'s name and its bars in words: "Verse, bars 9–16".
    fn title(&self, i: usize) -> String {
        let bars = self.bars(i);
        match bars.len() {
            1 => format!("{}, bar {}", self.sections[i].name, bars.end),
            _ => format!(
                "{}, bars {}–{}",
                self.sections[i].name,
                bars.start + 1,
                bars.end
            ),
        }
    }

    /// Section `i`'s keys in words, from the song's `scales`: the scale at its first bar,
    /// then each change inside it with its bar; none while it has no scale.
    fn keys(&self, i: usize, scales: &Scales) -> Option<String> {
        let bars = self.bars(i);
        let inside = scales
            .changes()
            .filter(|c| bars.start < c.bar && c.bar < bars.end);
        let changes: Vec<_> = std::iter::once(scales.at_bar(bars.start))
            .chain(inside)
            .collect();
        if changes.iter().all(|c| c.scale.is_none()) {
            return None;
        }
        let named: Vec<String> = (changes.iter().enumerate())
            .map(|(n, c)| {
                let key = c.scale.map_or("no scale".to_owned(), theory::key_name);
                match n {
                    0 => key,
                    _ => format!("{key} from bar {}", c.bar + 1),
                }
            })
            .collect();
        let label = if named.len() == 1 { "Key" } else { "Keys" };
        Some(format!("{label}: {}", named.join(", ")))
    }

    /// Track `name`'s roles as its header shows them, "Harmony, melody", if it has any.
    pub fn roles_shown(&self, name: &str) -> Option<String> {
        let roles = self.roles.get(name).filter(|r| !r.is_empty())?;
        let names: Vec<&str> = roles.iter().map(|r| r.name()).collect();
        let shown = names.join(", ");
        Some(shown[..1].to_uppercase() + &shown[1..])
    }
}

/// A bar's chords as written: each one, `None` for no chord, with the notes outside it
/// that sound with it.
fn spans(bar: &str) -> impl Iterator<Item = (Option<&str>, &str)> {
    bar.split_whitespace().map(|span| {
        let (chord, others) = match span.split_once('(') {
            Some((chord, others)) => (chord, others.trim_end_matches(')')),
            None => (span, ""),
        };
        ((chord != "-").then_some(chord), others)
    })
}

/// The ticks of each of bar `bar`'s `count` equal parts, and the bar's end, if it has one.
fn parts(meter: &Meter, bar: u32, count: usize) -> Option<Vec<f64>> {
    let (start, end) = (meter.bar_tick(bar)?, meter.bar_tick(bar + 1)?);
    let length = f64::from(end - start) / count as f64;
    Some(
        (0..=count)
            .map(|i| f64::from(start) + length * i as f64)
            .collect(),
    )
}

/// The card about section `shown`, filling `ui`: its name and bars, then what goes on in it
/// and its chords, scrolling if they are long, with a Hide button. Tab reaches it and a
/// screen reader reads it whole. Returns whether Hide was clicked.
pub fn card(ui: &mut Ui, explanation: &Explanation, shown: usize, scales: &Scales) -> bool {
    let p = theme::palette(ui.visuals());
    let shown = shown.min(explanation.sections.len() - 1);
    let section = &explanation.sections[shown];
    let title = explanation.title(shown);
    let bars: Vec<String> = (section.bars.iter())
        .map(|bar| {
            let chords: Vec<&str> = spans(bar).map(|(c, _)| c.unwrap_or("no chord")).collect();
            chords.join(" ")
        })
        .collect();
    let chords = (section
        .bars
        .iter()
        .any(|bar| spans(bar).any(|(c, _)| c.is_some())))
    .then(|| format!("Chords, bar by bar: {}", bars.join(" · ")));
    let keys = explanation.keys(shown, scales);
    let mut hide = false;
    let frame = Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(theme::PANEL_RADIUS)
        .inner_margin(12);
    // A full stop after the keys, so a screen reader pauses before the chords.
    let keys_spoken = keys.as_ref().map(|k| format!("{k}."));
    let parts = [Some(&section.about), keys_spoken.as_ref(), chords.as_ref()];
    let parts: Vec<&str> = parts.into_iter().flatten().map(String::as_str).collect();
    let spoken = format!("{title}. {}", parts.join(" "));
    frame.show(ui, |ui| {
        ui.set_min_size(ui.available_size());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&title)
                    .font(theme::heading_font())
                    .color(p.text),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                hide = ui.button("Hide").on_hover_text(HIDE_HELP).clicked();
            });
        });
        let scroll = ScrollArea::vertical().id_salt(("explanation card", shown));
        let text = scroll.auto_shrink(false).show(ui, |ui| {
            ui.label(&section.about);
            if let Some(keys) = &keys {
                ui.add_space(4.0);
                ui.label(RichText::new(keys).color(p.muted));
            }
            if let Some(chords) = &chords {
                ui.add_space(4.0);
                ui.label(RichText::new(chords).color(p.muted));
            }
        });
        // The text, over its labels: Tab reaches it and a screen reader reads the card.
        let id = ui.make_persistent_id("explanation card");
        let response = ui.interact(text.inner_rect, id, Sense::focusable_noninteractive());
        response.widget_info(|| WidgetInfo::labeled(AccessRole::Note, true, spoken.trim_end()));
        response.on_hover_text(CARD_HELP);
    });
    hide
}

/// The sections as named blocks along `row`, over the ruler, the card's highlighted. Each
/// is a button: a click, or the keyboard reaching it, shows its card, and the keyboard
/// brings it into sight.
pub fn sections(
    ui: &Ui,
    row: Rect,
    axis: &TimeAxis,
    meter: &Meter,
    explanation: &Explanation,
    view: &mut ArrangeView,
    id: Id,
) {
    let p = theme::palette(ui.visuals());
    let painter = ui.painter_at(row);
    let font = theme::number_font();
    for i in 0..explanation.sections.len() {
        let bars = explanation.bars(i);
        let (Some(start), Some(end)) = (meter.bar_tick(bars.start), meter.bar_tick(bars.end))
        else {
            continue;
        };
        // The part in sight: a section out of sight still takes the keyboard, from the edge.
        let (left, right) = (axis.x(f64::from(start)), axis.x(f64::from(end)));
        let x = |x: f32| x.clamp(row.left(), row.right());
        let block = Rect::from_x_y_ranges(
            x(left + 1.0)..=x(right - 1.0),
            row.shrink2(vec2(0.0, 2.0)).y_range(),
        );
        let title = explanation.title(i);
        let response = ui
            .interact(block, id.with(("section", i)), Sense::click())
            .on_hover_text(SECTION_HELP);
        response.widget_info(|| WidgetInfo::labeled(AccessRole::Button, true, &title));
        if response.clicked() || response.gained_focus() {
            view.section = i;
        }
        if response.gained_focus() && (left < row.left() || right > row.right()) {
            view.left = f64::from(start);
        }
        if block.width() <= 0.0 {
            continue;
        }
        let fill = if i == view.section {
            theme::mix(p.raised, p.accent, theme::ON_ACCENT)
        } else {
            p.raised
        };
        painter.rect_filled(block, theme::CHIP_RADIUS, fill);
        let name = explanation.sections[i].name.clone();
        let text = painter.layout_no_wrap(name, font.clone(), p.text);
        if text.size().x + 10.0 <= block.width() {
            let at = pos2(block.left() + 6.0, row.center().y - text.size().y / 2.0);
            painter.galley(at, text, p.text);
        }
    }
}

/// What a bar's part of the chords' row shows, each text with the part it starts at: every
/// chord (N.C. for none) from where it starts, if each fits its part; else the first one
/// followed by "…", or "…" alone, whichever fits the bar first. A bar of nothing but no
/// chord shows N.C. once. `fits(text, parts)` says whether `text` fits that many parts.
fn bar_labels(chords: &[Option<&str>], fits: impl Fn(&str, usize) -> bool) -> Vec<(usize, String)> {
    let label = |chord: Option<&str>| chord.unwrap_or(NO_CHORD).to_owned();
    if chords.iter().all(Option::is_none) {
        return fits(NO_CHORD, chords.len())
            .then(|| (0, label(None)))
            .into_iter()
            .collect();
    }
    if chords.iter().all(|&c| fits(&label(c), 1)) {
        return chords
            .iter()
            .enumerate()
            .map(|(i, &c)| (i, label(c)))
            .collect();
    }
    // A lone chord too long shows "…" alone: "Am…" would say more follow it.
    let more = (chords.len() > 1).then(|| format!("{}…", label(chords[0])));
    (more.into_iter().chain(["…".to_owned()]))
        .find(|text| fits(text, chords.len()))
        .map(|text| (0, text))
        .into_iter()
        .collect()
}

/// The chords along `row`, under the ruler, each from where it starts (see [`bar_labels`]),
/// N.C. muted. The pointer over it gets [`CHORDS_HINT`] in the status bar.
pub fn chords(
    ui: &Ui,
    painter: &Painter,
    row: Rect,
    axis: &TimeAxis,
    meter: &Meter,
    explanation: &Explanation,
    id: Id,
) {
    let p = theme::palette(ui.visuals());
    let painter = painter.with_clip_rect(row.intersect(painter.clip_rect()));
    let font = theme::number_font();
    let bars = explanation.sections.iter().flat_map(|s| &s.bars);
    for (bar, written) in (0..).zip(bars) {
        let chords: Vec<Option<&str>> = spans(written).map(|(c, _)| c).collect();
        if chords.is_empty() {
            continue;
        }
        let Some(ticks) = parts(meter, bar, chords.len()) else {
            break;
        };
        let part = axis.x(ticks[1]) - axis.x(ticks[0]);
        let width = |text: &str| painter.layout_no_wrap(text.to_owned(), font.clone(), p.text);
        let fits = |text: &str, parts: usize| width(text).size().x + 6.0 <= part * parts as f32;
        for (i, text) in bar_labels(&chords, fits) {
            let colour = if text == NO_CHORD { p.muted } else { p.text };
            let galley = painter.layout_no_wrap(text, font.clone(), colour);
            let at = pos2(
                axis.x(ticks[i]) + 3.0,
                row.center().y - galley.size().y / 2.0,
            );
            painter.galley(at, galley, colour);
        }
    }
    painter.hline(row.x_range(), row.bottom(), Stroke::new(1.0, p.border));
    let response = ui.interact(row, id.with("chords"), POINTER_ONLY);
    response.widget_info(|| WidgetInfo::labeled(AccessRole::Canvas, true, "Chords"));
    actions::status_hint(&response, CHORDS_HINT);
}

/// Track `name`'s roles in `rect`, in its header, muted: "Harmony, melody". Tab reaches
/// them, and their tooltip says what each role means.
pub fn role(ui: &Ui, painter: &Painter, rect: Rect, id: Id, name: &str, explanation: &Explanation) {
    let (Some(shown), Some(roles)) = (explanation.roles_shown(name), explanation.roles.get(name))
    else {
        return;
    };
    let names: Vec<&str> = roles.iter().map(|r| r.name()).collect();
    let meanings: Vec<&str> = roles.iter().map(|r| r.meaning()).collect();
    let p = theme::palette(ui.visuals());
    let font = FontId::proportional(theme::SMALL_SIZE);
    let text = painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        shown,
        font,
        p.muted,
    );
    let spoken = format!("{name}: {}", names.join(" and "));
    let response = ui
        .interact(text.intersect(rect), id, Sense::focusable_noninteractive())
        .on_hover_text(meanings.join("\n"));
    response.widget_info(|| WidgetInfo::labeled(AccessRole::Label, true, &spoken));
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use synth_core::song::{BAR, PITCH_CLASSES, Project, Scale, ScaleKind};
    use synth_core::theory::{self, Chord, Quality};

    use super::*;
    use crate::start;

    /// The pitch class of note name `name`: a letter, then any sharps or flats.
    fn pitch_class(name: &str) -> u8 {
        let letter = name.chars().next().unwrap();
        let natural = [0, 2, 4, 5, 7, 9, 11]["CDEFGAB".find(letter).unwrap()];
        let shift = name[1..].chars().map(|c| match c {
            '#' => 1,
            'b' => -1,
            _ => panic!("{name}"),
        });
        (natural + 12 + shift.sum::<i32>()).rem_euclid(12) as u8
    }

    #[test]
    fn a_bar_shows_its_chords_or_says_some_are_left_out_or_that_it_has_none() {
        // Each text with its part, where a text fits if it has no more characters than
        // `room` a part.
        let shown = |chords: &[Option<&str>], room: usize| -> Vec<String> {
            let fits = |text: &str, parts: usize| text.chars().count() <= room * parts;
            let labels = bar_labels(chords, fits).into_iter();
            labels.map(|(i, text)| format!("{i} {text}")).collect()
        };
        let canon = [Some("D"), Some("A"), Some("Bm"), Some("F#m")];
        assert_eq!(shown(&canon, 3), ["0 D", "1 A", "2 Bm", "3 F#m"]);
        assert_eq!(shown(&canon, 2), ["0 D…"]);
        assert!(shown(&canon, 0).is_empty());
        assert_eq!(shown(&[Some("Am"), None], 4), ["0 Am", "1 N.C."]);
        assert_eq!(shown(&[None; 4], 1), ["0 N.C."]);
        assert_eq!(shown(&[None], 4), ["0 N.C."]);
        assert_eq!(shown(&[Some("Cm7b5")], 2), ["0 …"]);
    }

    #[test]
    fn the_card_names_each_sections_keys_from_the_songs_scales() {
        let explanation: Explanation = serde_json::from_value(serde_json::json!({
            "roles": {},
            "sections": [
                {"name": "Verse", "bars": ["", "", "", ""], "about": ""},
                {"name": "Chorus", "bars": ["", "", "", ""], "about": ""},
                {"name": "Ending", "bars": [""], "about": ""},
            ],
        }))
        .unwrap();
        let mut song = Project::default();
        assert!(song.set_length(9 * BAR));
        let keys = |song: &Project| -> Vec<Option<String>> {
            (0..3).map(|i| explanation.keys(i, song.scales())).collect()
        };
        assert_eq!(keys(&song), [None, None, None], "no scale");
        // C major, then D major from the chorus's third bar, then no scale for the ending.
        let c_major = Scale {
            root: 0,
            kind: ScaleKind::Major,
        };
        assert!(song.set_scale(0, Some(c_major)));
        assert!(song.set_scale(6, Some(Scale { root: 2, ..c_major })));
        assert!(song.set_scale(8, None));
        let key = |k: &str| Some(k.to_owned());
        assert_eq!(
            keys(&song),
            [
                key("Key: C major"),
                key("Keys: C major, D major from bar 7"),
                None
            ]
        );
    }

    #[test]
    fn note_names_read_back_as_the_theory_core_spells_them() {
        for pc in 0..12 {
            assert_eq!(pitch_class(PITCH_CLASSES[usize::from(pc)]), pc);
        }
        assert_eq!(pitch_class("E#"), 5);
        assert_eq!(pitch_class("Cb"), 11);
    }

    /// The chord the theory core names `name` in `key`, read back through every chord.
    fn chord_named(name: &str, key: Option<Scale>) -> Option<Chord> {
        let chords = (0..12).flat_map(|root| {
            Quality::ALL.into_iter().flat_map(move |quality| {
                let tones = quality.intervals().len() as u8;
                (0..tones).map(move |inversion| Chord {
                    root,
                    quality,
                    inversion,
                })
            })
        });
        chords.into_iter().find(|c| c.name(key) == name)
    }

    /// Each written chord is the theory core's name for its notes in what its part of its
    /// bar plays, drums left out: every one of its tones sounds there, and the notes written
    /// beside it are exactly the others sounding, so they can't choose the chord. "-" has
    /// nothing beside it, and all that sounds there is no chord to the theory core. The
    /// lowest of its notes sounding as the chord starts is its bass, as a bass on the beat
    /// is heard: a bass line rocking down to the fifth later in the bar (The Lantern Road's
    /// C3 G2) doesn't turn C into C/G, so lower notes count an octave or more up.
    #[test]
    fn every_written_chord_is_the_theory_cores_name_for_what_sounds_in_its_bar() {
        let demos = start::demos().map(|(name, project)| (name, project.clone()));
        for (name, project) in demos.chain(crate::lessons::explained()) {
            let project = &project;
            let explanation = start::explanation(name).unwrap();
            let meter = project.meter();
            let bars: usize = explanation.sections.iter().map(|s| s.bars.len()).sum();
            assert_eq!(bars as u32, meter.bar(project.length()), "{name}: its bars");
            let tracks: Vec<&str> = project.tracks().iter().map(|t| t.name.as_str()).collect();
            for track in explanation.roles.keys() {
                assert!(tracks.contains(&track.as_str()), "{name}: {track}");
            }
            let written = explanation.sections.iter().flat_map(|s| &s.bars);
            for (bar, written) in (0..).zip(written) {
                // Spelt in the key guessed between the scale changes either side.
                let key = theory::song_key(project, bar).map(|k| k.scale);
                let spans: Vec<_> = spans(written).collect();
                let ticks = parts(meter, bar, spans.len()).unwrap();
                for ((chord, others), part) in spans.iter().zip(ticks.windows(2)) {
                    let at = format!("{name}, bar {}: {written}", bar + 1);
                    let others: BTreeSet<u8> = others
                        .split(',')
                        .filter(|o| !o.is_empty())
                        .map(pitch_class)
                        .collect();
                    let heard = sounding(project, part[0], part[1]);
                    let Some(chord) = chord else {
                        assert!(others.is_empty(), "{at}: no chord has nothing beside it");
                        assert!(theory::name_chord(&heard).is_empty(), "{at}");
                        continue;
                    };
                    let written = chord_named(chord, key).unwrap_or_else(|| panic!("{at}"));
                    let tones: BTreeSet<u8> = written.tones().collect();
                    let outside: BTreeSet<u8> = heard
                        .iter()
                        .map(|k| k % 12)
                        .filter(|pc| !tones.contains(pc))
                        .collect();
                    assert_eq!(others, outside, "{at}: the notes outside the chord");
                    let keys: Vec<u8> = (heard.into_iter())
                        .filter(|k| tones.contains(&(k % 12)))
                        .collect();
                    let on_the_beat = sounding(project, part[0], part[0] + 1.0);
                    let bass = (on_the_beat.into_iter())
                        .filter(|k| tones.contains(&(k % 12)))
                        .min()
                        .unwrap_or(0);
                    let keys: Vec<u8> = (keys.into_iter())
                        .map(|k| k + (bass.saturating_sub(k)).div_ceil(12) * 12)
                        .collect();
                    let named = theory::name_chord(&keys).first().map(|c| c.name(key));
                    assert_eq!(named.as_deref(), Some(*chord), "{at}");
                }
            }
        }
    }

    /// The keys of `project`'s notes that sound at their pitch between ticks `from` and
    /// `to`.
    fn sounding(project: &Project, from: f64, to: f64) -> Vec<u8> {
        let mut keys = Vec::new();
        for track in project.tracks() {
            for note in track.notes() {
                let (start, end) = (f64::from(note.start), f64::from(note.start + note.len));
                if start < to && end > from && theory::is_pitched(&track.instrument, note) {
                    keys.push(note.key);
                }
            }
        }
        keys
    }
}
