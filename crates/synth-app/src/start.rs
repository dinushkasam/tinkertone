//! The start screen (MVP design §2.12): a sheet over the dimmed window, shown on launch
//! and from File → Start screen. It starts a new song from a template, opens a demo song
//! or a recent one, starts a guided tour or a lesson, and offers the copies autosave kept
//! of songs left unsaved (§2.13). Whatever it opens replaces the song as New does, asking
//! first about unsaved changes.

use std::path::Path;
use std::sync::{Arc, LazyLock};
use std::time::SystemTime;

use eframe::egui::{
    Align, Align2, Button, Color32, ComboBox, Context, DragValue, FontFamily, FontId, Frame, Id,
    Layout, Margin, Modal, Painter, Rect, Response, RichText, Role, ScrollArea, Sense, Stroke,
    StrokeKind, Ui, Vec2, Visuals, WidgetInfo, pos2, vec2,
};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_ADD, ICON_CHECK_CIRCLE, ICON_CLOSE, ICON_DESCRIPTION, ICON_FOLDER_OPEN, ICON_MUSIC_NOTE,
    ICON_RESTORE,
};
use synth_core::instrument::{Category, Instrument};
use synth_core::mix::SEND_OFF_DB;
use synth_core::song::{BPM_RANGE, Project, TimeSignature, Track};

use crate::actions::{self, Action};
use crate::autosave::LeftOver;
use crate::explain::Explanation;
use crate::file_menu::{FileMenu, Pending};
use crate::lessons;
use crate::library::{self, Library};
use crate::project_file;
use crate::theme::{
    self, CONTROL_HEIGHT, CONTROL_RADIUS, INLINE_ICON_SIZE, PANEL_RADIUS, Palette, SMALL_SIZE,
    TEXT_SIZE, TOOLBAR_ICON_SIZE,
};
use crate::tours::{Course, TOURS, Tours};
use crate::widgets::canvas::soft;

/// The sheet's widest, the padding inside it, and the least room left around it.
const SHEET_WIDTH: f32 = 1120.0;
pub const PAD: f32 = 32.0;
pub const MARGIN: f32 = 24.0;
/// The gap between the columns; the left one takes this share of the rest.
const COLUMN_GAP: f32 = 40.0;
const LEFT_SHARE: f32 = 0.62;
/// The space under a section's heading, and between sections.
const HEADING_GAP: f32 = 12.0;
const SECTION_GAP: f32 = 32.0;
/// Heights of a template card, a demo card, a recent song's row and a recovered copy's
/// notice.
const TEMPLATE_HEIGHT: f32 = 132.0;
const DEMO_HEIGHT: f32 = 184.0;
const LIST_ROW: f32 = 40.0;
const NOTICE_HEIGHT: f32 = 56.0;
/// The least room the tours and lessons scroll in: Demo songs' height, beside them, a
/// heading and over four rows. With less, Demo songs wouldn't fit either, so the body under
/// the header scrolls as a whole instead.
const COURSE_ROOM: f32 = 24.0 + HEADING_GAP + DEMO_HEIGHT;
/// A demo's preview shows its first bars.
const PREVIEW_BARS: u32 = 8;
/// The longest song the length field allows, in bars, as the transport's.
const MAX_BARS: u32 = 999;

/// A template's track: its name, its instrument (embedded in the Library), its gain and
/// its reverb send. The lessons' songs take theirs too.
pub struct Part {
    name: &'static str,
    instrument: &'static str,
    category: Category,
    gain_db: f32,
    reverb_db: f32,
}

impl Part {
    /// A track for the part, playing `instrument`.
    pub fn track(&self, instrument: Arc<Instrument>) -> Track {
        let mut track = Track::new(self.name, Instrument::init());
        track.instrument = instrument;
        track.gain_db = self.gain_db;
        track.sends_db[0] = self.reverb_db;
        track
    }

    /// The part's instrument, read from the app's own.
    pub fn instrument(&self) -> Instrument {
        library::built_in(self.instrument, self.category)
    }
}

pub const PIANO: Part = Part {
    name: "Piano",
    instrument: "Grand piano",
    category: Category::Keys,
    gain_db: -2.0,
    reverb_db: -12.0,
};
const VIOLIN: Part = Part {
    name: "Violin",
    instrument: "Violin",
    category: Category::Strings,
    gain_db: -3.0,
    reverb_db: -10.0,
};
pub const FLUTE: Part = Part {
    name: "Flute",
    instrument: "Flute",
    category: Category::Woodwinds,
    gain_db: -4.0,
    reverb_db: -10.0,
};
const GUITAR: Part = Part {
    name: "Guitar",
    instrument: "Acoustic guitar",
    category: Category::Guitars,
    gain_db: -3.0,
    reverb_db: -14.0,
};
// The bass stays dry, under the others. Its gain keeps it as loud as Classic synth's Bass
// was at −6 dB: 3.5 dB up, as the band demo's bass line measures (T9.7).
pub const BASS: Part = Part {
    name: "Bass",
    instrument: "Electric bass",
    category: Category::Bass,
    gain_db: -2.5,
    reverb_db: SEND_OFF_DB,
};
pub const DRUMS: Part = Part {
    name: "Drums",
    instrument: "Drums",
    category: Category::Drums,
    gain_db: -3.0,
    reverb_db: -20.0,
};

/// A template: its name, what it sets up, and its tracks in order.
struct Template {
    name: &'static str,
    help: &'static str,
    parts: &'static [Part],
}

const TEMPLATES: [Template; 5] = [
    Template {
        name: "Empty",
        help: "One track with the Init sound, to start from scratch.",
        parts: &[],
    },
    Template {
        name: "Piano solo",
        help: "A track with the Grand piano.",
        parts: &[PIANO],
    },
    Template {
        name: "Classical trio",
        help: "Tracks for the Grand piano, the Violin and the Flute.",
        parts: &[PIANO, VIOLIN, FLUTE],
    },
    Template {
        name: "Folk band",
        help: "Tracks for the Flute, the Acoustic guitar, the Electric bass and the Drums.",
        parts: &[FLUTE, GUITAR, BASS, DRUMS],
    },
    Template {
        name: "Band",
        help: "Tracks for the Grand piano, the Acoustic guitar, the Electric bass and the Drums.",
        parts: &[PIANO, GUITAR, BASS, DRUMS],
    },
];

/// The demo songs: name, what they are, their file, and their explanation (beta design
/// §6.7), built into the app.
const DEMOS: [(&str, &str, &[u8], &str); 3] = [
    (
        "Canon in D",
        "Pachelbel",
        include_bytes!("../../../examples/canon-in-d.synth.json"),
        include_str!("../../../examples/canon-in-d.explain.json"),
    ),
    (
        "The Lantern Road",
        "A jig in D Dorian",
        include_bytes!("../../../examples/the-lantern-road.synth.json"),
        include_str!("../../../examples/the-lantern-road.explain.json"),
    ),
    (
        "Band demo",
        "Piano, guitar, bass, drums",
        include_bytes!("../../../examples/band-demo.synth.json"),
        include_str!("../../../examples/band-demo.explain.json"),
    ),
];

/// The demo songs, read the first time they are wanted.
static DEMO_SONGS: LazyLock<Vec<Project>> = LazyLock::new(|| {
    (DEMOS.iter())
        .map(|(_, _, bytes, _)| {
            synth_core::file::project_from_bytes(bytes).expect("the demo songs are valid")
        })
        .collect()
});

/// The demo songs' explanations, read the first time they are wanted.
static EXPLANATIONS: LazyLock<Vec<Explanation>> = LazyLock::new(|| {
    (DEMOS.iter())
        .map(|(_, _, _, json)| serde_json::from_str(json).expect("the explanations are valid"))
        .collect()
});

/// Opening demo song `i` as a new song, with the demo's name but no file of its own.
pub fn demo(i: usize) -> Pending {
    Pending::New(Box::new(DEMO_SONGS[i].clone()), Some(DEMOS[i].0))
}

/// The explanation of the demo song, or the lesson's song, named `name`.
pub fn explanation(name: &str) -> Option<&'static Explanation> {
    match DEMOS.iter().position(|demo| demo.0 == name) {
        Some(i) => Some(&EXPLANATIONS[i]),
        None => lessons::explanation(name),
    }
}

/// Each demo song, by name.
#[cfg(test)]
pub fn demos() -> impl Iterator<Item = (&'static str, &'static Project)> {
    DEMOS.iter().map(|demo| demo.0).zip(DEMO_SONGS.iter())
}

/// The start screen: whether it shows, and the new song's settings.
pub struct StartScreen {
    open: bool,
    /// The template the new song starts from, by its place in [`TEMPLATES`].
    template: usize,
    /// A song with no tracks of its own yet, holding the new song's tempo, time
    /// signature and length.
    song: Project,
    /// Whether the tours and lessons scrolled on their own last frame, rather than with
    /// the body; none until the screen first shows.
    courses_scroll: Option<bool>,
}

/// What was chosen on the start screen this frame.
enum Choice {
    /// Starts the new song.
    Create,
    /// Replaces the song, asking first about unsaved changes.
    Replace(Pending),
    /// Shows Open…'s dialog.
    Open,
    /// Deletes a left-over copy.
    Discard(usize),
    /// Starts a guided tour or a lesson.
    Course(Course),
}

impl StartScreen {
    /// Open, as at launch.
    pub fn new() -> Self {
        Self {
            open: true,
            template: 0,
            song: Project::default(),
            courses_scroll: None,
        }
    }

    #[cfg(test)]
    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn open(&mut self) {
        self.open = true;
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Shows the start screen while it is open, and does what is chosen on it through
    /// `files`, the File menu: replacing `project` asks first about unsaved changes, and
    /// a template's instruments come from `library`. A tour or lesson chosen starts through
    /// `tours`. While `locked` (an instrument file dialog is open), Open… waits. Returns
    /// whether `project` was replaced.
    pub fn show(
        &mut self,
        ctx: &Context,
        files: &mut FileMenu,
        library: &mut Library,
        project: &mut Project,
        locked: bool,
        tours: &mut Tours,
    ) -> bool {
        if !self.open {
            return false;
        }
        let visuals = ctx.global_style().visuals.clone();
        let p = theme::palette(&visuals);
        let window = ctx.content_rect();
        let width = (window.width() - 2.0 * MARGIN).min(SHEET_WIDTH) - 2.0 * PAD;
        let height = window.height() - 2.0 * (MARGIN + PAD);
        let mut choice = None;
        let frame = sheet_frame(&p, &visuals);
        let modal = Modal::new(Id::unique("start screen"))
            .backdrop_color(scrim(&p, visuals.dark_mode))
            .frame(frame)
            .show(ctx, |ui| {
                ui.set_width(width);
                // The area keeps last frame's size; the sheet may grow to fit the window.
                ui.set_max_height(height);
                let bottom = ui.max_rect().top() + height;
                let welcome = "Start a new song, pick up where you left off, or take a short \
                               tour.";
                let close = "Closes the start screen. File → Start screen brings it back.";
                let title = "Welcome to TinkerTone";
                if header(ui, &p, ICON_MUSIC_NOTE, title, welcome, close) {
                    self.open = false;
                }
                ui.add_space(24.0);
                // The header stays put; under it only the tours and lessons scroll, unless
                // they would be left too little room, when the whole body does.
                let room = bottom - ui.cursor().top();
                ScrollArea::vertical()
                    .id_salt("start screen body")
                    .max_height(room)
                    .show(ui, |ui| {
                        let end = ui.cursor().top() + room;
                        self.contents(ui, &p, files, tours, locked, end, &mut choice)
                    });
            });
        if modal.should_close() {
            self.open = false;
        }
        match choice {
            Some(Choice::Create) => {
                let song = self.new_song(library);
                files.ask(ctx, Pending::New(Box::new(song), None), project)
            }
            Some(Choice::Replace(pending)) => files.ask(ctx, pending, project),
            Some(Choice::Open) => files.run(ctx, Action::Open, project),
            Some(Choice::Discard(i)) => {
                files.discard(i);
                false
            }
            Some(Choice::Course(course)) => tours.start(course, ctx, files, project),
            None => false,
        }
    }

    /// The new song: the chosen template's tracks, with the chosen tempo, time signature
    /// and length.
    fn new_song(&self, library: &mut Library) -> Project {
        let mut song = self.song.clone();
        for (i, part) in TEMPLATES[self.template].parts.iter().enumerate() {
            let track = part.track(library.embedded(part.instrument, part.category));
            if i == 0 {
                *song.track_mut(0).expect("a song has a track") = track;
            } else {
                song.add_track(track);
            }
        }
        song
    }

    /// Under the header: the recovered copies, then New song beside the recent songs, and
    /// the demo songs beside the tours and lessons, which scroll in the room left above
    /// `end`, the body's bottom.
    #[allow(clippy::too_many_arguments)]
    fn contents(
        &mut self,
        ui: &mut Ui,
        p: &Palette,
        files: &FileMenu,
        tours: &Tours,
        locked: bool,
        end: f32,
        choice: &mut Option<Choice>,
    ) {
        for (i, left) in files.left_over().iter().enumerate() {
            recovered(ui, p, i, left, choice);
            ui.add_space(8.0);
        }
        ui.add_space(SECTION_GAP - 8.0);
        let left = (ui.available_width() - COLUMN_GAP) * LEFT_SHARE;
        // Two rows of two columns, so the second row's headings line up. `column` draws
        // the left one when given true.
        let row = |ui: &mut Ui, column: &mut dyn FnMut(&mut Ui, bool)| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = COLUMN_GAP;
                ui.vertical(|ui| {
                    ui.set_width(left);
                    column(ui, true);
                });
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    column(ui, false);
                });
            });
        };
        row(ui, &mut |ui, left| match left {
            true => self.new_song_section(ui, p, choice),
            false => recent(ui, p, files, locked, choice),
        });
        ui.add_space(SECTION_GAP);
        row(ui, &mut |ui, left| match left {
            true => demo_songs(ui, p, choice),
            // While a tour or lesson runs (a checklist step gives the File menu free rein),
            // another can't start over it.
            false => {
                let was = self.courses_scroll;
                let scrolls = ui
                    .add_enabled_ui(!tours.running(), |ui| {
                        let room = end - ui.cursor().top();
                        let scrolls = room >= COURSE_ROOM;
                        // The rows keep their ids either way, so a focused one stays
                        // focused, and shows, when the window's size moves it across.
                        let reveal = was.is_some_and(|was| was != scrolls);
                        let mut courses = |ui: &mut Ui| {
                            tour_list(ui, p, tours, reveal, choice);
                            lesson_list(ui, p, tours, reveal, choice);
                        };
                        match scrolls {
                            true => {
                                ScrollArea::vertical()
                                    .id_salt("start screen courses")
                                    .max_height(room)
                                    .show(ui, courses);
                            }
                            false => courses(ui),
                        }
                        scrolls
                    })
                    .inner;
                self.courses_scroll = Some(scrolls);
            }
        });
    }

    /// New song: the templates as cards, then tempo, time signature, length and Create.
    fn new_song_section(&mut self, ui: &mut Ui, p: &Palette, choice: &mut Option<Choice>) {
        heading(ui, p, "New song", |ui| {
            ui.label(
                RichText::new("Templates set up the tracks and instruments")
                    .size(SMALL_SIZE)
                    .color(p.muted),
            );
        });
        let gap = 8.0;
        let count = TEMPLATES.len() as f32;
        let width = (ui.available_width() - gap * (count - 1.0)) / count;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for (i, template) in TEMPLATES.iter().enumerate() {
                let card = template_card(ui, p, vec2(width, TEMPLATE_HEIGHT), template, {
                    i == self.template
                });
                if card.clicked() {
                    self.template = i;
                }
            }
        });
        ui.add_space(16.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let label = ui.label("Tempo");
            let mut bpm = self.song.tempo().at(0).bpm;
            let field = DragValue::new(&mut bpm)
                .range(BPM_RANGE)
                .speed(0.5)
                .max_decimals(1)
                .suffix(" BPM");
            let field = ui.add(field).labelled_by(label.id);
            actions::describe(field, "Tempo", "The new song's beats per minute.", Ok(()));
            self.song.set_tempo(0, bpm);
            ui.add_space(12.0);

            ui.label("Time signature");
            let sig = self.song.meter().at(0).signature;
            let mut chosen = sig;
            let menu = ui.name_inputs("Time signature", |ui| {
                ComboBox::from_id_salt("new song's time signature")
                    .selected_text(sig.to_string())
                    .width(56.0)
                    .show_ui(ui, |ui| {
                        for choice in TimeSignature::CHOICES {
                            ui.selectable_value(&mut chosen, choice, choice.to_string());
                        }
                    })
            });
            let help = "Beats in a bar, and the note value of a beat, for the new song.";
            actions::describe(menu.response, "Time signature", help, Ok(()));
            if chosen != sig {
                self.song.set_time_signature(0, chosen);
            }
            ui.add_space(12.0);

            let label = ui.label("Length");
            let meter = self.song.meter();
            let mut bars = meter.bar(self.song.length());
            let unit = if bars == 1 { " bar" } else { " bars" };
            let field = DragValue::new(&mut bars)
                .range(1..=MAX_BARS)
                .speed(0.05)
                .suffix(unit);
            let field = ui.add(field).labelled_by(label.id);
            let help = "The new song's length in bars. It grows as you write past its end.";
            actions::describe(field, "Length", help, Ok(()));
            if let Some(length) = meter.bar_tick(bars) {
                self.song.set_length(length);
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let create = Button::new(RichText::new("Create").color(theme::text_on(p.accent)))
                    .fill(p.accent)
                    .min_size(vec2(0.0, CONTROL_HEIGHT + 4.0));
                let help = "Starts a new song from the chosen template, with this tempo, \
                            time signature and length.";
                if actions::describe(ui.add(create), "Create", help, Ok(())).clicked() {
                    *choice = Some(Choice::Create);
                }
            });
        });
    }
}

/// A sheet's frame: the panel colour, its border, rounded, padded, with a window's shadow.
pub fn sheet_frame(p: &Palette, visuals: &Visuals) -> Frame {
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(PANEL_RADIUS)
        .inner_margin(PAD as i8)
        .shadow(visuals.window_shadow)
}

/// What dims the window behind the sheet: the background in the dark theme, the text
/// colour in the light one, partly transparent.
pub fn scrim(p: &Palette, dark: bool) -> Color32 {
    let (c, alpha) = if dark {
        (p.background, 200)
    } else {
        (p.text, 120)
    };
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

/// A sheet's header: `icon` on an accent badge, `title` over `line`, and a close button
/// that `close_help` explains. True when that is clicked.
pub fn header(
    ui: &mut Ui,
    p: &Palette,
    icon: MaterialIcon,
    title: &str,
    line: &str,
    close_help: &str,
) -> bool {
    ui.horizontal(|ui| {
        let (badge, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(badge, PANEL_RADIUS, soft(p, p.accent, 0.18));
        icon_at(painter, badge.center(), icon, TOOLBAR_ICON_SIZE, p.accent);
        ui.add_space(8.0);
        // The close button first, so the text wraps in the width it leaves.
        ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
            let close = Button::new(
                RichText::new(ICON_CLOSE.codepoint)
                    .font(FontId::new(TOOLBAR_ICON_SIZE, ICON_CLOSE.font_family())),
            );
            let close = ui.add(close);
            close.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Close"));
            let clicked = actions::describe(close, "Close", close_help, Ok(())).clicked();
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.label(
                    RichText::new(title)
                        .font(theme::heading_font())
                        .color(p.text),
                );
                ui.label(RichText::new(line).color(p.muted));
            });
            clicked
        })
        .inner
    })
    .inner
}

/// The notice for a copy autosave kept of a song left unsaved, with Discard and Open
/// (MVP design §2.13).
fn recovered(ui: &mut Ui, p: &Palette, i: usize, left: &LeftOver, choice: &mut Option<Choice>) {
    let dark = ui.visuals().dark_mode;
    let icon_colour = if dark {
        theme::WARNING
    } else {
        theme::mix(theme::WARNING, p.text, 0.35)
    };
    let name = left
        .path
        .as_deref()
        .map_or_else(|| "Untitled".to_owned(), project_file::display_name);
    let notice = Frame::new()
        .fill(soft(p, theme::WARNING, if dark { 0.10 } else { 0.12 }))
        .stroke(Stroke::new(1.0, soft(p, theme::WARNING, 0.5)))
        .corner_radius(PANEL_RADIUS)
        .inner_margin(Margin::symmetric(16, 8));
    notice.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.set_min_height(NOTICE_HEIGHT - 16.0);
            let (badge, _) = ui.allocate_exact_size(vec2(32.0, 32.0), Sense::hover());
            let painter = ui.painter();
            painter.circle_filled(badge.center(), 16.0, soft(p, theme::WARNING, 0.24));
            icon_at(
                painter,
                badge.center(),
                ICON_RESTORE,
                TOOLBAR_ICON_SIZE,
                icon_colour,
            );
            ui.add_space(8.0);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    let strong = FontId::new(TEXT_SIZE, FontFamily::Name(theme::SEMIBOLD.into()));
                    let lead = RichText::new(format!("Recovered: {name}")).font(strong);
                    ui.label(lead.color(p.text));
                    if let Some(saved) = left.saved {
                        let when = format!(", autosaved {}", ago(saved));
                        ui.label(RichText::new(when).color(p.text));
                    }
                });
                ui.label(
                    RichText::new(
                        "TinkerTone closed before this song was saved. Open the recovered \
                         copy, or discard it to keep the last saved version.",
                    )
                    .size(SMALL_SIZE)
                    .color(p.muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let open = Button::new(RichText::new("Open").color(theme::text_on(p.accent)))
                    .fill(p.accent)
                    .min_size(vec2(0.0, CONTROL_HEIGHT + 4.0));
                let help =
                    format!("Opens the copy of “{name}” autosaved before TinkerTone closed.");
                if actions::describe(ui.add(open), "Open", &help, Ok(())).clicked() {
                    *choice = Some(Choice::Replace(Pending::Recover(i)));
                }
                let discard = Button::new("Discard").min_size(vec2(0.0, CONTROL_HEIGHT + 4.0));
                let help = format!("Deletes the autosaved copy of “{name}”.");
                if actions::describe(ui.add(discard), "Discard", &help, Ok(())).clicked() {
                    *choice = Some(Choice::Discard(i));
                }
            });
        });
    });
}

/// The width a template card `width` wide gives its name: all but 12 px either side, and
/// Empty's (`blank`) check mark beside it; the others' sits in the lower right corner.
pub fn name_room(width: f32, blank: bool) -> f32 {
    width - 24.0 - if blank { 28.0 } else { 0.0 }
}

/// The widths a tour's row `width` wide gives its name, short of the count ("0/6") and bar
/// beside it, and what the tour covers, to 12 px from the right; both start 48 px in.
pub fn tour_rooms(width: f32) -> (f32, f32) {
    (width - 48.0 - 100.0, width - 48.0 - 12.0)
}

/// A template's card: its name, and a colour chip and name for each track, in the colours
/// the tracks get. The chosen one is outlined in the accent.
fn template_card(
    ui: &mut Ui,
    p: &Palette,
    size: Vec2,
    template: &Template,
    chosen: bool,
) -> Response {
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, chosen, template.name));
    let painter = ui.painter();
    let (fill, stroke) = if chosen {
        (soft(p, p.accent, 0.10), Stroke::new(1.5, p.accent))
    } else if response.hovered() {
        (p.panel, Stroke::new(1.0, p.muted))
    } else {
        (p.panel, Stroke::new(1.0, p.border))
    };
    painter.rect(rect, PANEL_RADIUS, fill, stroke, StrokeKind::Inside);
    let room = name_room(rect.width(), template.parts.is_empty());
    let name_clip = Rect::from_min_size(rect.min, vec2(12.0 + room, rect.height()));
    painter.with_clip_rect(name_clip).text(
        pos2(rect.left() + 12.0, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        template.name,
        body(),
        p.text,
    );
    // Beside the parts in the lower right corner, so the name has the card's width; Empty's
    // blank track fills that corner, and its short name leaves room beside it.
    if chosen {
        let at = if template.parts.is_empty() {
            pos2(rect.right() - 18.0, rect.top() + 20.0)
        } else {
            pos2(rect.right() - 18.0, rect.bottom() - 18.0)
        };
        icon_at(painter, at, ICON_CHECK_CIRCLE, INLINE_ICON_SIZE, p.accent);
    }
    let top = rect.top() + 40.0;
    if template.parts.is_empty() {
        let blank = Rect::from_min_max(
            pos2(rect.left() + 12.0, top),
            pos2(rect.right() - 12.0, rect.bottom() - 12.0),
        );
        painter.rect(
            blank,
            CONTROL_RADIUS,
            p.background,
            Stroke::new(1.0, p.border),
            StrokeKind::Inside,
        );
        icon_at(
            painter,
            blank.center() - vec2(0.0, 10.0),
            ICON_ADD,
            TOOLBAR_ICON_SIZE,
            p.muted,
        );
        painter.text(
            blank.center() + vec2(0.0, 14.0),
            Align2::CENTER_CENTER,
            "A blank track",
            small(),
            p.muted,
        );
    }
    for (i, part) in template.parts.iter().enumerate() {
        let y = top + 10.0 + i as f32 * 20.0;
        let chip = Rect::from_center_size(pos2(rect.left() + 14.0, y), vec2(4.0, 14.0));
        painter.rect_filled(chip, 2.0, theme::TRACK_COLOURS[i]);
        painter.text(
            pos2(chip.right() + 8.0, y),
            Align2::LEFT_CENTER,
            part.name,
            body(),
            p.muted,
        );
    }
    actions::describe(response, template.name, template.help, Ok(()))
}

/// The demo songs as cards, each with a small picture of its tracks' notes. Clicking one
/// opens it as a new song.
fn demo_songs(ui: &mut Ui, p: &Palette, choice: &mut Option<Choice>) {
    heading(ui, p, "Demo songs", |_| {});
    let gap = 12.0;
    let count = DEMOS.len() as f32;
    let width = (ui.available_width() - gap * (count - 1.0)) / count;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, ((name, about, _, _), song)) in DEMOS.iter().zip(DEMO_SONGS.iter()).enumerate() {
            let (rect, response) = ui.allocate_exact_size(vec2(width, DEMO_HEIGHT), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, *name));
            let painter = ui.painter();
            let border = if response.hovered() {
                p.muted
            } else {
                p.border
            };
            painter.rect(
                rect,
                PANEL_RADIUS,
                p.panel,
                Stroke::new(1.0, border),
                StrokeKind::Inside,
            );
            let preview = Rect::from_min_max(
                rect.left_top() + vec2(8.0, 8.0),
                pos2(rect.right() - 8.0, rect.bottom() - 52.0),
            );
            demo_preview(painter, p, preview, song);
            painter.text(
                pos2(rect.left() + 12.0, preview.bottom() + 18.0),
                Align2::LEFT_CENTER,
                *name,
                body(),
                p.text,
            );
            let tracks = song.tracks().len();
            painter.text(
                pos2(rect.left() + 12.0, preview.bottom() + 36.0),
                Align2::LEFT_CENTER,
                format!("{about} · {tracks} tracks"),
                small(),
                p.muted,
            );
            painter.text(
                pos2(rect.right() - 12.0, preview.bottom() + 18.0),
                Align2::RIGHT_CENTER,
                format!("{} BPM", song.tempo().at(0).bpm.round()),
                theme::number_font(),
                p.muted,
            );
            let help = format!("Opens {name} as a new song, to play, change and save as your own.");
            if actions::describe(response, name, &help, Ok(())).clicked() {
                *choice = Some(Choice::Replace(demo(i)));
            }
        }
    });
}

/// A song's first bars as lanes of small notes in its track colours, like Arrange in
/// miniature.
fn demo_preview(painter: &Painter, p: &Palette, rect: Rect, song: &Project) {
    painter.rect_filled(rect, CONTROL_RADIUS, p.background);
    let span = song.meter().bar_tick(PREVIEW_BARS).unwrap_or(song.length()) as f32;
    let area = rect.shrink2(vec2(8.0, 6.0));
    let lane_height = area.height() / song.tracks().len() as f32;
    for (i, track) in song.tracks().iter().enumerate() {
        let notes = track.notes();
        let low = notes.iter().map(|n| n.key).min().unwrap_or(0);
        let high = notes.iter().map(|n| n.key).max().unwrap_or(0);
        let range = f32::from(high.saturating_sub(low).max(1));
        let lane_top = area.top() + i as f32 * lane_height;
        let rise = (lane_height - 6.0).max(0.0);
        let colour = theme::track_colour(track.colour);
        for note in notes.iter().take_while(|n| (n.start as f32) < span) {
            let x = area.left() + area.width() * note.start as f32 / span;
            let w = (area.width() * note.len as f32 / span - 0.5).max(1.5);
            let y = lane_top + 2.0 + rise * (1.0 - f32::from(note.key - low) / range);
            painter.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, 2.5)), 1.0, colour);
        }
    }
}

/// Recent songs (File → Open recent's): name, folder and when each was saved, with Open…
/// for any other file.
fn recent(ui: &mut Ui, p: &Palette, files: &FileMenu, locked: bool, choice: &mut Option<Choice>) {
    heading(ui, p, "Recent", |ui| {
        let availability = files.availability(Action::Open, locked);
        let icon = RichText::new(ICON_FOLDER_OPEN.codepoint)
            .font(FontId::new(
                INLINE_ICON_SIZE,
                ICON_FOLDER_OPEN.font_family(),
            ))
            .color(p.muted);
        let open = Button::new((icon, Action::Open.label())).frame(false);
        let open = ui.add_enabled(availability.is_ok(), open);
        open.widget_info(|| WidgetInfo::labeled(Role::Button, availability.is_ok(), "Open…"));
        if actions::tooltip(open, Action::Open, availability).clicked() {
            *choice = Some(Choice::Open);
        }
    });
    let songs = files.recent();
    if songs.is_empty() {
        ui.label(RichText::new("The songs you open or save show here.").color(p.muted));
        return;
    }
    let list = Rect::from_min_size(
        ui.cursor().min,
        vec2(ui.available_width(), LIST_ROW * songs.len() as f32),
    );
    ui.painter().rect(
        list,
        PANEL_RADIUS,
        p.panel,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    ui.spacing_mut().item_spacing.y = 0.0;
    for (i, path) in songs.iter().enumerate() {
        let (row, response) = ui.allocate_exact_size(vec2(list.width(), LIST_ROW), Sense::click());
        let name = project_file::display_name(path);
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
        let painter = ui.painter_at(row);
        if i > 0 {
            painter.hline(
                (row.left() + 12.0)..=(row.right() - 12.0),
                row.top(),
                Stroke::new(1.0, p.border),
            );
        }
        if response.hovered() {
            painter.rect_filled(row.shrink(1.0), PANEL_RADIUS, soft(p, p.text, 0.04));
        }
        icon_at(
            &painter,
            pos2(row.left() + 20.0, row.center().y),
            ICON_DESCRIPTION,
            INLINE_ICON_SIZE,
            p.muted,
        );
        let when = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .map_or_else(|_| "Not found".to_owned(), ago);
        let when = painter.text(
            pos2(row.right() - 12.0, row.center().y),
            Align2::RIGHT_CENTER,
            when,
            small(),
            p.muted,
        );
        // The name and folder stop short of when.
        let text = painter.with_clip_rect(Rect::from_min_max(
            row.min,
            pos2(when.left() - 8.0, row.bottom()),
        ));
        let folder = path.parent().map(Path::display);
        text.text(
            pos2(row.left() + 40.0, row.top() + 13.0),
            Align2::LEFT_CENTER,
            &name,
            body(),
            p.text,
        );
        text.text(
            pos2(row.left() + 40.0, row.top() + 28.0),
            Align2::LEFT_CENTER,
            folder.map(|f| f.to_string()).unwrap_or_default(),
            small(),
            p.muted,
        );
        let help = format!("Opens {}.", path.display());
        if actions::describe(response, &name, &help, Ok(())).clicked() {
            *choice = Some(Choice::Replace(Pending::OpenFile(path.clone())));
        }
    }
}

/// The guided tours, each with its icon, name, what it covers, and how far you got in it.
/// Clicking one starts it.
fn tour_list(ui: &mut Ui, p: &Palette, tours: &Tours, reveal: bool, choice: &mut Option<Choice>) {
    heading(ui, p, "Guided tours", |_| {});
    let rows: Vec<_> = (TOURS.iter().enumerate())
        .map(|(i, tour)| {
            let (done, steps) = (tours.done(i), tour.steps());
            Row {
                id: Id::unique(("start tour", i)),
                icon: tour.icon,
                name: tour.name,
                about: tour.about,
                done,
                steps,
                help: format!(
                    "{}. Starts the tour on a new song; {done} of its {steps} steps passed so \
                     far.",
                    tour.about
                ),
            }
        })
        .collect();
    if let Some(i) = course_list(ui, p, &rows, reveal) {
        *choice = Some(Choice::Course(Course::Tour(i)));
    }
}

/// The lessons (beta design §6.2), by chapter, as the tours are listed; none while there
/// are none.
fn lesson_list(ui: &mut Ui, p: &Palette, tours: &Tours, reveal: bool, choice: &mut Option<Choice>) {
    for (chapter, list) in lessons::chapters(&tours.lessons) {
        ui.add_space(SECTION_GAP);
        heading(ui, p, &format!("Lessons: {chapter}"), |_| {});
        if let Some(i) = lessons::rows(ui, p, tours, &list, "start lesson", reveal) {
            *choice = Some(Choice::Course(Course::Lesson(list[i])));
        }
    }
}

/// A tour's or a lesson's row in a list: its icon, name, what it covers, its steps passed
/// of its steps, and its tooltip.
pub struct Row<'a> {
    /// The row's own id, the same wherever the row is laid out, so focus stays on it.
    pub id: Id,
    pub icon: MaterialIcon,
    pub name: &'a str,
    pub about: &'a str,
    pub done: usize,
    pub steps: usize,
    pub help: String,
}

/// `rows` in a box, each a button with its icon, name, what it covers, and how far you got
/// in it (steps passed of its steps, and as a bar). With `reveal`, the focused row scrolls
/// into view. Returns the row clicked.
pub fn course_list(ui: &mut Ui, p: &Palette, rows: &[Row], reveal: bool) -> Option<usize> {
    let list = Rect::from_min_size(
        ui.cursor().min,
        vec2(ui.available_width(), LIST_ROW * rows.len() as f32),
    );
    ui.painter().rect(
        list,
        PANEL_RADIUS,
        p.panel,
        Stroke::new(1.0, p.border),
        StrokeKind::Inside,
    );
    let spacing = std::mem::replace(&mut ui.spacing_mut().item_spacing.y, 0.0);
    let mut clicked = None;
    for (i, course) in rows.iter().enumerate() {
        let (_, row) = ui.allocate_space(vec2(list.width(), LIST_ROW));
        let response = ui.interact(row, course.id, Sense::click());
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, course.name));
        // egui scrolls nothing to a widget Tab reaches; a row in a scrolled list must show.
        if response.gained_focus() || (reveal && response.has_focus()) {
            response.scroll_to_me(None);
        }
        let painter = ui.painter_at(row);
        if i > 0 {
            painter.hline(
                (row.left() + 12.0)..=(row.right() - 12.0),
                row.top(),
                Stroke::new(1.0, p.border),
            );
        }
        if response.hovered() {
            painter.rect_filled(row.shrink(1.0), PANEL_RADIUS, soft(p, p.text, 0.04));
        }
        let (done, steps) = (course.done, course.steps);
        let started = done > 0;
        let tile =
            Rect::from_center_size(pos2(row.left() + 24.0, row.center().y), vec2(28.0, 28.0));
        let (fill, colour) = if started {
            (soft(p, p.accent, 0.18), p.accent)
        } else {
            (p.raised, p.muted)
        };
        painter.rect_filled(tile, CONTROL_RADIUS, fill);
        icon_at(
            &painter,
            tile.center(),
            course.icon,
            INLINE_ICON_SIZE,
            colour,
        );
        // The count and its bar beside the name, so what it covers has the row's width.
        let name_y = row.top() + 13.0;
        let bar = Rect::from_min_size(
            pos2(row.right() - 12.0 - 48.0, name_y - 2.0),
            vec2(48.0, 4.0),
        );
        painter.rect_filled(bar, 2.0, p.border);
        let share = done as f32 / steps as f32;
        let filled = Rect::from_min_size(bar.min, vec2(bar.width() * share, bar.height()));
        painter.rect_filled(filled, 2.0, p.accent);
        painter.text(
            pos2(bar.left() - 8.0, name_y),
            Align2::RIGHT_CENTER,
            format!("{done}/{steps}"),
            theme::number_font(),
            if started { p.text } else { p.muted },
        );
        let (name_room, about_room) = tour_rooms(row.width());
        let text_at = |room: f32| {
            painter.with_clip_rect(Rect::from_min_size(
                row.min,
                vec2(48.0 + room, row.height()),
            ))
        };
        text_at(name_room).text(
            pos2(row.left() + 48.0, name_y),
            Align2::LEFT_CENTER,
            course.name,
            body(),
            p.text,
        );
        text_at(about_room).text(
            pos2(row.left() + 48.0, row.top() + 28.0),
            Align2::LEFT_CENTER,
            course.about,
            small(),
            p.muted,
        );
        if actions::describe(response, course.name, &course.help, Ok(())).clicked() {
            clicked = Some(i);
        }
    }
    ui.spacing_mut().item_spacing.y = spacing;
    clicked
}

/// A section's heading, with `right` at its right, then the space under it.
fn heading(ui: &mut Ui, p: &Palette, title: &str, right: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(24.0);
        ui.label(
            RichText::new(title)
                .font(theme::heading_font())
                .color(p.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), right);
    });
    ui.add_space(HEADING_GAP);
}

/// How long ago `time` was: "just now", "5 min ago", "3 h ago", or else its day.
fn ago(time: SystemTime) -> String {
    let seconds = SystemTime::now()
        .duration_since(time)
        .map_or(0, |d| d.as_secs());
    match seconds {
        0..60 => "just now".to_owned(),
        60..3_600 => format!("{} min ago", seconds / 60),
        3_600..86_400 => format!("{} h ago", seconds / 3_600),
        _ => library::day(time),
    }
}

/// `glyph` at `size`, centred at `centre`.
fn icon_at(
    painter: &Painter,
    centre: eframe::egui::Pos2,
    glyph: MaterialIcon,
    size: f32,
    colour: Color32,
) {
    painter.text(
        centre,
        Align2::CENTER_CENTER,
        glyph.codepoint,
        FontId::new(size, glyph.font_family()),
        colour,
    );
}

fn body() -> FontId {
    FontId::proportional(TEXT_SIZE)
}

fn small() -> FontId {
    FontId::proportional(SMALL_SIZE)
}
