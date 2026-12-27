//! The live spectrum behind a Mixer strip's EQ curve (v0.5 design §3, D41): the sound the
//! engine sends of the strip shown ([`synth_core::engine::Tap`]), its FFT over the last
//! [`SIZE`] samples through a Hann window, drawn on the curve's log-frequency axis.

use std::sync::Arc;

use eframe::egui::{Color32, Mesh, Painter, Rect, Shape, Stroke, pos2};
use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use rtrb::Consumer;

/// Samples in each FFT: at 48 kHz an 85 ms window, its bins 11.7 Hz apart, so a bass
/// note's fundamental stands apart from its second harmonic.
pub const SIZE: usize = 4096;
/// Points drawn from 20 Hz to 20 kHz.
const POINTS: usize = 128;
/// Each point shows the mean power of the bins in a band this many octaves wide around
/// it, as analysers smooth: a lone harmonic is spread over its neighbours rather than
/// lost between points, and noise reads at its level in a bin, not at its loudest bin.
const SMOOTHING_OCTAVES: f32 = 1.0 / 6.0;
/// The bottom of the view, dBFS; the top is 0 dBFS.
const FLOOR_DB: f32 = -90.0;
/// How fast a level falls back, as the meters do.
const FALL_DB_PER_S: f32 = 24.0;
/// How long the view holds its levels while nothing comes, before it falls to the floor:
/// longer than the engine's largest buffer (4096 frames, 93 ms at 44.1 kHz) and a UI
/// frame or two, so a stream still running never makes it fall, and a stalled one does.
const GRACE_SECONDS: f32 = 0.5;

/// The frequency at `t` (0 to 1) along the Mixer's response curves: 20 Hz to 20 kHz on a
/// log scale.
pub fn axis_hz(t: f32) -> f32 {
    20.0 * 1_000.0_f32.powf(t)
}

pub struct Spectrum {
    /// The last [`SIZE`] samples heard, a ring written at `at`.
    heard: Vec<f32>,
    at: usize,
    /// Whether samples came since the last analysis, and seconds since the last did.
    fresh: bool,
    quiet: f32,
    sample_rate: f32,
    fft: Arc<dyn RealToComplex<f32>>,
    /// A periodic Hann window, scaled so a full-scale sine's peak reads 0 dBFS.
    window: Vec<f32>,
    input: Vec<f32>,
    bins: Vec<Complex<f32>>,
    scratch: Vec<Complex<f32>>,
    /// Each bin's level in the last analysis, dBFS.
    levels: Vec<f32>,
    /// Each point's level in the last analysis, and as drawn, falling back toward it.
    target: [f32; POINTS],
    shown: [f32; POINTS],
}

impl Default for Spectrum {
    fn default() -> Self {
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(SIZE);
        let scale = 4.0 / SIZE as f32;
        let window = (0..SIZE)
            .map(|n| scale * (0.5 - 0.5 * (std::f32::consts::TAU * n as f32 / SIZE as f32).cos()))
            .collect();
        Self {
            heard: vec![0.0; SIZE],
            at: 0,
            fresh: false,
            quiet: 0.0,
            sample_rate: 48_000.0,
            input: fft.make_input_vec(),
            bins: fft.make_output_vec(),
            scratch: fft.make_scratch_vec(),
            fft,
            window,
            levels: vec![FLOOR_DB; SIZE / 2 + 1],
            target: [FLOOR_DB; POINTS],
            shown: [FLOOR_DB; POINTS],
        }
    }
}

impl Spectrum {
    /// Takes what the engine sent, at `sample_rate`.
    pub fn hear(&mut self, queue: &mut Consumer<f32>, sample_rate: f32) {
        self.sample_rate = sample_rate;
        let n = queue.slots();
        let Ok(chunk) = queue.read_chunk(n) else {
            return;
        };
        let (a, b) = chunk.as_slices();
        for &s in a.iter().chain(b) {
            self.heard[self.at] = s;
            self.at = (self.at + 1) % SIZE;
        }
        self.fresh |= n > 0;
        chunk.commit_all();
    }

    /// Forgets what it heard, for another strip or output.
    pub fn clear(&mut self) {
        self.heard.fill(0.0);
        (self.fresh, self.quiet) = (false, 0.0);
        self.target.fill(FLOOR_DB);
        self.shown.fill(FLOOR_DB);
    }

    /// Each bin's level, dBFS, over the last [`SIZE`] samples heard; bin `k` is at
    /// `k * sample_rate / SIZE` Hz.
    pub fn analyse(&mut self) -> &[f32] {
        let oldest = self.heard[self.at..].iter().chain(&self.heard[..self.at]);
        for ((x, s), w) in self.input.iter_mut().zip(oldest).zip(&self.window) {
            *x = s * w;
        }
        (self.fft)
            .process_with_scratch(&mut self.input, &mut self.bins, &mut self.scratch)
            .expect("buffers made by the plan");
        for (level, bin) in self.levels.iter_mut().zip(&self.bins) {
            *level = (10.0 * bin.norm_sqr().log10()).max(FLOOR_DB);
        }
        &self.levels
    }

    /// Analyses what came since the last frame, and lets the levels drawn fall back
    /// toward it over `dt` seconds; once nothing has come for [`GRACE_SECONDS`], toward
    /// the floor, so a stream that stops doesn't hold the view up.
    pub fn update(&mut self, dt: f32) {
        if std::mem::take(&mut self.fresh) {
            self.quiet = 0.0;
            self.analyse();
            let hz_per_bin = self.sample_rate / SIZE as f32;
            let edge = (0.5 * SMOOTHING_OCTAVES).exp2();
            let last = self.bins.len() - 1;
            for (i, target) in self.target.iter_mut().enumerate() {
                let at = axis_hz(i as f32 / (POINTS - 1) as f32) / hz_per_bin;
                let low = (at / edge).ceil() as usize;
                let high = ((at * edge) as usize).min(last);
                let power = if low <= high {
                    let band = &self.bins[low..=high];
                    band.iter().map(Complex::norm_sqr).sum::<f32>() / band.len() as f32
                } else if at < last as f32 {
                    // Low down a band holds no bin: between the two around it.
                    let k = at as usize;
                    let f = at - k as f32;
                    let [a, b] = [k, k + 1].map(|k| self.bins[k].norm_sqr());
                    a + f * (b - a)
                } else {
                    // Past the highest frequency the rate carries.
                    0.0
                };
                *target = (10.0 * power.log10()).max(FLOOR_DB);
            }
        } else {
            self.quiet += dt;
            if self.quiet > GRACE_SECONDS {
                self.target.fill(FLOOR_DB);
            }
        }
        for (shown, &target) in self.shown.iter_mut().zip(&self.target) {
            *shown = target.max(*shown - FALL_DB_PER_S * dt);
        }
    }

    /// Whether anything shows over the floor, so the view needs drawing again.
    pub fn is_moving(&self) -> bool {
        self.shown.iter().any(|&db| db > FLOOR_DB)
    }

    /// The point drawn highest, as the fraction of the way along the axis it is at.
    #[cfg(test)]
    fn peak_t(&self) -> f32 {
        let i = (0..POINTS).max_by(|&a, &b| self.shown[a].total_cmp(&self.shown[b]));
        i.unwrap() as f32 / (POINTS - 1) as f32
    }

    /// Draws the levels in `plot`, from [`FLOOR_DB`] at its bottom to 0 dBFS at its top,
    /// on the response curves' axis, filled faintly in `colour`.
    pub fn paint(&self, painter: &Painter, plot: Rect, colour: Color32) {
        if !self.is_moving() {
            return;
        }
        let points = self.shown.iter().enumerate().map(|(i, &db)| {
            let t = i as f32 / (POINTS - 1) as f32;
            let up = (1.0 - db / FLOOR_DB).clamp(0.0, 1.0);
            pos2(
                plot.left() + 2.0 + (plot.width() - 4.0) * t,
                plot.bottom() - plot.height() * up,
            )
        });
        let fill = colour.gamma_multiply(0.12);
        let mut mesh = Mesh::default();
        let mut line = Vec::with_capacity(POINTS);
        for (i, point) in points.enumerate() {
            mesh.colored_vertex(point, fill);
            mesh.colored_vertex(pos2(point.x, plot.bottom()), fill);
            if i > 0 {
                let k = 2 * i as u32;
                mesh.add_triangle(k - 2, k - 1, k);
                mesh.add_triangle(k - 1, k, k + 1);
            }
            line.push(point);
        }
        painter.add(Shape::mesh(mesh));
        painter.add(Shape::line(
            line,
            Stroke::new(1.0, colour.gamma_multiply(0.4)),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth_core::bake::Baker;
    use synth_core::curve::Curve;
    use synth_core::engine::{Command, Engine, Tap};
    use synth_core::instrument::BakedInstrument;
    use synth_core::song::{BAR, Note, Project};

    /// Each point's level once `spectrum` has heard the next [`SIZE`] samples of
    /// `sound` at 48 kHz.
    fn analysed(spectrum: &mut Spectrum, sound: &mut impl Iterator<Item = f32>) -> [f32; POINTS] {
        let (mut tx, mut rx) = rtrb::RingBuffer::new(SIZE);
        for s in sound.take(SIZE) {
            tx.push(s).unwrap();
        }
        spectrum.hear(&mut rx, 48_000.0);
        spectrum.update(0.0);
        spectrum.target
    }

    fn point_hz(i: usize) -> f32 {
        axis_hz(i as f32 / (POINTS - 1) as f32)
    }

    #[test]
    fn a_lone_harmonic_is_spread_over_a_sixth_of_an_octave_its_power_kept() {
        // 1 kHz at −6 dBFS.
        let (hz, amp) = (1_000.0, 0.5_f32);
        let mut sine =
            (0..).map(|n| amp * (std::f32::consts::TAU * hz * n as f32 / 48_000.0).sin());
        let levels = analysed(&mut Spectrum::default(), &mut sine);
        let peak = levels.iter().fold(FLOOR_DB, |a, &b| a.max(b));
        // Its power, 1.5 bins' worth (the Hann window's noise bandwidth), over the bins a
        // sixth of an octave around it holds.
        let bins =
            hz * (2.0_f32.powf(1.0 / 12.0) - 2.0_f32.powf(-1.0 / 12.0)) / 48_000.0 * SIZE as f32;
        let expected = 10.0 * (1.5 * amp * amp / bins).log10();
        assert!((peak - expected).abs() < 1.0, "{peak} dBFS, not {expected}");
        for (i, &db) in levels.iter().enumerate() {
            let octaves = (point_hz(i) / hz).log2().abs();
            if octaves < 1.0 / 12.0 {
                assert!(db > peak - 8.0, "{} Hz: {db} dBFS", point_hz(i));
            } else if octaves > 1.0 / 3.0 {
                assert!(db < peak - 30.0, "{} Hz: {db} dBFS", point_hz(i));
            }
        }
    }

    #[test]
    fn white_noise_reads_at_its_level_in_a_bin_across_the_highs() {
        // Uniform from −0.5 to 0.5, so a variance of 1/12: through the window, 6σ²/SIZE in
        // each bin.
        let mut state = 1_u32;
        let mut noise = std::iter::repeat_with(move || {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 8) as f32 / (1 << 24) as f32 - 0.5
        });
        let expected = 10.0 * (6.0 / 12.0 / SIZE as f32).log10();
        // The mean power of eight analyses, so the noise in each settles.
        let mut spectrum = Spectrum::default();
        let mut power = [0.0_f32; POINTS];
        for _ in 0..8 {
            let levels = analysed(&mut spectrum, &mut noise);
            for (p, db) in power.iter_mut().zip(levels) {
                *p += 10.0_f32.powf(db / 10.0) / 8.0;
            }
        }
        for (i, p) in power.iter().enumerate() {
            let db = 10.0 * p.log10();
            if (1_000.0..18_000.0).contains(&point_hz(i)) {
                assert!(
                    (db - expected).abs() < 1.5,
                    "{} Hz: {db} dBFS, not {expected}",
                    point_hz(i)
                );
            }
        }
    }

    #[test]
    fn the_view_holds_between_buffers_and_falls_once_the_stream_stops() {
        let rate = 44_100.0;
        let (mut tx, mut rx) = rtrb::RingBuffer::new(SIZE);
        let mut spectrum = Spectrum::default();
        let frame = 1.0 / 60.0;
        let loudest = |s: &Spectrum| s.shown.iter().fold(FLOOR_DB, |a, &b| a.max(b));
        // The largest buffer, 4096 frames (93 ms), every sixth UI frame (100 ms).
        let mut at = 0;
        let mut levels = Vec::new();
        for i in 0..60 {
            if i % 6 == 0 {
                for _ in 0..SIZE {
                    let t = at as f32 / rate;
                    tx.push(0.5 * (std::f32::consts::TAU * 1_000.0 * t).sin())
                        .unwrap();
                    at += 1;
                }
            }
            spectrum.hear(&mut rx, rate);
            spectrum.update(frame);
            levels.push(loudest(&spectrum));
        }
        let held = levels[6..]
            .iter()
            .fold(0.0_f32, |a, &b| a.max((b - levels[6]).abs()));
        assert!(held < 0.5, "it held to within {held} dB");
        // Then nothing comes: it falls, and stops asking for frames.
        let mut frames = 0;
        while spectrum.is_moving() && frames < 1_000 {
            spectrum.hear(&mut rx, rate);
            spectrum.update(frame);
            frames += 1;
        }
        let seconds = frames as f32 * frame;
        let most = GRACE_SECONDS - FLOOR_DB / FALL_DB_PER_S + 0.1;
        assert!(seconds < most, "fell in {seconds} s");
    }

    #[test]
    fn a_sine_through_a_strip_peaks_at_its_frequency() {
        // A4 (440 Hz) on track 0, between bins 37 and 38.
        let rate = 48_000.0;
        let (mut engine, mut tx, _rx) = Engine::with_queues(rate, Arc::default());
        let sine = BakedInstrument::from_wave(Baker::new().bake_curve(&Curve::sine()));
        tx.push(Command::SetInstrument {
            slot: 0,
            inst: Arc::new(sine),
        })
        .unwrap();
        let mut project = Project::default();
        let track = project.track_mut(0).unwrap();
        track.add_note(Note::new(0, BAR, 69)).unwrap();
        assert!(project.set_length(BAR));
        tx.push(Command::SetSong(Arc::new(project.compile(rate))))
            .unwrap();
        let mut queue = engine.spectrum_queue();
        for tap in [Tap::Track(0), Tap::Master] {
            tx.push(Command::Tap(Some(tap))).unwrap();
            tx.push(Command::Seek(0)).unwrap();
            tx.push(Command::Play).unwrap();
            let mut out = vec![0.0; 2 * 9_600];
            engine.process(&mut out);
            let mut spectrum = Spectrum::default();
            spectrum.hear(&mut queue, rate);
            spectrum.update(0.0);
            let levels = spectrum.analyse();
            let peak = (0..levels.len())
                .max_by(|&a, &b| levels[a].total_cmp(&levels[b]))
                .unwrap();
            let hz = peak as f32 * rate / SIZE as f32;
            assert!((hz - 440.0).abs() < rate / SIZE as f32, "{tap:?}: {hz} Hz");
            // Drawn where the curve draws 440 Hz, within a point.
            let drawn = axis_hz(spectrum.peak_t());
            let point = 1_000.0_f32.powf(1.0 / (POINTS - 1) as f32);
            assert!(
                (drawn / 440.0).log(point).abs() <= 1.0,
                "{tap:?}: {drawn} Hz"
            );
            tx.push(Command::Stop).unwrap();
        }
    }
}
