//! The zone map (MVP design §2.9): the keyboard runs across and velocity runs up, and each
//! zone of the instrument is a block. Velocity layers over the same keys may overlap,
//! where they crossfade.
//!
//! - Click a zone: select it. Drag the selected zone's left or right edge: its keys move,
//!   with every layer over them, and a neighbour that touches the edge follows. Drag its
//!   top or bottom edge: its velocities move.
//! - Right-click a zone: split it at the key or the velocity under the pointer, or merge
//!   it with a neighbour.
//! - The zone bar above the map holds the selected zone's keys, root key, velocities,
//!   fixed pitch and choke group, and Split key, Split velocity and Merge.

use std::ops::RangeInclusive;

use eframe::egui::accesskit::Role;
use eframe::egui::containers::menu;
use eframe::egui::text::CCursorRange;
use eframe::egui::{
    Align, Align2, Color32, ComboBox, CursorIcon, FontId, Id, Key, Label, Layout, Margin, Mesh,
    Painter, Popup, PopupKind, Pos2, Rect, RectAlign, Response, RichText, Sense, SetOpenCommand,
    Shape, Stroke, StrokeKind, TextEdit, Tooltip, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use synth_core::instrument::{Instrument, InstrumentError, MAX_ZONES, Place, Zone, check_zone_map};

use super::canvas::{self, note_name, parse_note};
use crate::actions::{self, Action, Availability};
use crate::theme::{self, CONTROL_HEIGHT, CONTROL_RADIUS, Palette, SMALL_SIZE, TEXT_SIZE};

/// Width of the labels left of the zone map; the keys start to its right.
pub const GUTTER: f32 = 88.0;
/// Height of the zone map's area.
pub const MAP_HEIGHT: f32 = 132.0;
/// Height of the zone map with the key names under it.
pub const MAP_BLOCK: f32 = MAP_HEIGHT + 18.0;
/// Pointer distance, in points, within which an edge of the selected zone can be grabbed.
const GRAB: f32 = 5.0;
/// The highest MIDI velocity, which stands for velocity 1.
const MIDI: f32 = 127.0;
/// How to use the map, for the status bar while the pointer is over it.
const HINT: &str =
    "Click a zone to edit it · drag its edges to resize it · right-click to split or merge";
/// Why an edit the zone map's rules refuse is not made.
const REFUSED: &str = "The zone map's rules don't allow it";
const NO_ZONE: &str = "There is no such zone";
const TOO_MANY: &str = "An instrument has at most 128 zones";
const THREE_LAYERS: &str = "Three layers would overlap there";

/// Where keys sit across the zone map and the audition strip below it: from a C at or
/// below the instrument's lowest key (C3 at the highest) to a C at or above its highest
/// (C8 at the lowest), within MIDI's keys.
#[derive(Clone, Copy, Debug)]
pub struct KeyAxis {
    left: f32,
    /// Width of one key.
    step: f32,
    low: u8,
    high: u8,
}

impl KeyAxis {
    /// The keys `inst` needs, shown from `left` to `right`.
    pub fn new(inst: &Instrument, left: f32, right: f32) -> Self {
        let lowest = inst.zones().iter().map(|z| z.keys.0).min().unwrap_or(0);
        let highest = inst.zones().iter().map(|z| z.keys.1).max().unwrap_or(127);
        let low = lowest.min(48) / 12 * 12;
        let high = (u16::from(highest.max(108)).div_ceil(12) * 12).min(127) as u8;
        Self {
            left,
            step: (right - left) / f32::from(high - low + 1),
            low,
            high,
        }
    }

    /// Left edge of the lowest key shown.
    pub fn left(&self) -> f32 {
        self.left
    }

    /// Left edge of `key`.
    pub fn x(&self, key: u8) -> f32 {
        self.left + (f32::from(key) - f32::from(self.low)) * self.step
    }

    /// From `low`'s left edge to `high`'s right edge.
    pub fn span(&self, low: u8, high: u8) -> (f32, f32) {
        (self.x(low), self.x(high) + self.step)
    }

    pub fn centre(&self, key: u8) -> f32 {
        self.x(key) + self.step / 2.0
    }

    /// The key shown at `x`, if any.
    pub fn key_at(&self, x: f32) -> Option<u8> {
        let i = ((x - self.left) / self.step).floor();
        let key = f32::from(self.low) + i;
        (i >= 0.0 && key <= f32::from(self.high)).then_some(key as u8)
    }

    /// The keys shown.
    pub fn keys(&self) -> RangeInclusive<u8> {
        self.low..=self.high
    }

    /// The key whose left edge is nearest `x`, or one past the highest key shown for its
    /// right edge. It stays within the keys shown, so a drag past the map's ends doesn't
    /// run away as the map widens to the keys the instrument now needs.
    fn boundary(&self, x: f32) -> i32 {
        let i = ((x - self.left) / self.step).round() as i32;
        i.clamp(0, i32::from(self.high - self.low) + 1) + i32::from(self.low)
    }
}

/// A side of a zone to merge it with a neighbour on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// The nearest zones on the left, layer by layer.
    Left,
    /// The nearest zones on the right, layer by layer.
    Right,
    /// The next softer layer over the same keys.
    Below,
    /// The next louder layer over the same keys.
    Above,
}

impl Direction {
    pub const ALL: [Direction; 4] = [
        Direction::Left,
        Direction::Right,
        Direction::Below,
        Direction::Above,
    ];

    /// The command that merges this way.
    pub fn action(self) -> Action {
        match self {
            Direction::Left => Action::MergeLeft,
            Direction::Right => Action::MergeRight,
            Direction::Below => Action::MergeBelow,
            Direction::Above => Action::MergeAbove,
        }
    }
}

// ---------------------------------------------------------------------------------------
// Zone edits

/// A zone map edit: every zone after it, each a copy of a zone before it (in the order of
/// the zones they come from) at its new place, and where the selected zone ends up.
struct Plan {
    zones: Vec<(usize, Place)>,
    selected: usize,
}

fn places(inst: &Instrument) -> Vec<Place> {
    inst.zones().iter().map(Zone::place).collect()
}

/// The zones over `keys`, its velocity layers, softest first.
fn layers(places: &[Place], keys: (u8, u8)) -> Vec<usize> {
    let mut layers: Vec<usize> = (0..places.len()).filter(|&i| places[i].0 == keys).collect();
    layers.sort_by(|&a, &b| {
        let (a, b) = (places[a].1, places[b].1);
        a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
    });
    layers
}

/// The keys of the nearest zones left or right of `keys`, if any.
fn neighbour(places: &[Place], keys: (u8, u8), side: Direction) -> Option<(u8, u8)> {
    let others = places.iter().map(|p| p.0);
    match side {
        Direction::Left => others.filter(|k| k.1 < keys.0).max_by_key(|k| k.1),
        Direction::Right => others.filter(|k| k.0 > keys.1).min_by_key(|k| k.0),
        Direction::Below | Direction::Above => None,
    }
}

/// The stretches of velocity where zone `zone` plays alone, softest first.
fn alone(places: &[Place], zone: usize) -> Vec<(f32, f32)> {
    let (keys, (soft, loud)) = places[zone];
    let mut overlaps: Vec<(f32, f32)> = places
        .iter()
        .enumerate()
        .filter(|&(j, p)| j != zone && p.0 == keys)
        .map(|(_, p)| (p.1.0.max(soft), p.1.1.min(loud)))
        .filter(|(low, high)| low <= high)
        .collect();
    overlaps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut stretches = Vec::new();
    let mut from = soft;
    for (low, high) in overlaps {
        if low > from {
            stretches.push((from, low));
        }
        from = from.max(high);
    }
    if loud > from {
        stretches.push((from, loud));
    }
    stretches
}

/// The widest stretch where zone `zone` plays alone, if any.
fn widest_alone(places: &[Place], zone: usize) -> Option<(f32, f32)> {
    alone(places, zone)
        .into_iter()
        .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
}

/// The middle of zone `zone`'s keys: where Split key splits it.
fn middle_key(places: &[Place], zone: usize) -> Option<u8> {
    let (low, high) = places.get(zone)?.0;
    Some(low + (high - low).div_ceil(2))
}

/// The middle of the widest stretch where zone `zone` plays alone, on a MIDI velocity
/// where one lies inside it: where Split velocity splits it.
fn middle_velocity(places: &[Place], zone: usize) -> Option<f32> {
    let (low, high) = widest_alone(places, zone)?;
    let middle = (low + high) / 2.0;
    let midi = (middle * MIDI).round() / MIDI;
    Some(if low < midi && midi < high {
        midi
    } else {
        middle
    })
}

fn plan_split_at_key(places: &[Place], zone: usize, key: u8) -> Result<Plan, &'static str> {
    let (low, high) = places.get(zone).ok_or(NO_ZONE)?.0;
    if low == high {
        return Err("A zone of one key can't be split");
    }
    if key <= low || key > high {
        return Err("Split at a key inside the zone, above its lowest key");
    }
    let column = places.iter().filter(|p| p.0 == (low, high)).count();
    if places.len() + column > MAX_ZONES {
        return Err(TOO_MANY);
    }
    let mut zones = Vec::with_capacity(places.len() + column);
    let mut selected = 0;
    for (i, &(keys, velocities)) in places.iter().enumerate() {
        if i == zone {
            selected = zones.len();
        }
        if keys == (low, high) {
            zones.push((i, ((low, key - 1), velocities)));
            zones.push((i, ((key, high), velocities)));
        } else {
            zones.push((i, (keys, velocities)));
        }
    }
    Ok(Plan { zones, selected })
}

fn plan_split_at_velocity(places: &[Place], zone: usize, v: f32) -> Result<Plan, &'static str> {
    let (keys, (soft, loud)) = *places.get(zone).ok_or(NO_ZONE)?;
    if !(soft < v && v < loud) {
        return Err("Split at a velocity inside the zone");
    }
    if places.len() >= MAX_ZONES {
        return Err(TOO_MANY);
    }
    let mut zones = Vec::with_capacity(places.len() + 1);
    for (i, &place) in places.iter().enumerate() {
        if i == zone {
            zones.push((i, (keys, (soft, v))));
            zones.push((i, (keys, (v, loud))));
        } else {
            zones.push((i, place));
        }
    }
    let after: Vec<Place> = zones.iter().map(|z| z.1).collect();
    if check_zone_map(&after).is_err() {
        return Err(THREE_LAYERS);
    }
    Ok(Plan {
        zones,
        selected: zone,
    })
}

fn plan_merge(places: &[Place], zone: usize, direction: Direction) -> Result<Plan, &'static str> {
    let (keys, (soft, loud)) = *places.get(zone).ok_or(NO_ZONE)?;
    let column = layers(places, keys);
    let (gone, kept): (Vec<usize>, Vec<(usize, Place)>) = match direction {
        Direction::Left | Direction::Right => {
            let other = neighbour(places, keys, direction).ok_or(match direction {
                Direction::Left => "There is no zone on the left",
                _ => "There is no zone on the right",
            })?;
            let theirs = layers(places, other);
            let same = theirs.len() == column.len()
                && theirs
                    .iter()
                    .zip(&column)
                    .all(|(&a, &b)| places[a].1 == places[b].1);
            if !same {
                return Err(match direction {
                    Direction::Left => "The zones on the left have other velocity layers",
                    _ => "The zones on the right have other velocity layers",
                });
            }
            let joined = (keys.0.min(other.0), keys.1.max(other.1));
            let kept = column.iter().map(|&i| (i, (joined, places[i].1))).collect();
            (theirs, kept)
        }
        Direction::Below | Direction::Above => {
            let at = column.iter().position(|&i| i == zone).ok_or(NO_ZONE)?;
            let other = match direction {
                Direction::Below => at.checked_sub(1).map(|j| column[j]),
                _ => column.get(at + 1).copied(),
            }
            .ok_or(match direction {
                Direction::Below => "There is no softer layer over these keys",
                _ => "There is no louder layer over these keys",
            })?;
            let (low, high) = places[other].1;
            (
                vec![other],
                vec![(zone, (keys, (soft.min(low), loud.max(high))))],
            )
        }
    };
    let mut zones = Vec::with_capacity(places.len());
    let mut selected = 0;
    for (i, &place) in places.iter().enumerate() {
        if gone.contains(&i) {
            continue;
        }
        if i == zone {
            selected = zones.len();
        }
        let place = kept.iter().find(|k| k.0 == i).map_or(place, |k| k.1);
        zones.push((i, place));
    }
    let after: Vec<Place> = zones.iter().map(|z| z.1).collect();
    if check_zone_map(&after).is_err() {
        return Err(THREE_LAYERS);
    }
    Ok(Plan { zones, selected })
}

/// Makes `plan`'s edit, on a copy of `inst` that replaces it only once every step is
/// done; returns where the selected zone is now.
fn apply(inst: &mut Instrument, plan: &Plan) -> Result<usize, &'static str> {
    let mut next = inst.clone();
    // Zones no copy comes from go first: fewer zones never break the rules.
    for i in (0..inst.zones().len()).rev() {
        if !plan.zones.iter().any(|&(from, _)| from == i) && next.remove_zone(i).is_none() {
            return Err(REFUSED);
        }
    }
    // Then the first copy of each zone takes the zone's place, and the others are added.
    let mut moved = Vec::with_capacity(plan.zones.len());
    let mut added = Vec::new();
    for (at, &(from, place)) in plan.zones.iter().enumerate() {
        if at > 0 && plan.zones[at - 1].0 == from {
            added.push((at, from, place));
        } else {
            moved.push(place);
        }
    }
    next.set_places(&moved).map_err(|_| REFUSED)?;
    for (at, from, (keys, velocities)) in added {
        let mut zone = inst.zones()[from].clone();
        zone.keys = keys;
        zone.velocities = velocities;
        next.insert_zone(at, zone).map_err(|_| REFUSED)?;
    }
    *inst = next;
    Ok(plan.selected)
}

/// Splits zone `zone` and every layer over its keys at `key`: each into its keys below
/// `key` and the rest, both halves keeping their sound and root. Returns where the lower
/// half of zone `zone` is now; refused edits change nothing and say why.
pub fn split_at_key(inst: &mut Instrument, zone: usize, key: u8) -> Result<usize, &'static str> {
    let plan = plan_split_at_key(&places(inst), zone, key)?;
    apply(inst, &plan)
}

/// Splits zone `zone` at velocity `v` into two touching layers, both keeping its sound
/// and root, unless that would put three layers at a velocity. Returns where the softer
/// half is now; refused edits change nothing and say why.
pub fn split_at_velocity(
    inst: &mut Instrument,
    zone: usize,
    v: f32,
) -> Result<usize, &'static str> {
    let plan = plan_split_at_velocity(&places(inst), zone, v)?;
    apply(inst, &plan)
}

/// Merges zone `zone` with its neighbours in `direction`. Left or right: with the
/// nearest zones on that side, layer by layer, if they have the same velocity layers;
/// the layers over zone `zone`'s keys keep their sounds and roots. Below or above: with
/// the next layer by velocity over its keys, their velocities joined, zone `zone`'s
/// sound kept. Returns where zone `zone` is now; refused edits change nothing and say
/// why.
pub fn merge(
    inst: &mut Instrument,
    zone: usize,
    direction: Direction,
) -> Result<usize, &'static str> {
    let plan = plan_merge(&places(inst), zone, direction)?;
    apply(inst, &plan)
}

/// Whether `action` (Split key, Split velocity, Merge or one of the four merges) can run
/// on zone `zone` of zones at `places` and, if not, why. Split key splits in the middle
/// of the zone's keys and Split velocity in the middle of the velocities it plays alone.
/// Merge opens the menu of the four, which says why each can't run, so it only needs
/// another zone.
fn available(places: &[Place], zone: usize, action: Action) -> Availability {
    let merge = |direction| plan_merge(places, zone, direction).map(|_| ());
    match action {
        Action::SplitAtKey => {
            let key = middle_key(places, zone).ok_or(NO_ZONE)?;
            plan_split_at_key(places, zone, key).map(|_| ())
        }
        Action::SplitAtVelocity => {
            if zone >= places.len() {
                return Err(NO_ZONE);
            }
            let v = middle_velocity(places, zone)
                .ok_or("Other layers crossfade over all of the zone's velocities")?;
            plan_split_at_velocity(places, zone, v).map(|_| ())
        }
        Action::Merge if places.len() < 2 => Err("The instrument has one zone"),
        Action::Merge => Ok(()),
        Action::MergeLeft => merge(Direction::Left),
        Action::MergeRight => merge(Direction::Right),
        Action::MergeBelow => merge(Direction::Below),
        Action::MergeAbove => merge(Direction::Above),
        _ => Err("The zone map can't do that"),
    }
}

/// The dynamic, pp to ff, of a velocity: in bands of 16 MIDI steps, pp taking the softest
/// and ff the loudest.
fn dynamic(v: f32) -> &'static str {
    match v * MIDI {
        m if m < 32.0 => "pp",
        m if m < 48.0 => "p",
        m if m < 64.0 => "mp",
        m if m < 80.0 => "mf",
        m if m < 96.0 => "f",
        _ => "ff",
    }
}

/// Zone `zone`'s layer name, pp to ff by its middle velocity, when its keys have more
/// than one layer.
pub fn layer_name(inst: &Instrument, zone: usize) -> Option<&'static str> {
    let z = inst.zones().get(zone)?;
    let layers = inst.zones().iter().filter(|o| o.keys == z.keys).count();
    (layers > 1).then(|| dynamic((z.velocities.0 + z.velocities.1) / 2.0))
}

/// A velocity as MIDI shows it, 0 to 127.
fn midi(v: f32) -> u8 {
    (v * MIDI).round() as u8
}

/// An edit refused by the instrument's rules, in words.
fn refusal(e: InstrumentError) -> String {
    let why = e.to_string();
    let mut chars = why.chars();
    chars.next().map_or(why.clone(), |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

// ---------------------------------------------------------------------------------------
// The zone bar

/// The zone bar's text fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Keys,
    Root,
    Velocity,
}

impl Field {
    const ALL: [Field; 3] = [Field::Keys, Field::Root, Field::Velocity];

    fn label(self) -> &'static str {
        match self {
            Field::Keys => "Keys",
            Field::Root => "Root",
            Field::Velocity => "Velocity",
        }
    }

    fn help(self) -> &'static str {
        match self {
            Field::Keys => {
                "The zone's lowest and highest keys, such as G4–A4. The velocity layers over \
                 its keys move with it."
            }
            Field::Root => "The key the zone's sound was measured at, such as G#4.",
            Field::Velocity => {
                "The softest and loudest velocities the zone plays, 0 to 127, such as 45–95."
            }
        }
    }

    fn width(self) -> f32 {
        match self {
            Field::Keys => 76.0,
            Field::Root => 52.0,
            Field::Velocity => 68.0,
        }
    }

    fn shown(self, zone: &Zone) -> String {
        match self {
            Field::Keys => format!("{}–{}", note_name(zone.keys.0), note_name(zone.keys.1)),
            Field::Root => note_name(zone.root),
            Field::Velocity => {
                format!("{}–{}", midi(zone.velocities.0), midi(zone.velocities.1))
            }
        }
    }

    /// Sets zone `zone`'s value to `text`; true when it changed. Text that doesn't parse,
    /// or a place the rules refuse, changes nothing and says why.
    fn enter(self, inst: &mut Instrument, zone: usize, text: &str) -> Result<bool, String> {
        let (keys, (soft, loud)) = inst.zones()[zone].place();
        match self {
            Field::Keys => {
                let typed = parse_keys(text).ok_or("Type the keys as G4–A4")?;
                if typed.0 > typed.1 {
                    return Err("The lowest key comes first".into());
                }
                if typed == keys {
                    return Ok(false);
                }
                let moved: Vec<Place> = places(inst)
                    .into_iter()
                    .map(|(k, v)| (if k == keys { typed } else { k }, v))
                    .collect();
                inst.set_places(&moved).map_err(refusal)?;
            }
            Field::Root => {
                let root = parse_note(text).ok_or("Type a key such as G#4")?;
                let zone = inst.zone_mut(zone).ok_or(NO_ZONE)?;
                if zone.root == root {
                    return Ok(false);
                }
                zone.root = root;
            }
            Field::Velocity => {
                let (low, high) =
                    parse_velocities(text).ok_or("Type the velocities as 45–95, from 0 to 127")?;
                if low > high {
                    return Err("The softest velocity comes first".into());
                }
                // A value shown as typed keeps its exact velocity.
                let exact = |typed: u8, v: f32| {
                    if midi(v) == typed {
                        v
                    } else {
                        f32::from(typed) / MIDI
                    }
                };
                let typed = (exact(low, soft), exact(high, loud));
                if typed == (soft, loud) {
                    return Ok(false);
                }
                let mut moved = places(inst);
                moved[zone].1 = typed;
                inst.set_places(&moved).map_err(refusal)?;
            }
        }
        Ok(true)
    }
}

/// Keys typed as `G4–A4`, `G4-A4` or one key, `G4`.
fn parse_keys(text: &str) -> Option<(u8, u8)> {
    let text = text.trim();
    if let Some((low, high)) = text.split_once('–') {
        return Some((parse_note(low)?, parse_note(high)?));
    }
    // A hyphen can be a key's minus sign too, as in C-1.
    for (i, _) in text.match_indices('-') {
        if let (Some(low), Some(high)) = (parse_note(&text[..i]), parse_note(&text[i + 1..])) {
            return Some((low, high));
        }
    }
    parse_note(text).map(|key| (key, key))
}

/// MIDI velocities typed as `45–95` or `45-95`.
fn parse_velocities(text: &str) -> Option<(u8, u8)> {
    let (low, high) = text.split_once(['–', '-'])?;
    let value = |s: &str| s.trim().parse::<u8>().ok().filter(|&v| v <= 127);
    Some((value(low)?, value(high)?))
}

/// Typed text the instrument refused, kept in its field with the reason beside it until
/// the next click or another zone is selected.
#[derive(Clone, Debug)]
struct Refusal {
    field: Field,
    zone: usize,
    text: String,
    why: String,
}

/// A muted caption left-aligned at `x`, centred on `y`; returns it and its right edge.
fn caption(ui: &mut Ui, x: f32, y: f32, text: &str) -> (Response, f32) {
    let p = theme::palette(ui.visuals());
    let font = FontId::proportional(TEXT_SIZE);
    let width = canvas::text_width(ui, text, &font);
    let rect = Rect::from_min_size(
        pos2(x, y - CONTROL_HEIGHT / 2.0),
        vec2(width, CONTROL_HEIGHT),
    );
    let label = Label::new(RichText::new(text).font(font).color(p.muted)).selectable(false);
    (ui.put(rect, label), x + width)
}

/// A captioned text field starting at `x`, centred on `y`, showing `shown`, or `kept`
/// while a refused entry is kept in it. Returns the field's rectangle and the text
/// entered: on Enter or when it loses focus, not on Escape.
fn text_field(
    ui: &mut Ui,
    x: f32,
    y: f32,
    field: Field,
    shown: &str,
    kept: Option<&str>,
) -> (Rect, Option<String>) {
    let (name, right) = caption(ui, x, y, field.label());
    let rect = Rect::from_min_size(
        pos2(right + 8.0, y - CONTROL_HEIGHT / 2.0),
        vec2(field.width(), CONTROL_HEIGHT),
    );
    let id = ui.make_persistent_id(("zone field", field.label()));
    let typing_id = id.with("typing");
    let mut text = ui
        .data(|d| d.get_temp::<String>(typing_id))
        .unwrap_or_else(|| kept.unwrap_or(shown).to_owned());
    let edit = TextEdit::singleline(&mut text)
        .id(id)
        .font(theme::number_font())
        .margin(Margin::symmetric(7, 4))
        .desired_width(f32::INFINITY);
    let response = ui.put(rect, edit).labelled_by(name.id);
    if response.gained_focus() {
        // Typing replaces the value, as in a number field.
        let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
        state
            .cursor
            .set_char_range(Some(CCursorRange::select_all_str(&text)));
        state.store(ui.ctx(), id);
    }
    let entered = if response.has_focus() {
        ui.data_mut(|d| d.insert_temp(typing_id, text.clone()));
        None
    } else {
        ui.data_mut(|d| d.remove::<String>(typing_id));
        let escaped = ui.input(|i| i.key_pressed(Key::Escape));
        // A screen reader may set the text without focusing the field.
        ((response.lost_focus() && !escaped) || response.changed()).then_some(text)
    };
    if kept.is_some() && !response.has_focus() {
        ui.painter().rect_stroke(
            rect,
            CONTROL_RADIUS,
            Stroke::new(1.0, theme::ERROR),
            StrokeKind::Inside,
        );
    }
    actions::describe(response, field.label(), field.help(), Ok(()));
    (rect, entered)
}

/// How far apart the zone bar's rows are, and its items in a row.
const BAR_ROW: f32 = 36.0;
const BAR_GAP: f32 = 16.0;
/// The choke group drop-down's width.
const CHOKE_WIDTH: f32 = 84.0;
/// Split key, Split velocity and Merge, left to right.
const BAR_BUTTONS: [Action; 3] = [Action::SplitAtKey, Action::SplitAtVelocity, Action::Merge];

/// Where the zone bar's items go across a bar `width` wide: the row and the left edge of
/// the fields, Fixed pitch and Choke in turn, from [`GUTTER`] on, then the row of Split and
/// Merge, which sit at the right. An item that would run past the right edge, or into the
/// buttons, starts a new row.
fn bar_layout(ui: &Ui, width: f32) -> ([(usize, f32); 5], usize) {
    let font = FontId::proportional(TEXT_SIZE);
    let caption = |text: &str| canvas::text_width(ui, text, &font) + 8.0;
    let [keys, root, velocity] = Field::ALL.map(|f| caption(f.label()) + f.width());
    let widths = [
        keys,
        root,
        velocity,
        caption("Fixed pitch") + 28.0,
        caption("Choke") + CHOKE_WIDTH,
    ];
    let buttons: f32 = BAR_BUTTONS
        .map(|a| canvas::button_width(ui, a) + 4.0)
        .iter()
        .sum();
    let (mut row, mut x) = (0, GUTTER);
    let places = widths.map(|w| {
        if x + w > width && x > GUTTER {
            row += 1;
            x = GUTTER;
        }
        let at = (row, x);
        x += w + BAR_GAP;
        at
    });
    let button_row = if x + buttons > width { row + 1 } else { row };
    (places, button_row)
}

/// The zone bar's height `width` wide: a row, or more where its items don't fit in one.
pub fn bar_height(ui: &Ui, width: f32) -> f32 {
    let (_, rows) = bar_layout(ui, width);
    rows as f32 * BAR_ROW + CONTROL_HEIGHT + 4.0
}

/// The zone bar in `rect`, [`bar_height`] high (MVP design §2.9): "Zones", then the
/// selected zone's keys, root key, velocities, fixed pitch and choke group from [`GUTTER`]
/// on, and Split key, Split velocity and Merge at the right, in as many rows as they need.
/// Returns whether the instrument changed; `selected` follows the selected zone through
/// splits and merges.
pub fn zone_bar(ui: &mut Ui, rect: Rect, inst: &mut Instrument, selected: &mut usize) -> bool {
    *selected = (*selected).min(inst.zones().len() - 1);
    let p = theme::palette(ui.visuals());
    let id = ui.make_persistent_id("zone bar");
    let refusal_id = id.with("refusal");
    let pressed = ui.input(|i| i.pointer.any_pressed());
    let zone = *selected;
    let mut refused: Option<Refusal> = ui
        .data(|d| d.get_temp::<Refusal>(refusal_id))
        .filter(|r| r.zone == zone && !pressed);
    let (spots, button_row) = bar_layout(ui, rect.width());
    let row_y = |row: usize| rect.top() + row as f32 * BAR_ROW + (CONTROL_HEIGHT + 4.0) / 2.0;
    let at = |i: usize| (rect.left() + spots[i].1, row_y(spots[i].0));
    ui.painter().text(
        pos2(rect.left(), row_y(0)),
        Align2::LEFT_CENTER,
        "Zones",
        theme::heading_font(),
        p.text,
    );
    let mut changed = false;

    let mut field_rects = [Rect::NOTHING; 3];
    for (i, field) in Field::ALL.into_iter().enumerate() {
        let shown = field.shown(&inst.zones()[zone]);
        let kept = refused
            .as_ref()
            .filter(|r| r.field == field)
            .map(|r| r.text.as_str());
        let (x, y) = at(i);
        let (rect, entered) = text_field(ui, x, y, field, &shown, kept);
        field_rects[i] = rect;
        if let Some(text) = entered {
            match field.enter(inst, zone, &text) {
                Ok(edited) => {
                    changed |= edited;
                    refused = None;
                }
                Err(why) => {
                    refused = Some(Refusal {
                        field,
                        zone,
                        text,
                        why,
                    });
                }
            }
        }
    }

    let (x, y) = at(3);
    let (_, right) = caption(ui, x, y, "Fixed pitch");
    let x = right + 8.0;
    let mut fixed = inst.zones()[zone].fixed_pitch;
    let help = "Every key in the zone plays at its root key, as drums do.";
    if canvas::switch(
        ui,
        pos2(x + 14.0, y),
        id.with("fixed pitch"),
        &mut fixed,
        "Fixed pitch",
        help,
    ) && let Some(z) = inst.zone_mut(zone)
    {
        z.fixed_pitch = fixed;
        changed = true;
    }
    let (x, y) = at(4);
    let (_, right) = caption(ui, x, y, "Choke");
    let choke_rect = Rect::from_min_size(
        pos2(right + 8.0, y - CONTROL_HEIGHT / 2.0),
        vec2(CHOKE_WIDTH, CONTROL_HEIGHT),
    );
    changed |= choke(ui, choke_rect, id, inst, zone);

    // Split key, Split velocity and Merge, from the right.
    let mut right = rect.right();
    let top = row_y(button_row) - (CONTROL_HEIGHT + 4.0) / 2.0;
    for action in BAR_BUTTONS.into_iter().rev() {
        let width = canvas::button_width(ui, action);
        right -= width;
        let at = pos2(right, top);
        right -= 4.0;
        let places = places(inst);
        let clicked = canvas::action_button(ui, at, action, available(&places, zone, action));
        let done = match action {
            Action::SplitAtKey if clicked => {
                middle_key(&places, zone).map(|key| split_at_key(inst, zone, key))
            }
            Action::SplitAtVelocity if clicked => {
                middle_velocity(&places, zone).map(|v| split_at_velocity(inst, zone, v))
            }
            Action::Merge => {
                let button = Rect::from_min_size(at, vec2(width, CONTROL_HEIGHT + 4.0));
                merge_menu(ui, id.with("merge"), button, clicked, inst, zone)
            }
            _ => None,
        };
        if let Some(Ok(z)) = done {
            *selected = z;
            changed = true;
        }
    }

    if let Some(r) = &refused {
        let anchor = field_rects[Field::ALL.iter().position(|&f| f == r.field).unwrap_or(0)];
        Popup::new(id.with("why"), ui.ctx().clone(), anchor, ui.layer_id())
            .kind(PopupKind::Tooltip)
            .open(true)
            .gap(4.0)
            .show(|ui| ui.label(RichText::new(&r.why).color(p.text)));
    }
    ui.data_mut(|d| match refused {
        Some(r) => {
            d.insert_temp(refusal_id, r);
        }
        None => d.remove::<Refusal>(refusal_id),
    });
    changed
}

/// The choke group drop-down at `rect`: None or 1 to 16, and the zone's own group if it
/// is higher. True when it changed.
fn choke(ui: &mut Ui, rect: Rect, id: Id, inst: &mut Instrument, zone: usize) -> bool {
    let current = inst.zones()[zone].choke;
    let mut chosen = current;
    let shown = current.map_or_else(|| "None".to_owned(), |g| g.to_string());
    let menu = ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
        ComboBox::from_id_salt(id.with("choke"))
            .selected_text(RichText::new(shown).font(theme::number_font()))
            .width(rect.width())
            .height(f32::INFINITY)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut chosen, None, "None");
                let own = current.filter(|&g| g > 16);
                for group in (1..=16).chain(own) {
                    ui.selectable_value(&mut chosen, Some(group), group.to_string());
                }
            })
    });
    let response = menu.inner.response;
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, "Choke"));
    let help = "A new note in the zone's group fades the track's other notes in it, as a \
                closed hi-hat cuts an open one.";
    actions::describe(response, "Choke", help, Ok(()));
    if chosen == current {
        return false;
    }
    match inst.zone_mut(zone) {
        Some(z) => {
            z.choke = chosen;
            true
        }
        None => false,
    }
}

/// Merge's menu under `button`, opened by a click on it: the four merges, each disabled
/// with its reason. The result of the merge picked, if any.
fn merge_menu(
    ui: &mut Ui,
    id: Id,
    button: Rect,
    clicked: bool,
    inst: &mut Instrument,
    zone: usize,
) -> Option<Result<usize, &'static str>> {
    let places = places(inst);
    Popup::new(id, ui.ctx().clone(), button, ui.layer_id())
        .kind(PopupKind::Menu)
        .layout(Layout::top_down_justified(Align::Min))
        .style(menu::menu_style)
        .align(RectAlign::BOTTOM_END)
        .open_memory(clicked.then_some(SetOpenCommand::Toggle))
        .show(|ui| {
            for direction in Direction::ALL {
                let action = direction.action();
                if actions::menu_item(ui, action, available(&places, zone, action)) {
                    ui.close();
                    return Some(merge(inst, zone, direction));
                }
            }
            None
        })
        .and_then(|shown| shown.inner)
}

// ---------------------------------------------------------------------------------------
// The map

/// An edge of the selected zone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Bottom,
    Top,
}

/// A drag of an edge of the selected zone, and whether the neighbour touching it, if
/// any, follows it.
#[derive(Clone, Copy, Debug)]
struct Drag {
    edge: Edge,
    follow: bool,
}

/// Where a right-click asked for the zone menu: the zone, and the key and MIDI velocity
/// under the pointer.
#[derive(Clone, Copy, Debug)]
struct MenuAt {
    zone: usize,
    key: u8,
    velocity: u8,
}

/// The zones' area inside the map: the map less room above and below.
fn plot(area: Rect) -> Rect {
    area.shrink2(vec2(0.0, 8.0))
}

fn vel_y(plot: Rect, v: f32) -> f32 {
    plot.bottom() - v * plot.height()
}

/// Where velocity `v` is on a zone map drawn at `area` (the map, from the key axis's left
/// on); lets tests aim at a zone or an edge.
#[cfg(test)]
pub(crate) fn velocity_y(area: Rect, v: f32) -> f32 {
    vel_y(plot(area), v)
}

/// The MIDI velocity at `y`.
fn midi_at(plot: Rect, y: f32) -> i32 {
    (((plot.bottom() - y) / plot.height()).clamp(0.0, 1.0) * MIDI).round() as i32
}

/// The block of `keys` from velocity `low` to `high`, inset so neighbours stand apart.
fn band(axis: &KeyAxis, plot: Rect, keys: (u8, u8), low: f32, high: f32) -> Rect {
    let (left, right) = axis.span(keys.0, keys.1);
    Rect::from_min_max(
        pos2(left + 1.0, vel_y(plot, high) + 1.0),
        pos2(right - 1.0, vel_y(plot, low) - 1.0),
    )
}

/// The zone at `pos`; in a crossfade, the selected zone, else the one whose middle
/// velocity is nearer.
fn zone_at(
    places: &[Place],
    axis: &KeyAxis,
    plot: Rect,
    pos: Pos2,
    selected: usize,
) -> Option<usize> {
    let key = axis.key_at(pos.x)?;
    let v = ((plot.bottom() - pos.y) / plot.height()).clamp(0.0, 1.0);
    let distance = |i: usize| ((places[i].1.0 + places[i].1.1) / 2.0 - v).abs();
    (0..places.len())
        .filter(|&i| {
            let ((low, high), (soft, loud)) = places[i];
            low <= key && key <= high && soft <= v && v <= loud
        })
        .min_by(|&a, &b| {
            (a != selected)
                .cmp(&(b != selected))
                .then(distance(a).total_cmp(&distance(b)))
        })
}

/// The edge of the zone at `place` within grabbing distance of `pos`, the nearest first.
fn edge_at(place: Place, axis: &KeyAxis, plot: Rect, pos: Pos2) -> Option<Edge> {
    let ((low, high), (soft, loud)) = place;
    let (left, right) = axis.span(low, high);
    let (top, bottom) = (vel_y(plot, loud), vel_y(plot, soft));
    let along_y = (top - GRAB..=bottom + GRAB).contains(&pos.y);
    let along_x = (left - GRAB..=right + GRAB).contains(&pos.x);
    [
        (Edge::Left, (pos.x - left).abs(), along_y),
        (Edge::Right, (pos.x - right).abs(), along_y),
        (Edge::Top, (pos.y - top).abs(), along_x),
        (Edge::Bottom, (pos.y - bottom).abs(), along_x),
    ]
    .into_iter()
    .filter(|&(_, distance, along)| along && distance <= GRAB)
    .min_by(|a, b| a.1.total_cmp(&b.1))
    .map(|(edge, ..)| edge)
}

/// Whether a neighbour's keys touch zone `zone`'s `edge`, so it follows a drag of it.
fn touches(places: &[Place], zone: usize, edge: Edge) -> bool {
    let keys = places[zone].0;
    match edge {
        Edge::Left => neighbour(places, keys, Direction::Left)
            .is_some_and(|n| u16::from(n.1) + 1 == u16::from(keys.0)),
        Edge::Right => neighbour(places, keys, Direction::Right)
            .is_some_and(|n| u16::from(n.0) == u16::from(keys.1) + 1),
        Edge::Bottom | Edge::Top => false,
    }
}

/// Moves zone `zone`'s left or right edge, with every layer over its keys, to the key
/// boundary `boundary`: a following neighbour's edge moves with it, each keeping at
/// least one key; otherwise it stops at the next zone. True when the keys changed.
fn drag_keys(inst: &mut Instrument, zone: usize, drag: Drag, boundary: i32) -> bool {
    let mut places = places(inst);
    let keys = places[zone].0;
    let (low, high) = (i32::from(keys.0), i32::from(keys.1));
    let side = if drag.edge == Edge::Left {
        Direction::Left
    } else {
        Direction::Right
    };
    let other = neighbour(&places, keys, side);
    let (zone_keys, other_keys) = match side {
        Direction::Left => {
            let least = match other {
                Some(n) if drag.follow => i32::from(n.0) + 1,
                Some(n) => i32::from(n.1) + 1,
                None => 0,
            };
            let low = boundary.clamp(least, high) as u8;
            let other = other.filter(|_| drag.follow).map(|n| (n, (n.0, low - 1)));
            ((low, keys.1), other)
        }
        _ => {
            let most = match other {
                Some(n) if drag.follow => i32::from(n.1) - 1,
                Some(n) => i32::from(n.0) - 1,
                None => 127,
            };
            let high = (boundary - 1).clamp(low, most) as u8;
            let other = other.filter(|_| drag.follow).map(|n| (n, (high + 1, n.1)));
            ((keys.0, high), other)
        }
    };
    if zone_keys == keys {
        return false;
    }
    for place in &mut places {
        if place.0 == keys {
            place.0 = zone_keys;
        } else if let Some((from, to)) = other_keys
            && place.0 == from
        {
            place.0 = to;
        }
    }
    inst.set_places(&places).is_ok()
}

/// Moves zone `zone`'s top or bottom edge a MIDI step at a time towards MIDI velocity
/// `target`, stopping before a place the rules refuse; the zone keeps a velocity of its
/// own. True when its velocities changed.
fn drag_velocity(inst: &mut Instrument, zone: usize, edge: Edge, target: i32) -> bool {
    let mut places = places(inst);
    let (soft, loud) = places[zone].1;
    let (now, target) = if edge == Edge::Top {
        let least = (soft * MIDI + 1e-3).floor() as i32 + 1;
        (loud * MIDI, target.clamp(least.min(127), 127))
    } else {
        let most = (loud * MIDI - 1e-3).ceil() as i32 - 1;
        (soft * MIDI, target.clamp(0, most.max(0)))
    };
    let up = target as f32 > now;
    let mut m = if up {
        now.floor() as i32 + 1
    } else {
        now.ceil() as i32 - 1
    };
    let mut changed = false;
    while (up && m <= target) || (!up && m >= target) {
        let v = m as f32 / MIDI;
        places[zone].1 = if edge == Edge::Top {
            (soft, v)
        } else {
            (v, loud)
        };
        if inst.set_places(&places).is_err() {
            break;
        }
        changed = true;
        m += if up { 1 } else { -1 };
    }
    changed
}

/// The zone map in `rect` (MVP design §2.9): the gutter's labels, then the map from
/// `axis.left()`, [`MAP_HEIGHT`] high, with the key names under it. Click a zone to
/// select it; drag the selected zone's edges; right-click to split or merge. Content takes
/// `colour`, the track's. Returns whether the instrument changed; `selected` follows the
/// selected zone through splits and merges.
pub fn zone_map(
    ui: &mut Ui,
    rect: Rect,
    axis: &KeyAxis,
    inst: &mut Instrument,
    selected: &mut usize,
    colour: Color32,
) -> bool {
    *selected = (*selected).min(inst.zones().len() - 1);
    let id = ui.make_persistent_id("zone map");
    let area = Rect::from_min_max(
        pos2(axis.left(), rect.top()),
        pos2(rect.right(), rect.top() + MAP_HEIGHT),
    );
    let plot = plot(area);
    super::unpressable(ui, id);
    let response = ui.interact(area, id, Sense::click_and_drag());
    actions::status_hint(&response, HINT);
    response.widget_info(|| WidgetInfo::labeled(Role::Canvas, true, "Zone map"));
    super::arrows_select(ui, &response, selected, inst.zones().len());
    let mut changed = false;

    // Dragging an edge of the selected zone, picked where the drag started.
    let drag_id = id.with("drag");
    if response.drag_started() {
        let places = places(inst);
        let drag = ui
            .input(|i| i.pointer.press_origin())
            .and_then(|pos| edge_at(places[*selected], axis, plot, pos))
            .map(|edge| Drag {
                edge,
                follow: touches(&places, *selected, edge),
            });
        ui.data_mut(|d| d.insert_temp(drag_id, drag));
    }
    let dragging: Option<Drag> = ui.data(|d| d.get_temp(drag_id)).flatten();
    if let (Some(drag), Some(pos)) = (dragging, response.interact_pointer_pos())
        && response.dragged()
    {
        changed |= match drag.edge {
            Edge::Left | Edge::Right => drag_keys(inst, *selected, drag, axis.boundary(pos.x)),
            Edge::Bottom | Edge::Top => {
                drag_velocity(inst, *selected, drag.edge, midi_at(plot, pos.y))
            }
        };
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<Option<Drag>>(drag_id));
    }

    // A click selects the zone under the pointer; a right-click too, and opens its menu.
    let pointer = response.interact_pointer_pos();
    let hit = |inst: &Instrument, selected: usize| {
        pointer.and_then(|pos| zone_at(&places(inst), axis, plot, pos, selected))
    };
    if response.clicked()
        && let Some(zone) = hit(inst, *selected)
    {
        *selected = zone;
    }
    let menu_id = id.with("menu");
    if response.secondary_clicked() {
        let at = hit(inst, *selected).zip(pointer).map(|(zone, pos)| MenuAt {
            zone,
            key: axis.key_at(pos.x).unwrap_or(0),
            velocity: midi_at(plot, pos.y) as u8,
        });
        if let Some(at) = at {
            *selected = at.zone;
        }
        ui.data_mut(|d| d.insert_temp(menu_id, at));
    }
    response.context_menu(|ui| {
        let at: Option<MenuAt> = ui.data(|d| d.get_temp(menu_id)).flatten();
        if let Some(zone) = zone_menu(ui, inst, at) {
            *selected = zone;
            changed = true;
        }
    });

    let edge = dragging.map(|d| d.edge).or_else(|| {
        response
            .hover_pos()
            .and_then(|pos| edge_at(inst.zones()[*selected].place(), axis, plot, pos))
    });
    match edge {
        Some(Edge::Left | Edge::Right) => ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal),
        Some(Edge::Bottom | Edge::Top) => ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical),
        None => {}
    }

    paint(ui, rect, area, axis, inst, *selected, colour);

    // While an edge is dragged, a readout of the keys or velocities it sets.
    if let Some(drag) = dragging
        && response.dragged()
    {
        let zone = &inst.zones()[*selected];
        let field = match drag.edge {
            Edge::Left | Edge::Right => Field::Keys,
            Edge::Bottom | Edge::Top => Field::Velocity,
        };
        let readout = RichText::new(field.shown(zone)).font(theme::number_font());
        Tooltip::for_widget(&response)
            .at_pointer()
            .gap(12.0)
            .show(|ui| ui.label(readout));
    }
    changed
}

/// The zone menu's contents at `at`; where the selected zone is after the edit picked,
/// if any.
fn zone_menu(ui: &mut Ui, inst: &mut Instrument, at: Option<MenuAt>) -> Option<usize> {
    let Some(at) = at.filter(|at| at.zone < inst.zones().len()) else {
        ui.close();
        return None;
    };
    let places = places(inst);
    let v = f32::from(at.velocity) / MIDI;
    let label = format!("Split at {}", note_name(at.key));
    let possible = plan_split_at_key(&places, at.zone, at.key).map(|_| ());
    let mut done = None;
    if actions::named_menu_item(ui, Action::SplitAtKey, &label, possible) {
        done = Some(split_at_key(inst, at.zone, at.key));
    }
    let label = format!("Split at velocity {}", at.velocity);
    let possible = plan_split_at_velocity(&places, at.zone, v).map(|_| ());
    if actions::named_menu_item(ui, Action::SplitAtVelocity, &label, possible) {
        done = Some(split_at_velocity(inst, at.zone, v));
    }
    ui.separator();
    for direction in Direction::ALL {
        let action = direction.action();
        if actions::menu_item(ui, action, available(&places, at.zone, action)) {
            done = Some(merge(inst, at.zone, direction));
        }
    }
    let done = done?;
    ui.close();
    done.ok()
}

/// A rectangle filled from `bottom` at its bottom to `top` at its top.
fn gradient(painter: &Painter, rect: Rect, top: Color32, bottom: Color32) {
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));
}

/// The fill of layer `rank` of `count` over some keys: softer layers fainter.
fn layer_fill(p: &Palette, dark: bool, colour: Color32, rank: usize, count: usize) -> Color32 {
    let amounts = if dark {
        [0.14, 0.3, 0.5]
    } else {
        [0.1, 0.22, 0.38]
    };
    let t = if count < 2 {
        1.0
    } else {
        2.0 * rank as f32 / (count - 1) as f32
    };
    let i = (t.floor() as usize).min(1);
    let amount = amounts[i] + (amounts[i + 1] - amounts[i]) * (t - i as f32);
    canvas::soft_bg(p, colour, amount)
}

fn paint(
    ui: &Ui,
    rect: Rect,
    area: Rect,
    axis: &KeyAxis,
    inst: &Instrument,
    selected: usize,
    colour: Color32,
) {
    let p = theme::palette(ui.visuals());
    let dark = ui.visuals().dark_mode;
    let painter = ui.painter_at(rect.union(area).expand(2.0));
    let plot = plot(area);
    let small = FontId::proportional(SMALL_SIZE);
    let places = places(inst);
    canvas::area(&painter, &p, area);
    for key in axis.keys().filter(|&k| k % 12 == 0 && k > axis.low) {
        painter.vline(
            axis.x(key),
            area.y_range().shrink(1.0),
            Stroke::new(1.0, canvas::grid(&p)),
        );
    }

    // Each zone's block: where it plays alone in its layer's fill, and where two layers
    // crossfade, a hatched blend of their fills.
    let selected_fill = canvas::soft_bg(&p, p.accent, if dark { 0.62 } else { 0.5 });
    let column_of = |i: usize| layers(&places, places[i].0);
    let fill = |i: usize, column: &[usize]| {
        if i == selected {
            selected_fill
        } else {
            let rank = column.iter().position(|&j| j == i).unwrap_or(0);
            layer_fill(&p, dark, colour, rank, column.len())
        }
    };
    let painted = |r: Rect| r.height() >= 1.0 && r.width() >= 1.0;
    for (i, &(keys, (soft, loud))) in places.iter().enumerate() {
        let column = column_of(i);
        let own = fill(i, &column);
        let stretches = alone(&places, i);
        for &(low, high) in &stretches {
            let r = band(axis, plot, keys, low, high);
            if painted(r) {
                painter.rect_filled(r, 2.0, own);
            }
        }
        let root = inst.zones()[i].root;
        let lowest = stretches.first().copied().unwrap_or((soft, loud));
        let r = band(axis, plot, keys, lowest.0, lowest.1);
        if (keys.0..=keys.1).contains(&root) && r.height() >= 12.0 {
            let dot = if i == selected {
                p.text
            } else {
                theme::mix(own, p.text, 0.5)
            };
            painter.circle_filled(pos2(axis.centre(root), r.bottom() - 6.0), 2.0, dot);
        }
        // Crossfades with the louder layers above this one.
        let rank = column.iter().position(|&j| j == i).unwrap_or(0);
        for &j in &column[rank + 1..] {
            let (low, high) = (soft.max(places[j].1.0), loud.min(places[j].1.1));
            let r = band(axis, plot, keys, low, high);
            if !(low < high && painted(r)) {
                continue;
            }
            gradient(&painter, r, fill(j, &column), own);
            let hatch = painter.with_clip_rect(r.intersect(painter.clip_rect()));
            let upper_rank = column.iter().position(|&k| k == j).unwrap_or(rank + 1);
            let upper = layer_fill(&p, dark, colour, upper_rank, column.len());
            let stroke = Stroke::new(1.0, theme::mix(upper, p.text, 0.18));
            let mut x = r.left() - r.height();
            while x < r.right() {
                hatch.line_segment([pos2(x, r.bottom()), pos2(x + r.height(), r.top())], stroke);
                x += 5.0;
            }
        }
    }

    // The selected zone: outlined in the accent, grips on its edges, its root named.
    let (keys, (soft, loud)) = places[selected];
    let outline = band(axis, plot, keys, soft, loud).expand(1.0);
    painter.rect_stroke(outline, 3.0, Stroke::new(2.0, p.accent), StrokeKind::Inside);
    for x in [outline.left() + 1.0, outline.right() - 1.0] {
        let grip = Rect::from_center_size(pos2(x, outline.center().y), vec2(4.0, 14.0));
        painter.rect_filled(grip, 2.0, p.accent);
    }
    let top = widest_alone(&places, selected).map_or(loud, |(_, high)| high);
    painter.text(
        pos2(outline.center().x, vel_y(plot, top) + 9.0),
        Align2::CENTER_CENTER,
        note_name(inst.zones()[selected].root),
        small.clone(),
        theme::text_on(selected_fill),
    );

    // The gutter: the selected zone's keys' layers, and the crossfades between them.
    painter.text(
        pos2(rect.left(), area.top() + 4.0),
        Align2::LEFT_TOP,
        "Velocity",
        small.clone(),
        p.muted,
    );
    let column = layers(&places, keys);
    if column.len() > 1 {
        let gutter_x = axis.left() - 12.0;
        for (rank, &i) in column.iter().enumerate() {
            let (low, high) = places[i].1;
            let (a, b) = widest_alone(&places, i).unwrap_or((low, high));
            painter.text(
                pos2(gutter_x, vel_y(plot, (a + b) / 2.0)),
                Align2::RIGHT_CENTER,
                dynamic((low + high) / 2.0),
                FontId::proportional(TEXT_SIZE),
                if i == selected { p.text } else { p.muted },
            );
            for &j in &column[rank + 1..] {
                let (a, b) = (low.max(places[j].1.0), high.min(places[j].1.1));
                if a < b {
                    painter.text(
                        pos2(gutter_x, vel_y(plot, (a + b) / 2.0)),
                        Align2::RIGHT_CENTER,
                        "xfade",
                        small.clone(),
                        p.muted,
                    );
                }
            }
        }
    }

    // Key names under the map: the Cs, and the instrument's lowest and highest keys.
    let y = area.bottom() + 10.0;
    let lowest = places.iter().map(|z| z.0.0).min().unwrap_or(0);
    let highest = places.iter().map(|z| z.0.1).max().unwrap_or(127);
    let marks: Vec<(f32, f32)> = [lowest, highest]
        .iter()
        .map(|&key| {
            let half = canvas::text_width(ui, &note_name(key), &small) / 2.0 + 4.0;
            (axis.centre(key) - half, axis.centre(key) + half)
        })
        .collect();
    for key in axis.keys().filter(|k| k % 12 == 0) {
        let name = note_name(key);
        let left = axis.x(key) + 2.0;
        let right = left + canvas::text_width(ui, &name, &small);
        if marks.iter().any(|&(a, b)| left < b && a < right) {
            continue;
        }
        painter.text(
            pos2(left, y),
            Align2::LEFT_CENTER,
            name,
            small.clone(),
            p.muted,
        );
    }
    for key in [lowest, highest] {
        let x = axis.centre(key);
        painter.vline(
            x,
            (area.bottom() + 1.0)..=(area.bottom() + 4.0),
            Stroke::new(1.0, p.muted),
        );
        painter.text(
            pos2(x, y),
            Align2::CENTER_CENTER,
            note_name(key),
            small.clone(),
            p.text,
        );
    }
    painter.text(
        pos2(rect.left(), y),
        Align2::LEFT_CENTER,
        "Keys",
        small,
        p.muted,
    );
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Event, Modifiers, PointerButton};
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use synth_core::instrument::Sound;

    use super::*;

    struct State {
        inst: Instrument,
        selected: usize,
        /// Where the zone map was drawn, gutter and key names included.
        map: Rect,
        axis: Option<KeyAxis>,
        changes: usize,
    }

    /// A harness showing the zone bar above the zone map for `inst`, which every frame
    /// checks is valid.
    fn harness(inst: Instrument) -> Harness<'static, State> {
        let mut harness = Harness::builder()
            .with_size(vec2(1280.0, 600.0))
            .with_step_dt(1.0 / 60.0)
            // The theme's menus fade in over 150 ms, about ten frames at this rate.
            .with_max_steps(12)
            .build_ui_state(
                theme::themed(|ui, state: &mut State| {
                    let full = ui.max_rect();
                    let bar = Rect::from_min_size(full.min, vec2(full.width(), 28.0));
                    let map = Rect::from_min_size(
                        pos2(full.left(), bar.bottom() + 8.0),
                        vec2(full.width(), MAP_BLOCK),
                    );
                    if zone_bar(ui, bar, &mut state.inst, &mut state.selected) {
                        state.changes += 1;
                    }
                    let axis = KeyAxis::new(&state.inst, map.left() + GUTTER, map.right());
                    let colour = theme::track_colour(0);
                    if zone_map(ui, map, &axis, &mut state.inst, &mut state.selected, colour) {
                        state.changes += 1;
                    }
                    state.map = map;
                    state.axis = Some(axis);
                    assert_eq!(state.inst.check(), Ok(()), "the instrument stays valid");
                    assert!(state.selected < state.inst.zones().len());
                }),
                State {
                    inst,
                    selected: 0,
                    map: Rect::NOTHING,
                    axis: None,
                    changes: 0,
                },
            );
        harness.run();
        harness
    }

    /// A zone over `keys` and `velocities` at `root`, its sound told apart by `gain`.
    fn zone(keys: (u8, u8), velocities: (f32, f32), root: u8, gain: f32) -> Zone {
        let mut sound = Sound::init();
        sound.tone_gain = gain;
        Zone {
            keys,
            velocities,
            root,
            fixed_pitch: false,
            choke: None,
            sound,
        }
    }

    fn instrument(zones: Vec<Zone>) -> Instrument {
        Instrument::from_zones("Test", zones).unwrap()
    }

    /// Three columns of keys, C3–B3, C4–B4 and C5–B5, each with a soft layer (0–0.6) and
    /// a loud one (0.4–1) crossfading; zone `i`'s tone gain is `i / 10`.
    fn layered() -> Instrument {
        let columns = [(48, 59), (60, 71), (72, 83)];
        let layers = [(0.0, 0.6), (0.4, 1.0)];
        let mut zones = Vec::new();
        for keys in columns {
            for velocities in layers {
                let gain = zones.len() as f32 / 10.0;
                zones.push(zone(keys, velocities, keys.0 + 6, gain));
            }
        }
        instrument(zones)
    }

    fn keys(h: &Harness<'_, State>) -> Vec<(u8, u8)> {
        h.state().inst.zones().iter().map(|z| z.keys).collect()
    }

    fn velocities(h: &Harness<'_, State>) -> Vec<(f32, f32)> {
        h.state()
            .inst
            .zones()
            .iter()
            .map(|z| z.velocities)
            .collect()
    }

    fn gains(h: &Harness<'_, State>) -> Vec<f32> {
        h.state()
            .inst
            .zones()
            .iter()
            .map(|z| z.sound.tone_gain)
            .collect()
    }

    fn axis(h: &Harness<'_, State>) -> KeyAxis {
        h.state().axis.unwrap()
    }

    /// The zones' area inside the map as drawn.
    fn zones_area(h: &Harness<'_, State>) -> Rect {
        let map = h.state().map;
        plot(Rect::from_min_max(
            pos2(axis(h).left(), map.top()),
            pos2(map.right(), map.top() + MAP_HEIGHT),
        ))
    }

    /// The middle of `key` at velocity `v`.
    fn at(h: &Harness<'_, State>, key: u8, v: f32) -> Pos2 {
        pos2(axis(h).centre(key), vel_y(zones_area(h), v))
    }

    /// The left edge of `key` at velocity `v`.
    fn edge(h: &Harness<'_, State>, key: u8, v: f32) -> Pos2 {
        pos2(axis(h).x(key), vel_y(zones_area(h), v))
    }

    fn click(h: &mut Harness<'_, State>, pos: Pos2, button: PointerButton) {
        h.hover_at(pos);
        h.run();
        for pressed in [true, false] {
            h.event(Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        h.run();
    }

    fn drag(h: &mut Harness<'_, State>, from: Pos2, to: Pos2) {
        h.hover_at(from);
        h.run();
        h.drag_at(from);
        h.run();
        for k in 1..=8 {
            h.hover_at(from + (to - from) * (k as f32 / 8.0));
            h.run();
        }
        h.drop_at(to);
        h.run();
    }

    fn press(h: &mut Harness<'_, State>, label: &str) {
        h.get_by_label(label).click();
        h.run();
    }

    /// Types `text` into the field named `name` and presses Enter.
    fn type_into(h: &mut Harness<'_, State>, name: &str, text: &str) {
        h.get_by_label(name).click();
        h.run();
        h.get_by_label(name).type_text(text);
        h.run();
        h.key_press(Key::Enter);
        h.run();
    }

    #[test]
    fn the_key_axis_shows_c3_to_c8_or_every_key_the_instrument_needs() {
        let axis = KeyAxis::new(&layered(), 100.0, 100.0 + 61.0 * 10.0);
        assert_eq!(axis.keys(), 48..=108);
        assert_eq!(axis.x(48), 100.0);
        assert_eq!(axis.span(60, 61), (220.0, 240.0));
        assert_eq!(axis.centre(60), 225.0);
        assert_eq!(axis.span(108, 108).1, 710.0);
        assert_eq!(axis.key_at(225.0), Some(60));
        assert_eq!(axis.key_at(99.0), None);
        assert_eq!(axis.key_at(710.5), None);

        let axis = KeyAxis::new(&Instrument::init(), 0.0, 1280.0);
        assert_eq!(axis.keys(), 0..=127);
        assert_eq!(axis.span(0, 0), (0.0, 10.0));
        let low = instrument(vec![zone((30, 40), (0.0, 1.0), 35, 1.0)]);
        assert_eq!(KeyAxis::new(&low, 0.0, 100.0).keys(), 24..=108);
        let high = instrument(vec![zone((60, 115), (0.0, 1.0), 60, 1.0)]);
        assert_eq!(KeyAxis::new(&high, 0.0, 100.0).keys(), 48..=120);
    }

    #[test]
    fn splitting_at_a_key_splits_every_layer_and_keeps_their_sounds_and_roots() {
        let mut inst = layered();
        assert_eq!(split_at_key(&mut inst, 3, 65), Ok(4));
        assert_eq!(inst.check(), Ok(()));
        let zones = inst.zones();
        assert_eq!(zones.len(), 8);
        let halves = [
            (2, (60, 64), 0.0),
            (3, (65, 71), 0.0),
            (4, (60, 64), 0.4),
            (5, (65, 71), 0.4),
        ];
        for (i, keys, soft) in halves {
            assert_eq!((zones[i].keys, zones[i].velocities.0), (keys, soft));
            assert_eq!(zones[i].root, 66);
        }
        assert_eq!(zones[4].sound.tone_gain, 0.3);
        assert_eq!(zones[5].sound.tone_gain, 0.3);

        let before = inst.clone();
        assert!(split_at_key(&mut inst, 2, 60).is_err(), "its lowest key");
        assert!(split_at_key(&mut inst, 2, 70).is_err(), "outside it");
        assert_eq!(inst, before);
    }

    #[test]
    fn splitting_at_a_velocity_is_refused_where_three_layers_would_overlap() {
        let mut inst = layered();
        assert_eq!(split_at_velocity(&mut inst, 0, 0.2), Ok(0));
        assert_eq!(inst.zones()[0].velocities, (0.0, 0.2));
        assert_eq!(inst.zones()[1].velocities, (0.2, 0.6));
        assert_eq!(inst.zones()[1].sound.tone_gain, 0.0);
        assert_eq!(inst.check(), Ok(()));

        let before = inst.clone();
        assert_eq!(split_at_velocity(&mut inst, 1, 0.5), Err(THREE_LAYERS));
        assert!(split_at_velocity(&mut inst, 1, 0.7).is_err(), "outside it");
        assert_eq!(inst, before);
        // The button splits in the middle of where it plays alone, 0.6 to 1.
        assert_eq!(
            available(&places(&inst), 2, Action::SplitAtVelocity),
            Ok(())
        );
        assert_eq!(middle_velocity(&places(&inst), 2), Some(102.0 / MIDI));
    }

    #[test]
    fn merging_sideways_needs_the_same_layers_and_keeps_this_sides_sounds() {
        let mut inst = layered();
        assert_eq!(merge(&mut inst, 3, Direction::Right), Ok(3));
        assert_eq!(inst.check(), Ok(()));
        let zones = inst.zones();
        assert_eq!(zones.len(), 4);
        assert_eq!((zones[2].keys, zones[3].keys), ((60, 83), (60, 83)));
        assert_eq!(
            (zones[2].sound.tone_gain, zones[3].sound.tone_gain),
            (0.2, 0.3)
        );
        assert_eq!(zones[3].root, 66);

        let mut inst = instrument(vec![
            zone((48, 59), (0.0, 0.6), 54, 0.0),
            zone((48, 59), (0.4, 1.0), 54, 0.1),
            zone((64, 71), (0.0, 1.0), 66, 0.2),
        ]);
        let before = inst.clone();
        assert_eq!(
            merge(&mut inst, 2, Direction::Left),
            Err("The zones on the left have other velocity layers")
        );
        assert_eq!(
            merge(&mut inst, 2, Direction::Right),
            Err("There is no zone on the right")
        );
        assert_eq!(inst, before);
        assert_eq!(merge(&mut inst, 1, Direction::Below), Ok(0));
        assert_eq!(inst.zones()[0].velocities, (0.0, 1.0));
        assert_eq!(inst.zones()[0].sound.tone_gain, 0.1);
        // Now both sides have one layer: across the gap, the left zone's sound plays.
        assert_eq!(merge(&mut inst, 0, Direction::Right), Ok(0));
        assert_eq!(inst.zones().len(), 1);
        assert_eq!(inst.zones()[0].keys, (48, 71));
        assert_eq!(
            available(&places(&inst), 0, Action::Merge),
            Err("The instrument has one zone")
        );
    }

    #[test]
    fn layer_names_follow_each_layers_middle_velocity() {
        let inst = layered();
        assert_eq!(layer_name(&inst, 0), Some("p"));
        assert_eq!(layer_name(&inst, 1), Some("f"));
        assert_eq!(layer_name(&Instrument::init(), 0), None);
        let three = instrument(vec![
            zone((60, 71), (0.0, 0.45), 66, 1.0),
            zone((60, 71), (0.35, 0.75), 66, 1.0),
            zone((60, 71), (0.65, 1.0), 66, 1.0),
        ]);
        let names: Vec<_> = (0..3).map(|i| layer_name(&three, i)).collect();
        assert_eq!(names, [Some("pp"), Some("mf"), Some("ff")]);
    }

    #[test]
    fn typed_keys_and_velocities_parse_as_shown() {
        assert_eq!(parse_keys("G4–A4"), Some((67, 69)));
        assert_eq!(parse_keys(" g4-a4 "), Some((67, 69)));
        assert_eq!(parse_keys("C-1-C0"), Some((0, 12)));
        assert_eq!(parse_keys("C-1"), Some((0, 0)));
        assert_eq!(parse_keys("G4 to A4"), None);
        assert_eq!(parse_velocities("45–95"), Some((45, 95)));
        assert_eq!(parse_velocities("0-127"), Some((0, 127)));
        assert_eq!(parse_velocities("0-128"), None);
        assert_eq!(parse_velocities("64"), None);
    }

    #[test]
    fn clicking_a_zone_selects_it_and_changes_nothing() {
        let mut h = harness(layered());
        let pos = at(&h, 66, 0.9);
        click(&mut h, pos, PointerButton::Primary);
        assert_eq!(h.state().selected, 3);
        // In a crossfade, the selected zone keeps the click.
        let pos = at(&h, 66, 0.5);
        click(&mut h, pos, PointerButton::Primary);
        assert_eq!(h.state().selected, 3);
        let pos = at(&h, 50, 0.1);
        click(&mut h, pos, PointerButton::Primary);
        assert_eq!(h.state().selected, 0);
        assert_eq!(h.state().inst, layered());
        assert_eq!(h.state().changes, 0);
        h.get_by_role_and_label(Role::Canvas, "Zone map");
    }

    #[test]
    fn split_key_splits_the_zone_and_its_layers_at_its_middle_key() {
        let mut h = harness(Instrument::init());
        press(&mut h, "Split key");
        assert_eq!(keys(&h), [(0, 63), (64, 127)]);
        assert_eq!(h.state().selected, 0);

        let mut h = harness(layered());
        let pos = at(&h, 66, 0.9);
        click(&mut h, pos, PointerButton::Primary);
        press(&mut h, "Split key");
        assert_eq!(keys(&h)[2..6], [(60, 65), (66, 71), (60, 65), (66, 71)]);
        assert_eq!(h.state().selected, 4, "the loud layer's lower half");
        assert_eq!(h.state().changes, 1);
    }

    #[test]
    fn the_menu_splits_at_the_key_under_the_pointer() {
        let mut h = harness(layered());
        let pos = at(&h, 65, 0.2);
        click(&mut h, pos, PointerButton::Secondary);
        assert_eq!(h.state().selected, 2, "right-clicking selects the zone");
        press(&mut h, "Split at F4");
        assert_eq!(keys(&h)[2..6], [(60, 64), (65, 71), (60, 64), (65, 71)]);
        assert_eq!(h.state().selected, 2);
    }

    #[test]
    fn split_velocity_and_the_menu_split_layers_where_the_rules_allow() {
        let mut h = harness(Instrument::init());
        press(&mut h, "Split velocity");
        let middle = 64.0 / MIDI;
        assert_eq!(velocities(&h), [(0.0, middle), (middle, 1.0)]);

        let mut h = harness(layered());
        let pos = at(&h, 54, 0.2);
        click(&mut h, pos, PointerButton::Secondary);
        press(&mut h, "Split at velocity 25");
        let split = 25.0 / MIDI;
        assert_eq!(velocities(&h)[..2], [(0.0, split), (split, 0.6)]);

        // At 66 the new layer would overlap both the one below it and the loud one.
        let pos = at(&h, 54, 0.52);
        click(&mut h, pos, PointerButton::Secondary);
        assert_eq!(h.state().selected, 1);
        crate::actions::rest_on(&mut h, "Split at velocity 66");
        h.get_by_label(THREE_LAYERS);
        let before = h.state().inst.clone();
        press(&mut h, "Split at velocity 66");
        assert_eq!(h.state().inst, before);
    }

    #[test]
    fn merge_joins_the_columns_beside_layer_by_layer() {
        let mut h = harness(layered());
        let pos = at(&h, 66, 0.2);
        click(&mut h, pos, PointerButton::Primary);
        press(&mut h, "Merge");
        press(&mut h, "Merge with the zone on the left");
        assert_eq!(keys(&h), [(48, 71), (48, 71), (72, 83), (72, 83)]);
        assert_eq!(gains(&h), [0.2, 0.3, 0.4, 0.5]);
        assert_eq!(h.state().selected, 0);
        press(&mut h, "Merge");
        press(&mut h, "Merge with the zone on the right");
        assert_eq!(keys(&h), [(48, 83), (48, 83)]);
        assert_eq!(gains(&h), [0.2, 0.3]);
    }

    #[test]
    fn merge_joins_the_layers_below_and_above() {
        let mut h = harness(layered());
        let pos = at(&h, 66, 0.9);
        click(&mut h, pos, PointerButton::Primary);
        press(&mut h, "Merge");
        press(&mut h, "Merge with the softer zone");
        assert_eq!(h.state().inst.zones().len(), 5);
        let zone = &h.state().inst.zones()[2];
        assert_eq!((zone.keys, zone.velocities), ((60, 71), (0.0, 1.0)));
        assert_eq!(zone.sound.tone_gain, 0.3, "the selected zone's sound");
        assert_eq!(h.state().selected, 2);

        let mut h = harness(Instrument::init());
        press(&mut h, "Split velocity");
        press(&mut h, "Merge");
        press(&mut h, "Merge with the louder zone");
        assert_eq!(velocities(&h), [(0.0, 1.0)]);
    }

    #[test]
    fn a_merge_the_zones_dont_allow_is_refused_and_says_why() {
        let mut h = harness(instrument(vec![
            zone((48, 59), (0.0, 0.6), 54, 0.0),
            zone((48, 59), (0.4, 1.0), 54, 0.1),
            zone((60, 71), (0.0, 1.0), 66, 0.2),
        ]));
        let pos = at(&h, 66, 0.5);
        click(&mut h, pos, PointerButton::Primary);
        press(&mut h, "Merge");
        let before = h.state().inst.clone();
        crate::actions::rest_on(&mut h, "Merge with the zone on the left");
        h.get_by_label("The zones on the left have other velocity layers");
        h.get_by_role_and_label(Role::Button, "Merge with the zone on the left")
            .click();
        h.run();
        assert_eq!(h.state().inst, before);
        assert_eq!(h.state().changes, 0);
    }

    #[test]
    fn dragging_a_key_edge_moves_every_layer_and_a_touching_neighbour() {
        let mut h = harness(layered());
        let pos = at(&h, 66, 0.2);
        click(&mut h, pos, PointerButton::Primary);
        let (from, to) = (edge(&h, 60, 0.3) + vec2(1.0, 0.0), edge(&h, 56, 0.3));
        drag(&mut h, from, to);
        assert_eq!(
            keys(&h),
            [(48, 55), (48, 55), (56, 71), (56, 71), (72, 83), (72, 83)]
        );

        // A neighbour with a gap before it stops the edge.
        let mut inst = layered();
        let mut places = places(&inst);
        places[4].0 = (75, 83);
        places[5].0 = (75, 83);
        inst.set_places(&places).unwrap();
        let mut h = harness(inst);
        let pos = at(&h, 66, 0.2);
        click(&mut h, pos, PointerButton::Primary);
        let (from, to) = (edge(&h, 72, 0.3) - vec2(1.0, 0.0), edge(&h, 80, 0.3));
        drag(&mut h, from, to);
        assert_eq!(keys(&h)[2..], [(60, 74), (60, 74), (75, 83), (75, 83)]);
    }

    #[test]
    fn dragging_a_velocity_edge_makes_a_crossfade_and_stops_before_a_third_layer() {
        let mut h = harness(instrument(vec![
            zone((60, 71), (0.0, 0.3), 66, 0.0),
            zone((60, 71), (0.35, 0.8), 66, 0.1),
            zone((60, 71), (0.7, 1.0), 66, 0.2),
        ]));
        let (from, to) = (at(&h, 66, 0.3), at(&h, 66, 0.95));
        drag(&mut h, from, to);
        let loud = velocities(&h)[0].1;
        assert!(loud > 0.35, "it crossfades with the layer above");
        assert_eq!(loud, 88.0 / MIDI, "it stops where the top layer starts");

        // Its bottom edge comes up, and stops where the layer above starts (0.35, between
        // MIDI 44 and 45): any higher, it would lie inside that layer, and notes just above
        // its top would jump from it straight back to that layer.
        let (from, to) = (at(&h, 66, 0.0) - vec2(0.0, 1.0), at(&h, 66, 0.95));
        drag(&mut h, from, to);
        assert_eq!(velocities(&h)[0], (44.0 / MIDI, 88.0 / MIDI));

        // Its top edge comes down, and stops a step above its bottom.
        let (from, to) = (at(&h, 66, 88.0 / MIDI), at(&h, 66, 0.0));
        drag(&mut h, from, to);
        assert_eq!(velocities(&h)[0], (44.0 / MIDI, 45.0 / MIDI));
    }

    #[test]
    fn typing_keys_root_and_velocity_sets_the_selected_zone() {
        let mut h = harness(layered());
        type_into(&mut h, "Keys", "C3–A3");
        assert_eq!(keys(&h)[..2], [(48, 57), (48, 57)], "with its layer");
        type_into(&mut h, "Root", "G#3");
        assert_eq!(h.state().inst.zones()[0].root, 56);
        type_into(&mut h, "Velocity", "0–70");
        assert_eq!(velocities(&h)[0], (0.0, 70.0 / MIDI));
        assert_eq!(h.get_by_label("Velocity").value().as_deref(), Some("0–70"));
        assert_eq!(h.state().changes, 3);
    }

    #[test]
    fn a_typed_place_the_rules_refuse_leaves_the_instrument_and_says_why() {
        let mut h = harness(layered());
        type_into(&mut h, "Keys", "C3–D4");
        assert_eq!(h.state().inst, layered());
        h.get_by_label(&refusal(InstrumentError::ZonesOverlap(0, 2)));
        assert_eq!(h.get_by_label("Keys").value().as_deref(), Some("C3–D4"));

        type_into(&mut h, "Root", "H4");
        h.get_by_label("Type a key such as G#4");
        type_into(&mut h, "Velocity", "90–10");
        h.get_by_label("The softest velocity comes first");
        assert_eq!(h.state().inst, layered());
        assert_eq!(h.state().changes, 0);
    }

    #[test]
    fn fixed_pitch_and_the_choke_group_set_the_selected_zone() {
        let mut h = harness(Instrument::init());
        h.get_by_role_and_label(Role::Switch, "Fixed pitch").click();
        h.run();
        assert!(h.state().inst.zones()[0].fixed_pitch);
        h.get_by_role_and_label(Role::ComboBox, "Choke").click();
        h.run();
        press(&mut h, "3");
        assert_eq!(h.state().inst.zones()[0].choke, Some(3));
        assert_eq!(h.state().changes, 2);
    }
}
