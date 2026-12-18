//! Holds the poses of this crate against those that Godot wrote into tests/play/ (tests/play.sh).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use bonekit_play::{Character, Player, Pose, Take};

/// Degrees and units of the drawing. Both sides are written with three digits.
const ALLOWED: f64 = 0.02;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// tests/check.sh compares with files it has just written, so old ones cannot hide a change.
fn written() -> PathBuf {
    std::env::var("BONEKIT_PLAYED").map_or_else(|_| root().join("tests/play"), PathBuf::from)
}

struct Reader<'c> {
    c: &'c Character,
    player: Option<Player>,
    runs: usize,
    poses: usize,
}

impl Reader<'_> {
    /// The pose that a line such as "[run idle attack 1 15]" names.
    fn pose(&mut self, line: &str) -> Pose {
        let words: Vec<&str> = line.trim_matches(['[', ']']).split(' ').collect();
        let clip = |name: &str| {
            self.c
                .clip(name)
                .unwrap_or_else(|| panic!("no clip {name}"))
        };
        if words[0] == "pose" {
            self.poses += 1;
            return self.c.pose(clip(words[1]), words[2].parse().unwrap());
        }
        self.runs += 1;
        let take = Take {
            base: clip(words[1]),
            once: (words[2] != "-").then(|| clip(words[2])),
            left: words[3] == "-1",
            every: 0,
        };
        let ticks: u32 = words[4].parse().unwrap();
        let mut player = match self.player.take() {
            Some(p) if p.take == take && p.ticks < ticks => p,
            _ => Player::new(self.c, take),
        };
        let mut pose = player.tick(self.c);
        while player.ticks < ticks {
            pose = player.tick(self.c);
        }
        self.player = Some(player);
        pose
    }
}

#[test]
fn moves_every_character_as_godot_does() {
    let mut off = vec![];
    for file in std::fs::read_dir(root().join("godot/characters")).unwrap() {
        let file = file.unwrap().path();
        if file.extension().is_none_or(|e| e != "bonekit") {
            continue;
        }
        let id = file.file_stem().unwrap().to_string_lossy().to_string();
        let c = Character::read(&std::fs::read(&file).unwrap()).unwrap();
        let text = std::fs::read_to_string(written().join(format!("{id}.txt")))
            .unwrap_or_else(|_| panic!("tests/play/{id}.txt is missing, run tests/play.sh"));
        let mut reader = Reader {
            c: &c,
            player: None,
            runs: 0,
            poses: 0,
        };
        let mut pose = c.rest();
        let mut section = "";
        let mut worst: BTreeMap<&str, (f64, String)> = BTreeMap::new();
        for line in text.lines().filter(|l| !l.starts_with('#')) {
            if line.starts_with('[') {
                section = line;
                pose = reader.pose(line);
                continue;
            }
            let (name, rest) = line.split_once(' ').unwrap();
            if name == "hidden" {
                let parts = c.parts.iter().zip(&pose.shown);
                let mut hidden: Vec<&str> = parts.filter(|p| !p.1).map(|p| &p.0[..]).collect();
                hidden.sort_unstable();
                if hidden.join(" ") != rest {
                    off.push(format!("{id} {section}: hides {hidden:?}, Godot {rest}"));
                }
                continue;
            }
            let there: Vec<f64> = rest.split(' ').map(|n| n.parse().unwrap()).collect();
            let here = if name == "face" {
                let [a, b, c, d, e] = pose.face;
                vec![pose.look.x, pose.look.y, a, b, c, d, e]
            } else {
                let bone = c.bone(name).unwrap_or_else(|| panic!("no bone {name}"));
                let b = pose.bones[bone];
                vec![b.angle.to_degrees(), b.at.x, b.at.y, b.scale.x, b.scale.y]
            };
            let there = there.into_iter().chain([1.0, 1.0]);
            for (i, (a, b)) in here.iter().zip(there).enumerate() {
                // A whole turn more or less is the same angle.
                let gap = match (i, name) {
                    (0, n) if n != "face" => ((a - b + 540.0).rem_euclid(360.0) - 180.0).abs(),
                    _ => (a - b).abs(),
                };
                let kind = section.split(' ').next().unwrap();
                let entry = worst.entry(kind).or_default();
                if gap > entry.0 {
                    *entry = (gap, format!("{section} {name}: {a:.3}, Godot {b:.3}"));
                }
            }
        }
        // Every clip has to be in there.
        assert_eq!(reader.poses, 4 * c.clips.len(), "{id}: run tests/play.sh");
        assert!(reader.runs > 50);
        for (gap, what) in worst.into_values() {
            println!("{id}: at most {gap:.4}, {what}");
            if gap > ALLOWED {
                off.push(format!("{id} {what}"));
            }
        }
    }
    assert!(
        off.is_empty(),
        "{} off, such as\n{}",
        off.len(),
        off[..off.len().min(20)].join("\n")
    );
}
