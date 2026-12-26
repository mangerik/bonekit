//! Values of a track between its keys, as Godot's AnimationPlayer finds them.

use libm::pow;

/// One number or a pair; the second of one number is 0.
pub type Two = [f64; 2];

pub struct Clip {
    pub name: String,
    pub length: f64,
    pub looped: bool,
    pub action: Option<crate::file::Action>,
    pub tracks: Vec<Track>,
    /// Seconds with a name, in their order.
    pub marks: Vec<(f64, String)>,
}

#[derive(Clone)]
pub struct Track {
    pub channel: usize,
    /// Flows through its keys instead of easing from key to key.
    pub smooth: bool,
    pub times: Vec<f64>,
    /// Those of a channel with one number use only the first.
    pub values: Vec<Two>,
    /// From each key to the next.
    pub easing: Vec<f64>,
}

/// How far a value has come at `t`, from 0 to 1 between two keys. The table is in docs/format.md.
pub fn ease(t: f64, e: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if e > 0.0 {
        if e < 1.0 {
            1.0 - pow(1.0 - t, 1.0 / e)
        } else {
            pow(t, e)
        }
    } else if e < 0.0 {
        if t < 0.5 {
            0.5 * pow(2.0 * t, -e)
        } else {
            1.0 - 0.5 * pow(2.0 - 2.0 * t, -e)
        }
    } else {
        0.0
    }
}

pub(crate) fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

/// Barry and Goldman's way through four keys at any distance from each other. Times count from the second key.
fn flow([pre, from, to, post]: [f64; 4], w: f64, [pre_t, to_t, post_t]: [f64; 3]) -> f64 {
    let part = |x: f64, whole: f64, none: f64| if whole == 0.0 { none } else { x / whole };
    let t = to_t * w;
    let a1 = lerp(pre, from, part(t - pre_t, -pre_t, 0.0));
    let a2 = lerp(from, to, part(t, to_t, 0.5));
    let a3 = lerp(to, post, part(t - to_t, post_t - to_t, 1.0));
    let b1 = lerp(a1, a2, part(t - pre_t, to_t - pre_t, 0.0));
    let b2 = lerp(a2, a3, part(t, post_t, 1.0));
    lerp(b1, b2, part(t, to_t, 0.5))
}

impl Clip {
    /// The second of its tracks after so many seconds: a looped one starts again, another one keeps its end.
    pub(crate) fn moment(&self, time: f64) -> f64 {
        match self.looped {
            true => time.rem_euclid(self.length),
            false => time.min(self.length),
        }
    }
}

impl Track {
    /// One value all the time.
    pub(crate) fn still(channel: usize, value: Two) -> Track {
        Track {
            channel,
            smooth: false,
            times: vec![0.0],
            values: vec![value],
            easing: vec![1.0],
        }
    }

    /// None when the lists do not fit together.
    pub(crate) fn new(
        channel: usize,
        times: Vec<f64>,
        values: &[f64],
        easing: Option<Vec<f64>>,
    ) -> Option<Track> {
        let size = values.len().checked_div(times.len())?;
        let fits = (1..=2).contains(&size) && values.len() == size * times.len();
        if !fits || easing.as_ref().is_some_and(|e| e.len() != times.len()) {
            return None;
        }
        let pair = |v: &[f64]| [v[0], v.get(1).copied().unwrap_or(0.0)];
        let mut track = Track {
            channel,
            smooth: easing.is_none(),
            values: values.chunks(size).map(pair).collect(),
            easing: easing.unwrap_or_else(|| vec![1.0; times.len()]),
            times,
        };
        // Of two keys in the same moment Godot keeps only the later one.
        for i in (1..track.times.len()).rev() {
            if track.times[i] - track.times[i - 1] < 1e-5 {
                track.times.remove(i - 1);
                track.values.remove(i - 1);
                track.easing.remove(i - 1);
            }
        }
        Some(track)
    }

    /// It has more than one value.
    pub fn moves(&self) -> bool {
        self.values.windows(2).any(|v| v[0] != v[1])
    }

    pub fn at(&self, time: f64, length: f64, looped: bool) -> Two {
        let n = self.times.len();
        if n == 1 {
            return self.values[0];
        }
        let before = self.times.partition_point(|t| *t <= time);
        // A looped clip goes on from its last key to its first one.
        let (from, to, start, span) = match before {
            0 if !looped => return self.values[0],
            b if b == n && !looped => return self.values[n - 1],
            b if b == 0 || b == n => {
                let gap = length - self.times[n - 1] + self.times[0];
                let start = if b == 0 {
                    self.times[n - 1] - length
                } else {
                    self.times[n - 1]
                };
                (n - 1, 0, start, gap)
            }
            b => (
                b - 1,
                b,
                self.times[b - 1],
                self.times[b] - self.times[b - 1],
            ),
        };
        // Godot too takes less than this for no gap at all: the last key of a looped clip lies at its end.
        let w = if span > 1e-5 {
            (time - start) / span
        } else {
            0.0
        };
        let [a, b] = [self.values[from], self.values[to]];
        if !self.smooth {
            let w = ease(w, self.easing[from]);
            return [lerp(a[0], b[0], w), lerp(a[1], b[1], w)];
        }
        let (pre, post) = if looped {
            ((from + n - 1) % n, (to + 1) % n)
        } else {
            (from.saturating_sub(1), (to + 1).min(n - 1))
        };
        let after = |i: usize, than: f64| {
            let t = self.times[i];
            if looped && t < than { t + length } else { t }
        };
        let pre_t = {
            let t = self.times[pre];
            let t = if looped && t > self.times[from] {
                t - length
            } else {
                t
            };
            t - self.times[from]
        };
        let to_t = span;
        let post_t = span + after(post, self.times[to]) - self.times[to];
        let way = |i: usize| {
            let v = |k: usize| self.values[k][i];
            flow([v(pre), v(from), v(to), v(post)], w, [pre_t, to_t, post_t])
        };
        [way(0), way(1)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(easing: Option<Vec<f64>>, looped: bool) -> Vec<f64> {
        let times = vec![0.4, 1.0, 1.6];
        let track = Track::new(0, times, &[10.0, 20.0, 40.0], easing).unwrap();
        let at = |i: i32| track.at(f64::from(i) * 0.2, 2.0, looped)[0];
        (0..10).map(at).collect()
    }

    /// The numbers are what Godot 4.7 gives for the same keys. No example character has such a track.
    #[test]
    fn a_looped_track_goes_on_from_its_last_key_to_its_first() {
        let eased = [
            25.0, 14.3076, 10.0, 11.1111, 14.4444, 20.0, 31.1111, 37.7778, 40.0, 35.6924,
        ];
        let smooth = [
            25.9524, 15.5357, 10.0, 10.8995, 14.8942, 20.0, 27.2751, 35.6614, 40.0, 35.8929,
        ];
        let near = |a: Vec<f64>, b: [f64; 10]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 2e-4);
        assert!(near(values(Some(vec![2.0, 0.5, -1.8]), true), eased));
        assert!(near(values(None, true), smooth));
        let once = values(Some(vec![2.0, 0.5, -1.8]), false);
        assert_eq!((once[0], once[9]), (10.0, 40.0));
    }

    #[test]
    fn a_looped_track_with_a_key_at_its_end_shows_that_key_there() {
        // As it stands in a file: the key is a number of 32 bits, the length is not.
        let keys = vec![0.0, f64::from(0.32_f32)];
        let track = Track::new(0, keys, &[-4.0, 2.0], Some(vec![1.0; 2])).unwrap();
        assert_eq!(track.at(0.32, 0.32, true)[0], 2.0);
    }

    #[test]
    fn of_two_keys_in_one_moment_the_later_one_counts() {
        let keys = vec![0.0, 0.5, 0.5, 1.0];
        let track = Track::new(0, keys, &[1.0, 1.0, 0.0, 0.0], Some(vec![1.0; 4])).unwrap();
        assert_eq!(track.at(0.25, 1.0, false)[0], 0.5);
    }
}
