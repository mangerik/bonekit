//! Films as they are saved, read back by the reader and the decoder of `bonekit look`, and compared picture by picture
//! with what the painter painted.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use bonekit_play::Character;
use eframe::egui::Color32;
use eframe::egui_wgpu::{RenderState, RendererOptions};
use rust_h264::decoder::Decoder;
use rust_h264::nal::{parse_avcc, parse_avcc_config};

use super::*;
use crate::look;

#[path = "../../../crates/cli/src/mp4.rs"]
#[allow(dead_code)]
mod read;

fn state() -> RenderState {
    let setup = egui_kittest::wgpu::default_wgpu_setup();
    egui_kittest::wgpu::create_render_state(setup, RendererOptions::PREDICTABLE)
}

/// A folder of its own for each test, which goes with it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Folder {
        let name = format!("bonekit movie ñ {name} {}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&path).unwrap();
        Folder(path)
    }

    fn files(&self) -> Vec<String> {
        let all = std::fs::read_dir(&self.0).unwrap();
        all.map(|f| f.unwrap().file_name().to_string_lossy().into())
            .collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = crate::own::remove(&self.0);
    }
}

fn character(folder: &str) -> Arc<Character> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join(folder);
    let made = bonekit_core::compile_folder(&folder);
    let made = made.unwrap_or_else(|p| panic!("{}", p[0].text));
    Arc::new(Character::read(&made.bytes).unwrap())
}

fn order(painter: &Painter, c: &Arc<Character>, parts: &[Part], size: [u32; 2]) -> Order {
    let what = What::Moves {
        c: Arc::clone(c),
        atlas: painter.atlas(c),
        words: Some("Mulai · はじめる".into()),
    };
    let plan = Plan {
        parts: parts.to_vec(),
        rounds: 1,
        left: false,
        moving: false,
    };
    Order {
        measured: measure(&what, &plan),
        what,
        plan,
        size,
        rate: 30,
        ground: look::SHEET,
        pointer: true,
        comes: Comes::Cut,
    }
}

fn clip(c: &Character, name: &str) -> Part {
    let names = || c.clips.iter().map(|c| &c.name[..]).collect::<Vec<_>>();
    let clip = c.clip(name);
    Part::Clip(clip.unwrap_or_else(|| panic!("{name} is none of {:?}", names())))
}

/// Brightness and the two colours of every picture, as NV12, and what the file says about itself.
fn decoded(path: &Path) -> (Vec<Vec<u8>>, read::Movie) {
    let mut file = File::open(path).unwrap();
    let movie = read::read(&mut file).unwrap();
    let settings = parse_avcc_config(&movie.settings).unwrap();
    let mut decoder = Decoder::new();
    let mut all = vec![];
    let mut take = |f: rust_h264::decoder::Frame| {
        let colours = f.u.iter().zip(&f.v).flat_map(|(u, v)| [*u, *v]);
        all.push(f.y.iter().copied().chain(colours).collect());
    };
    for part in settings.sps_nals.iter().chain(&settings.pps_nals) {
        assert!(decoder.decode_nal(part).unwrap().is_none());
    }
    for picture in &movie.pictures {
        let data = picture.read(&mut file).unwrap();
        for part in parse_avcc(&data, settings.length_size) {
            decoder.decode_nal(&part).unwrap().map(&mut take);
        }
    }
    while let Some(f) = decoder.flush() {
        take(f);
    }
    (all, movie)
}

/// What the painter paints for the same film.
fn painted(order: &Order, painter: &Painter, state: &RenderState) -> Vec<Vec<u8>> {
    let mut film = Film::new(order.clone(), painter, state);
    let sides = order.size.map(|n| n as usize);
    let mut all = vec![];
    while film.paint(painter).is_some() {
        all.push(yuv::nv12(&painter.wait_for(&film.canvas), sides));
    }
    all
}

/// The mean of the squares of all differences.
fn apart(a: &[u8], b: &[u8]) -> f64 {
    assert_eq!(a.len(), b.len());
    let sum: u64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| u64::from(a.abs_diff(*b)).pow(2))
        .sum();
    sum as f64 / a.len() as f64
}

/// The most that a picture of a film may be away from the painted one: 38 dB, where nobody sees a difference. What a
/// picture is away from its neighbour is far more as soon as something moves.
const TOLERANCE: f64 = 10.3;

/// Saves the film, reads it back and compares all of it. Gives the pictures.
fn saved(order: &Order, painter: &Painter, state: &RenderState, name: &str) -> Vec<Vec<u8>> {
    let folder = Folder::new(name);
    let path = folder.0.join("ein Film, 影片.mp4");
    make(order.clone(), &path, state, &|_| false).unwrap();
    assert_eq!(folder.files().len(), 1);
    let (film, movie) = decoded(&path);
    let own = painted(order, painter, state);
    assert_eq!((film.len(), movie.pictures.len()), (own.len(), own.len()));
    let rate = f64::from(order.rate);
    for (i, p) in movie.pictures.iter().enumerate() {
        assert!((p.time - i as f64 / rate).abs() < 1e-6 && p.shown, "{i}");
    }
    let seconds = order.measured.round * f64::from(order.plan.rounds) + order.comes.seconds();
    assert!((own.len() as f64 / rate - seconds).abs() <= 0.5 / rate + 1e-9);
    let colours = movie.colours.unwrap();
    assert!(colours.matrix == 1 && !colours.full_range && !colours.hdr);
    assert!(movie.pictures[0].key && movie.turn == read::Turn::default());
    let worst = film.iter().zip(&own).map(|(a, b)| apart(a, b));
    let worst = worst.fold(0.0, f64::max);
    println!("{name}: {} pictures, at most {worst:.2} away", own.len());
    assert!(worst <= TOLERANCE, "{name}: {worst}");
    own
}

/// A loop goes on from its last picture to its first as it does from any picture to the next.
fn joins(film: &[Vec<u8>]) {
    let steps = film.windows(2).map(|w| apart(&w[0], &w[1]));
    let largest = steps.fold(0.0, f64::max);
    let seam = apart(film.last().unwrap(), &film[0]);
    assert!(
        seam <= 1.2 * largest,
        "{seam} at the seam, {largest} elsewhere"
    );
}

#[test]
fn a_walk_in_each_shape_comes_back_as_it_was_painted() {
    let state = state();
    let painter = Painter::new(&state);
    let c = character("characters/kirana");
    for size in [[1080, 1920], [1080, 1080], [1920, 1080]] {
        let order = order(&painter, &c, &[clip(&c, "walk")], size.map(|n| n / 2));
        joins(&saved(&order, &painter, &state, &format!("walk {size:?}")));
    }
}

#[test]
fn moves_flow_into_each_other_and_the_end_into_the_beginning() {
    let state = state();
    let painter = Painter::new(&state);
    let c = character("characters/kirana");
    let parts = ["idle", "attack", "walk"].map(|n| clip(&c, n));
    let mut order = order(&painter, &c, &parts, [540, 540]);
    order.rate = 60;
    joins(&saved(&order, &painter, &state, "three"));
}

#[test]
fn components_are_used() {
    let state = state();
    let painter = Painter::new(&state);
    for name in ["switch", "button", "slider", "progress", "loader"] {
        let c = character(&format!("components/{name}"));
        let order = order(&painter, &c, &[Part::Touched], [540, 540]);
        let film = saved(&order, &painter, &state, name);
        // It does something that is not just the pointer: it is seen without it, too.
        let bare = Order {
            pointer: false,
            ..order
        };
        let bare = painted(&bare, &painter, &state);
        assert_eq!(bare.len(), film.len());
        let most = bare.iter().map(|p| apart(p, &bare[0])).fold(0.0, f64::max);
        assert!(most > 20.0, "{name}: {most}");
        joins(&bare);
    }
}

/// Kirana with these lines first in her clip for standing.
fn standing(folder: &Folder, lines: &str) -> Arc<Character> {
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../characters/kirana");
    let to = folder.0.join("kirana");
    std::fs::create_dir_all(&to).unwrap();
    std::fs::copy(from.join("drawing.svg"), to.join("drawing.svg")).unwrap();
    let text = std::fs::read_to_string(from.join("character.toml")).unwrap();
    let new = text.replace("[idle]\n", &format!("[idle]\n{lines}\n"));
    assert_ne!(new, text);
    std::fs::write(to.join("character.toml"), new).unwrap();
    character(to.to_str().unwrap())
}

#[test]
fn who_faces_left_on_the_stage_does_so_in_the_film() {
    let state = state();
    let painter = Painter::new(&state);
    let c = character("characters/kirana");
    let mut order = order(&painter, &c, &[clip(&c, "attack")], [540, 540]);
    let right = order.measured.reach;
    order.plan.left = true;
    order.measured = measure(&order.what, &order.plan);
    let left = order.measured.reach;
    // The staff reaches farther than her hair does, and lies on the other side then.
    assert!(right.max.x > 1.2 * -right.min.x, "{right:?}");
    assert!(-left.min.x > 1.2 * left.max.x, "{left:?}");
    saved(&order, &painter, &state, "left");
}

#[test]
fn what_fades_on_the_stage_fades_in_the_film() {
    let state = state();
    let painter = Painter::new(&state);
    let folder = Folder::new("fading");
    let c = standing(
        &folder,
        r#""root.opacity" = [[0, 1], [2, 0], [3, 0], [5, 1]]"#,
    );
    let order = order(&painter, &c, &[clip(&c, "idle")], [540, 540]);
    let film = saved(&order, &painter, &state, "fade");
    joins(&film);
    // Halfway nobody is there: one colour and nothing else.
    let gone = &film[film.len() / 2];
    let (light, colours) = gone.split_at(540 * 540);
    assert!(light.iter().all(|l| *l == light[0]));
    assert!(colours.chunks(2).all(|c| c == &colours[..2]));
    // On the way there she is seen in part: nearer to nothing in every picture.
    let left: Vec<_> = film
        .iter()
        .take(film.len() * 2 / 5)
        .map(|p| apart(p, gone))
        .collect();
    assert!(
        left[0] > 100.0 && left.iter().step_by(10).is_sorted_by(|a, b| a > b),
        "{left:?}"
    );
}

#[test]
fn nothing_is_left_where_a_film_could_not_be_saved() {
    let state = state();
    let painter = Painter::new(&state);
    let c = character("components/switch");
    let order = order(&painter, &c, &[Part::Touched], [320, 320]);
    let folder = Folder::new("refused");
    let path = folder.0.join("a.mp4");
    std::fs::write(&path, "older").unwrap();
    // Stopped at the first picture, in the middle and after the last one, and while somebody comes in out of focus.
    let count = order.count();
    let soft = Order {
        comes: Comes::Focus,
        ..order.clone()
    };
    let ends = [1, count / 2, count].map(|end| (&order, end));
    for (order, end) in ends.into_iter().chain([(&soft, 7)]) {
        let made = make(order.clone(), &path, &state, &|n| n >= end);
        assert_eq!(made, Err(Ended::Stopped));
        assert_eq!(folder.files(), ["a.mp4"]);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let may = |mode| {
            std::fs::set_permissions(&folder.0, std::fs::Permissions::from_mode(mode)).unwrap();
        };
        may(0o500);
        // Whoever may do everything is not refused.
        let refused = std::fs::write(folder.0.join("b"), "").is_err();
        let made = refused.then(|| make(order.clone(), &path, &state, &|_| false));
        may(0o700);
        if let Some(made) = made {
            assert!(
                matches!(&made, Err(Ended::Failed(why)) if why.starts_with("Nothing can be written there")),
                "{made:?}"
            );
        }
    }
    assert_eq!(std::fs::read(&path).unwrap(), b"older");
}

/// Every picture of a film as it is painted, RGBA.
fn pictures(order: &Order, painter: &Painter, state: &RenderState) -> Vec<Vec<u8>> {
    let mut film = Film::new(order.clone(), painter, state);
    let mut all = vec![];
    while film.paint(painter).is_some() {
        all.push(painter.wait_for(&film.canvas));
    }
    all
}

/// The most that one colour of one point changes.
fn most(a: &[u8], b: &[u8]) -> u8 {
    let apart = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
    apart.max().unwrap()
}

/// Held against the same film without a way in and out.
fn comes_and_leaves(order: &Order, painter: &Painter, state: &RenderState, name: &str) {
    let plain = pictures(order, painter, state);
    let [w, h] = order.size.map(|n| n as usize);
    let ground = order.ground.to_array();
    for comes in [Comes::Fade, Comes::Focus] {
        let order = Order {
            comes,
            ..order.clone()
        };
        let way = comes.pictures(order.rate);
        assert_eq!(way, order.rate as usize / 2);
        let film = pictures(&order, painter, state);
        assert_eq!(film.len(), plain.len() + 2 * way);
        // It takes nothing of the movement. Only the way back to the beginning is left out, which nobody needs now.
        let same = plain.len() - (0.25 * f64::from(order.rate)).ceil() as usize;
        for i in 0..same {
            assert!(film[way + i] == plain[i], "{name} {comes:?}: {i}");
        }
        // It comes out of nothing and leaves nothing.
        for empty in [&film[0], film.last().unwrap()] {
            assert!(empty.chunks(4).all(|p| p == ground), "{name} {comes:?}");
        }
        // The ground stays as it is, and nothing reaches the edge.
        for (i, picture) in film.iter().enumerate() {
            let row = |y: usize| &picture[y * w * 4..][..w * 4];
            let sides = (0..h).flat_map(|y| [&row(y)[..4], &row(y)[w * 4 - 4..]]);
            let mut edge = row(0).chunks(4).chain(row(h - 1).chunks(4)).chain(sides);
            assert!(edge.all(|p| p == ground), "{name} {comes:?}: {i}");
        }
        // No jump where the softness ends and begins: no step there is larger than the largest one of the way.
        let step = |i: usize| apart(&film[i], &film[i + 1]);
        let ways = [0..way - 1, film.len() - way..film.len() - 1];
        let largest = ways.into_iter().flatten().map(step).fold(0.0, f64::max);
        for i in [way - 1, film.len() - way - 1] {
            let still = plain.windows(2).map(|p| apart(&p[0], &p[1]));
            let limit = largest.max(still.fold(0.0, f64::max));
            assert!(step(i) <= limit, "{name} {comes:?}: {} at {i}", step(i));
        }
    }
}

#[test]
fn each_kind_of_thing_comes_in_and_leaves_in_each_shape() {
    let state = state();
    let painter = Painter::new(&state);
    let grounds = [look::SHEET, Color32::WHITE, look::PAGE];
    let things = [
        ("characters/kirana", vec!["walk", "attack"], [270, 480]),
        ("characters/_mascot", vec![], [480, 270]),
        ("components/switch", vec![], [360, 360]),
        ("components/bell", vec!["idle"], [270, 480]),
    ];
    for ((folder, clips, size), ground) in things.into_iter().zip(grounds.iter().cycle()) {
        let c = character(folder);
        let mut parts: Vec<_> = clips.iter().map(|n| clip(&c, n)).collect();
        if parts.is_empty() {
            parts.push(Part::Touched);
        }
        let mut order = order(&painter, &c, &parts, size);
        // A pointer may come from beyond the edge.
        (order.ground, order.pointer) = (*ground, false);
        comes_and_leaves(&order, &painter, &state, folder);
    }
}

#[test]
fn a_drawing_comes_in_and_leaves() {
    let state = state();
    let painter = Painter::new(&state);
    let c = character("components/heart");
    let what = What::Still {
        frame: Arc::new(reel::frame(&c, &reel_of(&c, "idle", Comes::Cut)[0])),
        atlas: painter.atlas(&c),
    };
    let mut order = order(&painter, &c, &[clip(&c, "idle")], [360, 360]);
    order.plan.parts = vec![];
    order.measured = measure(&what, &order.plan);
    order.what = what;
    order.ground = Color32::from_rgb(12, 34, 200);
    comes_and_leaves(&order, &painter, &state, "drawing");
}

#[test]
fn what_is_saved_is_as_soft_as_what_was_painted() {
    let state = state();
    let painter = Painter::new(&state);
    let c = character("characters/kirana");
    for (size, rate) in [([540, 960], 60), ([540, 540], 30), ([960, 540], 30)] {
        let mut order = order(&painter, &c, &[clip(&c, "attack")], size);
        (order.rate, order.comes) = (rate, Comes::Focus);
        let film = saved(&order, &painter, &state, &format!("soft {size:?}"));
        joins(&film);
    }
}

/// egui reads the pictures of the window all the while it paints, and `quick` reads them once more meanwhile. Whoever
/// waited to write there in between would stop both for good.
#[test]
fn a_film_is_made_while_the_window_paints() {
    let state = state();
    let c = character("components/bell");
    let mut order = order(&Painter::new(&state), &c, &[Part::Touched], [360, 360]);
    order.comes = Comes::Focus;
    let folder = Folder::new("while it paints");
    let path = folder.0.join("bell.mp4");
    let paints = state.renderer.read();
    let job = Job::start(order, &path, &state, &egui::Context::default());
    let end = job.end.recv_timeout(Duration::from_secs(120));
    assert_eq!(end, Ok(Ok(())), "it waits for the window");
    drop(paints);
    assert!(path.exists());
}

/// The same as `Soft`, worked out as it stands in a book.
fn softened(picture: &[u8], [w, h]: [usize; 2], ground: [u8; 4], soft: f64, seen: f64) -> Vec<f64> {
    let mut now: Vec<f64> = picture.iter().map(|n| f64::from(*n)).collect();
    let far = (4.0 * soft).ceil() as i64;
    let much: Vec<f64> = (-far..=far)
        .map(|i| (-0.5 * (i as f64 / soft.max(1e-3)).powi(2)).exp())
        .collect();
    let all: f64 = much.iter().sum();
    for (long, step) in [(w as i64, 4), (h as i64, 4 * w)] {
        let from = now.clone();
        for (n, to) in now.iter_mut().enumerate() {
            let at = (n / step) as i64 % long;
            let sum = much.iter().zip(-far..).map(|(much, i)| {
                let other = (at + i).clamp(0, long - 1) - at;
                much * from[(n as i64 + other * step as i64) as usize]
            });
            *to = sum.sum::<f64>() / all;
        }
    }
    for (n, to) in now.iter_mut().enumerate() {
        let ground = f64::from(ground[n % 4]);
        *to = ground + (*to - ground) * seen;
    }
    now
}

#[test]
fn it_is_as_soft_as_it_should_be() {
    let state = state();
    let painter = Painter::new(&state);
    let c = character("characters/kirana");
    // Large enough for each size that it is softened in.
    let mut order = order(&painter, &c, &[clip(&c, "idle")], [900, 900]);
    order.comes = Comes::Focus;
    let mut film = first(order.clone(), &painter, &state);
    let sharp = painter.wait_for(&film.canvas);
    for there in [0.1, 0.3, 0.5, 0.62, 0.63, 0.7, 0.8, 0.9, 0.97] {
        film.show(&painter, there);
        let own = painter.wait_for(&film.canvas);
        let [far, seen] = order.comes.at(there);
        let book = softened(&sharp, [900; 2], order.ground.to_array(), far * 900.0, seen);
        let worst = own
            .iter()
            .zip(&book)
            .map(|(a, b)| (f64::from(*a) - b).abs());
        let worst = worst.fold(0.0, f64::max);
        println!(
            "{there}: {:.2} points soft, at most {worst:.2} away",
            far * 900.0
        );
        assert!(worst <= 3.0, "{there}: {worst}");
    }
}

fn reel_of(c: &Arc<Character>, name: &str, comes: Comes) -> Vec<Moment> {
    let state = state();
    let atlas = Painter::new(&state).atlas(c);
    let plan = Plan {
        parts: vec![clip(c, name)],
        rounds: 2,
        left: false,
        moving: false,
    };
    let mut reel = Reel::new(c, &atlas, &plan, 60, comes.pictures(60));
    std::iter::from_fn(|| reel.next()).collect()
}

#[test]
fn nobody_begins_anew_while_leaving() {
    let c = character("characters/kirana");
    for name in ["idle", "attack", "hurt", "defeated", "get_up", "block"] {
        let film = reel_of(&c, name, Comes::Focus);
        // Before and after it somebody only stands or lies there, breathes, and lets the hair swing.
        let boxes = film.iter().map(|m| reel::around(&reel::frame(&c, m), None));
        let boxes: Vec<_> = boxes.collect();
        let far = |a: &Rect, b: &Rect| (a.min - b.min).length().max((a.max - b.max).length());
        let step = |i: usize| far(&boxes[i], &boxes[i + 1]);
        let ways = (0..30).chain(film.len() - 31..film.len() - 1);
        let ways = ways.map(step).fold(0.0, f32::max);
        let between = (30..film.len() - 31).map(step).fold(0.0, f32::max);
        println!("{name}: {ways} on the ways, {between} in between");
        assert!(ways < 20.0, "{name}: {ways}");
        assert!(name != "attack" || between > 60.0, "{between}");
        // Whoever gets up lies there from the first picture on, and does not stand before.
        println!("{name}: {} at the beginning", step(30));
        assert!(name != "get_up" || step(30) < 20.0, "{}", step(30));
    }
}

#[test]
fn the_pointer_is_not_there_before_the_figure() {
    let state = state();
    let painter = Painter::new(&state);
    let c = character("components/button");
    let mut order = order(&painter, &c, &[Part::Touched], [360, 360]);
    order.comes = Comes::Focus;
    let with = pictures(&order, &painter, &state);
    order.pointer = false;
    let without = pictures(&order, &painter, &state);
    let way = Comes::Focus.pictures(order.rate);
    let differs: Vec<_> = (0..with.len())
        .filter(|i| with[*i] != without[*i])
        .collect();
    assert!(differs[0] >= way && *differs.last().unwrap() < with.len() - way);
    assert!(most(&with[with.len() / 2], &without[with.len() / 2]) > 100);
}

/// Paints films for people to look at, into the folder BONEKIT_FILMS. BONEKIT_FILM_COMES is `fade` or `blur`,
/// BONEKIT_FILM_ON the colour of the ground. BONEKIT_FILM_OF is a list of folders with their
/// movements, such as `characters/kirana:walk+attack:9:60,components/bell:use:1:60`, and how many rounds at the end if it
/// shall not be the usual length: `characters/oren:run:16:60:100`.
#[test]
#[ignore = "only paints"]
fn films_to_look_at() {
    let given = |name: &str| std::env::var(name).unwrap();
    let state = state();
    let painter = Painter::new(&state);
    for one in given("BONEKIT_FILM_OF").split(',') {
        let (folder, moves, shape, rate, rounds) = match one.split(':').collect::<Vec<_>>()[..] {
            [folder, moves, shape, rate] => (folder, moves, shape, rate, None),
            [folder, moves, shape, rate, rounds] => (folder, moves, shape, rate, Some(rounds)),
            _ => panic!("{one}"),
        };
        let c = character(folder);
        let parts = moves.split('+').map(|m| match m {
            "use" => Part::Touched,
            name => clip(&c, name),
        });
        let parts: Vec<_> = parts.collect();
        let size = match shape {
            "9" => [1080, 1920],
            "1" => [1080, 1080],
            _ => [1920, 1080],
        };
        let mut order = order(&painter, &c, &parts, size);
        order.rate = rate.parse().unwrap();
        let usual = reel::usual_rounds(order.measured.round, parts.len());
        order.plan.rounds = rounds.map_or(usual, |n| n.parse().unwrap());
        order.comes = match std::env::var("BONEKIT_FILM_COMES").as_deref() {
            Ok("fade") => Comes::Fade,
            Ok("blur") => Comes::Focus,
            _ => Comes::Cut,
        };
        if let Ok(ground) = std::env::var("BONEKIT_FILM_ON") {
            order.ground = Color32::from_hex(&ground).unwrap();
        } else if folder.starts_with("components") {
            order.ground = Color32::WHITE;
        }
        let name = folder.rsplit('/').next().unwrap();
        let path = Path::new(&given("BONEKIT_FILMS")).join(format!("{name}-{moves}-{shape}.mp4"));
        let start = std::time::Instant::now();
        make(order.clone(), &path, &state, &|_| false).unwrap();
        println!("{}: {:?}", path.display(), start.elapsed());
    }
}
