//! A peak meter: a bar from −60 dBFS to 0 dBFS that jumps to each peak and falls back
//! slowly (design §9), with a peak line that holds for 1.5 s and a clip light that stays
//! on until cleared (MVP design §2.2).

use eframe::egui::{Color32, Painter, Rect, Sense, Stroke, Ui, Vec2, pos2, vec2};

use crate::theme;

/// The bottom of the scale, in dBFS.
pub const FLOOR_DB: f32 = -60.0;
/// How fast the bar falls after a peak, in dB per second.
const FALL_DB_PER_S: f32 = 24.0;
/// How long the peak line stays put before it falls, in seconds.
const HOLD_SECONDS: f32 = 1.5;
/// Where the meter turns yellow, and red, in dBFS.
const YELLOW_DB: f32 = -12.0;
const RED_DB: f32 = -3.0;

/// The level a meter shows, in dBFS.
pub struct Meter {
    level_db: f32,
    /// The highest level lately, and how long it has held.
    held_db: f32,
    held_for: f32,
    /// A peak went over 0 dBFS since the clip light was last cleared.
    clipped: bool,
}

impl Default for Meter {
    fn default() -> Self {
        Self {
            level_db: FLOOR_DB,
            held_db: FLOOR_DB,
            held_for: 0.0,
            clipped: false,
        }
    }
}

impl Meter {
    /// Takes the latest peak, as a factor; `dt` is the time since the last update.
    pub fn update(&mut self, peak: f32, dt: f32) {
        let peak_db = 20.0 * peak.max(1e-6).log10();
        self.level_db = peak_db
            .max(self.level_db - FALL_DB_PER_S * dt)
            .max(FLOOR_DB);
        if self.level_db >= self.held_db {
            self.held_db = self.level_db;
            self.held_for = 0.0;
        } else {
            self.held_for += dt;
            if self.held_for > HOLD_SECONDS {
                self.held_db = (self.held_db - FALL_DB_PER_S * dt).max(self.level_db);
            }
        }
        self.clipped |= peak > 1.0;
    }

    /// The level the bar shows, in dBFS.
    pub fn level_db(&self) -> f32 {
        self.level_db
    }

    /// Whether a peak went over 0 dBFS since [`Meter::clear_clip`].
    pub fn clipped(&self) -> bool {
        self.clipped
    }

    /// Puts the clip light out.
    pub fn clear_clip(&mut self) {
        self.clipped = false;
    }

    /// Whether the bar or the peak line shows a level, so it needs drawing again as it
    /// falls.
    pub fn is_moving(&self) -> bool {
        self.held_db > FLOOR_DB
    }

    /// Draws the bar at `size`: green, then yellow above −12 dB and red above −3 dB.
    pub fn paint(&self, ui: &mut Ui, size: Vec2) {
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 1.0, ui.visuals().extreme_bg_color);
        let fraction = fraction(self.level_db);
        if fraction > 0.0 {
            let filled =
                Rect::from_min_size(rect.min, vec2(rect.width() * fraction, rect.height()));
            painter.rect_filled(filled, 1.0, colour(self.level_db));
        }
    }

    /// Draws the bar upright in `rect` on `background`, each part of it in its colour,
    /// with the peak line above it.
    pub fn paint_vertical(&self, painter: &Painter, rect: Rect, background: Color32) {
        painter.rect_filled(rect, 2.0, background);
        let y = |db: f32| rect.bottom() - rect.height() * fraction(db);
        let zones = [(FLOOR_DB, YELLOW_DB), (YELLOW_DB, RED_DB), (RED_DB, 0.0)];
        for (from, to) in zones {
            let top = to.min(self.level_db);
            if top > from {
                let part =
                    Rect::from_min_max(pos2(rect.left(), y(top)), pos2(rect.right(), y(from)));
                painter.rect_filled(part, 2.0, colour(from));
            }
        }
        if self.held_db > self.level_db {
            let line = Stroke::new(2.0, colour(self.held_db));
            painter.hline(rect.x_range(), y(self.held_db.min(0.0)), line);
        }
    }
}

/// How far up the scale `db` is, 0 to 1.
fn fraction(db: f32) -> f32 {
    ((db - FLOOR_DB) / -FLOOR_DB).clamp(0.0, 1.0)
}

/// The meter's colour at `db`: green, then yellow from −12 dB and red from −3 dB.
fn colour(db: f32) -> Color32 {
    if db >= RED_DB {
        theme::ERROR
    } else if db >= YELLOW_DB {
        theme::WARNING
    } else {
        theme::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// −6 dBFS as a factor.
    const HALF: f32 = 0.501_187;

    #[test]
    fn the_peak_line_holds_for_a_second_and_a_half_then_falls() {
        let mut meter = Meter::default();
        meter.update(HALF, 0.0);
        for _ in 0..14 {
            meter.update(0.0, 0.1);
        }
        assert!(meter.level_db() < -30.0, "the bar falls");
        assert!((meter.held_db + 6.0).abs() < 0.01, "the line holds");
        meter.update(0.0, 0.2);
        assert!(meter.held_db < -6.0, "then falls");
        for _ in 0..40 {
            meter.update(0.0, 0.1);
        }
        assert!(!meter.is_moving());
    }

    #[test]
    fn the_clip_light_comes_on_over_0_dbfs_and_stays_until_cleared() {
        let mut meter = Meter::default();
        meter.update(1.0, 0.0);
        assert!(!meter.clipped(), "0 dBFS itself is no clip");
        meter.update(1.2, 0.0);
        for _ in 0..100 {
            meter.update(0.0, 0.1);
        }
        assert!(meter.clipped());
        meter.clear_clip();
        assert!(!meter.clipped());
    }
}
