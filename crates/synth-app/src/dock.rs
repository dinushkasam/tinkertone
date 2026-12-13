//! The dock area (MVP design §2.1): the views as tabs that can be split, merged, closed
//! and opened again from the View menu, ready-made layouts, and a layout that lasts
//! between sessions.

use std::collections::HashSet;

use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke};
use egui_dock::{DockState, Node, NodeIndex, OverlayType, TabIndex, TabInteractionStyle};
use egui_material_icons::MaterialIcon;
use egui_material_icons::icons::{
    ICON_GRAPHIC_EQ, ICON_GRID_ON, ICON_LIBRARY_MUSIC, ICON_PIANO, ICON_SCHOOL, ICON_TUNE,
    ICON_VIEW_TIMELINE,
};
use serde::{Deserialize, Serialize};

use crate::theme;

/// The layout's key in eframe's storage.
pub const STORAGE_KEY: &str = "dock";
/// Gap between panes, px.
pub const GAP: f32 = 6.0;
/// Sound's share of the height when it sits above the Piano roll.
const SOUND_SHARE: f32 = 0.55;
/// Arrange's share of the height when it sits above the Piano roll.
const ARRANGE_SHARE: f32 = 0.4;
/// The Mixer's share of the height when it sits above Arrange: enough for its strips'
/// sections and a fader of useful length on a typical screen.
const MIXER_SHARE: f32 = 0.7;
/// The share of the width left of the Library when it sits on the right: about 300 px
/// beside a dock of 1100, a list of instruments.
const BESIDE_LIBRARY_SHARE: f32 = 0.73;

/// A view in the dock; each is open at most once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tab {
    Arrange,
    PianoRoll,
    DrumGrid,
    Sound,
    Mixer,
    Library,
    Learn,
}

impl Tab {
    pub const ALL: [Tab; 7] = [
        Tab::Arrange,
        Tab::PianoRoll,
        Tab::DrumGrid,
        Tab::Sound,
        Tab::Mixer,
        Tab::Library,
        Tab::Learn,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Arrange => "Arrange",
            Tab::PianoRoll => "Piano roll",
            Tab::DrumGrid => "Drum grid",
            Tab::Sound => "Sound",
            Tab::Mixer => "Mixer",
            Tab::Library => "Library",
            Tab::Learn => "Learn",
        }
    }

    pub fn icon(self) -> MaterialIcon {
        match self {
            Tab::Arrange => ICON_VIEW_TIMELINE,
            Tab::PianoRoll => ICON_PIANO,
            Tab::DrumGrid => ICON_GRID_ON,
            Tab::Sound => ICON_GRAPHIC_EQ,
            Tab::Mixer => ICON_TUNE,
            Tab::Library => ICON_LIBRARY_MUSIC,
            Tab::Learn => ICON_SCHOOL,
        }
    }

    /// What the tab shows, for its tooltip.
    pub fn help(self) -> &'static str {
        match self {
            Tab::Arrange => "Every track's notes on one timeline. Drag the tab to move it.",
            Tab::PianoRoll => "The selected track's notes. Drag the tab to move it.",
            Tab::DrumGrid => {
                "The selected drum track's hits: a row per drum and a column per step. Drag \
                 the tab to move it."
            }
            Tab::Sound => "The selected track's instrument. Drag the tab to move it.",
            Tab::Mixer => {
                "A strip per track, the reverb and delay returns, and the master. Drag the \
                 tab to move it."
            }
            Tab::Library => {
                "Every instrument, to try and to pick for a track. Drag the tab to move it."
            }
            Tab::Learn => {
                "The lessons, by chapter, with how far you got in each. Drag the tab to move \
                 it."
            }
        }
    }
}

/// A ready-made arrangement of the dock (View → Layout).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Writing music: Arrange above the Piano roll, with the Drum grid, Sound and the
    /// Mixer beside the Piano roll as tabs, and the Library on the right, Learn beside it.
    Compose,
    /// Shaping a sound: Sound above the Piano roll, with the Drum grid, Arrange, the
    /// Mixer, the Library and Learn beside the Piano roll as tabs.
    SoundDesign,
    /// Mixing: the Mixer above Arrange, with the Piano roll, the Drum grid, Sound, the
    /// Library and Learn beside Arrange as tabs.
    Mix,
}

impl Layout {
    pub const ALL: [Layout; 3] = [Layout::Compose, Layout::SoundDesign, Layout::Mix];

    pub fn title(self) -> &'static str {
        match self {
            Layout::Compose => "Compose",
            Layout::SoundDesign => "Sound design",
            Layout::Mix => "Mix",
        }
    }

    /// The layout as a dock state, its top pane focused, so a tab opened again from the
    /// View menu joins it.
    pub fn dock(self) -> DockState<Tab> {
        let (top, share, below) = match self {
            Layout::Compose => (
                Tab::Arrange,
                ARRANGE_SHARE,
                vec![Tab::PianoRoll, Tab::DrumGrid, Tab::Sound, Tab::Mixer],
            ),
            Layout::SoundDesign => (
                Tab::Sound,
                SOUND_SHARE,
                vec![
                    Tab::PianoRoll,
                    Tab::DrumGrid,
                    Tab::Arrange,
                    Tab::Mixer,
                    Tab::Library,
                    Tab::Learn,
                ],
            ),
            Layout::Mix => (
                Tab::Mixer,
                MIXER_SHARE,
                vec![
                    Tab::Arrange,
                    Tab::PianoRoll,
                    Tab::DrumGrid,
                    Tab::Sound,
                    Tab::Library,
                    Tab::Learn,
                ],
            ),
        };
        let mut dock = DockState::new(vec![top]);
        let surface = dock.main_surface_mut();
        let left = if self == Layout::Compose {
            let [left, _] = surface.split_right(
                NodeIndex::root(),
                BESIDE_LIBRARY_SHARE,
                vec![Tab::Library, Tab::Learn],
            );
            left
        } else {
            NodeIndex::root()
        };
        let [top, _] = surface.split_below(left, share, below);
        surface.set_focused_node(top);
        dock
    }
}

/// The layout a new installation starts in, and Reset layout restores (MVP design §2.1).
pub const DEFAULT: Layout = Layout::Compose;

/// Whether `tab` is open.
pub fn is_open(dock: &DockState<Tab>, tab: Tab) -> bool {
    dock.find_tab(&tab).is_some()
}

/// Shows `tab`: makes it its pane's active tab if it is open, or opens it in the
/// focused pane (the first, if none is focused; a new one if there are none).
pub fn open(dock: &mut DockState<Tab>, tab: Tab) {
    match dock.find_tab(&tab) {
        Some(path) => {
            // The path was just found, so it is valid.
            let _ = dock.set_active_tab(path);
        }
        None => dock.push_to_focused_leaf(tab),
    }
}

/// Closes `tab` if it is open; a pane left empty goes, and its neighbour takes its space.
pub fn close(dock: &mut DockState<Tab>, tab: Tab) {
    if let Some(path) = dock.find_tab(&tab) {
        dock.remove_tab(path);
    }
}

/// A layout read back from storage, with each tab in it only once. A pane shows the
/// tab it showed if that stays in it, or else its first; a pane left empty goes.
pub fn deduplicated(mut dock: DockState<Tab>) -> DockState<Tab> {
    let mut seen = HashSet::new();
    for (_, leaf) in dock.iter_leaves_mut() {
        let shown = leaf.tabs.get(leaf.active.0).copied();
        leaf.tabs.retain(|tab| seen.insert(*tab));
        let kept = shown.and_then(|shown| leaf.tabs.iter().position(|&tab| tab == shown));
        leaf.active = TabIndex(kept.unwrap_or(0));
    }
    // Removes the panes left empty, and lets their neighbours take the space.
    dock.retain_tabs(|_| true);
    dock
}

/// A place in the dock's split tree, as [`arrangement`] lists it.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    /// A pane, with its tabs in order.
    Pane(Vec<Tab>),
    /// A split side by side (egui_dock's horizontal) or one above the other (vertical).
    SideBySide,
    Stacked,
}

/// How the dock is arranged: each place in each surface's split tree (the surface's and
/// the node's index), with what is there.
pub type Arrangement = Vec<(usize, usize, Part)>;

/// How `dock` is arranged: every split with its direction and every pane with its tabs,
/// by place in the tree; not which tab each pane shows, nor where the splits are dragged
/// to.
pub fn arrangement(dock: &DockState<Tab>) -> Arrangement {
    (dock.iter_all_nodes())
        .filter_map(|(path, node)| {
            let part = match node {
                Node::Empty => return None,
                Node::Leaf(leaf) => Part::Pane(leaf.tabs.clone()),
                Node::Horizontal(_) => Part::SideBySide,
                Node::Vertical(_) => Part::Stacked,
            };
            Some((path.surface.0, path.node.0, part))
        })
        .collect()
}

/// Whether `tab` is in sight: its pane's active tab.
pub fn in_sight(dock: &DockState<Tab>, tab: Tab) -> bool {
    dock.iter_leaves()
        .any(|(_, leaf)| leaf.tabs.get(leaf.active.0) == Some(&tab))
}

/// The active tab of each pane.
pub fn active_tabs(dock: &DockState<Tab>) -> Vec<Tab> {
    dock.iter_leaves()
        .filter_map(|(_, leaf)| leaf.tabs.get(leaf.active.0).copied())
        .collect()
}

/// The dock's look in `style`'s theme (MVP design §2.2): panes on the background with
/// gaps between them, tab strips of panel colour, and the active tab's name in the text
/// colour (the others muted). The accent line under it is drawn by the tab viewer.
pub fn style(style: &egui::Style) -> egui_dock::Style {
    let p = theme::palette(&style.visuals);
    let mut dock = egui_dock::Style::from_egui(style);
    dock.main_surface_border_stroke = Stroke::NONE;
    dock.separator.width = GAP;
    dock.separator.color_idle = p.background;
    dock.separator.color_hovered = p.border;
    dock.separator.color_dragged = p.accent;
    let top = CornerRadius {
        nw: theme::PANEL_RADIUS,
        ne: theme::PANEL_RADIUS,
        sw: 0,
        se: 0,
    };
    dock.tab_bar.height = theme::TAB_HEIGHT;
    dock.tab_bar.bg_fill = p.panel;
    dock.tab_bar.hline_color = p.border;
    dock.tab_bar.corner_radius = top;
    let tab = |text_color| TabInteractionStyle {
        outline_color: Color32::TRANSPARENT,
        corner_radius: CornerRadius::ZERO,
        bg_fill: p.panel,
        text_color,
    };
    let keyboard = TabInteractionStyle {
        outline_color: p.accent,
        ..tab(p.text)
    };
    dock.tab.active = tab(p.text);
    dock.tab.focused = tab(p.text);
    dock.tab.hovered = tab(p.text);
    dock.tab.inactive = tab(p.muted);
    dock.tab.active_with_kb_focus = keyboard.clone();
    dock.tab.focused_with_kb_focus = keyboard.clone();
    dock.tab.inactive_with_kb_focus = TabInteractionStyle {
        text_color: p.muted,
        ..keyboard
    };
    dock.tab.hline_below_active_tab_name = false;
    dock.tab.tab_body.bg_fill = p.panel;
    dock.tab.tab_body.stroke = Stroke::NONE;
    dock.tab.tab_body.inner_margin = Margin::same(8);
    dock.tab.tab_body.corner_radius = CornerRadius {
        nw: 0,
        ne: 0,
        sw: theme::PANEL_RADIUS,
        se: theme::PANEL_RADIUS,
    };
    // Dropping near a pane's edge splits it; in its middle, the tab joins it.
    dock.overlay.overlay_type = OverlayType::HighlightedAreas;
    dock.overlay.selection_color = p.accent.gamma_multiply(0.35);
    dock
}

#[cfg(test)]
mod tests {
    use egui_dock::Node;

    use super::*;

    /// Each pane's tabs, in order.
    fn panes(dock: &DockState<Tab>) -> Vec<Vec<Tab>> {
        dock.iter_leaves()
            .map(|(_, leaf)| leaf.tabs().to_vec())
            .collect()
    }

    fn count(dock: &DockState<Tab>, tab: Tab) -> usize {
        dock.iter_all_tabs().filter(|(_, t)| **t == tab).count()
    }

    #[test]
    fn every_layout_holds_every_tab_once() {
        for layout in Layout::ALL {
            let dock = layout.dock();
            for tab in Tab::ALL {
                assert_eq!(count(&dock, tab), 1, "{tab:?} in {layout:?}");
            }
        }
    }

    #[test]
    fn sound_design_puts_sound_above_the_piano_roll() {
        let dock = Layout::SoundDesign.dock();
        let root = &dock.main_surface()[NodeIndex::root()];
        assert!(matches!(root, Node::Vertical(_)), "a stack of two panes");
        assert_eq!(
            panes(&dock),
            [
                vec![Tab::Sound],
                vec![
                    Tab::PianoRoll,
                    Tab::DrumGrid,
                    Tab::Arrange,
                    Tab::Mixer,
                    Tab::Library,
                    Tab::Learn
                ]
            ]
        );
        assert_eq!(active_tabs(&dock), [Tab::Sound, Tab::PianoRoll]);
    }

    #[test]
    fn compose_puts_arrange_above_the_piano_roll_and_the_library_and_learn_on_the_right() {
        let dock = Layout::Compose.dock();
        let surface = dock.main_surface();
        let root = &surface[NodeIndex::root()];
        assert!(matches!(root, Node::Horizontal(_)), "two columns");
        let left = &surface[NodeIndex::root().left()];
        assert!(matches!(left, Node::Vertical(_)), "a stack of two panes");
        let right = &surface[NodeIndex::root().right()];
        assert_eq!(right.tabs(), Some(&[Tab::Library, Tab::Learn][..]));
        assert_eq!(
            panes(&dock),
            [
                vec![Tab::Library, Tab::Learn],
                vec![Tab::Arrange],
                vec![Tab::PianoRoll, Tab::DrumGrid, Tab::Sound, Tab::Mixer]
            ]
        );
        assert_eq!(
            active_tabs(&dock),
            [Tab::Library, Tab::Arrange, Tab::PianoRoll]
        );
    }

    #[test]
    fn a_tab_opened_again_in_compose_joins_the_top_pane() {
        let mut dock = Layout::Compose.dock();
        close(&mut dock, Tab::Mixer);
        open(&mut dock, Tab::Mixer);
        assert_eq!(
            panes(&dock),
            [
                vec![Tab::Library, Tab::Learn],
                vec![Tab::Arrange, Tab::Mixer],
                vec![Tab::PianoRoll, Tab::DrumGrid, Tab::Sound]
            ]
        );
    }

    #[test]
    fn mix_puts_the_mixer_above_arrange() {
        let dock = Layout::Mix.dock();
        let root = &dock.main_surface()[NodeIndex::root()];
        assert!(matches!(root, Node::Vertical(_)), "a stack of two panes");
        assert_eq!(
            panes(&dock),
            [
                vec![Tab::Mixer],
                vec![
                    Tab::Arrange,
                    Tab::PianoRoll,
                    Tab::DrumGrid,
                    Tab::Sound,
                    Tab::Library,
                    Tab::Learn
                ]
            ]
        );
        assert_eq!(active_tabs(&dock), [Tab::Mixer, Tab::Arrange]);
    }

    #[test]
    fn a_closed_tab_opens_again_once_however_often_it_is_opened() {
        let mut dock = Layout::SoundDesign.dock();
        close(&mut dock, Tab::Sound);
        assert!(!is_open(&dock, Tab::Sound));
        assert_eq!(
            panes(&dock),
            [vec![
                Tab::PianoRoll,
                Tab::DrumGrid,
                Tab::Arrange,
                Tab::Mixer,
                Tab::Library,
                Tab::Learn
            ]],
            "the other pane fills the dock"
        );
        open(&mut dock, Tab::Sound);
        open(&mut dock, Tab::Sound);
        assert_eq!(count(&dock, Tab::Sound), 1);
    }

    #[test]
    fn the_arrangement_tells_splits_apart_but_not_the_tab_shown_or_the_split_dragged() {
        let design = Layout::SoundDesign.dock();
        // Sound moved from above the others to their left: the same panes, split
        // another way.
        let mut beside = DockState::new(
            Layout::SoundDesign.dock().main_surface()[NodeIndex(2)]
                .tabs()
                .unwrap()
                .to_vec(),
        );
        beside
            .main_surface_mut()
            .split_left(NodeIndex::root(), 0.3, vec![Tab::Sound]);
        assert_eq!(panes(&beside), panes(&design));
        assert_ne!(arrangement(&beside), arrangement(&design));
        let mut stacked = beside.clone();
        stacked.main_surface_mut()[NodeIndex::root()] = Node::Vertical(Default::default());
        assert_ne!(arrangement(&stacked), arrangement(&beside));
        // Another tab shown, or the split dragged, is the same arrangement.
        let mut shown = Layout::SoundDesign.dock();
        open(&mut shown, Tab::Mixer);
        if let Node::Vertical(split) = &mut shown.main_surface_mut()[NodeIndex::root()] {
            split.fraction = 0.7;
        }
        assert_eq!(arrangement(&shown), arrangement(&design));
    }

    #[test]
    fn opening_an_open_tab_brings_it_to_the_front_of_its_pane() {
        let mut dock = Layout::Compose.dock();
        open(&mut dock, Tab::Sound);
        assert_eq!(active_tabs(&dock), [Tab::Library, Tab::Arrange, Tab::Sound]);
    }

    #[test]
    fn with_every_tab_closed_opening_one_gives_it_a_pane() {
        let mut dock = Layout::SoundDesign.dock();
        for tab in Tab::ALL {
            close(&mut dock, tab);
        }
        assert!(panes(&dock).iter().all(Vec::is_empty));
        open(&mut dock, Tab::PianoRoll);
        assert_eq!(panes(&dock), [vec![Tab::PianoRoll]]);
    }

    #[test]
    fn a_stored_layout_holding_a_tab_twice_keeps_it_once() {
        let mut dock = Layout::SoundDesign.dock();
        dock.push_to_first_leaf(Tab::PianoRoll);
        let dock = deduplicated(dock);
        for tab in Tab::ALL {
            assert_eq!(count(&dock, tab), 1, "{tab:?}");
        }
    }

    #[test]
    fn a_pane_that_showed_a_tabs_second_copy_shows_the_one_kept() {
        let mut dock = DockState::new(vec![Tab::PianoRoll, Tab::Sound, Tab::PianoRoll]);
        for (_, leaf) in dock.iter_leaves_mut() {
            leaf.active = TabIndex(2);
        }
        let dock = deduplicated(dock);
        assert_eq!(panes(&dock), [vec![Tab::PianoRoll, Tab::Sound]]);
        assert_eq!(active_tabs(&dock), [Tab::PianoRoll]);
    }
}
