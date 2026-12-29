//! Writes H.264 pictures as an MP4 file, with its table of contents in front, so that a page plays it before all of it
//! is there. Memory stays flat: the pictures go to the disk as they come, into a file beside the one that was asked for,
//! which takes its place only when everything is written.

use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// One picture as the encoder gives it: its units, without start codes or lengths.
pub type Coded = Vec<Vec<u8>>;

/// Ticks of the file's clock for one picture.
const STEP: u32 = 1000;
/// What the table of contents takes besides the lists that grow with the number of pictures.
const TABLE: usize = 4096;

const SPS: u8 = 7;
const PPS: u8 = 8;
/// A picture that stands by itself.
const KEY: u8 = 5;

fn kind(unit: &[u8]) -> u8 {
    unit.first().map_or(0, |b| b & 31)
}

/// The units of a stream with start codes, as Media Foundation and FFmpeg give it.
#[cfg_attr(target_os = "macos", allow(dead_code))]
pub fn units(stream: &[u8]) -> Coded {
    let starts: Vec<usize> = stream
        .windows(3)
        .enumerate()
        .filter_map(|(i, w)| (w == [0, 0, 1]).then_some(i))
        .collect();
    let ends = starts.iter().skip(1).copied().chain([stream.len()]);
    let unit = |(start, end): (&usize, usize)| {
        let mut unit = &stream[start + 3..end];
        // A unit never ends in 0: these belong to the next start code.
        while let [rest @ .., 0] = unit {
            unit = rest;
        }
        unit.to_vec()
    };
    let all = starts.iter().zip(ends).map(unit);
    all.filter(|u| !u.is_empty()).collect()
}

pub struct Writer {
    file: Option<BufWriter<File>>,
    draft: PathBuf,
    target: PathBuf,
    size: [u32; 2],
    rate: u32,
    /// How many pictures are coming, for the room in front.
    count: usize,
    lengths: Vec<u32>,
    keys: Vec<u32>,
    /// Where every second begins.
    seconds: Vec<u32>,
    at: u64,
    sps: Vec<u8>,
    pps: Vec<u8>,
}

impl Drop for Writer {
    fn drop(&mut self) {
        // Windows removes no file that is open.
        if self.file.take().is_some() {
            let _ = std::fs::remove_file(&self.draft);
        }
    }
}

impl Writer {
    pub fn new(target: &Path, size: [u32; 2], rate: u32, count: usize) -> io::Result<Writer> {
        static NUMBER: AtomicU32 = AtomicU32::new(0);
        let number = NUMBER.fetch_add(1, Ordering::Relaxed);
        let name = format!(".bonekit-film-{}-{number}.part", std::process::id());
        let draft = target.with_file_name(name);
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&draft)?;
        let mut writer = Writer {
            file: Some(BufWriter::with_capacity(1 << 20, file)),
            draft,
            target: target.to_owned(),
            size,
            rate,
            count,
            lengths: Vec::with_capacity(count),
            keys: vec![],
            seconds: vec![],
            at: 0,
            sps: vec![],
            pps: vec![],
        };
        let front = writer.front();
        writer.write(&vec![0; front])?;
        Ok(writer)
    }

    /// What lies before the first picture: `ftyp`, the table and room for the rest of it, and the head of `mdat`.
    fn front(&self) -> usize {
        TABLE + 12 * self.count
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        let file = self.file.as_mut().expect("it is there until the end");
        file.write_all(bytes)?;
        self.at += bytes.len() as u64;
        Ok(())
    }

    pub fn put(&mut self, picture: &Coded) -> io::Result<()> {
        if self.lengths.len() == self.count {
            return Err(io::Error::other("more pictures than announced"));
        }
        if self.lengths.len().is_multiple_of(self.rate as usize) {
            let at = u32::try_from(self.at).map_err(|_| io::ErrorKind::FileTooLarge)?;
            self.seconds.push(at);
        }
        let from = self.at;
        for unit in picture {
            match kind(unit) {
                SPS => self.sps.clone_from(unit),
                PPS => self.pps.clone_from(unit),
                // Slices and what the decoder may be told. The rest only marks where a picture begins or ends.
                1..=6 => {
                    self.write(&(unit.len() as u32).to_be_bytes())?;
                    self.write(unit)?;
                }
                _ => {}
            }
        }
        self.lengths.push((self.at - from) as u32);
        if picture.iter().any(|u| kind(u) == KEY) {
            self.keys.push(self.lengths.len() as u32);
        }
        Ok(())
    }

    /// Writes the table and puts the film in its place. An older one stays as it is until then.
    pub fn finish(mut self) -> io::Result<()> {
        if self.lengths.len() != self.count || self.sps.len() < 4 || self.pps.is_empty() {
            return Err(io::Error::other("the film is not complete"));
        }
        let front = self.front();
        let mut head = part(b"ftyp", &[b"isom", &[0, 0, 2, 0], b"isomiso2avc1mp41"]);
        head.extend(self.table());
        // The room that is left over, and then the pictures.
        let left = front - head.len() - 8;
        head.extend(part(b"free", &[&vec![0; left - 8]]));
        let pictures = u32::try_from(self.at - front as u64 + 8);
        head.extend(
            pictures
                .map_err(|_| io::ErrorKind::FileTooLarge)?
                .to_be_bytes(),
        );
        head.extend(b"mdat");
        let mut file = self.file.take().expect("it is there until the end");
        let written = (|| {
            file.seek(SeekFrom::Start(0))?;
            file.write_all(&head)?;
            file.flush()?;
            file.get_ref().sync_all()?;
            drop(file);
            std::fs::rename(&self.draft, &self.target)
        })();
        if written.is_err() {
            let _ = std::fs::remove_file(&self.draft);
        }
        written
    }

    fn table(&self) -> Vec<u8> {
        let count = self.count as u32;
        let [w, h] = self.size;
        let (clock, long) = (
            (self.rate * STEP).to_be_bytes(),
            (count * STEP).to_be_bytes(),
        );
        // Neither turned nor stretched.
        let one = 0x1_0000;
        let matrix = numbers(&[one, 0, 0, 0, one, 0, 0, 0, 0x4000_0000]);
        let zero = |n| vec![0; n];
        let mvhd = part(
            b"mvhd",
            &[
                &zero(12),
                &clock,
                &long,
                &one.to_be_bytes(),
                &[1, 0],
                &zero(10),
                &matrix,
                &zero(24),
                &2u32.to_be_bytes(),
            ],
        );
        let tkhd = part(
            b"tkhd",
            &[
                &[0, 0, 0, 3],
                &zero(8),
                &1u32.to_be_bytes(),
                &zero(4),
                &long,
                &zero(16),
                &matrix,
                &numbers(&[w << 16, h << 16]),
            ],
        );
        // "und", no language.
        let mdhd = part(b"mdhd", &[&zero(12), &clock, &long, &[0x55, 0xC4, 0, 0]]);
        let hdlr = part(b"hdlr", &[&zero(8), b"vide", &zero(12), b"Film\0"]);
        let vmhd = part(b"vmhd", &[&[0, 0, 0, 1], &zero(8)]);
        let url = part(b"url ", &[&[0, 0, 0, 1]]);
        let dref = part(b"dref", &[&zero(4), &1u32.to_be_bytes(), &url]);
        let dinf = part(b"dinf", &[&dref]);
        let stbl = part(b"stbl", &[&self.picture(), &self.lists()]);
        let minf = part(b"minf", &[&vmhd, &dinf, &stbl]);
        let mdia = part(b"mdia", &[&mdhd, &hdlr, &minf]);
        part(b"moov", &[&mvhd, &part(b"trak", &[&tkhd, &mdia])])
    }

    /// How a picture is to be read: its size, H.264 with its settings, and BT.709 for the colours.
    fn picture(&self) -> Vec<u8> {
        let [w, h] = self.size.map(|n| (n as u16).to_be_bytes());
        let long = |bytes: &[u8]| (bytes.len() as u16).to_be_bytes();
        let mut settings = vec![1, self.sps[1], self.sps[2], self.sps[3], 0xFF, 0xE1];
        settings.extend(long(&self.sps));
        settings.extend(&self.sps);
        settings.push(1);
        settings.extend(long(&self.pps));
        settings.extend(&self.pps);
        // From High on it is said again: 4:2:0 with 8 bits.
        if self.sps[1] >= 100 {
            settings.extend([0xFD, 0xF8, 0xF8, 0]);
        }
        let colours = part(b"colr", &[b"nclx", &[0, 1, 0, 1, 0, 1, 0]]);
        let square = part(b"pasp", &[&numbers(&[1, 1])]);
        let avc1 = part(
            b"avc1",
            &[
                &[0, 0, 0, 0, 0, 0, 0, 1],
                &[0; 16],
                &w,
                &h,
                &numbers(&[0x48_0000, 0x48_0000, 0]),
                &[0, 1],
                &[0; 32],
                &[0, 24, 0xFF, 0xFF],
                &part(b"avcC", &[&settings]),
                &colours,
                &square,
            ],
        );
        part(b"stsd", &[&numbers(&[0, 1]), &avc1])
    }

    /// Where every picture lies, and for how long it is seen.
    fn lists(&self) -> Vec<u8> {
        let count = self.count as u32;
        let list = |list: &[u32]| [vec![list.len() as u32], list.to_vec()].concat();
        let chunks = self.seconds.len() as u32;
        // Every second has as many pictures, but for the last.
        let last = count - (chunks - 1) * self.rate;
        let mut seconds = vec![0, 1, 1, self.rate.min(count), 1];
        if chunks > 1 && last != self.rate {
            seconds[1] = 2;
            seconds.extend([chunks, last, 1]);
        }
        [
            part(b"stts", &[&numbers(&[0, 1, count, STEP])]),
            part(b"stss", &[&[0; 4], &numbers(&list(&self.keys))]),
            part(b"stsc", &[&numbers(&seconds)]),
            part(b"stsz", &[&[0; 8], &numbers(&list(&self.lengths))]),
            part(b"stco", &[&[0; 4], &numbers(&list(&self.seconds))]),
        ]
        .concat()
    }
}

fn numbers(all: &[u32]) -> Vec<u8> {
    all.iter().flat_map(|n| n.to_be_bytes()).collect()
}

fn part(name: &[u8; 4], inside: &[&[u8]]) -> Vec<u8> {
    let long = 8 + inside.iter().map(|b| b.len()).sum::<usize>();
    let mut all = (long as u32).to_be_bytes().to_vec();
    all.extend(name);
    inside.iter().for_each(|b| all.extend(*b));
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_is_cut_at_its_start_codes() {
        let stream = [0, 0, 0, 1, 7, 9, 0, 0, 0, 1, 8, 5, 0, 0, 1, 0x65, 0, 3];
        assert_eq!(units(&stream), [vec![7, 9], vec![8, 5], vec![0x65, 0, 3]]);
        assert!(units(&[1, 2, 3]).is_empty());
    }

    #[test]
    fn nothing_is_left_of_a_film_that_was_not_finished() {
        let folder = std::env::temp_dir().join(format!("bonekit-mp4-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let target = folder.join("film.mp4");
        std::fs::write(&target, "older").unwrap();
        let files = || std::fs::read_dir(&folder).unwrap().count();
        let key = vec![vec![7, 100, 0, 40], vec![8, 1], vec![0x65, 1]];

        let mut film = Writer::new(&target, [16, 16], 30, 2).unwrap();
        film.put(&key).unwrap();
        assert_eq!(files(), 2);
        drop(film);
        assert_eq!(files(), 1);

        let mut film = Writer::new(&target, [16, 16], 30, 2).unwrap();
        film.put(&key).unwrap();
        assert!(film.finish().is_err());
        assert_eq!(files(), 1);
        assert_eq!(std::fs::read(&target).unwrap(), b"older");

        let mut film = Writer::new(&target, [16, 16], 30, 1).unwrap();
        film.put(&key).unwrap();
        film.finish().unwrap();
        assert_eq!(files(), 1);
        assert_eq!(&std::fs::read(&target).unwrap()[4..8], b"ftyp");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
