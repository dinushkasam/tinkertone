//! Playing notes from the computer keyboard, in Ableton's layout: A W S E D F T G Y H U J K
//! play C up to the next C, Z and X shift the octave. Keys are matched by position, so the
//! layout works on any keyboard language.

use eframe::egui::{Event, Key};
use synth_core::engine::MidiEvent;

/// The note keys and their semitones above C.
const NOTE_KEYS: [(Key, u8); 13] = [
    (Key::A, 0),
    (Key::W, 1),
    (Key::S, 2),
    (Key::E, 3),
    (Key::D, 4),
    (Key::F, 5),
    (Key::T, 6),
    (Key::G, 7),
    (Key::Y, 8),
    (Key::H, 9),
    (Key::U, 10),
    (Key::J, 11),
    (Key::K, 12),
];
/// The keys that shift the octave down and up.
const OCTAVE_DOWN: Key = Key::Z;
const OCTAVE_UP: Key = Key::X;
/// Octaves run from 0 (A plays C0, MIDI 12) to this one, where K plays C9 (MIDI 120).
const HIGHEST_OCTAVE: u8 = 8;

/// Whether the piano plays or shifts the octave with `key` (its position on a QWERTY
/// keyboard), when pressed without Ctrl or Alt; the registry's tests keep shortcuts off
/// these keys.
pub fn takes(key: Key) -> bool {
    key == OCTAVE_DOWN || key == OCTAVE_UP || NOTE_KEYS.iter().any(|&(k, _)| k == key)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteEvent {
    On(u8),
    Off(u8),
}

pub struct KeyboardPiano {
    /// Octave of the A key's C (C4 = MIDI 60 in octave 4).
    octave: u8,
    /// Note keys that are down, with the MIDI note each one plays. After an octave change
    /// two keys can play the same note; it sounds once and ends with the last key.
    held: Vec<(Key, u8)>,
}

impl Default for KeyboardPiano {
    fn default() -> Self {
        Self {
            octave: 4,
            held: Vec::new(),
        }
    }
}

impl KeyboardPiano {
    pub fn octave(&self) -> u8 {
        self.octave
    }

    /// Turns one input event into note events. Presses count only when `typing` is false
    /// (no text field has focus); releases always count, so no note gets stuck.
    pub fn handle(&mut self, event: &Event, typing: bool, notes: &mut Vec<NoteEvent>) {
        match event {
            Event::Key {
                key,
                physical_key,
                pressed,
                repeat,
                modifiers,
            } => {
                if *repeat {
                    return;
                }
                let key = physical_key.unwrap_or(*key);
                if !*pressed {
                    if let Some(i) = self.held.iter().position(|&(k, _)| k == key) {
                        let note = self.held.swap_remove(i).1;
                        if !self.is_sounding(note) {
                            notes.push(NoteEvent::Off(note));
                        }
                    }
                    return;
                }
                if typing || modifiers.command || modifiers.ctrl || modifiers.alt {
                    return;
                }
                match key {
                    OCTAVE_DOWN => self.octave = self.octave.saturating_sub(1),
                    OCTAVE_UP => self.octave = (self.octave + 1).min(HIGHEST_OCTAVE),
                    _ => {
                        let Some(&(_, semitone)) = NOTE_KEYS.iter().find(|&&(k, _)| k == key)
                        else {
                            return;
                        };
                        if self.held.iter().any(|&(k, _)| k == key) {
                            return;
                        }
                        let note = 12 * (self.octave + 1) + semitone;
                        if !self.is_sounding(note) {
                            notes.push(NoteEvent::On(note));
                        }
                        self.held.push((key, note));
                    }
                }
            }
            // No key-up events arrive while the window is unfocused.
            Event::WindowFocused(false) => {
                let mut held = std::mem::take(&mut self.held);
                held.sort_unstable_by_key(|&(_, note)| note);
                held.dedup_by_key(|&mut (_, note)| note);
                notes.extend(held.into_iter().map(|(_, note)| NoteEvent::Off(note)));
            }
            _ => {}
        }
    }

    /// Whether a held key already plays `note`.
    fn is_sounding(&self, note: u8) -> bool {
        self.held.iter().any(|&(_, n)| n == note)
    }
}

/// Audition notes held from the app's inputs (the computer keyboard, the key strips): a
/// note sounds once while any of them holds it, and stops when the last one lets go. The
/// keys MIDI keyboards hold light up too, but the engine hears those from the keyboards
/// themselves and lets go of each input's notes apart, so a key held on both sounds
/// until both let go.
pub struct NoteHolds {
    holders: [u8; 128],
    /// The keys MIDI keyboards hold (bit `k` for key `k`).
    midi: u128,
}

impl Default for NoteHolds {
    fn default() -> Self {
        Self {
            holders: [0; 128],
            midi: 0,
        }
    }
}

impl NoteHolds {
    /// Counts `event` from one of the app's inputs; returns it if the engine must hear it:
    /// a note's first press or its last release.
    pub fn apply(&mut self, event: NoteEvent) -> Option<NoteEvent> {
        match event {
            NoteEvent::On(key) => {
                let count = self.holders.get_mut(usize::from(key))?;
                *count = count.saturating_add(1);
                (*count == 1).then_some(event)
            }
            NoteEvent::Off(key) => {
                let count = self.holders.get_mut(usize::from(key))?;
                if *count == 0 {
                    return None;
                }
                *count -= 1;
                (*count == 0).then_some(event)
            }
        }
    }

    /// Takes note of a MIDI keyboard's key going down or up, for the lights alone.
    pub fn midi(&mut self, event: MidiEvent) {
        match event {
            MidiEvent::NoteOn { key, .. } => self.midi |= key_bit(key),
            MidiEvent::NoteOff { key } => self.midi &= !key_bit(key),
            MidiEvent::Pedal(_) => {}
        }
    }

    /// Whether any input holds `key`, a MIDI keyboard included.
    pub fn is_held(&self, key: u8) -> bool {
        self.holders.get(usize::from(key)).is_some_and(|&n| n > 0) || self.midi & key_bit(key) != 0
    }
}

/// Key `key`'s bit in a set of keys; none for a key past MIDI's 127.
fn key_bit(key: u8) -> u128 {
    1_u128.checked_shl(u32::from(key)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use eframe::egui::Modifiers;

    use super::*;

    fn key(key: Key, pressed: bool) -> Event {
        Event::Key {
            key,
            physical_key: Some(key),
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        }
    }

    fn play(piano: &mut KeyboardPiano, events: &[Event]) -> Vec<NoteEvent> {
        let mut notes = Vec::new();
        for event in events {
            piano.handle(event, false, &mut notes);
        }
        notes
    }

    #[test]
    fn a_note_held_from_two_inputs_sounds_once_and_stops_with_the_last() {
        let mut holds = NoteHolds::default();
        // A on the keyboard, then C4 on the key strip.
        assert_eq!(holds.apply(NoteEvent::On(60)), Some(NoteEvent::On(60)));
        assert_eq!(holds.apply(NoteEvent::On(60)), None);
        // The strip lets go first: A still holds the note.
        assert_eq!(holds.apply(NoteEvent::Off(60)), None);
        assert_eq!(holds.apply(NoteEvent::Off(60)), Some(NoteEvent::Off(60)));
        // A release of a note nothing holds is dropped.
        assert_eq!(holds.apply(NoteEvent::Off(60)), None);
    }

    #[test]
    fn a_midi_keyboards_key_lights_up_but_leaves_the_apps_notes_to_the_app() {
        let mut holds = NoteHolds::default();
        holds.midi(MidiEvent::NoteOn { key: 60, vel: 1.0 });
        assert!(holds.is_held(60));
        // The computer keyboard strikes it too, and the engine hears it, and its release.
        assert_eq!(holds.apply(NoteEvent::On(60)), Some(NoteEvent::On(60)));
        holds.midi(MidiEvent::NoteOff { key: 60 });
        assert!(holds.is_held(60), "the computer keyboard holds it");
        assert_eq!(holds.apply(NoteEvent::Off(60)), Some(NoteEvent::Off(60)));
        assert!(!holds.is_held(60));
    }

    #[test]
    fn a_plays_c4_and_k_the_c_above() {
        let mut piano = KeyboardPiano::default();
        let notes = play(
            &mut piano,
            &[key(Key::A, true), key(Key::K, true), key(Key::A, false)],
        );
        assert_eq!(
            notes,
            [NoteEvent::On(60), NoteEvent::On(72), NoteEvent::Off(60)]
        );
    }

    #[test]
    fn a_note_ends_as_it_started_even_after_an_octave_change() {
        let mut piano = KeyboardPiano::default();
        let notes = play(
            &mut piano,
            &[
                key(Key::A, true),
                key(Key::X, true),
                key(Key::A, false),
                key(Key::A, true),
            ],
        );
        assert_eq!(
            notes,
            [NoteEvent::On(60), NoteEvent::Off(60), NoteEvent::On(72)]
        );
    }

    #[test]
    fn two_keys_on_one_note_sound_it_once_and_the_last_release_ends_it() {
        let mut piano = KeyboardPiano::default();
        // K plays C5 in octave 4; one octave up, A plays C5 too.
        let notes = play(
            &mut piano,
            &[
                key(Key::K, true),
                key(Key::X, true),
                key(Key::A, true),
                key(Key::A, false),
            ],
        );
        assert_eq!(notes, [NoteEvent::On(72)]);
        assert_eq!(
            play(&mut piano, &[key(Key::K, false)]),
            [NoteEvent::Off(72)]
        );
    }

    #[test]
    fn octaves_stop_at_c0_and_c8() {
        let mut piano = KeyboardPiano::default();
        play(&mut piano, &vec![key(Key::Z, true); 9]);
        assert_eq!(piano.octave(), 0);
        play(&mut piano, &vec![key(Key::X, true); 12]);
        assert_eq!(piano.octave(), 8);
        assert_eq!(play(&mut piano, &[key(Key::K, true)]), [NoteEvent::On(120)]);
    }

    #[test]
    fn typing_and_repeats_start_no_notes_but_releases_still_end_them() {
        let mut piano = KeyboardPiano::default();
        let mut notes = Vec::new();
        piano.handle(&key(Key::A, true), false, &mut notes);
        piano.handle(&key(Key::S, true), true, &mut notes);
        let repeat = Event::Key {
            key: Key::D,
            physical_key: Some(Key::D),
            pressed: true,
            repeat: true,
            modifiers: Modifiers::NONE,
        };
        piano.handle(&repeat, false, &mut notes);
        piano.handle(&key(Key::A, false), true, &mut notes);
        assert_eq!(notes, [NoteEvent::On(60), NoteEvent::Off(60)]);
    }

    #[test]
    fn losing_focus_releases_every_held_note() {
        let mut piano = KeyboardPiano::default();
        let mut notes = play(&mut piano, &[key(Key::A, true), key(Key::D, true)]);
        piano.handle(&Event::WindowFocused(false), false, &mut notes);
        assert_eq!(notes[2..], [NoteEvent::Off(60), NoteEvent::Off(64)]);
        assert!(play(&mut piano, &[key(Key::A, false)]).is_empty());
    }
}
