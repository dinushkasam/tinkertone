//! An unpitched note's tones (T24.7): the hundreds of modes a cymbal rings with, picked
//! from its recording, each with its own fall, and grouped by third-octave, each group's
//! level following the recording's tonal power there over the note
//! ([`synth_core::tones`]). The noise then covers what the tones leave.

use std::f32::consts::LN_2;

use crate::analysis::Note;
use crate::spectrum::{Spectra, blackman_harris, peak};

/// The spans of the note, seconds from the strike, whose spectra the modes are picked
/// from: the start, for modes that die quickly, and longer spans after, which part the
/// modes more finely.
const PICK_SPANS: [(f32, f32); 3] = [(0.01, 0.26), (0.3, 1.3), (1.3, 3.3)];
/// A peak is a mode where it stands this far over the spectrum's floor around it, dB: the
/// median within a semitone either side, which noise alone reads ln 2 under its mean.
const OVER_FLOOR_DB: f32 = 10.0;
/// Modes are picked between these, Hz.
const MODE_SPAN: (f32, f32) = (60.0, 16_000.0);
/// Each mode's level is tracked through windows this long, seconds: long enough to part
/// modes 10 Hz apart. A short note's are shorter, to this.
const TRACK_WINDOW: f32 = 0.2;
const SHORTEST_TRACK: f32 = 0.05;
/// The most a tone's gain is taken back from its loudest window to the strike, dB: a mode
/// falling 60 dB in 0.5 s or slower is taken back whole from the first window's middle,
/// 0.1 s in. A quicker one is part of the strike, which the noise plays; taken back whole,
/// the loudest of them came out 40 dB over the rest and set the zone's level.
const MOST_BACK_DB: f32 = 12.0;
/// A mode counts in a window where it stands this far over the median within this many
/// Hz either side, dB.
const HEARD_DB: f32 = 6.0;
const TRACK_FLOOR_HZ: f32 = 200.0;
/// The fastest and slowest a tone may fall, seconds per 60 dB.
const DECAY_SPAN: (f32, f32) = (0.05, 60.0);
/// A tone heard in one window only falls 60 dB in this long.
const BRIEF_DECAY: f32 = 0.3;
/// The groups: third-octaves centred from this up.
const GROUPS_FROM: f32 = 100.0;
const GROUPS: usize = 23;
/// The spans whose spectra give each group's tonal share of its power, seconds from the
/// strike: the strike itself, which is mostly noise, then the ring.
const SHARE_SPANS: [(f32, f32); 4] = [(0.0, 0.04), (0.05, 0.35), (0.5, 1.5), (1.5, 3.5)];
/// A span reads a group's tonal share only where its window gives the group this many
/// bins: with fewer, a mode's main lobe fills them and reads as noise.
const SHARE_BINS: usize = 16;
/// A note whose power this far into it (seconds) is at least [`RINGS_TONAL`] tonal rings
/// as tones, as the VCSL crash's and ride's do (87–99 %) and its hi-hats' don't (15–69 %);
/// its noise fades over [`NOISE_FADE`] seconds once the strike is over.
const RING_AT: f32 = 0.2;
const RINGS_TONAL: f32 = 0.8;
const NOISE_FADE: f32 = 0.1;
/// A group's power over time is read through a window this long, seconds.
const LEVEL_WINDOW: f32 = 0.046;
/// The most a group's level may lift its tones over their own fall (30 dB), so a group
/// whose tones fall too fast doesn't play its noise as tones.
const MOST_LIFT: f32 = 31.6;
/// A group's level is held where its power is this far under its loudest, dB: there the
/// recording's background is read.
const GROUP_RANGE_DB: f32 = 60.0;
/// Frames a group's level is smoothed over, in dB, so the beating of its tones doesn't
/// draw it.
const LEVEL_SMOOTH: usize = 5;

/// A tone fitted from a recording: its frequency, Hz, its level at the strike in the
/// recording's units (amplitude), its fall (seconds per 60 dB) and its group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FitTone {
    pub hz: f32,
    pub gain: f32,
    pub decay: f32,
    pub group: usize,
}

/// A note's tones ([`fit`]).
#[derive(Clone, Debug, PartialEq)]
pub struct FittedTones {
    pub tones: Vec<FitTone>,
    /// Each group's level per frame of the note, its loudest 1; empty for a group with no
    /// tones.
    pub levels: Vec<Vec<f32>>,
    /// What the tones leave, the note's noise: per frame of the note, its density (power
    /// per Hz) in each group's third-octave, centred at [`FittedTones::noise_freqs`]. It is
    /// each third-octave's power less the tonal share of it, read up to 16 kHz; after the
    /// strike, none if the note rings as tones ([`RINGS_TONAL`]).
    pub noise: Vec<Vec<f32>>,
    pub noise_freqs: Vec<f32>,
}

impl FittedTones {
    /// The groups that have tones, in order.
    pub fn groups(&self) -> impl Iterator<Item = usize> + '_ {
        (0..GROUPS).filter(|&g| self.tones.iter().any(|t| t.group == g))
    }
}

/// The tones of `signal`, an unpitched note from its strike at `sample_rate`, measured as
/// `note`: its modes, at most `most` of them, those carrying the most energy (level
/// squared times decay) kept, each at its level where it is loudest and falling as it
/// falls from there; and each third-octave group's level per frame, bringing its tones'
/// power to the recording's tonal share of its power there. None if it has no modes.
pub fn fit(signal: &[f32], sample_rate: f32, note: &Note, most: usize) -> Option<FittedTones> {
    let modes = pick_modes(signal, sample_rate);
    let mut tones: Vec<FitTone> = track(signal, sample_rate, &modes);
    if tones.is_empty() {
        return None;
    }
    tones.sort_by(|a, b| (b.gain * b.gain * b.decay).total_cmp(&(a.gain * a.gain * a.decay)));
    tones.truncate(most);
    tones.sort_by(|a, b| a.hz.total_cmp(&b.hz));
    let n = note.levels_db.len();
    let fr = note.frame_rate();
    let powers = group_powers(signal, sample_rate, note);
    let shares = tonal_shares(signal, sample_rate, n, fr);
    let mut levels = vec![Vec::new(); GROUPS];
    let mut dropped = [false; GROUPS];
    for (g, level) in levels.iter_mut().enumerate() {
        let members: Vec<&FitTone> = tones.iter().filter(|t| t.group == g).collect();
        if members.is_empty() {
            continue;
        }
        let modelled = |t: f32| -> f32 {
            (members.iter())
                .map(|m| 0.5 * (m.gain * fall(m.decay, t)).powi(2))
                .sum()
        };
        let power: Vec<f32> = powers.iter().map(|p| p[g]).collect();
        let share: Vec<f32> = shares.iter().map(|s| s[g]).collect();
        let Some(lift) = lifts(&power, &share, |j| modelled(j as f32 / fr)) else {
            dropped[g] = true;
            continue;
        };
        let smoothed = smooth_db(&lift);
        let peak = smoothed.iter().copied().fold(0.0_f32, f32::max);
        if peak <= 0.0 {
            dropped[g] = true;
            continue;
        }
        for t in tones.iter_mut().filter(|t| t.group == g) {
            t.gain *= peak;
        }
        *level = smoothed.iter().map(|l| l / peak).collect();
    }
    tones.retain(|t| !levels[t.group].is_empty());
    // Every group measured silent as tones: the partials and the noise play the note.
    if tones.is_empty() {
        return None;
    }
    // A note that rings as tones plays noise only for its strike: the engine's noise
    // bands fall 12 dB an octave at most, so noise kept on under a cymbal's few per cent
    // that aren't tonal would hiss far over the recording above 12 kHz.
    let at = ((RING_AT * fr) as usize).min(n.saturating_sub(1));
    let (tonal, whole) = (shares[at].iter().zip(&powers[at]))
        .fold((0.0, 0.0), |(tonal, whole), (s, p)| {
            (tonal + s * p, whole + p)
        });
    let rings = whole > 0.0 && tonal / whole >= RINGS_TONAL;
    let kept = |j: usize| {
        let after = j as f32 / fr - SHARE_SPANS[0].1;
        if rings {
            (1.0 - after / NOISE_FADE).clamp(0.0, 1.0)
        } else {
            1.0
        }
    };
    let noise = residual_noise(&powers, &shares, &dropped, kept);
    let noise_freqs = (0..GROUPS)
        .map(|g| GROUPS_FROM * 2.0_f32.powf(g as f32 / 3.0))
        .collect();
    Some(FittedTones {
        tones,
        levels,
        noise,
        noise_freqs,
    })
}

/// What the tones leave as noise: per frame, each group's density (power per Hz), its
/// power less its tonal share, times `kept(j)`. A group `dropped` as measured silent
/// keeps all its power, as no tone plays it. A group whose tones the cap took gives its
/// share up all the same: the kit was chosen blind with that tonal power gone.
fn residual_noise(
    powers: &[[f32; GROUPS]],
    shares: &[[f32; GROUPS]],
    dropped: &[bool; GROUPS],
    kept: impl Fn(usize) -> f32,
) -> Vec<Vec<f32>> {
    (powers.iter().zip(shares).enumerate())
        .map(|(j, (power, share))| {
            (0..GROUPS)
                .map(|g| {
                    let (lo, hi) = group_span(g);
                    let tonal = if dropped[g] { 0.0 } else { share[g] };
                    kept(j) * (1.0 - tonal) * power[g] / (hi - lo)
                })
                .collect()
        })
        .collect()
}

/// How far one group's level lifts its tones over their own fall, frame by frame: what
/// brings `model(j)`, their power at frame `j`, to the group's tonal power there, its
/// `power` times its tonal `share`, within [`MOST_LIFT`]. A frame is measured where its
/// power is within [`GROUP_RANGE_DB`] of the group's loudest and the tones sound; one that
/// isn't holds the last measured lift, and those before the first measured frame take
/// its. A measured zero (no tonal power at all, as at a strike that is all noise) stays
/// zero. None if no frame is measured.
fn lifts(power: &[f32], share: &[f32], model: impl Fn(usize) -> f32) -> Option<Vec<f32>> {
    let loudest = power.iter().copied().fold(0.0_f32, f32::max);
    let heard = loudest * 10.0_f32.powf(-GROUP_RANGE_DB / 10.0);
    let mut last = None;
    let held: Vec<Option<f32>> = (0..power.len())
        .map(|j| {
            let model = model(j);
            if power[j] >= heard && power[j] > 0.0 && model > 0.0 {
                last = Some((share[j] * power[j] / model).sqrt().min(MOST_LIFT));
            }
            last
        })
        .collect();
    let first = held.iter().flatten().copied().next()?;
    Some(held.into_iter().map(|l| l.unwrap_or(first)).collect())
}

/// A tone's level `t` seconds on against its start, falling 60 dB in `decay` seconds.
fn fall(decay: f32, t: f32) -> f32 {
    10.0_f32.powf(-3.0 * t / decay)
}

/// The group of a tone at `hz`: its third-octave from [`GROUPS_FROM`], the lowest and
/// highest taking those beyond.
fn group_of(hz: f32) -> usize {
    let third = (3.0 * (hz / GROUPS_FROM).log2()).round();
    third.clamp(0.0, (GROUPS - 1) as f32) as usize
}

/// A third-octave group's lowest and highest frequency, Hz: the lowest group's reaches
/// down to [`MODE_SPAN`]'s bottom, as it takes the modes below its own third-octave.
fn group_span(g: usize) -> (f32, f32) {
    let centre = GROUPS_FROM * 2.0_f32.powf(g as f32 / 3.0);
    let lo = if g == 0 {
        MODE_SPAN.0
    } else {
        centre * 2.0_f32.powf(-1.0 / 6.0)
    };
    (lo, centre * 2.0_f32.powf(1.0 / 6.0))
}

/// The Hann window.
fn hann(len: usize) -> Vec<f32> {
    let span = len.max(2) as f32;
    (0..len)
        .map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / span).cos())
        .collect()
}

/// The modes of `signal`: the peaks over [`OVER_FLOOR_DB`] above the floor around them in
/// each of the [`PICK_SPANS`] it reaches, Hz, those of the longer spans first, as they
/// part them more finely, and a shorter span's only where no mode lies within either's
/// resolution (the half-width of its window's main lobe). The spans are read through
/// Blackman–Harris windows, whose side lobes lie 92 dB down, under any recording's noise,
/// so no mode's side lobe reads as a mode.
fn pick_modes(signal: &[f32], sample_rate: f32) -> Vec<f32> {
    let length = signal.len() as f32 / sample_rate;
    let top = MODE_SPAN.1.min(0.45 * sample_rate);
    let mut modes: Vec<(f32, f32)> = Vec::new();
    for &(from, to) in PICK_SPANS.iter().rev() {
        let to = to.min(length);
        if to - from < 0.1 {
            continue;
        }
        let len = ((to - from) * sample_rate) as usize;
        let mut spectra = Spectra::new(blackman_harris(len), 1, sample_rate);
        let bin_hz = spectra.bin_hz();
        let resolution = 4.0 * sample_rate / len as f32;
        let centre = (from * sample_rate) as usize + len / 2;
        let power = spectra.frame(signal, centre).to_vec();
        let floor = floors(&power, bin_hz);
        let over = 10.0_f32.powf(OVER_FLOOR_DB / 10.0);
        for i in 1..power.len() - 1 {
            let f = i as f32 * bin_hz;
            let is_peak = power[i] > power[i - 1] && power[i] >= power[i + 1];
            if !is_peak || f < MODE_SPAN.0 || f > top || power[i] <= floor[i] * over {
                continue;
            }
            let Some((f, _)) = peak(&power, bin_hz, f - bin_hz, f + bin_hz) else {
                continue;
            };
            if (modes.iter()).all(|&(m, r)| (f - m).abs() > resolution.max(r)) {
                modes.push((f, resolution));
            }
        }
    }
    let mut hz: Vec<f32> = modes.into_iter().map(|(f, _)| f).collect();
    hz.sort_by(f32::total_cmp);
    hz
}

/// Each bin's floor: the median of the bins within a semitone either side of its own
/// semitone, over ln 2, which is where noise's mean lies against its median.
fn floors(power: &[f32], bin_hz: f32) -> Vec<f32> {
    let semitone = 2.0_f32.powf(1.0 / 12.0);
    let mut floor = vec![0.0; power.len()];
    let mut lo = MODE_SPAN.0 / semitone;
    while lo < power.len() as f32 * bin_hz {
        let hi = lo * semitone;
        let bins = |a: f32, b: f32| {
            ((a / bin_hz).ceil() as usize).min(power.len())
                ..((b / bin_hz).ceil() as usize).min(power.len())
        };
        let mut around: Vec<f32> = power[bins(lo / semitone, hi * semitone)].to_vec();
        if !around.is_empty() {
            around.sort_by(f32::total_cmp);
            let median = around[around.len() / 2] / LN_2;
            floor[bins(lo, hi)].fill(median);
        }
        lo = hi;
    }
    floor
}

/// Each mode's tone, from its level in windows every quarter window: [`TRACK_WINDOW`], or
/// an eighth of a shorter note, as short as [`SHORTEST_TRACK`], so a hi-hat's quick modes
/// are read more than once. A mode's level in a window is the highest bin within one of
/// its own; it is heard where that stands [`HEARD_DB`] over the median within
/// [`TRACK_FLOOR_HZ`]. Its fall is the line through its levels from its loudest heard
/// window on, while it stays heard: once it sinks into the noise, the noise's own peaks
/// would hold the line up. Its gain is where that line starts at the strike, no more than
/// [`MOST_BACK_DB`] over its loudest, as the first window is centred half a window in.
fn track(signal: &[f32], sample_rate: f32, modes: &[f32]) -> Vec<FitTone> {
    let length = signal.len() as f32 / sample_rate;
    let window = (length / 8.0).clamp(SHORTEST_TRACK, TRACK_WINDOW);
    let len = (window * sample_rate) as usize;
    let hop = len / 4;
    if signal.len() < len || modes.is_empty() {
        return Vec::new();
    }
    let mut spectra = Spectra::new(hann(len), 1, sample_rate);
    let bin_hz = spectra.bin_hz();
    let bins: Vec<usize> = modes
        .iter()
        .map(|&f| (f / bin_hz).round() as usize)
        .collect();
    let reach = (TRACK_FLOOR_HZ / bin_hz).round() as usize;
    let over = 10.0_f32.powf(HEARD_DB / 10.0);
    // Each mode's level per window, dB, and whether it was heard there.
    let mut levels: Vec<Vec<(f32, f32, bool)>> = vec![Vec::new(); modes.len()];
    for start in (0..=signal.len() - len).step_by(hop) {
        let t = (start + len / 2) as f32 / sample_rate;
        let power = spectra.frame(signal, start + len / 2).to_vec();
        for (k, &b) in bins.iter().enumerate() {
            if b == 0 || b + 1 >= power.len() {
                continue;
            }
            let p = power[b - 1].max(power[b]).max(power[b + 1]);
            let mut around: Vec<f32> =
                power[b.saturating_sub(reach)..(b + reach).min(power.len())].to_vec();
            around.sort_by(f32::total_cmp);
            let heard = p > around[around.len() / 2] * over;
            let db = 20.0 * spectra.amplitude(p).max(1e-12).log10();
            levels[k].push((t, db, heard));
        }
    }
    (modes.iter().zip(&levels))
        .filter_map(|(&hz, levels)| {
            let loudest = (0..levels.len())
                .filter(|&j| levels[j].2)
                .max_by(|&a, &b| levels[a].1.total_cmp(&levels[b].1))?;
            let run: Vec<(f32, f32)> = (levels[loudest..].iter())
                .take_while(|l| l.2)
                .map(|l| (l.0, l.1))
                .collect();
            let (at, peak_db) = run[0];
            let (decay, back_db) = match slope(&run) {
                Some(s) => {
                    let s = s.min(-60.0 / DECAY_SPAN.1).max(-60.0 / DECAY_SPAN.0);
                    (-60.0 / s, (-s * at).min(MOST_BACK_DB))
                }
                None => (BRIEF_DECAY, (60.0 / BRIEF_DECAY * at).min(MOST_BACK_DB)),
            };
            Some(FitTone {
                hz,
                gain: 10.0_f32.powf((peak_db + back_db) / 20.0),
                decay,
                group: group_of(hz),
            })
        })
        .collect()
}

/// The least-squares slope through `points`, if there are two or more at different times.
fn slope(points: &[(f32, f32)]) -> Option<f32> {
    let n = points.len() as f32;
    if points.len() < 2 {
        return None;
    }
    let (mx, my) = points
        .iter()
        .fold((0.0, 0.0), |(x, y), p| (x + p.0 / n, y + p.1 / n));
    let sxx: f32 = points.iter().map(|p| (p.0 - mx).powi(2)).sum();
    let sxy: f32 = points.iter().map(|p| (p.0 - mx) * (p.1 - my)).sum();
    (sxx > 0.0).then(|| sxy / sxx)
}

/// Each group's power per frame of `note`, mean square, read through [`LEVEL_WINDOW`] of
/// Hann centred on the frame. A window reaching back before the strike reads silence
/// there, so its power is taken over the part that reads the note.
fn group_powers(signal: &[f32], sample_rate: f32, note: &Note) -> Vec<[f32; GROUPS]> {
    let len = (LEVEL_WINDOW * sample_rate) as usize;
    let window = hann(len);
    let energy: f32 = window.iter().map(|w| w * w).sum();
    let mut spectra = Spectra::new(window.clone(), 1, sample_rate);
    let bin_hz = spectra.bin_hz();
    (0..note.levels_db.len())
        .map(|j| {
            let centre = j * note.hop;
            let before = (len / 2).saturating_sub(centre).min(len);
            let inside: f32 = window[before..].iter().map(|w| w * w).sum();
            let whole = if inside > 0.0 { energy / inside } else { 0.0 };
            let power = spectra.frame(signal, centre).to_vec();
            std::array::from_fn(|g| {
                let (lo, hi) = group_span(g);
                let bins = ((lo / bin_hz).ceil() as usize).min(power.len())
                    ..((hi / bin_hz).ceil() as usize).min(power.len());
                let sum: f32 = power[bins]
                    .iter()
                    .map(|&p| spectra.density(p) * bin_hz)
                    .sum();
                sum * whole
            })
        })
        .collect()
}

/// Each group's tonal share of its power per frame (`n` at `frame_rate`): in each of the
/// [`SHARE_SPANS`] the note reaches, what its power has over its floor (its median over
/// ln 2, the mean of noise alone) as a share of it, read between the spans' middles. A
/// span whose window gives a group fewer than [`SHARE_BINS`] bins takes the next span's
/// reading there.
fn tonal_shares(signal: &[f32], sample_rate: f32, n: usize, frame_rate: f32) -> Vec<[f32; GROUPS]> {
    let length = signal.len() as f32 / sample_rate;
    let mut spans: Vec<(f32, [Option<f32>; GROUPS])> = (SHARE_SPANS.iter())
        .filter(|&&(from, _)| from < length - 0.02)
        .map(|&(from, to)| {
            let to = to.min(length);
            let len = ((to - from) * sample_rate) as usize;
            let mut spectra = Spectra::new(hann(len), 1, sample_rate);
            let bin_hz = spectra.bin_hz();
            let power = spectra.frame(signal, (from * sample_rate) as usize + len / 2);
            let shares = std::array::from_fn(|g| {
                let (lo, hi) = group_span(g);
                let bins = ((lo / bin_hz).ceil() as usize).min(power.len())
                    ..((hi / bin_hz).ceil() as usize).min(power.len());
                let mut band = power[bins].to_vec();
                if band.len() < SHARE_BINS {
                    return None;
                }
                let total: f32 = band.iter().sum();
                band.sort_by(f32::total_cmp);
                let noise = band[band.len() / 2] / LN_2 * band.len() as f32;
                Some(if total > 0.0 {
                    (1.0 - noise / total).max(0.0)
                } else {
                    0.0
                })
            });
            (0.5 * (from + to), shares)
        })
        .collect();
    // A span too short to read a group takes the next span's reading, or the last's.
    for g in 0..GROUPS {
        let mut next = spans.iter().rev().find_map(|s| s.1[g]);
        for span in spans.iter_mut().rev() {
            match span.1[g] {
                Some(share) => next = Some(share),
                None => span.1[g] = next,
            }
        }
    }
    let spans: Vec<(f32, [f32; GROUPS])> = (spans.into_iter())
        .map(|(t, shares)| (t, shares.map(|s| s.unwrap_or(0.0))))
        .collect();
    (0..n)
        .map(|j| {
            let t = j as f32 / frame_rate;
            std::array::from_fn(|g| {
                let after = spans.iter().position(|s| s.0 > t);
                match after {
                    Some(0) => spans[0].1[g],
                    Some(i) => {
                        let ((t0, a), (t1, b)) = (spans[i - 1], spans[i]);
                        a[g] + (b[g] - a[g]) * (t - t0) / (t1 - t0)
                    }
                    None => spans.last().map_or(0.0, |s| s.1[g]),
                }
            })
        })
        .collect()
}

/// `levels` smoothed over [`LEVEL_SMOOTH`] frames in dB, zeros left out.
fn smooth_db(levels: &[f32]) -> Vec<f32> {
    let half = LEVEL_SMOOTH / 2;
    (0..levels.len())
        .map(|j| {
            // A measured zero stays silent: averaging its neighbours would play the group
            // where it has no tonal power.
            if levels[j] <= 0.0 {
                return 0.0;
            }
            let span = &levels[j.saturating_sub(half)..(j + half + 1).min(levels.len())];
            let db: Vec<f32> = span
                .iter()
                .filter(|&&l| l > 0.0)
                .map(|l| l.log10())
                .collect();
            if db.is_empty() {
                0.0
            } else {
                10.0_f32.powf(db.iter().sum::<f32>() / db.len() as f32)
            }
        })
        .collect()
}

/// The tones' group `g`'s span, for reports and tests.
pub fn group_hz(g: usize) -> (f32, f32) {
    group_span(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyse_unpitched;

    const SR: f32 = 44_100.0;

    /// Sines at `modes` (Hz, amplitude, seconds per 60 dB) from 0, `seconds` long, with
    /// white noise at `noise` RMS.
    fn struck(modes: &[(f32, f32, f32)], seconds: f32, noise: f32) -> Vec<f32> {
        let mut seed = 1_u32;
        (0..(seconds * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let white = (seed as f32 / u32::MAX as f32 - 0.5) * 3.464;
                let tones: f32 = (modes.iter())
                    .map(|&(f, a, d)| a * fall(d, t) * (std::f32::consts::TAU * f * t).sin())
                    .sum();
                tones + noise * white
            })
            .collect()
    }

    #[test]
    fn modes_are_found_with_their_levels_and_falls() {
        let modes = [
            (523.0, 0.2, 4.0),
            (1_187.0, 0.1, 2.0),
            (1_201.0, 0.05, 3.0),
            (5_310.0, 0.05, 0.8),
        ];
        let signal = struck(&modes, 3.5, 0.001);
        let note = analyse_unpitched(&signal, SR, 4);
        // The four with the most energy: any peak of the noise read as a mode is faint.
        let fitted = fit(&signal, SR, &note, modes.len()).expect("tones");
        for &(hz, gain, decay) in &modes {
            let t = (fitted.tones.iter())
                .min_by(|a, b| (a.hz - hz).abs().total_cmp(&(b.hz - hz).abs()))
                .unwrap();
            assert!((t.hz - hz).abs() < 1.0, "{} for {hz}", t.hz);
            let level = t.gain * fitted.levels[t.group][0];
            assert!(
                (20.0 * (level / gain).log10()).abs() < 1.5,
                "{level} for {gain} at {hz}"
            );
            assert!(
                (t.decay / decay - 1.0).abs() < 0.15,
                "{} for {decay}",
                t.decay
            );
        }
    }

    #[test]
    fn a_mode_under_the_first_third_octave_plays_at_its_own_level() {
        // At 70 Hz, under 100 Hz's third-octave (89–112 Hz): the lowest group reads it.
        let modes = [(70.0, 0.2, 4.0), (1_000.0, 0.1, 4.0)];
        let signal = struck(&modes, 3.5, 0.0005);
        let note = analyse_unpitched(&signal, SR, 2);
        let fitted = fit(&signal, SR, &note, 10).expect("tones");
        let low = (fitted.tones.iter())
            .find(|t| (t.hz - 70.0).abs() < 1.0)
            .expect("the 70 Hz mode");
        let frame = (0.5 * note.frame_rate()) as usize;
        let level = low.gain * fall(low.decay, 0.5) * fitted.levels[low.group][frame];
        let expected = 0.2 * fall(4.0, 0.5);
        assert!(
            (20.0 * (level / expected).log10()).abs() < 2.0,
            "{level} for {expected}"
        );
    }

    #[test]
    fn a_measured_zero_stays_zero_and_only_unmeasured_frames_take_the_first_measure() {
        let model = |_| 1.0;
        // No tonal power in the first two frames, measured there: they stay silent.
        let lift = lifts(&[1.0; 4], &[0.0, 0.0, 0.25, 0.25], model).unwrap();
        assert_eq!(lift, [0.0, 0.0, 0.5, 0.5]);
        // Too quiet to measure in the first two: they take the first measured lift.
        let lift = lifts(&[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 0.25, 0.25], model).unwrap();
        assert_eq!(lift, [0.5, 0.5, 0.5, 0.5]);
        // Never measured: no level.
        assert_eq!(lifts(&[0.0; 4], &[0.5; 4], model), None);
        assert_eq!(lifts(&[1.0; 4], &[0.5; 4], |_| 0.0), None);
    }

    #[test]
    fn smoothing_keeps_a_measured_zero_at_zero() {
        let smoothed = smooth_db(&[0.0, 0.0, 0.5, 0.5, 0.5, 0.5]);
        assert_eq!(&smoothed[..2], [0.0, 0.0]);
        assert!(
            smoothed[2..].iter().all(|&l| (l - 0.5).abs() < 1e-6),
            "{smoothed:?}"
        );
    }

    #[test]
    fn a_dropped_group_keeps_all_its_power_in_the_noise() {
        // Two groups half tonal: the first's tones were thinned away by the cap, or play;
        // the second's were dropped as measured silent.
        let mut power = [0.0; GROUPS];
        let mut share = [0.0; GROUPS];
        (power[5], power[9], share[5], share[9]) = (1.0, 1.0, 0.5, 0.5);
        let mut dropped = [false; GROUPS];
        dropped[9] = true;
        let noise = residual_noise(&[power], &[share], &dropped, |_| 1.0);
        let width = |g: usize| group_span(g).1 - group_span(g).0;
        assert!((noise[0][5] * width(5) - 0.5).abs() < 1e-6);
        assert!((noise[0][9] * width(9) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn the_most_energetic_tones_are_kept() {
        let modes = [(500.0, 0.2, 4.0), (900.0, 0.2, 0.6), (2_000.0, 0.02, 4.0)];
        let signal = struck(&modes, 3.5, 0.0005);
        let note = analyse_unpitched(&signal, SR, 3);
        let fitted = fit(&signal, SR, &note, 2).expect("tones");
        let hz: Vec<f32> = fitted.tones.iter().map(|t| t.hz.round()).collect();
        assert_eq!(hz, [500.0, 900.0]);
    }

    /// Modes every 23 Hz from 2 to 12 kHz, ringing over white noise at `noise` RMS.
    fn dense(noise: f32) -> Vec<f32> {
        let modes: Vec<(f32, f32, f32)> = (0..440)
            .map(|i| (2_000.0 + 23.0 * i as f32, 0.01, 3.0))
            .collect();
        struck(&modes, 3.0, noise)
    }

    #[test]
    fn a_note_that_rings_as_tones_keeps_its_noise_for_its_strike_only() {
        let late = |signal: &[f32]| {
            let note = analyse_unpitched(signal, SR, 8);
            let fitted = fit(signal, SR, &note, 1_000).expect("tones");
            let at = |t: f32| fitted.noise[(t * note.frame_rate()) as usize][group_of(4_000.0)];
            (at(0.02), at(1.0))
        };
        let (strike, after) = late(&dense(0.0002));
        assert!(strike > 0.0 && after == 0.0, "{strike} then {after}");
        // Three modes in noise louder than them, as a hi-hat's: it doesn't ring as tones,
        // and its noise goes on.
        let hat = [
            (3_000.0, 0.1, 3.0),
            (5_000.0, 0.1, 3.0),
            (7_000.0, 0.1, 3.0),
        ];
        let (_, after) = late(&struck(&hat, 3.0, 0.2));
        assert!(after > 0.0);
    }

    #[test]
    fn a_group_rises_where_its_tones_swell() {
        // A mode at 4 kHz rising over 0.3 s from a tenth of its level, then falling.
        let signal: Vec<f32> = (0..(3.0 * SR) as usize)
            .map(|i| {
                let t = i as f32 / SR;
                let swell = if t < 0.3 { 0.1 + 0.9 * t / 0.3 } else { 1.0 };
                0.2 * swell * fall(2.0, t) * (std::f32::consts::TAU * 4_000.0 * t).sin()
            })
            .collect();
        let note = analyse_unpitched(&signal, SR, 1);
        let fitted = fit(&signal, SR, &note, 10).expect("tones");
        let g = fitted.tones[0].group;
        let at = |t: f32| fitted.levels[g][(t * note.frame_rate()) as usize];
        assert!(at(0.05) < 0.5 * at(0.35), "{} then {}", at(0.05), at(0.35));
    }
}
