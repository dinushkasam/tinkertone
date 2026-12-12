//! MIDI keyboards (MVP design §4.5), through ALSA with `midir`. Each message a device
//! sends goes straight into the engine's MIDI queue, so playing doesn't wait for a UI
//! frame, and a copy goes to the UI to light the keys. During a tour or lesson step that
//! plays no notes, keys pressed are held back. Devices may come and go: the list is read
//! again every second, and the devices chosen open and close with it.

use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use eframe::egui::Context;
use parking_lot::Mutex;
use rtrb::Producer;
use serde::{Deserialize, Serialize};
use synth_core::engine::MidiEvent;

/// How often the devices are listed again, to find those plugged in or out.
const RELIST: Duration = Duration::from_secs(1);
/// Our name to ALSA.
const CLIENT_NAME: &str = "TinkerTone";

/// The MIDI devices to play from (MVP design §2.14).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MidiInput {
    /// Every device there is, as they come and go, but ALSA's Midi Through.
    #[default]
    All,
    /// None.
    Off,
    /// The device of this name, whenever it is there.
    Device(String),
}

impl MidiInput {
    /// Whether to play from device `name`.
    fn takes(&self, name: &str) -> bool {
        match self {
            MidiInput::All => !name.starts_with("Midi Through:"),
            MidiInput::Off => false,
            MidiInput::Device(chosen) => chosen == name,
        }
    }
}

/// An open device; dropping it closes it.
pub type Connection = Box<dyn Any>;

/// Called with each message an open device sends, on the device's own thread.
pub type OnMessage = Box<dyn FnMut(&[u8]) + Send>;

/// How the devices are found and opened: through ALSA, or in tests, as the test says.
/// A port is known by its full name, which tells two devices of one name apart (ALSA's
/// ends in their client and port numbers); its stable name is what Settings show and keep.
#[derive(Clone, Copy)]
pub struct Ports {
    /// The input ports there are, by full name.
    pub list: fn() -> Vec<String>,
    /// Opens the port of full name `port`, calling back with each message it sends until
    /// the connection drops; none if it can't be opened.
    pub open: fn(&str, OnMessage) -> Option<Connection>,
}

impl Ports {
    /// The system's devices, through ALSA's sequencer.
    pub const SYSTEM: Ports = Ports {
        list: system_list,
        open: system_open,
    };
}

/// What a device holds down: its keys (bit `k` for key `k`) and the sustain pedal, so they
/// can be let go of when it closes.
#[derive(Clone, Copy, Debug, Default)]
struct Held {
    keys: u128,
    pedal: bool,
}

impl Held {
    fn apply(&mut self, event: MidiEvent) {
        match event {
            MidiEvent::NoteOn { key, .. } => self.keys |= 1 << key,
            MidiEvent::NoteOff { key } => self.keys &= !(1 << key),
            MidiEvent::Pedal(down) => self.pedal = down,
        }
    }

    /// The events that let go of all of it: each key, then the pedal.
    fn releases(self) -> impl Iterator<Item = MidiEvent> {
        (0..=127_u8)
            .filter(move |&key| self.keys & (1 << key) != 0)
            .map(|key| MidiEvent::NoteOff { key })
            .chain(self.pedal.then_some(MidiEvent::Pedal(false)))
    }
}

/// An open device.
struct Device {
    /// Its port's full name.
    port: String,
    /// Its stable name.
    name: String,
    connection: Connection,
    /// What it holds down, as its thread last heard.
    held: Arc<Mutex<Held>>,
}

/// The MIDI devices open now, and the queues their events go into.
pub struct Midi {
    ports: Ports,
    open: Vec<Device>,
    /// The engine's MIDI queue, shared by the devices' threads. A new audio output brings a
    /// new engine, and its queue takes this one's place.
    queue: Arc<Mutex<Option<Producer<MidiEvent>>>>,
    /// Copies of the events, for the UI.
    copies: (mpsc::Sender<MidiEvent>, mpsc::Receiver<MidiEvent>),
    /// The devices at the last listing, by stable name, each once: two keyboards of one
    /// model share a name.
    devices: Vec<String>,
    /// When that was, and for which choice.
    listed: Option<(Instant, MidiInput)>,
    /// Whether keys pressed play: not during a lesson's step that plays no notes. Read by
    /// the devices' threads under their `held` lock.
    plays: Arc<AtomicBool>,
    /// A key was pressed while they don't play.
    refused: Arc<AtomicBool>,
}

impl Midi {
    pub fn new(ports: Ports) -> Self {
        Self {
            ports,
            open: Vec::new(),
            queue: Arc::new(Mutex::new(None)),
            copies: mpsc::channel(),
            devices: Vec::new(),
            listed: None,
            plays: Arc::new(AtomicBool::new(true)),
            refused: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Whether keys pressed play from now on. Turned off, the keys held are let go of, and
    /// the pedal if it is down, so no note sounds on; keys let go of and the pedal still go
    /// through. Turned on again with the pedal down, it is pressed again in the engine.
    pub fn set_plays(&self, plays: bool) {
        if self.plays.swap(plays, Ordering::Relaxed) == plays {
            return;
        }
        for device in &self.open {
            // Held while the events go, so the device's own can't come between them.
            let mut held = device.held.lock();
            if plays {
                if held.pedal {
                    self.send(MidiEvent::Pedal(true));
                }
            } else {
                // The pedal stays down in `held`, as it is on the device.
                let keys = std::mem::take(&mut held.keys);
                self.let_go(Held {
                    keys,
                    pedal: held.pedal,
                });
            }
        }
    }

    /// Whether a key was pressed, and refused, since the last call.
    pub fn refused(&self) -> bool {
        self.refused.swap(false, Ordering::Relaxed)
    }

    /// Lets go of what `held` holds, in the engine and on the keys.
    fn let_go(&self, held: Held) {
        held.releases().for_each(|event| self.send(event));
    }

    /// Sends `event` to the engine and to the keys.
    fn send(&self, event: MidiEvent) {
        if let Some(queue) = self.queue.lock().as_mut() {
            let _ = queue.push(event);
        }
        let _ = self.copies.0.send(event);
    }

    /// Plays into `queue` from now on: a new engine's, or none without audio.
    pub fn set_queue(&mut self, queue: Option<Producer<MidiEvent>>) {
        // A device's thread holds the lock only while it pushes.
        *self.queue.lock() = queue;
    }

    /// Every second, and at once when `input` changes: lists the ports, opens those whose
    /// device `input` takes that aren't open, and closes those gone or no longer taken,
    /// letting go of the keys and the pedal they hold. Events repaint `ctx`.
    pub fn refresh(&mut self, input: &MidiInput, ctx: &Context, now: Instant) {
        if self
            .listed
            .as_ref()
            .is_some_and(|(at, listed)| listed == input && now.duration_since(*at) < RELIST)
        {
            return;
        }
        self.listed = Some((now, input.clone()));
        let ports = (self.ports.list)();
        self.devices.clear();
        for name in ports.iter().map(|port| stable_name(port)) {
            if !self.devices.iter().any(|device| device == name) {
                self.devices.push(name.to_owned());
            }
        }
        let (kept, closed): (Vec<Device>, Vec<Device>) = std::mem::take(&mut self.open)
            .into_iter()
            .partition(|device| ports.contains(&device.port) && input.takes(&device.name));
        self.open = kept;
        for Device {
            connection, held, ..
        } in closed
        {
            // Its thread calls back no more once the connection drops, so what it holds
            // is settled.
            drop(connection);
            self.let_go(*held.lock());
        }
        for port in ports.iter().filter(|port| input.takes(stable_name(port))) {
            if self.open.iter().any(|device| device.port == *port) {
                continue;
            }
            let queue = Arc::clone(&self.queue);
            let copies = self.copies.0.clone();
            let ctx = ctx.clone();
            let held = Arc::new(Mutex::new(Held::default()));
            let holding = Arc::clone(&held);
            let (plays, refused) = (Arc::clone(&self.plays), Arc::clone(&self.refused));
            let on_message: OnMessage = Box::new(move |message| {
                let Some(event) = MidiEvent::parse(message) else {
                    return;
                };
                // Held while the key goes to the engine, so a key `Midi::set_plays` lets go
                // of can't be pressed behind its back.
                let mut holding = holding.lock();
                if !plays.load(Ordering::Relaxed) && matches!(event, MidiEvent::NoteOn { .. }) {
                    refused.store(true, Ordering::Relaxed);
                    ctx.request_repaint();
                    return;
                }
                holding.apply(event);
                if let Some(queue) = queue.lock().as_mut() {
                    // A full queue drops the event: it holds far more than a buffer's.
                    let _ = queue.push(event);
                }
                let _ = copies.send(event);
                ctx.request_repaint();
            });
            if let Some(connection) = (self.ports.open)(port, on_message) {
                self.open.push(Device {
                    port: port.clone(),
                    name: stable_name(port).to_owned(),
                    connection,
                    held,
                });
            }
        }
    }

    /// The devices there were at the last listing, by stable name, each once.
    pub fn devices(&self) -> &[String] {
        &self.devices
    }

    /// The devices open now, by name.
    pub fn open(&self) -> impl Iterator<Item = &str> {
        self.open.iter().map(|device| device.name.as_str())
    }

    /// The events since the last call, for the UI.
    pub fn events(&self) -> impl Iterator<Item = MidiEvent> + '_ {
        self.copies.1.try_iter()
    }
}

/// The input ports ALSA's sequencer offers, by full name.
fn system_list() -> Vec<String> {
    let Ok(input) = midir::MidiInput::new(CLIENT_NAME) else {
        return Vec::new();
    };
    input
        .ports()
        .iter()
        .filter_map(|port| input.port_name(port).ok())
        .collect()
}

/// Opens the ALSA input port of full name `port`, leaving out system messages (clock,
/// sensing, SysEx).
fn system_open(port: &str, mut on_message: OnMessage) -> Option<Connection> {
    let mut input = midir::MidiInput::new(CLIENT_NAME).ok()?;
    input.ignore(midir::Ignore::All);
    let found = input
        .ports()
        .into_iter()
        .find(|found| input.port_name(found).is_ok_and(|name| name == port))?;
    let connection = input
        .connect(
            &found,
            "input",
            move |_, message, ()| on_message(message),
            (),
        )
        .ok()?;
    Some(Box::new(connection))
}

/// A device's name without the client and port numbers ALSA appends ("Keys:Keys MIDI 1
/// 24:0"), which can change when it is plugged in again.
fn stable_name(name: &str) -> &str {
    match name.rsplit_once(' ') {
        Some((stable, numbers))
            if numbers
                .split_once(':')
                .is_some_and(|(c, p)| is_number(c) && is_number(p)) =>
        {
            stable
        }
        _ => name,
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
pub mod tests {
    use std::cell::RefCell;

    use super::*;

    thread_local! {
        /// The devices the test's system has.
        static DEVICES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
        /// Each device opened, and where its messages go; dropped connections leave theirs.
        static OPENED: RefCell<Vec<(String, std::sync::Weak<Mutex<OnMessage>>)>> =
            const { RefCell::new(Vec::new()) };
    }

    /// Devices the test plugs in and out with [`plug`].
    pub const TEST_PORTS: Ports = Ports {
        list: || DEVICES.with(|d| d.borrow().clone()),
        open: |name, on_message| {
            let on_message = Arc::new(Mutex::new(on_message));
            let weak = Arc::downgrade(&on_message);
            OPENED.with(|o| o.borrow_mut().push((name.to_owned(), weak)));
            Some(Box::new(on_message))
        },
    };

    /// No devices at all.
    pub const NO_PORTS: Ports = Ports {
        list: Vec::new,
        open: |_, _| None,
    };

    /// The test's system now has `devices`.
    pub fn plug(devices: &[&str]) {
        DEVICES.with(|d| *d.borrow_mut() = devices.iter().map(|&n| n.to_owned()).collect());
    }

    /// Device `name` sends `message`, if it is open; returns whether it was.
    pub fn send(name: &str, message: &[u8]) -> bool {
        OPENED.with(|o| {
            o.borrow()
                .iter()
                .filter(|(opened, _)| opened == name)
                .filter_map(|(_, on_message)| on_message.upgrade())
                .map(|on_message| (on_message.lock())(message))
                .count()
                > 0
        })
    }

    fn open_names(midi: &Midi) -> Vec<&str> {
        midi.open().collect()
    }

    #[test]
    fn devices_open_and_close_as_they_come_and_go_and_as_chosen() {
        let ctx = Context::default();
        let mut midi = Midi::new(TEST_PORTS);
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        plug(&["Midi Through:Midi Through Port-0", "Keys:Keys MIDI 1"]);
        midi.refresh(&MidiInput::All, &ctx, at(0));
        assert_eq!(open_names(&midi), ["Keys:Keys MIDI 1"], "not Midi Through");
        // A second keyboard plugged in opens within a second.
        plug(&["Keys:Keys MIDI 1", "Pads:Pads 1"]);
        midi.refresh(&MidiInput::All, &ctx, at(0));
        assert_eq!(
            open_names(&midi),
            ["Keys:Keys MIDI 1"],
            "not listed again yet"
        );
        midi.refresh(&MidiInput::All, &ctx, at(1));
        assert_eq!(open_names(&midi), ["Keys:Keys MIDI 1", "Pads:Pads 1"]);
        // Choosing one closes the other at once; unplugged, it closes too.
        let pads = MidiInput::Device("Pads:Pads 1".to_owned());
        midi.refresh(&pads, &ctx, at(1));
        assert_eq!(open_names(&midi), ["Pads:Pads 1"]);
        assert!(!send("Keys:Keys MIDI 1", &[0x90, 60, 100]), "closed");
        plug(&["Keys:Keys MIDI 1"]);
        midi.refresh(&pads, &ctx, at(2));
        assert!(open_names(&midi).is_empty());
        assert_eq!(midi.devices(), ["Keys:Keys MIDI 1"]);
        midi.refresh(&MidiInput::Off, &ctx, at(2));
        assert!(open_names(&midi).is_empty());
    }

    #[test]
    fn a_devices_events_go_to_the_engines_queue_and_a_copy_to_the_ui() {
        let ctx = Context::default();
        let mut midi = Midi::new(TEST_PORTS);
        let (producer, mut consumer) = rtrb::RingBuffer::new(8);
        midi.set_queue(Some(producer));
        plug(&["Keys:Keys MIDI 1"]);
        midi.refresh(&MidiInput::All, &ctx, Instant::now());
        // A note, a message that is none, and the pedal.
        for message in [&[0x91, 60, 127][..], &[0xFE], &[0xB1, 64, 127]] {
            assert!(send("Keys:Keys MIDI 1", message));
        }
        let expected = [
            MidiEvent::NoteOn { key: 60, vel: 1.0 },
            MidiEvent::Pedal(true),
        ];
        let queued: Vec<MidiEvent> = std::iter::from_fn(|| consumer.pop().ok()).collect();
        assert_eq!(queued, expected);
        assert_eq!(midi.events().collect::<Vec<_>>(), expected);
        // Without an engine, the keys still light.
        midi.set_queue(None);
        assert!(send("Keys:Keys MIDI 1", &[0x81, 60, 0]));
        assert_eq!(
            midi.events().collect::<Vec<_>>(),
            [MidiEvent::NoteOff { key: 60 }]
        );
    }

    #[test]
    fn a_device_that_goes_lets_go_of_the_keys_and_the_pedal_it_held() {
        let ctx = Context::default();
        let mut midi = Midi::new(TEST_PORTS);
        let (producer, mut consumer) = rtrb::RingBuffer::new(16);
        midi.set_queue(Some(producer));
        let start = Instant::now();
        plug(&["Keys:Keys MIDI 1"]);
        midi.refresh(&MidiInput::All, &ctx, start);
        // C4 and E4 down, E4 up again, then the pedal down.
        for message in [
            &[0x90, 60, 100][..],
            &[0x90, 64, 100],
            &[0x80, 64, 0],
            &[0xB0, 64, 127],
        ] {
            assert!(send("Keys:Keys MIDI 1", message));
        }
        let mut queued = || std::iter::from_fn(|| consumer.pop().ok()).collect::<Vec<_>>();
        queued();
        midi.events().for_each(drop);
        // Unplugged: C4 and the pedal go up, in the engine and on the keys.
        plug(&[]);
        midi.refresh(&MidiInput::All, &ctx, start + RELIST);
        let released = [MidiEvent::NoteOff { key: 60 }, MidiEvent::Pedal(false)];
        assert_eq!(queued(), released);
        assert_eq!(midi.events().collect::<Vec<_>>(), released);
    }

    #[test]
    fn two_keyboards_of_one_model_both_play_and_each_goes_on_its_own() {
        let ctx = Context::default();
        let mut midi = Midi::new(TEST_PORTS);
        let (producer, mut consumer) = rtrb::RingBuffer::new(16);
        midi.set_queue(Some(producer));
        let start = Instant::now();
        // ALSA tells them apart by their client numbers alone.
        let (first, second) = ("Keys:Keys MIDI 1 24:0", "Keys:Keys MIDI 1 28:0");
        plug(&[first, second]);
        midi.refresh(&MidiInput::All, &ctx, start);
        assert_eq!(midi.devices(), ["Keys:Keys MIDI 1"], "listed once");
        assert_eq!(open_names(&midi), ["Keys:Keys MIDI 1", "Keys:Keys MIDI 1"]);
        let mut queued = || std::iter::from_fn(|| consumer.pop().ok()).collect::<Vec<_>>();
        assert!(send(first, &[0x90, 60, 127]));
        assert!(send(second, &[0x90, 64, 127]));
        let both = [
            MidiEvent::NoteOn { key: 60, vel: 1.0 },
            MidiEvent::NoteOn { key: 64, vel: 1.0 },
        ];
        assert_eq!(queued(), both);
        // Chosen by name, both play; the first unplugged lets go of its key alone.
        let keys = MidiInput::Device("Keys:Keys MIDI 1".to_owned());
        plug(&[second]);
        midi.refresh(&keys, &ctx, start + RELIST);
        assert_eq!(queued(), [MidiEvent::NoteOff { key: 60 }]);
        assert!(send(second, &[0x80, 64, 0]));
        assert_eq!(queued(), [MidiEvent::NoteOff { key: 64 }]);
    }

    #[test]
    fn held_back_a_device_lets_go_of_its_keys_and_pedal_and_presses_the_pedal_again_after() {
        let ctx = Context::default();
        let mut midi = Midi::new(TEST_PORTS);
        let (producer, mut consumer) = rtrb::RingBuffer::new(16);
        midi.set_queue(Some(producer));
        plug(&["Keys:Keys MIDI 1"]);
        midi.refresh(&MidiInput::All, &ctx, Instant::now());
        let mut queued = || std::iter::from_fn(|| consumer.pop().ok()).collect::<Vec<_>>();
        // The pedal and C4 down, then held back: both let go of in the engine.
        for message in [&[0xB0, 64, 127][..], &[0x90, 60, 100]] {
            assert!(send("Keys:Keys MIDI 1", message));
        }
        queued();
        midi.set_plays(false);
        let let_go = [MidiEvent::NoteOff { key: 60 }, MidiEvent::Pedal(false)];
        assert_eq!(queued(), let_go);
        // A key pressed meanwhile is refused; let go of, it goes through.
        assert!(send("Keys:Keys MIDI 1", &[0x90, 64, 100]));
        assert!(midi.refused());
        assert!(send("Keys:Keys MIDI 1", &[0x80, 60, 0]));
        assert_eq!(queued(), [MidiEvent::NoteOff { key: 60 }]);
        // Playing again with the pedal still down, the engine's goes down again.
        midi.set_plays(true);
        assert_eq!(queued(), [MidiEvent::Pedal(true)]);
        midi.set_plays(true);
        assert_eq!(queued(), [], "once");
    }

    #[test]
    fn a_devices_stable_name_leaves_out_alsas_client_and_port_numbers() {
        assert_eq!(stable_name("Keys:Keys MIDI 1 24:0"), "Keys:Keys MIDI 1");
        assert_eq!(stable_name("Keys:Keys MIDI 1"), "Keys:Keys MIDI 1");
        assert_eq!(stable_name("Keys:Port 2"), "Keys:Port 2", "no client:port");
        assert_eq!(stable_name("Keys:Port 2:x"), "Keys:Port 2:x", "not numbers");
    }
}
