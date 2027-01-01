//! Names, seconds and pins on a picture. Letters of 3 x 5 pixels, so that no font has to come along.

use bonekit_hints::paint::Canvas;

const SIGNS: &str = "abcdefghijklmnopqrstuvwxyz0123456789._- ";
/// Five rows for each sign, each the sum of 4, 2 and 1 for its left, middle and right pixel.
const ROWS: &str = "25755 65656 34443 65556 74647 74644 34553 55755 72227 11152 55655 44447 57755 65555 25552 65644 \
                    25563 65655 34216 72222 55557 55552 55775 55255 55222 71247 75557 26227 61247 61216 55711 74616 \
                    34652 71222 25252 25316 00002 00007 00700 00000";
pub const INK: [u8; 4] = [0x2b, 0x10, 0x26, 255];
const LIGHT: [u8; 4] = [0xff, 0xfb, 0xf0, 255];
const PIN: [u8; 4] = [0xff, 0xc5, 0x3d, 255];

/// How much room a text takes when each of its pixels is `k` wide.
pub fn room(text: &str, k: i32) -> [i32; 2] {
    [(text.chars().count() as i32 * 4 - 1) * k, 5 * k]
}

pub fn write(c: &mut Canvas, [x, y]: [i32; 2], text: &str, k: i32) {
    for (n, sign) in text.to_lowercase().chars().enumerate() {
        let found = SIGNS.find(sign).unwrap_or(38);
        let rows = ROWS.split_whitespace().nth(found).unwrap_or_default();
        for (j, row) in rows.bytes().enumerate() {
            for i in (0..3).filter(|i| (row - b'0') >> (2 - i) & 1 == 1) {
                for m in 0..k * k {
                    let at = [(n as i32 * 4 + i) * k + m % k, j as i32 * k + m / k];
                    c.set(x + at[0], y + at[1], INK);
                }
            }
        }
    }
}

/// A text on a ground of its own, so that it can be read on any drawing.
pub fn label(c: &mut Canvas, [x, y]: [i32; 2], text: &str, k: i32) {
    let [wide, high] = room(text, k);
    for (i, j) in (-k..wide + k).flat_map(|i| (-k..high + k).map(move |j| (i, j))) {
        c.set(x + i, y + j, LIGHT);
    }
    write(c, [x, y], text, k);
}

pub fn pin(c: &mut Canvas, [x, y]: [i32; 2]) {
    for (i, j) in (-4..=4).flat_map(|i| (-4..=4).map(move |j| (i, j))) {
        match i * i + j * j {
            0..=6 => c.set(x + i, y + j, PIN),
            7..=17 => c.set(x + i, y + j, INK),
            _ => {}
        }
    }
}
