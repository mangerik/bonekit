//! The colours of a picture as films hold them: one brightness for every pixel and one colour for every four, NV12 with
//! BT.709 in its narrow range.

/// Numbers of 16 bits behind the point.
const ONE: f64 = 65536.0;
/// How much red, green and blue make up the brightness.
const BRIGHT: [f64; 3] = [0.2126, 0.7152, 0.0722];

const fn fixed(n: f64) -> i32 {
    if n < 0.0 {
        (n * ONE - 0.5) as i32
    } else {
        (n * ONE + 0.5) as i32
    }
}

const fn row(n: [f64; 3]) -> [i32; 3] {
    [fixed(n[0]), fixed(n[1]), fixed(n[2])]
}

const Y: [i32; 3] = {
    let to = 219.0 / 255.0;
    row([BRIGHT[0] * to, BRIGHT[1] * to, BRIGHT[2] * to])
};
const BLUE: [i32; 3] = {
    let to = 224.0 / 255.0 / 2.0 / (1.0 - BRIGHT[2]);
    row([-BRIGHT[0] * to, -BRIGHT[1] * to, (1.0 - BRIGHT[2]) * to])
};
const RED: [i32; 3] = {
    let to = 224.0 / 255.0 / 2.0 / (1.0 - BRIGHT[0]);
    row([(1.0 - BRIGHT[0]) * to, -BRIGHT[1] * to, -BRIGHT[2] * to])
};

fn mix(by: [i32; 3], rgb: [i32; 3], zero: i32, bits: i32) -> u8 {
    let sum: i32 = (0..3).map(|i| by[i] * rgb[i]).sum();
    ((sum + (zero << bits) + (1 << (bits - 1))) >> bits) as u8
}

/// `rgba` has no transparency left, and both sides are even.
pub fn nv12(rgba: &[u8], [w, h]: [usize; 2]) -> Vec<u8> {
    let mut all = vec![0; w * h * 3 / 2];
    let (light, colour) = all.split_at_mut(w * h);
    // Two rows of pixels share one row of colours. Four threads, because a film has many pictures.
    let pairs = h / 2;
    let each = pairs.div_ceil(4).max(1);
    std::thread::scope(|s| {
        let light = light.chunks_mut(each * 2 * w);
        let parts = light
            .zip(colour.chunks_mut(each * w))
            .zip(rgba.chunks(each * 8 * w));
        for ((light, colour), rgba) in parts {
            s.spawn(move || {
                let rows = light.chunks_mut(2 * w).zip(colour.chunks_mut(w));
                for ((light, colour), rgba) in rows.zip(rgba.chunks(8 * w)) {
                    pair(light, colour, rgba, w);
                }
            });
        }
    });
    all
}

fn pair(light: &mut [u8], colour: &mut [u8], rgba: &[u8], w: usize) {
    for (y, p) in light.iter_mut().zip(rgba.as_chunks::<4>().0) {
        *y = mix(Y, [p[0].into(), p[1].into(), p[2].into()], 16, 16);
    }
    let (above, below) = rgba.split_at(4 * w);
    let sum = |x: usize| {
        let (a, b) = (&above[4 * x..4 * x + 3], &below[4 * x..4 * x + 3]);
        [0, 1, 2].map(|i| i32::from(a[i]) + i32::from(b[i]))
    };
    // A colour lies on the left one of its two columns, half way between the rows.
    let mut before = sum(0);
    for (x, out) in colour.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let (here, after) = (sum(2 * x), sum(2 * x + 1));
        let all = [0, 1, 2].map(|i| before[i] + 2 * here[i] + after[i]);
        *out = [mix(BLUE, all, 128, 19), mix(RED, all, 128, 19)];
        before = after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_colours() {
        // The numbers of BT.709: white, black, red, green, blue.
        let known = [
            ([255, 255, 255], [235, 128, 128]),
            ([0, 0, 0], [16, 128, 128]),
            ([255, 0, 0], [63, 102, 240]),
            ([0, 255, 0], [173, 42, 26]),
            ([0, 0, 255], [32, 240, 118]),
        ];
        for ([r, g, b], [y, cb, cr]) in known {
            let picture = [r, g, b, 255].repeat(4 * 6);
            let all = nv12(&picture, [4, 6]);
            assert!(all[..24].iter().all(|n| *n == y), "{all:?}");
            assert!(all[24..].chunks(2).all(|c| c == [cb, cr]), "{all:?}");
        }
    }
}
