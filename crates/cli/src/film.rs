//! `bonekit look` for a film: some moments of it on one sheet with their seconds, so that an agent can imitate what
//! moves there. Agents see pictures, not films.
//!
//! A film comes from strangers: everything here has a limit, and whatever goes wrong ends in a sentence.

use std::fs::File;
use std::io::{Read, Seek};
use std::panic::{AssertUnwindSafe, catch_unwind, set_hook, take_hook};
use std::path::Path;

use rust_h264::nal as h264;
use rust_h265::{DecodeLimits, PixelData};

use crate::letters;
use crate::look::{Order, PAPER, Seen, encode, grid};
use crate::mp4::{self, Codec, Colours, Movie, READS, Turn};
use bonekit_hints::paint::Canvas;

/// Seconds at once. A movement is shorter, and more time between two moments would hide it.
const LONGEST: f64 = 10.0;
/// Pixels of one picture: 4K, as phones film.
const LARGEST: u64 = 4096 * 2304;
/// Pixels that are decoded for one sheet. Ten seconds in 1080p with 60 pictures a second are 1.3 billion.
const MOST_WORK: u64 = 2_600_000_000;
const DAMAGED: &str = "the film is damaged. Copy or export it once more";

/// A file, or something with the name of one. Characters are folders.
pub fn is_film(path: &Path) -> bool {
    const ENDINGS: [&str; 7] = ["mp4", "mov", "m4v", "webm", "mkv", "avi", "gif"];
    let ending = path.extension().unwrap_or_default().to_ascii_lowercase();
    !path.is_dir() && (path.is_file() || ENDINGS.iter().any(|e| ending == *e))
}

pub fn look(order: &Order) -> Result<Seen, String> {
    let name = order.folder.display();
    let mut file = File::open(order.folder).map_err(|e| format!("{name}: cannot be read: {e}"))?;
    // The decoders are young. Should one of them stop the program, only this film is lost, and nobody reads its last words.
    let hook = take_hook();
    set_hook(Box::new(|_| {}));
    let seen = catch_unwind(AssertUnwindSafe(|| cut(&mut file, order)));
    set_hook(hook);
    let seen = seen.unwrap_or_else(|_| Err(DAMAGED.into()));
    let (words, sheet) = seen.map_err(|text| format!("{name}: {text}"))?;
    Ok(Seen {
        words: format!("{name}: {words}"),
        asked: None,
        png: order.out.map(|_| encode(&sheet)),
    })
}

fn cut(file: &mut (impl Read + Seek), order: &Order) -> Result<(String, Canvas), String> {
    let movie = mp4::read(file)?;
    let (times, length) = moments(&movie, order)?;
    let colours = colours(&movie);
    let (cells, size) = decode(file, &movie, &times, colours, order.size)?;
    let wide = cells[0].size;
    let [columns, rows] = grid(cells.len(), wide[0]);
    let mut sheet = Canvas::new([wide[0] * columns, wide[1] * rows], PAPER);
    let mut seconds = String::new();
    for (i, (mut cell, n)) in cells.into_iter().zip(&times).enumerate() {
        let second = format!("{:.2}", movie.pictures[*n].time);
        letters::label(&mut cell, [8, 8], &second, 3);
        sheet.put(&cell, [i % columns * wide[0], i / columns * wide[1]]);
        seconds += &format!(" {second}");
    }
    let shown = movie.pictures.iter().filter(|p| p.shown).count();
    let mut words = format!(
        "a film of {length:.2} s with {shown} pictures of {} x {}, in {}.\nmoments, in seconds:{seconds}\n",
        size[0],
        size[1],
        ["H.264", "H.265"][movie.codec as usize],
    );
    if colours.is_some_and(|c| c.hdr) {
        words += "It is an HDR film, so its colours look pale here.\n";
    }
    words += "What moves in it can only be seen in the picture.\n";
    Ok((words, sheet))
}

/// How the numbers of the film become colours. An H.264 film may say it in its settings alone.
fn colours(movie: &Movie) -> Option<Colours> {
    let own = || {
        let settings = h264::parse_avcc_config(&movie.settings).ok()?;
        let about = h264::parse_sps_info(settings.sps_nals.first()?).ok()?;
        (about.matrix != 2 || about.full_range).then_some(Colours {
            matrix: about.matrix,
            full_range: about.full_range,
            hdr: matches!(about.transfer, 16 | 18),
        })
    };
    let own = (movie.codec == Codec::H264).then(own).flatten();
    own.or(movie.colours)
}

/// The pictures to show, as places in the list, and how long the film is.
fn moments(movie: &Movie, order: &Order) -> Result<(Vec<usize>, f64), String> {
    let all = &movie.pictures;
    let mut shown: Vec<usize> = (0..all.len()).filter(|i| all[*i].shown).collect();
    shown.sort_by(|a, b| all[*a].time.total_cmp(&all[*b].time));
    let last = all[shown[shown.len() - 1]].time;
    // The last picture stays as long as the others do on average.
    let length = last + last / (shown.len() - 1).max(1) as f64;
    let from = order.from.unwrap_or(0.0);
    let to = order.to.unwrap_or(last).min(last);
    if from > last {
        return Err(format!("the film is only {length:.2} s long"));
    }
    if to - from > LONGEST + 0.01 {
        return Err(format!(
            "the film is {length:.1} s long, and look shows at most {LONGEST} s at once. Name the part that matters, for example --from {from} --to {}",
            from + LONGEST
        ));
    }
    let parts = order.moments.max(2) - 1;
    let mut out: Vec<usize> = vec![];
    for k in 0..order.moments {
        let second = from + (to - from) * k as f64 / parts as f64;
        let after = shown.partition_point(|i| all[*i].time < second);
        let near = [after.saturating_sub(1), after.min(shown.len() - 1)];
        let off = near.map(|n| (all[shown[n]].time - second).abs());
        out.push(shown[near[usize::from(off[1] <= off[0])]]);
    }
    // A short piece may have fewer pictures than moments were asked for.
    out.dedup();
    Ok((out, length))
}

/// Decodes as little as it can, and makes each wanted picture small at once, so that only a few large ones exist at a
/// time. Gives the small ones, and the size of the film as it is shown.
fn decode(
    file: &mut (impl Read + Seek),
    movie: &Movie,
    wanted: &[usize],
    colours: Option<Colours>,
    size: usize,
) -> Result<(Vec<Canvas>, [usize; 2]), String> {
    let all = &movie.pictures;
    let earliest = all[wanted[0]].time;
    // The last place to begin from which the first wanted picture can be reached.
    let start = (0..=wanted[0])
        .rev()
        .find(|i| all[*i].key && all[*i].time <= earliest);
    let start = start.unwrap_or(0);
    let end = wanted.iter().max().map_or(0, |n| n + 1);
    // What is shown before the place where decoding begins may need pictures from before it, and nothing needs it.
    let fed = (start..end).filter(|i| all[*i].time >= all[start].time);
    // Each picture that goes in comes out once, in the same order.
    let mut coming = fed.clone();
    let mut cells: Vec<Option<Canvas>> = wanted.iter().map(|_| None).collect();
    let (mut whole, mut work) = ([0; 2], 0);
    let mut take = |frame: Frame| {
        let n = coming.next().ok_or(DAMAGED)?;
        work += (frame.size[0] * frame.size[1]) as u64;
        if work > MOST_WORK {
            return Err(
                "it would take too long to read this part. Choose a shorter one with --from and --to, or save the film smaller"
                    .to_string(),
            );
        }
        if let Some(k) = wanted.iter().position(|w| *w == n) {
            let (cell, size) = shrink(&frame, movie.turn, colours, size)?;
            // One size for all. A film that changes it halfway is not one film.
            if whole != [0; 2] && whole != size {
                return Err(DAMAGED.into());
            }
            (cells[k], whole) = (Some(cell), size);
        }
        Ok(())
    };
    let mut decoder = Decoder::new(movie, &mut take)?;
    for n in fed {
        decoder.feed(&all[n].read(file)?, &mut take)?;
    }
    decoder.end(&mut take)?;
    let cells: Option<Vec<Canvas>> = cells.into_iter().collect();
    match coming.next() {
        None => Ok((cells.ok_or(DAMAGED)?, whole)),
        Some(_) => Err(DAMAGED.into()),
    }
}

type Taker<'a> = &'a mut dyn FnMut(Frame) -> Result<(), String>;

/// One of two decoders, with how many bytes say how long a part of a picture is.
enum Decoder {
    H264(Box<rust_h264::decoder::Decoder>, usize),
    H265(Box<rust_h265::Decoder>, u8),
}

/// A decoded picture: brightness, and two planes of colour that are often smaller.
struct Frame<'a> {
    size: [usize; 2],
    /// Pixels of the film for one of colour, across and down.
    colour: [usize; 2],
    depth: u8,
    planes: [Plane<'a>; 3],
}

enum Plane<'a> {
    Bytes(&'a [u8]),
    /// Two bytes each, the low one first.
    Pairs(&'a [u8]),
    Words(&'a [u16]),
}

impl Plane<'_> {
    fn at(&self, i: usize) -> u64 {
        match self {
            Plane::Bytes(p) => p[i].into(),
            Plane::Pairs(p) => u16::from_le_bytes([p[2 * i], p[2 * i + 1]]).into(),
            Plane::Words(p) => p[i].into(),
        }
    }
}

impl Decoder {
    fn new(movie: &Movie, take: Taker) -> Result<Decoder, String> {
        let settings = &movie.settings[..];
        if movie.codec == Codec::H264 {
            let found = h264::parse_avcc_config(settings).map_err(|_| DAMAGED)?;
            let mut new = Decoder::H264(Box::default(), found.length_size);
            for part in found.sps_nals.iter().chain(&found.pps_nals) {
                new.part_264(part, take)?;
            }
            return Ok(new);
        }
        let limits = DecodeLimits {
            max_picture_pixels: LARGEST,
            ..DecodeLimits::default()
        };
        let length = settings.get(21).ok_or(DAMAGED)? % 4 + 1;
        let mut new = Decoder::H265(Box::new(rust_h265::Decoder::with_limits(limits)), length);
        // `hvcC`: 22 bytes, the number of lists, and before each list its kind and how many settings it has.
        let mut rest = settings.get(22..).ok_or(DAMAGED)?;
        let mut next = |n: usize| {
            let (part, after) = rest.split_at_checked(n).ok_or(DAMAGED)?;
            rest = after;
            Ok::<&[u8], String>(part)
        };
        for _ in 0..next(1)?[0] {
            let list = next(3)?;
            for _ in 0..u16::from_be_bytes([list[1], list[2]]) {
                let long = next(2)?;
                let part = next(u16::from_be_bytes([long[0], long[1]]).into())?;
                if let Some(part) = rust_h265::parse_nal(part) {
                    new.part_265(&part, take)?;
                }
            }
        }
        Ok(new)
    }

    /// One picture as it lies in the file.
    fn feed(&mut self, data: &[u8], take: Taker) -> Result<(), String> {
        match self {
            Decoder::H264(_, length) => h264::parse_avcc(data, *length)
                .iter()
                .try_for_each(|part| self.part_264(part, take)),
            Decoder::H265(_, length) => rust_h265::parse_hvcc(data, *length)
                .iter()
                .try_for_each(|part| self.part_265(part, take)),
        }
    }

    fn part_264(&mut self, part: &h264::NalUnit, take: Taker) -> Result<(), String> {
        let Decoder::H264(decoder, _) = self else {
            return Ok(());
        };
        if part.nal_unit_type == h264::NalUnitType::Sps {
            // This decoder has no limits of its own.
            let about = h264::parse_sps_info(part).map_err(|e| refused(&e.to_string()))?;
            let pixels = u64::from(about.coded_width) * u64::from(about.coded_height);
            // Earlier pictures that it keeps. 1080p may have 16 and 4K 5, as the standard says.
            if pixels > LARGEST || pixels * u64::from(about.reference_frames) > 6 * LARGEST {
                return Err(too_large());
            }
        }
        match decoder.decode_nal(part) {
            Ok(Some(frame)) => take(Frame::of_264(&frame)),
            Ok(None) => Ok(()),
            Err(e) => Err(refused(&e.to_string())),
        }
    }

    fn part_265(&mut self, part: &rust_h265::NalUnit, take: Taker) -> Result<(), String> {
        let Decoder::H265(decoder, _) = self else {
            return Ok(());
        };
        match decoder.decode_nal(part) {
            Ok(Some(frame)) => take(Frame::of_265(&frame)),
            Ok(None) => Ok(()),
            Err(rust_h265::DecodeError::ResourceLimit(_)) => Err(too_large()),
            Err(e) => Err(refused(&e.to_string())),
        }
    }

    fn end(&mut self, take: Taker) -> Result<(), String> {
        match self {
            Decoder::H264(d, _) => while_some(|| d.flush(), |f| take(Frame::of_264(&f))),
            Decoder::H265(d, _) => while_some(|| d.flush(), |f| take(Frame::of_265(&f))),
        }
    }
}

fn while_some<T>(
    mut next: impl FnMut() -> Option<T>,
    mut each: impl FnMut(T) -> Result<(), String>,
) -> Result<(), String> {
    std::iter::from_fn(&mut next).try_for_each(&mut each)
}

fn too_large() -> String {
    "its pictures are larger than 4K. Save the film smaller".into()
}

/// What a decoder says against a film, for people.
fn refused(reason: &str) -> String {
    match reason.starts_with("unsupported") {
        true => format!("it uses a rare kind of its format, and {READS} with ordinary settings"),
        false => DAMAGED.into(),
    }
}

impl<'a> Frame<'a> {
    fn of_264(f: &'a rust_h264::decoder::Frame) -> Frame<'a> {
        let size = [f.width as usize, f.height as usize];
        let down = if f.chroma_height() == f.height { 1 } else { 2 };
        let plane = |p| match f.bytes_per_sample() {
            1 => Plane::Bytes(p),
            _ => Plane::Pairs(p),
        };
        Frame {
            size,
            colour: [2, down],
            depth: f.bit_depth,
            planes: [plane(&f.y), plane(&f.u), plane(&f.v)],
        }
    }

    fn of_265(f: &'a rust_h265::Frame) -> Frame<'a> {
        let plane = |p: &'a PixelData| match p {
            PixelData::U8(p) => Plane::Bytes(p),
            PixelData::U16(p) => Plane::Words(p),
        };
        Frame {
            size: [f.width as usize, f.height as usize],
            colour: if f.chroma_format_idc == 3 {
                [1, 1]
            } else {
                [2, 2]
            },
            depth: f.bit_depth,
            planes: [plane(&f.y), plane(&f.u), plane(&f.v)],
        }
    }
}

/// A picture as the film is meant to be seen, turned, and with its longer side `most` px long. Also its full size.
fn shrink(
    f: &Frame,
    turn: Turn,
    colours: Option<Colours>,
    most: usize,
) -> Result<(Canvas, [usize; 2]), String> {
    let mut whole = f.size;
    if turn.swapped {
        whole.reverse();
    }
    let longer = whole[0].max(whole[1]);
    if whole.contains(&0) {
        return Err(DAMAGED.into());
    }
    let small = whole.map(|n| (n * most / longer).max(1));
    // Small films name no matrix. Then it goes by their size, as players do.
    let (red, blue) = match colours.map_or(2, |c| c.matrix) {
        1 => (0.2126, 0.0722),
        5 | 6 => (0.299, 0.114),
        9 | 10 => (0.2627, 0.0593),
        _ if f.size[0].min(f.size[1]) >= 720 => (0.2126, 0.0722),
        _ => (0.299, 0.114),
    };
    let full = colours.is_some_and(|c| c.full_range);
    let (dark, light, colourful) = if full {
        (0.0, 255.0, 255.0)
    } else {
        (16.0, 219.0, 224.0)
    };
    let step = f64::from(1u32 << (f.depth.clamp(8, 16) - 8));
    // The pixels of the film along one of its sides that fall into pixel `n` of the small picture.
    let span = |axis: usize, at: [usize; 2]| {
        let along = if turn.swapped { 1 - axis } else { axis };
        let (to, from) = (small[along], f.size[axis]);
        let n = if turn.mirrored[axis] {
            to - 1 - at[along]
        } else {
            at[along]
        };
        let first = n * from / to;
        [first, ((n + 1) * from / to).max(first + 1)]
    };
    let mut out = Canvas::new(small, PAPER);
    for y in 0..small[1] {
        for x in 0..small[0] {
            let spans = [span(0, [x, y]), span(1, [x, y])];
            // The mean of all of them, in steps of 8 bits.
            let mean = |plane: usize| {
                let part = if plane == 0 { [1, 1] } else { f.colour };
                let wide = f.size[0].div_ceil(part[0]);
                let [across, down] =
                    [0, 1].map(|i| spans[i][0] / part[i]..(spans[i][1] - 1) / part[i] + 1);
                let count = across.len() * down.len();
                let rows = down.map(|j| {
                    across
                        .clone()
                        .map(|i| f.planes[plane].at(j * wide + i))
                        .sum::<u64>()
                });
                rows.sum::<u64>() as f64 / count as f64 / step
            };
            let bright = (mean(0) - dark) * 255.0 / light;
            let [cb, cr] = [1, 2].map(|p| (mean(p) - 128.0) * 255.0 / colourful);
            let (r, b) = (
                bright + 2.0 * (1.0 - red) * cr,
                bright + 2.0 * (1.0 - blue) * cb,
            );
            let g = (bright - red * r - blue * b) / (1.0 - red - blue);
            let [r, g, b] = [r, g, b].map(|c| c.round().clamp(0.0, 255.0) as u8);
            out.pixels[y * small[0] + x] = [r, g, b, 255];
        }
    }
    Ok((out, whole))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    /// A red square that crosses the picture and jumps once, 24 pictures of 96 x 64 in one second. See tests/films/make.py.
    const FILMS: [&[u8]; 2] = [
        include_bytes!("../../../tests/films/square-h264.mp4"),
        include_bytes!("../../../tests/films/square-h265.mov"),
    ];

    fn look(film: &[u8], options: &str) -> Result<(String, Canvas), String> {
        let words = ["film.mp4", "--size", "288"].into_iter();
        let order = Order::read(&words.chain(options.split_whitespace()).collect::<Vec<_>>())?;
        cut(&mut Cursor::new(film), &order)
    }

    /// The bytes after the name of a box, `skip` further.
    fn inside<'a>(film: &'a mut [u8], name: &[u8; 4], skip: usize) -> &'a mut [u8] {
        let at = film.windows(4).position(|w| w == name).unwrap();
        &mut film[at + 4 + skip..]
    }

    /// The middle of what is red in a cell, in pixels of the film.
    fn square(sheet: &Canvas, cell: [usize; 2], place: [usize; 2]) -> [usize; 2] {
        let (mut sum, mut count) = ([0; 2], 0);
        for y in 0..cell[1] {
            for x in 0..cell[0] {
                let at = (place[1] * cell[1] + y) * sheet.size[0] + place[0] * cell[0] + x;
                let [r, g, _, _] = sheet.pixels[at];
                if r > 150 && g < 90 {
                    sum = [sum[0] + x, sum[1] + y];
                    count += 1;
                }
            }
        }
        sum.map(|n| (n as f64 / f64::from(count) / 3.0).round() as usize)
    }

    /// Where it is in picture `i`, by tests/films/make.py.
    fn expected(i: usize) -> [usize; 2] {
        let high = 28.0 * (1.0 - ((i as f64 - 12.0) / 12.0).powi(2));
        [4 + i * 3 + 8, 44 - high.round() as usize + 8]
    }

    fn near(a: [usize; 2], b: [usize; 2]) -> bool {
        (0..2).all(|i| a[i].abs_diff(b[i]) <= 1)
    }

    #[test]
    fn each_moment_shows_the_picture_of_its_second() {
        for (film, codec) in FILMS.iter().zip(["H.264", "H.265"]) {
            // 24 pictures in rows of 4, and a part of them that begins between two key pictures.
            for (options, first, count, columns) in [
                ("--moments 24", 0, 24, 4),
                ("--from 0.625 --to 0.8334 --moments 6", 15, 6, 3),
            ] {
                let (words, sheet) = look(film, options).unwrap();
                let about = format!("a film of 1.00 s with 24 pictures of 96 x 64, in {codec}.");
                assert!(words.starts_with(&about), "{words}");
                for i in 0..count {
                    let found = square(&sheet, [288, 192], [i % columns, i / columns]);
                    assert!(
                        near(found, expected(first + i)),
                        "{codec} {}: {found:?}",
                        first + i
                    );
                    assert!(words.contains(&format!(" {:.2}", (first + i) as f64 / 24.0)));
                }
            }
        }
    }

    #[test]
    fn films_are_turned_as_the_phone_noted() {
        const ONE: i32 = 0x10000;
        let [x, y] = expected(6);
        for (matrix, wanted) in [
            ([0, ONE, -ONE, 0], [63 - y, x]),
            ([-ONE, 0, 0, -ONE], [95 - x, 63 - y]),
            ([0, -ONE, ONE, 0], [y, 95 - x]),
            ([-ONE, 0, 0, ONE], [95 - x, y]),
        ] {
            let mut film = FILMS[0].to_vec();
            for (i, n) in [0, 1, 3, 4].into_iter().zip(matrix) {
                inside(&mut film, b"tkhd", 40 + i * 4)[..4].copy_from_slice(&n.to_be_bytes());
            }
            let (words, sheet) = look(&film, "--moments 1 --from 0.25").unwrap();
            let found = square(&sheet, sheet.size, [0, 0]);
            assert!(
                near(found, wanted),
                "{matrix:?}: {found:?} and not {wanted:?}"
            );
            assert_eq!(words.contains("64 x 96"), matrix[0] == 0);
        }
    }

    #[test]
    fn what_a_phone_cut_off_is_not_shown() {
        let mut film = FILMS[0].to_vec();
        // From picture 6 on, for half a second. The note counts its length in thousandths.
        let tick = u32::from_be_bytes(inside(&mut film, b"mdhd", 12)[..4].try_into().unwrap()) / 24;
        let note = inside(&mut film, b"elst", 8);
        let begin = u32::from_be_bytes(note[4..8].try_into().unwrap()) + 6 * tick;
        note[..4].copy_from_slice(&500u32.to_be_bytes());
        note[4..8].copy_from_slice(&begin.to_be_bytes());
        let (words, sheet) = look(&film, "--moments 12").unwrap();
        assert!(
            words.starts_with("a film of 0.50 s with 12 pictures"),
            "{words}"
        );
        assert!(near(square(&sheet, [288, 192], [0, 0]), expected(6)));
        assert!(near(square(&sheet, [288, 192], [3, 2]), expected(17)));
    }

    #[test]
    fn what_cannot_be_read_is_explained() {
        let changed = |name, skip, value: &[u8]| {
            let mut film = FILMS[0].to_vec();
            inside(&mut film, name, skip)[..value.len()].copy_from_slice(value);
            film
        };
        let mut other = FILMS[0].to_vec();
        let at = other.windows(4).position(|w| w == b"avc1").unwrap();
        // The first is the kind of the file, the second that of the pictures.
        let at = at
            + 4
            + other[at + 4..]
                .windows(4)
                .position(|w| w == b"avc1")
                .unwrap_or(0);
        other[at..at + 4].copy_from_slice(b"av01");
        // A second with a thousandth of its ticks lasts a thousand times as long.
        let mut long = changed(b"mdhd", 12, &12u32.to_be_bytes());
        let note = long.windows(4).position(|w| w == b"edts").unwrap();
        long[note..note + 4].copy_from_slice(b"free");
        let cases: [(&[u8], &str, &str); 11] = [
            (
                b"\x1a\x45\xdf\xa3 and more of it",
                "",
                "a WebM or Matroska film, and bonekit reads .mp4 and .mov",
            ),
            (b"GIF89a and more of it", "", "this is a GIF"),
            (b"just some words", "", "no film that bonekit knows"),
            (b"", "", "no film that bonekit knows"),
            (
                &FILMS[0][..FILMS[0].len() / 2],
                "",
                "broken or not complete",
            ),
            (&other, "", "stored as AV1"),
            (
                include_bytes!("../../../tests/films/too-large.mp4"),
                "",
                "larger than 4K",
            ),
            (
                &long,
                "",
                "the film is 1024.0 s long, and look shows at most 10 s at once. Name the part that matters, for example --from 0 --to 10",
            ),
            (&long, "--from 100 --to 600", "look shows at most 10 s"),
            (FILMS[0], "--from 1.5", "the film is only 1.00 s long"),
            (
                &changed(b"hdlr", 8, b"soun"),
                "",
                "there are no pictures in it",
            ),
        ];
        for (film, options, message) in cases {
            let text = look(film, options).err().unwrap_or_default();
            assert!(text.contains(message), "{message}\n{text}");
        }
    }

    /// Films come from strangers. Every one ends in a sheet or in a sentence, whatever is in it.
    #[test]
    fn damaged_films_stop_nothing() {
        let mut refused = 0;
        let mut tries = 0;
        let mut attempt = |film: &[u8]| {
            tries += 1;
            refused += usize::from(look(film, "--moments 3 --size 100").is_err());
        };
        for film in FILMS {
            for end in (0..film.len()).step_by(61) {
                attempt(&film[..end]);
            }
            for at in (0..film.len()).step_by(29) {
                for value in [0, 0x7f, 0xff] {
                    let mut film = film.to_vec();
                    film[at] = value;
                    attempt(&film);
                }
            }
            // Numbers of four bytes that are as large as they can be, in every table.
            for at in 0..film.len() - 4 {
                if film[at..at + 4].iter().all(|b| b.is_ascii_lowercase()) {
                    for n in 1..6 {
                        let mut film = film.to_vec();
                        if let Some(number) = film.get_mut(at + n * 4..at + n * 4 + 4) {
                            number.fill(0xff);
                            attempt(&film);
                        }
                    }
                }
            }
        }
        assert!(
            refused > tries / 10 && refused < tries,
            "{refused} of {tries}"
        );
    }
}
