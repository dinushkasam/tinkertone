//! The look of the app (MVP design §2.2): Inter and JetBrains Mono, Material Symbols
//! icons, a dark and a light palette with the accent the settings choose, and the
//! spacing, corners and motion both share.

use std::sync::Arc;

use eframe::egui::style::{ScrollAnimation, WidgetVisuals};
use eframe::egui::{
    Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Shadow,
    Stroke, Style, TextStyle, Theme, Vec2, Visuals,
};
use serde::{Deserialize, Serialize};

/// The colours that differ between the dark and the light theme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    /// Behind everything, and inside content areas such as the piano roll and the curve
    /// editors.
    pub background: Color32,
    /// Panels and windows.
    pub panel: Color32,
    /// Controls raised from a panel: buttons, fields, tabs.
    pub raised: Color32,
    pub border: Color32,
    pub text: Color32,
    /// Secondary text: hints, units, inactive tabs.
    pub muted: Color32,
    /// The one colour for what is active: the current tab, a pressed toggle, the
    /// playhead. The settings choose it; the styles carry it as egui's link colour.
    pub accent: Color32,
}

pub const DARK: Palette = Palette {
    background: hex(0x121418),
    panel: hex(0x1A1D23),
    raised: hex(0x22262E),
    border: hex(0x2E333D),
    text: hex(0xE8EAED),
    muted: hex(0x9AA0A9),
    accent: Accent::Blue.colours().0,
};

pub const LIGHT: Palette = Palette {
    background: hex(0xF6F7F9),
    panel: hex(0xFFFFFF),
    raised: hex(0xF0F2F5),
    border: hex(0xDADDE3),
    text: hex(0x1C1F24),
    muted: hex(0x5F6670),
    accent: Accent::Blue.colours().1,
};

/// The accent colours the settings offer: each a hue, lighter in the dark theme and
/// deeper in the light one, so it stands out from both themes' panels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Accent {
    #[default]
    Blue,
    Violet,
    Pink,
    Orange,
    Green,
}

impl Accent {
    pub const ALL: [Accent; 5] = [
        Accent::Blue,
        Accent::Violet,
        Accent::Pink,
        Accent::Orange,
        Accent::Green,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Accent::Blue => "Blue",
            Accent::Violet => "Violet",
            Accent::Pink => "Pink",
            Accent::Orange => "Orange",
            Accent::Green => "Green",
        }
    }

    /// The accent in the dark theme, and in the light one.
    pub const fn colours(self) -> (Color32, Color32) {
        match self {
            Accent::Blue => (hex(0x5B9DFF), hex(0x2F6FEB)),
            Accent::Violet => (hex(0xA78BFA), hex(0x7C3AED)),
            Accent::Pink => (hex(0xF472B6), hex(0xBE185D)),
            Accent::Orange => (hex(0xF97316), hex(0xC2410C)),
            Accent::Green => (hex(0x10B981), hex(0x047857)),
        }
    }
}

/// What the settings choose about the look; egui keeps the theme and the zoom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub accent: Accent,
    /// No animation: hover, tab and panel changes and scrolling happen at once.
    pub reduce_motion: bool,
}

/// State colours, the same in both themes. Meters run green, yellow from −12 dB and
/// red from −3 dB. Warning and error text take `Visuals::warn_fg_color` and
/// `error_fg_color`: the state colours in the dark theme, and deeper shades of their hues
/// in the light one, which read at 4.5:1 on its surfaces.
pub const SUCCESS: Color32 = hex(0x3DDC97);
pub const WARNING: Color32 = hex(0xF5B94A);
pub const ERROR: Color32 = hex(0xFF6B6B);
const LIGHT_WARNING_TEXT: Color32 = hex(0x916108);
const LIGHT_ERROR_TEXT: Color32 = hex(0xC62828);

/// Track colours, given out in turn: blue, green, amber, red, violet, cyan, orange,
/// pink, lime, slate, yellow, indigo.
pub const TRACK_COLOURS: [Color32; 12] = [
    hex(0x3B82F6),
    hex(0x22C55E),
    hex(0xF59E0B),
    hex(0xEF4444),
    hex(0x8B5CF6),
    hex(0x06B6D4),
    hex(0xF97316),
    hex(0xEC4899),
    hex(0x84CC16),
    hex(0x64748B),
    hex(0xEAB308),
    hex(0x6366F1),
];

/// Track colour `index`: a track's `colour`, which stays below the palette's length.
pub fn track_colour(index: u8) -> Color32 {
    TRACK_COLOURS[usize::from(index) % TRACK_COLOURS.len()]
}

/// Text sizes, px.
pub const TEXT_SIZE: f32 = 13.0;
pub const HEADING_SIZE: f32 = 15.0;
pub const SMALL_SIZE: f32 = 11.0;
/// Numbers use JetBrains Mono at this size, so changing readouts don't jitter.
pub const NUMBER_SIZE: f32 = 12.0;
/// Icon sizes, px.
pub const TOOLBAR_ICON_SIZE: f32 = 20.0;
pub const INLINE_ICON_SIZE: f32 = 16.0;
/// Everything sits on a 4 px grid.
pub const GRID: f32 = 4.0;
/// Inside a window's edge (Settings, About): room to breathe (#214).
pub const PANEL_PADDING: i8 = 24;
pub const CONTROL_HEIGHT: f32 = 24.0;
pub const TAB_HEIGHT: f32 = 32.0;
/// Corner radii, px.
pub const PANEL_RADIUS: u8 = 8;
pub const CONTROL_RADIUS: u8 = 6;
/// Corner radius of chips, such as a tooltip's shortcut or the M and S toggles.
pub const CHIP_RADIUS: u8 = 4;
/// Hover, tab and panel changes take this long.
pub const MOTION_SECONDS: f32 = 0.15;
/// How far an icon button that is on, such as Loop, blends the accent into the panel
/// behind its accent-coloured icon (as in the mockups).
pub const ON_ACCENT: f32 = 0.28;
/// How far a picked row, such as the selected track, blends the accent into the panel:
/// faint enough that muted text on it reads at 4.5:1.
pub const PICKED: f32 = 0.14;

/// The font family for headings: Inter SemiBold.
pub const SEMIBOLD: &str = "Inter SemiBold";

const INTER: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const MONO: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Installs the fonts, the icons and both themes' styles in the default look. egui shows
/// the theme the system prefers.
pub fn install(ctx: &Context) {
    ctx.set_fonts(fonts());
    // After `set_fonts`, which would otherwise drop the icon font.
    egui_material_icons::initialize(ctx);
    apply(ctx, Look::default());
}

/// Sets both themes' styles for `look`.
pub fn apply(ctx: &Context, look: Look) {
    let (dark, light) = look.accent.colours();
    let themes = [
        (
            Theme::Dark,
            Palette {
                accent: dark,
                ..DARK
            },
        ),
        (
            Theme::Light,
            Palette {
                accent: light,
                ..LIGHT
            },
        ),
    ];
    for (theme, palette) in themes {
        let mut style = style(&palette, theme == Theme::Dark);
        if look.reduce_motion {
            style.animation_time = 0.0;
            style.scroll_animation = ScrollAnimation::none();
        }
        ctx.set_style_of(theme, style);
    }
}

/// `show`, with the theme installed in its first frame, before any text is laid out: a
/// test harness draws its first frame as it is built.
#[cfg(test)]
pub fn themed<State>(
    mut show: impl FnMut(&mut eframe::egui::Ui, &mut State),
) -> impl FnMut(&mut eframe::egui::Ui, &mut State) {
    let mut installed = false;
    move |ui, state| {
        if !installed {
            install(ui.ctx());
            installed = true;
        }
        show(ui, state);
    }
}

/// The palette of the theme `visuals` belong to, with their accent.
pub fn palette(visuals: &Visuals) -> Palette {
    let base = if visuals.dark_mode { DARK } else { LIGHT };
    Palette {
        accent: visuals.hyperlink_color,
        ..base
    }
}

/// The font for numbers.
pub fn number_font() -> FontId {
    FontId::monospace(NUMBER_SIZE)
}

/// The font for headings.
pub fn heading_font() -> FontId {
    FontId::new(HEADING_SIZE, FontFamily::Name(SEMIBOLD.into()))
}

/// egui's fonts with ours in front; egui's stay as fallbacks for symbols and emoji.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        ("Inter", INTER),
        (SEMIBOLD, INTER_SEMIBOLD),
        ("JetBrains Mono", MONO),
    ] {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(data)));
    }
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    let fallbacks = proportional.clone();
    proportional.insert(0, "Inter".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "JetBrains Mono".to_owned());
    fonts.families.insert(
        FontFamily::Name(SEMIBOLD.into()),
        std::iter::once(SEMIBOLD.to_owned())
            .chain(fallbacks)
            .collect(),
    );
    fonts
}

/// The whole style for one palette.
pub fn style(palette: &Palette, dark: bool) -> Style {
    let mut style = Style {
        text_styles: [
            (TextStyle::Small, FontId::proportional(SMALL_SIZE)),
            (TextStyle::Body, FontId::proportional(TEXT_SIZE)),
            (TextStyle::Button, FontId::proportional(TEXT_SIZE)),
            (TextStyle::Heading, heading_font()),
            (TextStyle::Monospace, number_font()),
        ]
        .into(),
        visuals: visuals(palette, dark),
        animation_time: MOTION_SECONDS,
        ..Style::default()
    };
    let spacing = &mut style.spacing;
    spacing.item_spacing = Vec2::new(2.0 * GRID, GRID);
    spacing.button_padding = Vec2::new(2.0 * GRID, 3.0);
    spacing.interact_size = Vec2::new(10.0 * GRID, CONTROL_HEIGHT);
    spacing.window_margin = Margin::same(PANEL_PADDING);
    spacing.menu_margin = Margin::same(6);
    style
}

fn visuals(p: &Palette, dark: bool) -> Visuals {
    let base = if dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let control = CornerRadius::same(CONTROL_RADIUS);
    let widget = |fill: Color32, border: Stroke, text: f32| WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: border,
        corner_radius: control,
        fg_stroke: Stroke::new(text, p.text),
        expansion: 0.0,
    };
    let edge = Stroke::new(1.0, p.border);
    let shadow = |offset: i8, blur: u8, alpha: u8| Shadow {
        offset: [0, offset],
        blur,
        spread: 0,
        color: Color32::from_black_alpha(alpha),
    };
    let mut v = Visuals {
        panel_fill: p.panel,
        window_fill: p.panel,
        extreme_bg_color: p.background,
        faint_bg_color: mix(p.background, p.panel, 0.5),
        code_bg_color: p.raised,
        window_stroke: edge,
        window_corner_radius: CornerRadius::same(PANEL_RADIUS),
        menu_corner_radius: control,
        window_shadow: shadow(8, 24, if dark { 96 } else { 32 }),
        popup_shadow: shadow(4, 12, if dark { 80 } else { 24 }),
        hyperlink_color: p.accent,
        warn_fg_color: if dark { WARNING } else { LIGHT_WARNING_TEXT },
        error_fg_color: if dark { ERROR } else { LIGHT_ERROR_TEXT },
        weak_text_color: Some(p.muted),
        ..base
    };
    // The accent at full strength behind text fails contrast, so selections blend it
    // into the panel; enough in the light theme to read as a line on its background.
    v.selection.bg_fill = mix(p.panel, p.accent, if dark { 0.55 } else { 0.65 });
    v.selection.stroke = Stroke::new(1.0, p.text);
    v.widgets.noninteractive = widget(p.panel, edge, 1.0);
    v.widgets.inactive = widget(p.raised, Stroke::NONE, 1.0);
    v.widgets.hovered = widget(mix(p.raised, p.text, 0.06), edge, 1.5);
    // A pressed or focused control keeps the hovered fill, so its muted text still reads,
    // and shows the accent round it.
    v.widgets.active = widget(mix(p.raised, p.text, 0.06), Stroke::new(1.0, p.accent), 2.0);
    v.widgets.open = widget(p.raised, edge, 1.0);
    v
}

/// `a` moved `t` of the way to `b`, per sRGB channel.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let channel = |x: u8, y: u8| (f32::from(x) + t * (f32::from(y) - f32::from(x))).round() as u8;
    Color32::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}

/// The Piano roll's rows outside the song's scale (without one, no row is shaded): the
/// background shaded toward the border, lighter in the dark theme and darker in the light
/// one, enough to stand plainly apart from the rows in the scale.
pub fn off_scale_row(p: &Palette, dark: bool) -> Color32 {
    mix(p.background, p.border, if dark { 0.75 } else { 0.9 })
}

/// WCAG contrast ratio between two opaque colours, 1 to 21.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let luminance = |c: Color32| {
        let lin = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
    };
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Text on `fill`, such as an on chip's letter: white or black, whichever reads better.
/// One of them reads at 4.5:1 or more on any fill.
pub fn text_on(fill: Color32) -> Color32 {
    if contrast(Color32::WHITE, fill) > contrast(Color32::BLACK, fill) {
        Color32::WHITE
    } else {
        Color32::BLACK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each accent in both themes: its palette and visuals.
    fn looks() -> impl Iterator<Item = (Accent, Palette, Visuals)> {
        Accent::ALL.into_iter().flat_map(|accent| {
            let (dark, light) = accent.colours();
            [(true, dark, DARK), (false, light, LIGHT)].map(|(dark_mode, colour, base)| {
                let p = Palette {
                    accent: colour,
                    ..base
                };
                (accent, p, visuals(&p, dark_mode))
            })
        })
    }

    #[test]
    fn text_reads_at_4_5_to_1_on_every_surface_in_both_themes_with_every_accent() {
        for (accent, p, v) in looks() {
            let surfaces = [
                ("the background", p.background),
                ("a panel", p.panel),
                ("a raised control", p.raised),
                ("a faint fill", v.faint_bg_color),
            ];
            let mut pairs = Vec::new();
            for (surface, fill) in surfaces {
                pairs.extend([
                    ("text", p.text, surface, fill),
                    ("muted text", p.muted, surface, fill),
                    ("warning text", v.warn_fg_color, surface, fill),
                    ("error text", v.error_fg_color, surface, fill),
                ]);
            }
            let picked = mix(p.panel, p.accent, PICKED);
            let hovered = v.widgets.hovered.weak_bg_fill;
            let active = v.widgets.active.weak_bg_fill;
            let tint = mix(p.panel, p.accent, ON_ACCENT);
            pairs.extend([
                ("text", p.text, "the selection", v.selection.bg_fill),
                // The selected track's row, with its instrument muted.
                ("text", p.text, "a picked row", picked),
                ("muted text", p.muted, "a picked row", picked),
                // A hovered menu entry, with its shortcut muted.
                ("text", p.text, "a hovered control", hovered),
                ("muted text", p.muted, "a hovered control", hovered),
                // A menu entry pressed, or reached by Tab.
                ("text", p.text, "a focused control", active),
                ("muted text", p.muted, "a focused control", active),
                // A pressed segment's label, or an on text button's.
                ("text", p.text, "the accent's tint", tint),
                // A tour card's name. The playhead and the tab line need only 3:1 there.
                ("the accent", p.accent, "a panel", p.panel),
            ]);
            for (text, colour, surface, fill) in pairs {
                let ratio = contrast(colour, fill);
                let theme = if v.dark_mode { "dark" } else { "light" };
                assert!(
                    ratio >= 4.5,
                    "{accent:?}, {theme} theme: {text} on {surface}: {ratio:.2}"
                );
            }
        }
    }

    #[test]
    fn text_on_any_fill_reads_at_4_5_to_1() {
        let steps = || (0..=255u8).step_by(17);
        for r in steps() {
            for g in steps() {
                for b in steps() {
                    let fill = Color32::from_rgb(r, g, b);
                    let ratio = contrast(text_on(fill), fill);
                    assert!(ratio >= 4.5, "text on {fill:?}: {ratio:.2}");
                }
            }
        }
    }

    #[test]
    fn rows_off_the_scale_stand_plainly_apart_from_those_in_it_in_both_themes() {
        for (p, dark) in [(&DARK, true), (&LIGHT, false)] {
            let ratio = contrast(off_scale_row(p, dark), p.background);
            assert!(ratio >= 1.2, "dark theme {dark}: {ratio:.2}");
        }
    }

    #[test]
    fn every_accent_stands_out_from_its_tint_and_the_visuals_carry_it() {
        for (accent, p, v) in looks() {
            assert_eq!(palette(&v), p, "the visuals carry the accent");
            // WCAG's minimum for graphics: an on button's icon, such as Loop's, on its tint.
            let icon = contrast(p.accent, mix(p.panel, p.accent, ON_ACCENT));
            assert!(icon >= 3.0, "{accent:?} on its tint: {icon:.2}");
        }
    }

    #[test]
    fn mixing_moves_each_channel_the_given_part_of_the_way() {
        let (black, white) = (Color32::BLACK, Color32::WHITE);
        assert_eq!(mix(black, white, 0.0), black);
        assert_eq!(mix(black, white, 1.0), white);
        assert_eq!(mix(black, white, 0.5), Color32::from_gray(128));
    }

    #[test]
    fn contrast_runs_from_1_for_equal_colours_to_21_for_black_on_white() {
        assert!((contrast(Color32::BLACK, Color32::WHITE) - 21.0).abs() < 0.01);
        assert!((contrast(DARK.text, DARK.text) - 1.0).abs() < 1e-6);
    }
}
