//! Finds the pictures in an .mp4 or .mov file: where each lies, when it is shown, and how the film is turned.
//!
//! A film comes from strangers. So no number in it is believed before it fits into the file, nothing is set aside for a
//! number alone, and what does not fit ends in a sentence. `re_mp4` was tried: it sets a gigabyte aside for a file of
//! three kilobytes that says it holds 20 million pictures.

use std::io::{Read, Seek, SeekFrom};

/// The table of contents of a film of some hours is a few MB long.
const LONGEST_TABLE: u64 = 32 << 20;
const MOST_PICTURES: usize = 500_000;
/// Bytes of one picture. In 4K they are a few MB at most.
const LARGEST_PICTURE: usize = 64 << 20;

pub const READS: &str =
    "bonekit reads .mp4 and .mov films in H.264 or H.265. Export it once more as one of these";
const BROKEN: &str = "the film is broken or not complete. Copy or export it once more";

pub struct Movie {
    pub codec: Codec,
    /// What the decoder needs before the first picture: the content of `avcC` or `hvcC`.
    pub settings: Vec<u8>,
    /// In the order in which they are decoded.
    pub pictures: Vec<Picture>,
    pub turn: Turn,
    pub colours: Option<Colours>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Codec {
    H264,
    H265,
}

pub struct Picture {
    offset: u64,
    size: usize,
    /// In seconds. The film begins with 0; what is cut off by a note in the file lies before that or is not `shown`.
    pub time: f64,
    pub shown: bool,
    /// Decoding can begin here.
    pub key: bool,
}

/// Phones store a film as the sensor lies, and note how it has to be turned.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Turn {
    /// Rows become columns.
    pub swapped: bool,
    /// The stored picture is read from its end, across and down.
    pub mirrored: [bool; 2],
}

/// Numbers of ISO/IEC 23091-2.
#[derive(Clone, Copy)]
pub struct Colours {
    pub matrix: u8,
    pub full_range: bool,
    pub hdr: bool,
}

/// The boxes in `data`, up to the first that does not fit.
fn boxes(mut data: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    std::iter::from_fn(move || {
        let (size, name) = (number(data, 0)?, data.get(4..8)?.try_into().ok()?);
        let inside = data.get(8..size as usize)?;
        data = &data[size as usize..];
        Some((name, inside))
    })
}

fn find<'a>(data: &'a [u8], path: &[&[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(data, |data, name| {
        boxes(data).find(|(n, _)| n == *name).map(|b| b.1)
    })
}

/// Four bytes at a place.
fn number(data: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?))
}

fn long(data: &[u8], at: usize) -> Option<u64> {
    Some(u64::from_be_bytes(data.get(at..at + 8)?.try_into().ok()?))
}

/// The lines of a table, `wide` numbers each, which stand after their count at byte `from`.
fn lines(data: &[u8], from: usize, wide: usize) -> Option<impl Iterator<Item = &[u8]>> {
    let (count, rest) = (number(data, from)? as usize, data.get(from + 4..)?);
    (rest.len() / (wide * 4) >= count).then(|| rest.chunks_exact(wide * 4).take(count))
}

/// Ticks in a second, in `mvhd` and `mdhd`.
fn scale(data: &[u8]) -> Option<f64> {
    let at = if *data.first()? == 1 { 20 } else { 12 };
    number(data, at).filter(|n| *n > 0).map(f64::from)
}

pub fn read(file: &mut (impl Read + Seek)) -> Result<Movie, String> {
    let moov = contents(file)?;
    let is_film = |trak: &&[u8]| {
        let kind = find(trak, &[b"mdia", b"hdlr"]).and_then(|h| h.get(8..12));
        kind == Some(b"vide")
    };
    let mut tracks = boxes(&moov).filter(|b| b.0 == *b"trak").map(|b| b.1);
    let trak = tracks.find(is_film).ok_or("there are no pictures in it")?;
    let table = find(trak, &[b"mdia", b"minf", b"stbl"]).ok_or(BROKEN)?;
    let entry = find(table, &[b"stsd"]).and_then(|d| boxes(d.get(8..)?).next());
    let (name, entry) = entry.ok_or(BROKEN)?;
    let (codec, settings) = match &name {
        b"avc1" | b"avc3" => (Codec::H264, b"avcC"),
        b"hvc1" | b"hev1" => (Codec::H265, b"hvcC"),
        _ => {
            return Err(format!(
                "its pictures are stored as {}, and {READS}",
                called(name)
            ));
        }
    };
    let inside = entry.get(78..).ok_or(BROKEN)?;
    let pictures = pictures(&moov, trak, table).ok_or(BROKEN)?;
    if pictures.is_empty() {
        let pieces = find(&moov, &[b"mvex"]).is_some();
        return Err(match pieces {
            true => format!(
                "the film is stored in many small pieces, as some recorders do, and bonekit reads only whole ones. {READS}"
            ),
            false => "there are no pictures in it".into(),
        });
    }
    Ok(Movie {
        codec,
        settings: find(inside, &[settings]).ok_or(BROKEN)?.to_vec(),
        pictures,
        turn: turn(find(trak, &[b"tkhd"]).ok_or(BROKEN)?).ok_or(BROKEN)?,
        colours: find(inside, &[b"colr"]).and_then(colours),
    })
}

/// The box `moov`, which lists everything else.
fn contents(file: &mut (impl Read + Seek)) -> Result<Vec<u8>, String> {
    let lost = |e: std::io::Error| format!("it cannot be read: {e}");
    let end = file.seek(SeekFrom::End(0)).map_err(lost)?;
    let mut at = 0;
    // A film has a handful of boxes at its top, one with many pieces some thousand.
    for n in 0..100_000 {
        let mut head = [0; 16];
        file.seek(SeekFrom::Start(at)).map_err(lost)?;
        let read = file.take(16).read(&mut head).map_err(lost)?;
        if n == 0 {
            known(&head[..read])?;
        }
        if read < 8 {
            break;
        }
        let (size, before) = match number(&head, 0) {
            Some(0) => (end - at, 8),
            Some(1) => (long(&head, 8).unwrap_or_default(), 16),
            size => (size.unwrap_or_default().into(), 8),
        };
        if size < before || size > end - at {
            break;
        }
        if head[4..8] == *b"moov" {
            if size > LONGEST_TABLE {
                return Err("the film is too long to read. Cut out the part that matters".into());
            }
            let mut inside = vec![];
            file.seek(SeekFrom::Start(at + before)).map_err(lost)?;
            file.take(size - before)
                .read_to_end(&mut inside)
                .map_err(lost)?;
            return Ok(inside);
        }
        at += size;
        if at == end {
            break;
        }
    }
    Err(BROKEN.into())
}

/// Tells other kinds of files from a broken film.
fn known(head: &[u8]) -> Result<(), String> {
    let other = match head {
        [0x1a, 0x45, 0xdf, 0xa3, ..] => "a WebM or Matroska film",
        [b'G', b'I', b'F', b'8', ..] => "a GIF",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'A', b'V', b'I', ..] => "an AVI film",
        [_, _, _, _, name @ ..] if name.len() >= 4 => {
            // Old .mov files begin with one of the others.
            let first = [b"ftyp", b"moov", b"mdat", b"free", b"skip", b"wide"];
            match first.into_iter().any(|f| name.starts_with(f)) {
                true => return Ok(()),
                false => "no film that bonekit knows",
            }
        }
        _ => "no film that bonekit knows",
    };
    Err(format!("this is {other}, and {READS}"))
}

/// What people call the codecs that cameras and websites use.
fn called(name: [u8; 4]) -> String {
    match &name {
        b"av01" => "AV1".into(),
        b"vp08" => "VP8".into(),
        b"vp09" => "VP9".into(),
        b"mp4v" => "MPEG-4 Part 2".into(),
        b"apch" | b"apcn" | b"apcs" | b"apco" | b"ap4h" | b"ap4x" => "ProRes".into(),
        b"encv" => "a protected film".into(),
        _ => format!("\"{}\"", name.escape_ascii()),
    }
}

/// None if the tables do not belong together.
fn pictures(moov: &[u8], trak: &[u8], table: &[u8]) -> Option<Vec<Picture>> {
    let of = |name| find(table, &[name]);
    let sizes = of(b"stsz")?;
    let count = number(sizes, 8)? as usize;
    if count == 0 || count > MOST_PICTURES {
        return (count == 0).then(Vec::new);
    }
    // One number for all, or one for each.
    let sizes: Vec<usize> = match number(sizes, 4)? {
        0 => lines(sizes, 8, 1)?
            .filter_map(|l| number(l, 0).map(|n| n as usize))
            .collect(),
        one => vec![one as usize; count],
    };
    // Where each chunk begins, and how many pictures lie in it.
    let chunks: Vec<u64> = match of(b"stco") {
        Some(t) => lines(t, 4, 1)?
            .filter_map(|l| number(l, 0).map(u64::from))
            .collect(),
        None => lines(of(b"co64")?, 4, 2)?
            .filter_map(|l| long(l, 0))
            .collect(),
    };
    let runs: Vec<[u32; 2]> = lines(of(b"stsc")?, 4, 3)?
        .filter_map(|l| Some([number(l, 0)?, number(l, 4)?]))
        .collect();
    let (mut run, mut chunk, mut left, mut offset) = (0, 0, 0, 0);
    let mut pictures = Vec::with_capacity(count);
    for size in sizes {
        while left == 0 {
            offset = *chunks.get(chunk)?;
            chunk += 1;
            while runs.get(run + 1).is_some_and(|r| r[0] as usize <= chunk) {
                run += 1;
            }
            left = runs.get(run)?[1];
        }
        pictures.push(Picture {
            offset,
            size,
            time: 0.0,
            shown: true,
            key: true,
        });
        offset = offset.checked_add(size as u64)?;
        left -= 1;
    }
    if let Some(keys) = of(b"stss") {
        pictures.iter_mut().for_each(|p| p.key = false);
        for line in lines(keys, 4, 1)? {
            pictures
                .get_mut((number(line, 0)? as usize).checked_sub(1)?)?
                .key = true;
        }
    }
    // When each is shown, in ticks: the lengths of all before it, and what is added for pictures out of order.
    let repeated = |name| {
        let runs = lines(of(name)?, 4, 2)?;
        Some(runs.flat_map(|l| {
            let [times, value] = [0, 4].map(|at| number(l, at).unwrap_or_default());
            std::iter::repeat_n(value, times as usize)
        }))
    };
    let mut ticks: Vec<i64> = vec![];
    let mut now = 0;
    for length in repeated(b"stts")?.take(count) {
        ticks.push(now);
        now += i64::from(length);
    }
    if ticks.len() != count {
        return None;
    }
    if of(b"ctts").is_some() {
        // Some programs write numbers below zero here, whatever the version of the box is.
        let later = repeated(b"ctts")?.map(|n| i64::from(n as i32));
        ticks.iter_mut().zip(later).for_each(|(t, n)| *t += n);
    }
    let second = scale(find(trak, &[b"mdia", b"mdhd"])?)?;
    let first = *ticks.iter().min()? as f64 / second;
    let whole = [first, f64::INFINITY];
    let piece = piece(moov, trak, second).unwrap_or(whole);
    let times: Vec<f64> = ticks.into_iter().map(|t| t as f64 / second).collect();
    // Half a millisecond for what is lost between two ways to count time.
    let within = |[from, to]: [f64; 2], t: f64| t > from - 0.0005 && t < to - 0.0005;
    let piece = match times.iter().any(|t| within(piece, *t)) {
        true => piece,
        false => whole,
    };
    for (p, time) in pictures.iter_mut().zip(times) {
        (p.shown, p.time) = (within(piece, time), time - piece[0]);
    }
    Some(pictures)
}

/// From which second to which the film is shown: phones cut a film by a note and leave the rest in the file.
fn piece(moov: &[u8], trak: &[u8], second: f64) -> Option<[f64; 2]> {
    let notes = find(trak, &[b"edts", b"elst"])?;
    let wide = *notes.first()? == 1;
    let mut piece: Option<[f64; 2]> = None;
    for line in lines(notes, 4, if wide { 5 } else { 3 })? {
        let (length, from) = match wide {
            true => (long(line, 0)? as f64, long(line, 8)? as i64),
            false => (
                f64::from(number(line, 0)?),
                i64::from(number(line, 4)? as i32),
            ),
        };
        // Below zero it is a pause before the film begins.
        if from < 0 {
            continue;
        }
        let from = from as f64 / second;
        let to = match length {
            0.0 => f64::INFINITY,
            _ => from + length / scale(find(moov, &[b"mvhd"])?)?,
        };
        piece = Some([piece.map_or(from, |p| p[0]), to]);
    }
    piece
}

/// By the matrix in `tkhd`. Only quarter turns and mirrors, as cameras write them.
fn turn(track: &[u8]) -> Option<Turn> {
    let at = if *track.first()? == 1 { 52 } else { 40 };
    let part = |n: usize| number(track, at + n * 4).map(|n| i64::from(n as i32));
    let [a, b, c, d] = [part(0)?, part(1)?, part(3)?, part(4)?];
    let swapped = a.abs() < b.abs();
    let mirrored = if swapped {
        [b < 0, c < 0]
    } else {
        [a < 0, d < 0]
    };
    Some(Turn { swapped, mirrored })
}

fn colours(data: &[u8]) -> Option<Colours> {
    let [.., _, transfer, _, matrix] = *data.get(4..10)? else {
        return None;
    };
    matches!(data.get(..4)?, b"nclx" | b"nclc").then_some(Colours {
        matrix,
        full_range: data.starts_with(b"nclx") && data.get(10).is_some_and(|b| b & 0x80 != 0),
        hdr: matches!(transfer, 16 | 18),
    })
}

impl Picture {
    pub fn read(&self, file: &mut (impl Read + Seek)) -> Result<Vec<u8>, String> {
        if self.size > LARGEST_PICTURE {
            return Err(BROKEN.into());
        }
        let mut data = vec![];
        let read = file
            .seek(SeekFrom::Start(self.offset))
            .and_then(|_| file.take(self.size as u64).read_to_end(&mut data));
        match read {
            Ok(n) if n == self.size => Ok(data),
            _ => Err(BROKEN.into()),
        }
    }
}
