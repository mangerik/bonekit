//! Films of the real window, picture by picture, without a screen: of the stand-in for an agent at work, and of a run
//! with a real agent that was recorded. And a camera that moves over such a film afterwards.

mod kit;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
#[allow(clippy::disallowed_types, reason = "ffmpeg has no window")]
use std::process::{Child, Command, Stdio};

use eframe::egui::{self, Event, Key, Pos2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::camera::{self, Moment, Wish};
use kit::{Window, drop_files, programs};
use serde_json::{Value, json};

/// Writes pictures into a film without losing anything, or as one to be given to others.
#[allow(clippy::disallowed_types, reason = "ffmpeg has no window")]
fn ffmpeg(film: &Path, from: &str, size: [usize; 2], rate: u32, last: bool) -> Child {
    let size = format!("{}x{}", size[0], size[1]);
    let mut command = Command::new("ffmpeg");
    command.args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", from]);
    command.args(["-s", &size, "-r", &rate.to_string(), "-i", "-"]);
    let how: &[&str] = match last {
        // The colours of a screen, said in the file, and in the form that every phone plays.
        true => &[
            "-vf",
            "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p",
            "-c:v",
            "libx264",
            "-profile:v",
            "high",
            "-crf",
            "16",
            "-preset",
            "slow",
            "-colorspace",
            "bt709",
            "-color_primaries",
            "bt709",
            "-color_trc",
            "bt709",
            "-movflags",
            "+faststart",
        ],
        false => &["-c:v", "libx264rgb", "-qp", "0", "-preset", "ultrafast"],
    };
    command.args(how).args(["-threads", "4"]).arg(film);
    command.stdin(Stdio::piped()).spawn().unwrap()
}

/// BONEKIT_FILM is the film to make, with ffmpeg and without losing anything. BONEKIT_FILM_STEPS is a folder with the
/// states of a character, `0/<name>` and so on, and `plan.txt`: a second and what the stand-in does then, line by line.
/// BONEKIT_FILM_WORDS is what the person says, with "Grow" at the beginning. BONEKIT_FILM_MAKE begins on the start screen and makes a character of this name. BONEKIT_FILM_RATE is 60 or another number of pictures.
#[test]
#[ignore = "only paints, and needs ffmpeg"]
#[allow(clippy::disallowed_types, reason = "ffmpeg has no window")]
fn films_the_agent_at_work() {
    let given = |name: &str| std::env::var(format!("BONEKIT_FILM{name}")).ok();
    let film = given("").expect("the film to make");
    let steps = PathBuf::from(given("_STEPS").expect("the steps"));
    let rate: u32 = given("_RATE").map_or(60, |r| r.parse().unwrap());
    let plan = std::fs::read_to_string(steps.join("plan.txt")).unwrap();
    let mut plan: Vec<(f64, &str)> = plan
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(t, what)| (t.parse().unwrap(), what))
        .collect();
    plan.reverse();
    let top = std::env::temp_dir().join(format!("bonekit-film-{}", std::process::id()));
    let home = top.join("characters");
    let made = given("_MAKE");
    let name = made.clone().unwrap_or_else(|| {
        let first = std::fs::read_dir(steps.join("0")).unwrap().next().unwrap();
        first.unwrap().file_name().to_string_lossy().into()
    });
    let folder = home.join(&name);
    std::fs::create_dir_all(home.join("go")).unwrap();
    let size = vec2(1600.0, 1000.0);
    let words =
        given("_WORDS").unwrap_or("Grow a stout mushroom knight with a wooden spoon".into());
    let mut window = if made.is_some() {
        Window::sized(Some(home.clone()), size, 2.0)
    } else {
        std::fs::create_dir_all(&folder).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            std::fs::copy(steps.join("0").join(&name).join(file), folder.join(file)).unwrap();
        }
        Window::sized(Some(folder.clone()), size, 2.0)
    };
    let agents = programs(&folder, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(agents);
    window.harness.state_mut().show_agent(true);
    window.run(3);
    let type_in = |window: &mut Window, field: &str, text: &str| {
        window.harness.get_by_label(field).click();
        window.run(2);
        window.harness.event(Event::Text(text.into()));
        window.run(2);
    };
    if made.is_some() {
        type_in(&mut window, "What should it be?", &words);
        type_in(&mut window, "Its name", &name);
        window.press("Make it");
    } else {
        type_in(&mut window, "Say what should change", &words);
        window.key(Key::Enter);
    }
    window.harness.get_by_label("Go on").click();
    window.run(1);
    // The hand of the person rests in the chat.
    let rests = pos2(1450.0, 700.0);
    window.harness.hover_at(rests);

    let mut ffmpeg = ffmpeg(Path::new(&film), "rgba", [3200, 2000], rate, false);
    let mut into = ffmpeg.stdin.take().unwrap();
    let (mut frame, mut done) = (0, 0);
    let mut times = vec![];
    loop {
        let now = f64::from(frame) / f64::from(rate);
        while plan.last().is_some_and(|p| p.0 <= now) {
            let (_, what) = plan.pop().unwrap();
            // What the person does, and not the agent.
            if let Some(label) = what.strip_prefix("press ") {
                window.harness.get_by_label(label).click();
                window.run(1);
                window.harness.hover_at(rests);
                continue;
            }
            if let Some(second) = what.strip_prefix("seek ") {
                window.harness.state_mut().seek(second.parse().unwrap());
                continue;
            }
            done += 1;
            let what = match what.split_once(' ') {
                Some(("write", n)) => format!("write {}", steps.join(n).join(&name).display()),
                _ => what.to_string(),
            };
            std::fs::write(home.join(format!("go/{done}")), what + "\n").unwrap();
        }
        // The last line says when the film ends.
        if plan.is_empty() {
            break;
        }
        let start = std::time::Instant::now();
        window.run(1);
        times.push((
            start.elapsed().as_secs_f64() * 1000.0,
            window.harness.state().agent_shows(),
        ));
        for (tip, tag, says) in window.harness.state().agent_pointers() {
            let tag = tag.map_or([0.0; 4], |t| [t.left(), t.top(), t.right(), t.bottom()]);
            println!("AT {now:.3} {:.2} {:.2} {tag:?} {says}", tip.x, tip.y);
        }
        into.write_all(&window.harness.render().unwrap()).unwrap();
        frame += 1;
    }
    drop(into);
    for shows in [false, true] {
        let mut own: Vec<f64> = times.iter().filter(|t| t.1 == shows).map(|t| t.0).collect();
        own.sort_by(f64::total_cmp);
        let part = |k: f64| own[((own.len() - 1) as f64 * k) as usize];
        let (middle, most, worst) = (part(0.5), part(0.99), part(1.0));
        println!(
            "shows {shows}: {middle:.1} ms a picture, 99 of 100 below {most:.1}, at most {worst:.1}"
        );
    }
    assert!(ffmpeg.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(top);
}

/// What happens in the film of a recorded run, and in which second of the film.
#[derive(Clone, PartialEq, Debug)]
enum Act {
    /// The hand arrives there.
    To(Pos2),
    /// It presses what has this label. `false` means that it does not let go on it, so nothing but the look of it changes.
    Press(String, bool),
    /// It begins to write the request, with about so many seconds for each letter.
    Type(f64),
    /// The next picture comes into the message.
    Drop,
    /// The wheel turns under the hand, so that a list moves on by so many points.
    Wheel(f32),
    /// The folder of a game was chosen, and the character is built into it. The window asks for it with a dialog of the system.
    Game,
    /// The next write of the agent lands in the files.
    Write,
    /// The last thing that was recorded has happened.
    Done,
    End,
}

/// Line by line: a second and what happens then.
fn acts(plan: &str) -> Vec<(f64, Act)> {
    let one = |line: &str| {
        let (second, what) = line.split_once(' ').unwrap();
        let (verb, rest) = what.split_once(' ').unwrap_or((what, ""));
        let act = match verb {
            "to" => {
                let (x, y) = rest.split_once(' ').unwrap();
                Act::To(pos2(x.parse().unwrap(), y.parse().unwrap()))
            }
            "press" => Act::Press(rest.into(), true),
            "touch" => Act::Press(rest.into(), false),
            "type" => Act::Type(rest.parse().unwrap()),
            "drop" => Act::Drop,
            "game" => Act::Game,
            "wheel" => Act::Wheel(rest.parse().unwrap()),
            "write" => Act::Write,
            "done" => Act::Done,
            "end" => Act::End,
            _ => panic!("{line}"),
        };
        (second.parse().unwrap(), act)
    };
    let lines = plan.lines().map(str::trim);
    lines
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(one)
        .collect()
}

/// Where the hand presses something: a little beside its middle, so that one can still read it.
fn tip(area: egui::Rect) -> Pos2 {
    area.center() + area.size() * vec2(0.2, 0.18)
}

/// What has this label. The list of clips comes first where the chat names the same clip.
fn labelled(window: &Window, label: &str) -> egui::Rect {
    let mut all = window.harness.query_all_by_label(label);
    let first = all.next();
    first.unwrap_or_else(|| panic!("no {label}")).rect()
}

/// Which second of the run it is in a second of the film. `known` are seconds of the film with those of the run. After
/// each of them time passes as it did, while there is something to see, and then races softly to the next one.
fn raced(known: &[(f64, f64)], now: f64) -> f64 {
    let next = known.iter().position(|k| k.0 > now);
    let Some(next) = next.filter(|n| *n > 0) else {
        return known[if next.is_some() { 0 } else { known.len() - 1 }].1;
    };
    let ((from, begin), (to, end)) = (known[next - 1], known[next]);
    let calm = if next == 1 { 0.3 } else { 0.55 * (to - from) };
    let calm = calm.min(end - begin);
    if now - from <= calm {
        return begin + now - from;
    }
    let t = (now - from - calm) / (to - from - calm);
    begin + calm + (end - begin - calm) * t * t * (3.0 - 2.0 * t)
}

/// How far a hand has come: it begins softly, and slows down for a long time before it arrives.
fn reach(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0).powf(0.8);
    t * t * t * (t * (6.0 * t - 15.0) + 10.0)
}

/// Seconds before each letter, as hands write: a little longer after a word and more after a sentence. The same each time.
fn rhythm(words: &str, each: f64) -> Vec<f64> {
    let mut chance = 7u32;
    let mut before = ' ';
    let one = |letter: char| {
        chance = chance.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let some = 0.75 + 0.5 * f64::from(chance >> 16) / 65535.0;
        let rest = match before {
            '.' | ':' => 4.0,
            ',' => 2.0,
            ' ' => 1.25,
            _ => 1.0,
        };
        before = letter;
        each * some * rest
    };
    words.chars().map(one).collect()
}

/// Films a run with a real agent from its record: what is typed is what was sent then, letter by letter, and each state
/// of the files comes as it came. Only the time in which nothing is shown passes faster.
///
/// BONEKIT_FILM is the film to make, and gets a file with the ending `.notes` beside it for the camera. BONEKIT_FILM_RECORD
/// is the record, BONEKIT_FILM_PICTURES the pictures that go along, one in each line, and BONEKIT_FILM_SCALE how many
/// pixels a point of the window gets, and BONEKIT_FILM_HOME the folder that the window shows. For a camera that goes close,
/// BONEKIT_FILM_PARTS is a file with the size of the pictures in its first line, and for each picture a line with the sides of
/// the part of the window that it shows, and by how much its pixels are divided. BONEKIT_FILM_PACE is the least time for a
/// picture in ms. BONEKIT_FILM_PLAN is a file that says when things happen, see `Act`:
///
/// ```text
/// 0 to 900 520
/// 1.5 press What should it be?
/// 2 type 0.043
/// 9 touch Picture
/// 9.3 drop
/// 11 press Make it
/// 14 write
/// 20 done
/// 22 press wave
/// 24 end
/// ```
#[test]
#[ignore = "only paints, and needs ffmpeg and a record"]
fn films_a_recorded_run() {
    let given = |name: &str| std::env::var(format!("BONEKIT_FILM{name}")).ok();
    let film = PathBuf::from(given("").expect("the film to make"));
    let record = PathBuf::from(given("_RECORD").expect("the record"));
    let scale: f64 = given("_SCALE").map_or(2.0, |n| n.parse().unwrap());
    let plan = std::fs::read_to_string(given("_PLAN").expect("the plan")).unwrap();
    let plan = acts(&plan);
    let rate = 60;
    let lines: Vec<Value> = std::fs::read_to_string(&record)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    let folder = Path::new(lines[0]["folder"].as_str().unwrap());
    let name = folder.file_name().unwrap().to_str().unwrap().to_string();
    let prompt = |l: &&Value| l["to"]["method"] == "session/prompt";
    let sent = lines.iter().find(prompt).expect("something was said");
    let said = sent["to"]["params"]["prompt"][0]["text"].as_str().unwrap();
    // The line in brackets comes from the editor.
    let (words, _) = said.split_once("\n\n[").unwrap();
    let begins = sent["t"].as_f64().unwrap();
    // The first states are those of the template, and come with the press. Both files of one write count as one.
    let mut writes: Vec<f64> = vec![];
    for line in lines.iter().filter(|l| l["file"].is_string()) {
        let second = line["t"].as_f64().unwrap();
        if second > begins && writes.last().is_none_or(|w| second > w + 0.5) {
            writes.push(second);
        }
    }
    let end = lines.last().unwrap()["t"].as_f64().unwrap();
    // When the film knows what second of the run it is.
    let mut known: Vec<(f64, f64)> = vec![];
    let mut left = writes.iter();
    for (second, act) in &plan {
        match act {
            Act::Press(label, true) if label == "Make it" => known.push((*second, begins)),
            // Both files are there.
            Act::Write => known.push((*second, left.next().expect("one write") + 0.1)),
            Act::Done => known.push((*second, end)),
            _ => {}
        }
    }
    assert!(left.next().is_none(), "the plan has all {}", writes.len());

    let top = std::env::temp_dir().join(format!("bonekit-film-{}", std::process::id()));
    let home = top.join(given("_HOME").unwrap_or("my-page/characters".into()));
    let game = top.join("game");
    std::fs::create_dir_all(home.join("go")).unwrap();
    std::fs::copy(&record, home.join("go/record.jsonl")).unwrap();
    std::fs::write(home.join("go/clock"), format!("{begins}\n")).unwrap();
    let size = vec2(1600.0, 900.0);
    let mut window = Window::sized(Some(home.clone()), size, scale as f32);
    let agents = programs(&home, &["codex-acp", "bonekit"]);
    window.harness.input_mut().max_texture_side = Some(8192);
    window.harness.state_mut().look_for_agents_in(agents);
    window.harness.state_mut().show_agent(true);
    window.run(1);
    window.harness.state_mut().told_about_agent();
    window.harness.set_render_cursor(false);
    let blink = |style: &mut egui::Style| style.visuals.text_cursor.blink = true;
    window.harness.ctx.all_styles_mut(blink);
    window.run(3);
    let whole = egui::Rect::from_min_size(Pos2::ZERO, size);
    let parts = match given("_PARTS") {
        Some(file) => std::fs::read_to_string(file).unwrap(),
        None => format!("{} {}\n0 0 1600 900 1", 1600.0 * scale, 900.0 * scale),
    };
    let numbers = |l: &str| {
        let numbers = l.split(' ').map(|n| n.parse().unwrap());
        numbers.collect::<Vec<f32>>()
    };
    let parts: Vec<Vec<f32>> = parts.lines().map(numbers).collect();
    let pixels = [parts[0][0], parts[0][1]];
    let close = kit::close::Close::new(&window.state, pixels.map(|n| n as u32), scale as f32);
    let mut ffmpeg = ffmpeg(&film, "rgba", pixels.map(|n| n as usize), rate, false);
    let mut into = ffmpeg.stdin.take().unwrap();
    let mut notes = std::fs::File::create(film.with_extension("notes")).unwrap();

    let moves = |act: &Act| matches!(act, Act::To(_) | Act::Press(..));
    let pictures = given("_PICTURES").unwrap_or_default();
    let mut pictures = pictures.lines();
    let mut letters: std::collections::VecDeque<(f64, char)> = Default::default();
    let mut hand = pos2(0.0, 0.0);
    let (mut from, mut begun, mut free) = (hand, None, 0.0);
    // What is held, until when, and whether it is let go on it.
    let mut held: Option<(Pos2, f64, bool)> = None;
    // Since when the wheel turns, how far it goes, and how far it came.
    let mut wheel: Option<(f64, f32, f32)> = None;
    let (mut next, mut frame) = (0, 0u32);
    while plan[next].1 != Act::End || f64::from(frame) < plan[next].0 * f64::from(rate) {
        let begun_at = std::time::Instant::now();
        let now = f64::from(frame) / f64::from(rate);
        let mut pressed = None;
        if let Some((at, _, lets)) = held.take_if(|h| h.1 <= now) {
            let at = if lets { at } else { pos2(2.0, 2.0) };
            if !lets {
                // Away from it first, or it is a click all the same.
                window.harness.event(Event::PointerMoved(at));
            }
            window.harness.event(Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            });
        }
        // The hand is on its way to the next place.
        let goal = plan[next..].iter().find(|p| moves(&p.1));
        if let Some((arrives, act)) = goal.filter(|_| held.is_none()) {
            let starts = (arrives - 0.85).max(free);
            if now >= starts {
                let to = match act {
                    Act::Press(label, _) => tip(labelled(&window, label)),
                    Act::To(to) => *to,
                    _ => unreachable!(),
                };
                if begun != Some(*arrives) {
                    (from, begun) = (hand, Some(*arrives));
                }
                let t = reach(((now - starts) / (arrives - starts).max(1e-3)) as f32);
                let side = (to - from).rot90() * 0.09;
                hand = from + (to - from) * t + side * (4.0 * t * (1.0 - t));
                window.harness.hover_at(hand);
            }
        }
        while plan[next].0 <= now && plan[next].1 != Act::End {
            match &plan[next].1 {
                Act::To(to) => (hand, free) = (*to, now),
                Act::Press(label, lets) => {
                    let area = labelled(&window, label);
                    hand = tip(area);
                    window.harness.hover_at(hand);
                    window.harness.drag_at(hand);
                    held = Some((hand, now + 0.12, *lets));
                    free = now + 0.16;
                    pressed = Some([area.left(), area.top(), area.right(), area.bottom()]);
                }
                Act::Game => {
                    std::fs::create_dir_all(&game).unwrap();
                    window.harness.state_mut().set_game(Some(game.clone()));
                }
                Act::Wheel(points) => wheel = Some((now, *points, 0.0)),
                Act::Type(each) => {
                    let mut due = now;
                    for (letter, rest) in words.chars().zip(rhythm(words, *each)) {
                        due += rest;
                        letters.push_back((due, letter));
                    }
                }
                Act::Drop => {
                    let all = |window: &Window| {
                        let all = window.harness.query_all_by_label_contains(", Picture, ");
                        all.count()
                    };
                    let before = all(&window);
                    drop_files(
                        &mut window,
                        &[Path::new(pictures.next().expect("a picture"))],
                    );
                    while all(&window) == before {
                        window.run(1);
                        std::thread::sleep(std::time::Duration::from_millis(5));
                    }
                }
                Act::Write | Act::Done | Act::End => {}
            }
            next += 1;
        }
        while let Some((_, letter)) = letters.pop_front_if(|l| l.0 <= now) {
            window.harness.event(Event::Text(letter.into()));
        }
        if let Some((from, points, came)) = &mut wheel {
            let to = *points * reach(((now - *from) / 0.5) as f32);
            window.harness.event(Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, *came - to),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::NONE,
            });
            *came = to;
            wheel = wheel.filter(|w| now < w.0 + 0.5);
        }
        let real = raced(&known, now);
        std::fs::write(home.join("go/clock.new"), format!("{real}\n")).unwrap();
        std::fs::rename(home.join("go/clock.new"), home.join("go/clock")).unwrap();
        let seconds = (real - begins) as u64;
        window.harness.state_mut().set_agent_seconds(seconds);
        window.run(1);
        let p = parts
            .get(frame as usize + 1)
            .unwrap_or(&parts[parts.len() - 1]);
        let part = egui::Rect::from_min_max(pos2(p[0], p[1]), pos2(p[2], p[3]));
        let mut picture = Vec::with_capacity((pixels[0] * pixels[1]) as usize * 4);
        let output = window.harness.output();
        close.paint(&window.harness.ctx, output, part, p[4], |l| {
            picture.extend(l)
        });
        into.write_all(&picture).unwrap();
        // The threads that compile and read files work by the real clock, and need their time between two pictures.
        let pace =
            std::time::Duration::from_millis(given("_PACE").map_or(75, |p| p.parse().unwrap()));
        std::thread::sleep(pace.saturating_sub(begun_at.elapsed()));

        let app = window.harness.state();
        let pointers = app.agent_pointers().iter();
        let pointers: Vec<Value> = pointers
            .map(|(at, _, says)| json!([at.x, at.y, says]))
            .collect();
        let output = &window.harness.output().platform_output;
        let beam = output.cursor_icon == egui::CursorIcon::Text;
        let caret = output.ime.map(|i| i.cursor_rect.center());
        let note = json!({
            "t": now,
            "run": real - begins,
            "pointers": pointers,
            "hand": [hand.x, hand.y, beam, held.is_some()],
            "caret": caret.map(|c| [c.x, c.y]),
            "pressed": pressed,
            "shows": app.agent_shows(),
            // What comes after this film, such as a game, can begin where the stage stops.
            "plays": app.playing(),
            "ground": app.spot("root", whole).map(|at| [at.x, at.y]),
            "head": app.spot("head", whole).map(|at| [at.x, at.y]),
        });
        writeln!(notes, "{note}").unwrap();
        frame += 1;
    }
    assert!(!window.harness.state().agent_works(), "it is done");
    println!("{frame} pictures, the run took {:.0} s", end - begins);
    let kept = ["drawing.svg", "character.toml"].map(|f| {
        let state = |l: &&Value| l["file"] == f;
        let last = lines.iter().rev().find(state).unwrap()["text"].as_str();
        std::fs::read_to_string(home.join(&name).join(f)).unwrap() == last.unwrap()
    });
    drop(into);
    drop(window);
    assert!(ffmpeg.wait().unwrap().success());
    assert_eq!(kept, [true; 2], "the files end as they did then");
    let _ = std::fs::remove_dir_all(top);
}

/// What the painting has written down, picture by picture.
fn moments(notes: &str) -> Vec<Moment> {
    let one = |line: &str| {
        let line: Value = serde_json::from_str(line).unwrap();
        let n = |v: &Value| v.as_f64().unwrap();
        let pointers = line["pointers"].as_array().unwrap().iter();
        let hand = line["hand"].as_array();
        Moment {
            second: n(&line["t"]),
            pointers: pointers
                .map(|p| ([n(&p[0]), n(&p[1])], p[2].as_str().unwrap().into()))
                .collect(),
            hand: hand.map(|h| ([n(&h[0]), n(&h[1])], h[2] == true, h[3] == true)),
        }
    };
    notes.lines().map(one).collect()
}

/// A line of small white letters on black, so many pixels high.
fn letters(words: &str, high: f32) -> image::RgbImage {
    let words = words.to_string();
    let line = move |ui: &egui::Ui| {
        let font = egui::FontId::proportional(high * 0.5);
        ui.painter()
            .layout_no_wrap(words.clone(), font, egui::Color32::WHITE)
    };
    let wide = std::rc::Rc::new(std::cell::Cell::new(0.0f32));
    let told = wide.clone();
    let paint = move |ui: &mut egui::Ui| {
        let whole = ui.ctx().content_rect();
        let text = line(ui);
        told.set(text.size().x);
        ui.painter().rect_filled(whole, 0.0, egui::Color32::BLACK);
        let at = whole.center() - text.size() / 2.0;
        ui.painter().galley(at, text, egui::Color32::WHITE);
    };
    let mut fonts = egui::FontDefinitions::empty();
    let inter = egui::FontData::from_static(include_bytes!("../fonts/Inter.ttf"));
    fonts.font_data.insert("Inter".into(), inter.into());
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.insert(family, vec!["Inter".into()]);
    }
    let mut harness = egui_kittest::Harness::builder().wgpu().build_ui(move |ui| {
        // The letters are there from the second picture on.
        if ui.ctx().cumulative_pass_nr() == 0 {
            ui.ctx().set_fonts(fonts.clone());
        } else {
            paint(ui);
        }
    });
    harness.run_steps(3);
    harness.set_size(vec2((wide.get() + high * 1.4).ceil(), high));
    harness.run_steps(2);
    let picture = harness.render().unwrap();
    image::DynamicImage::from(picture).into_rgb8()
}

/// Moves the camera over a film that `films_a_recorded_run` has painted.
///
/// BONEKIT_FILM is that film, BONEKIT_FILM_CUT the one to make, and BONEKIT_FILM_CAMERA a file with the plan, line by line:
/// `size 1920 1080`; `soft 0.4`, the seconds in which a movement begins and ends; `note 3 20 Words`, a small line from
/// one second to another; `3.5 see 800 450 1600`, the middle and the width of what is seen from this second on; and
/// `9 follow 800 450 700 0.3 draws`, the same, leaning 0.3 of the way towards the pointers whose words begin so, or towards
/// all of them without words.
#[test]
#[ignore = "only paints, and needs ffmpeg and a film"]
fn moves_a_camera_over_a_film() {
    let given = |name: &str| std::env::var(format!("BONEKIT_FILM{name}")).unwrap();
    let film = PathBuf::from(given(""));
    let moments = moments(&std::fs::read_to_string(film.with_extension("notes")).unwrap());
    let plan = std::fs::read_to_string(given("_CAMERA")).unwrap();
    let (mut size, mut soft, mut notes, mut wishes) = ([1920, 1080], 0.4, vec![], vec![]);
    for line in plan
        .lines()
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        let all: Vec<&str> = line.splitn(4, ' ').collect();
        let n = |s: &str| s.parse::<f64>().unwrap();
        match all[..] {
            ["size", wide, high] => size = [wide, high].map(|s| s.parse::<usize>().unwrap()),
            ["soft", seconds] => soft = n(seconds),
            ["note", from, to, words] => notes.push((n(from), n(to), words)),
            [from, "see", x, rest] => {
                let (y, wide) = rest.split_once(' ').unwrap();
                let (x, y, wide) = (n(x), n(y), n(wide));
                wishes.push((n(from), Wish::See { x, y, wide }));
            }
            [from, "follow", x, rest] => {
                let rest: Vec<&str> = rest.splitn(4, ' ').collect();
                let [x, y, wide, part] = [x, rest[0], rest[1], rest[2]].map(n);
                let words = rest.get(3).unwrap_or(&"").to_string();
                let wish = Wish::Follow {
                    x,
                    y,
                    wide,
                    part,
                    words,
                };
                wishes.push((n(from), wish));
            }
            _ => panic!("{line}"),
        }
    }
    let rate = 60;
    let shape = size[0] as f64 / size[1] as f64;
    let window = [1600.0, 900.0];
    let path = camera::path(&moments, &wishes, shape, window, f64::from(rate), soft);
    #[allow(clippy::disallowed_types, reason = "ffmpeg has no window")]
    let ask = |program: &str, words: &[&str]| {
        let mut command = Command::new(program);
        command.args(["-v", "error"]).args(words);
        command.stdout(Stdio::piped()).spawn().unwrap()
    };
    let name = film.to_str().unwrap();
    let words = ["-show_entries", "stream=width", "-of", "csv=p=0", name];
    let asked = ask("ffprobe", &words).wait_with_output().unwrap();
    let wide = String::from_utf8(asked.stdout).unwrap();
    let wide: usize = wide.trim().trim_end_matches(',').parse().unwrap();
    let pixels = [wide, wide * 900 / 1600];
    let scale = wide as f64 / window[0];
    let words = [
        "-threads", "4", "-i", name, "-f", "rawvideo", "-pix_fmt", "rgb24", "-",
    ];
    let mut from = ask("ffmpeg", &words);
    let mut source = from.stdout.take().unwrap();
    let mut to = ffmpeg(Path::new(&given("_CUT")), "rgb24", size, rate, true);
    let mut into = to.stdin.take().unwrap();
    let notes: Vec<_> = notes
        .into_iter()
        .map(|(a, b, words)| {
            (
                a,
                b,
                letters(words, (size[0].min(size[1]) as f32 / 27.0).round()),
            )
        })
        .collect();
    let mut picture = vec![0u8; 3 * pixels[0] * pixels[1]];
    for (moment, view) in moments.iter().zip(&path) {
        source.read_exact(&mut picture).unwrap();
        let mut out = camera::cut(&picture, pixels, view.map(|n| n * scale), size);
        let zoom = size[0] as f64 / (view[2] - view[0]);
        if let Some((at, beam, presses)) = moment.hand {
            let at = [0, 1].map(|i| (at[i] - view[i]) * zoom);
            let unit = zoom.clamp(1.6, 3.0) * if presses { 0.9 } else { 1.0 };
            camera::hand(&mut out, at, beam, unit);
        }
        for (a, b, words) in &notes {
            let fade = ((moment.second - a).min(b - moment.second) / 0.4).clamp(0.0, 1.0);
            camera::note(&mut out, words, fade as f32);
        }
        into.write_all(&out).unwrap();
    }
    drop(into);
    drop(source);
    assert!(to.wait().unwrap().success());
    let _ = from.wait();
}

/// It stays inside the window, keeps its shape, and never jolts, also where the plan jumps.
#[test]
fn the_camera_never_jumps() {
    let moments: Vec<Moment> = (0..600)
        .map(|i| {
            let second = f64::from(i) / 60.0;
            // A pointer that appears somewhere else from one picture to the next.
            let x = if i < 400 { 200.0 } else { 1500.0 };
            let pointers = vec![([x, 850.0], "draws the head".to_string())];
            Moment {
                second,
                pointers,
                hand: None,
            }
        })
        .collect();
    let plan = [
        (
            0.0,
            Wish::See {
                x: 560.0,
                y: 150.0,
                wide: 480.0,
            },
        ),
        (
            3.0,
            Wish::See {
                x: 800.0,
                y: 450.0,
                wide: 1600.0,
            },
        ),
        (
            5.0,
            Wish::Follow {
                x: 800.0,
                y: 450.0,
                wide: 700.0,
                part: 1.0,
                words: "draws".into(),
            },
        ),
        (
            8.0,
            Wish::Follow {
                x: 800.0,
                y: 450.0,
                wide: 700.0,
                part: 1.0,
                words: "nobody".into(),
            },
        ),
    ];
    for shape in [16.0 / 9.0, 4.0 / 5.0] {
        let path = camera::path(&moments, &plan, shape, [1600.0, 900.0], 60.0, 0.35);
        let mut fastest: f64 = 0.0;
        for [a, b, c] in path.array_windows() {
            for i in 0..4 {
                let jolt = c[i] - 2.0 * b[i] + a[i];
                assert!(jolt.abs() < 4.0, "{jolt}");
                fastest = fastest.max((b[i] - a[i]).abs());
            }
            let [left, top, right, bottom] = *b;
            assert!(left > -1e-6 && top > -1e-6 && right < 1600.0 + 1e-6 && bottom < 900.0 + 1e-6);
            assert!(((right - left) / (bottom - top) - shape).abs() < 1e-9);
        }
        assert!(fastest > 5.0, "it does move");
        assert_eq!(path[599][2].round(), 1600.0);
    }
}

#[test]
fn a_cut_shows_the_place_it_was_asked_for() {
    let size = [64usize, 36];
    let shade = |x: usize, y: usize| [(x * 4) as u8, (y * 7) as u8, 90];
    let source: Vec<u8> = (0..36)
        .flat_map(|y| (0..64).flat_map(move |x| shade(x, y)))
        .collect();
    let same = camera::cut(&source, size, [0.0, 0.0, 64.0, 36.0], size);
    assert!(
        same.as_raw() == &source,
        "the whole of it is the same picture"
    );
    // Half as large, and moved by a half of a pixel of the result.
    let part = camera::cut(&source, size, [17.0, 8.0, 49.0, 26.0], [16, 9]);
    for (x, y, pixel) in part.enumerate_pixels() {
        let there = [17.5 + 2.0 * f64::from(x), 8.5 + 2.0 * f64::from(y)];
        assert!(
            (f64::from(pixel.0[0]) - 4.0 * there[0]).abs() <= 1.0,
            "{x} {y}"
        );
        assert!(
            (f64::from(pixel.0[1]) - 7.0 * there[1]).abs() <= 1.0,
            "{x} {y}"
        );
    }
}

/// The states of the files come again in their order, none before its second, and what was said then is said.
#[test]
fn a_record_is_played_again() {
    let top = std::env::temp_dir().join(format!("bonekit-record-{}", std::process::id()));
    let folder = top.join("pip");
    bonekit_core::make_folder(&folder, bonekit_core::Begin::Mascot).unwrap();
    std::fs::create_dir_all(top.join("go")).unwrap();
    let first = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    let second = first.replace("length = 1.8", "length = 1.9");
    let says = |kind: &str, about: Value| {
        let mut update = about;
        update["sessionUpdate"] = kind.into();
        json!({ "method": "session/update", "params": { "sessionId": "s", "update": update } })
    };
    // As it was in another folder, with other numbers for the questions.
    let place = json!([{ "path": "/then/pip/character.toml" }]);
    let edit = json!({ "toolCallId": "a", "title": "Edit", "kind": "edit", "locations": place, "status": "completed" });
    let words = json!({ "messageId": "m", "content": { "type": "text", "text": "Slower now." } });
    let lines = [
        json!({ "t": 0, "folder": "/then/pip" }),
        json!({ "t": 0, "to": { "id": 11, "method": "initialize" } }),
        json!({ "t": 0, "from": { "id": 11, "result": { "protocolVersion": 1, "agentCapabilities": {} } } }),
        json!({ "t": 0, "to": { "id": 12, "method": "session/new" } }),
        json!({ "t": 0, "from": { "id": 12, "result": { "sessionId": "s" } } }),
        json!({ "t": 1, "to": { "id": 13, "method": "session/prompt" } }),
        json!({ "t": 40, "file": "character.toml", "text": second }),
        json!({ "t": 40, "from": says("tool_call", edit) }),
        json!({ "t": 90, "from": says("agent_message_chunk", words) }),
        json!({ "t": 90, "from": { "id": 13, "result": { "stopReason": "end_turn" } } }),
    ];
    let lines = lines.map(|l| format!("{l}\n")).concat();
    std::fs::write(top.join("go/record.jsonl"), lines).unwrap();
    let clock = |second: &str| std::fs::write(top.join("go/clock"), format!("{second}\n")).unwrap();
    clock("39");
    let mut window = Window::open(Some(folder.clone()));
    let agents = programs(&folder, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(agents);
    window.run(3);
    window
        .harness
        .get_by_label("Say what should change")
        .click();
    window.run(2);
    window.harness.event(Event::Text("slower".into()));
    window.run(2);
    window.key(Key::Enter);
    window.press("Go on");
    window.harness.state_mut().set_agent_seconds(39);
    let there = |window: &Window, words: &str| {
        let all = window.harness.query_all_by_label_contains(words);
        all.count() > 0
    };
    let start = std::time::Instant::now();
    while !there(&window, "is at work, 39 s") {
        assert!(start.elapsed().as_secs() < 20, "it does not begin");
        window.run(1);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert!(window.text() == first, "the write has not come yet");
    clock("89");
    window.until(|app| app.document().unwrap().text == second);
    assert!(window.harness.state().agent_works());
    clock("90");
    window.until(|app| !app.agent_works());
    assert!(there(&window, "Slower now."));
    drop(window);
    let _ = std::fs::remove_dir_all(top);
}

/// The run passes as it did after each write, races to the next one, and is never ahead of it.
#[test]
fn only_the_waiting_races() {
    let plan = acts(
        "# a plan\n0 to 5 6\n1 press Make it\n\n2 touch Picture\n3 type 0.04\n4 write\n5 wheel -120\n6 game\n9 end",
    );
    let press = |label: &str, lets| Act::Press(label.into(), lets);
    let all: Vec<Act> = plan.iter().map(|p| p.1.clone()).collect();
    let typed = Act::Type(0.04);
    let first = [Act::To(pos2(5.0, 6.0)), press("Make it", true)];
    let last = [press("Picture", false), typed, Act::Write];
    let game = [Act::Wheel(-120.0), Act::Game, Act::End];
    assert_eq!(all, [&first[..], &last[..], &game[..]].concat());
    let known = [(1.0, 4.0), (4.0, 144.0), (8.0, 270.0), (10.0, 271.0)];
    assert_eq!(
        [0.0, 1.0, 11.0].map(|s| raced(&known, s)),
        [4.0, 4.0, 271.0]
    );
    assert!(
        (raced(&known, 5.0) - 145.0).abs() < 1e-9,
        "a second is a second"
    );
    let all: Vec<f64> = (0..1200)
        .map(|n| raced(&known, f64::from(n) / 100.0))
        .collect();
    assert!(all.array_windows().all(|[a, b]| a <= b));
    assert!((399..401).any(|n| all[n] > 143.9 && all[n] <= 144.0));
}

#[test]
fn letters_come_as_a_hand_writes_them() {
    let words = "Make this cat our mascot: same jacket.";
    let rests = rhythm(words, 0.05);
    assert!(rests.len() == words.chars().count() && rests.iter().all(|r| (0.03..0.26).contains(r)));
    assert_eq!(rests, rhythm(words, 0.05));
    let note =
        r#"{"t":1.5,"pointers":[[3,4,"draws the cap"]],"hand":[5,6,true,false],"shows":true}"#;
    let seen = moments(note);
    assert_eq!(
        seen[0].pointers,
        [([3.0, 4.0], "draws the cap".to_string())]
    );
    assert_eq!(seen[0].hand, Some(([5.0, 6.0], true, false)));
}

/// A part of the window from close is the same picture as the window itself, and a divided one its mean.
#[test]
fn a_part_from_close_is_that_of_the_window() {
    let folder = kit::copy_of("jalak", "close");
    let size = vec2(800.0, 600.0);
    let mut window = Window::sized(Some(folder.clone()), size, 2.0);
    window.run(2);
    let whole = window.harness.render().unwrap();
    let part = |from: Pos2, by: f32| {
        let size = [400, 300];
        let close = kit::close::Close::new(&window.state, size, 2.0);
        let part = egui::Rect::from_min_size(from, vec2(200.0, 150.0) * by);
        let mut out = vec![];
        let output = window.harness.output();
        close.paint(&window.harness.ctx, output, part, by, |l| out.extend(l));
        image::RgbaImage::from_raw(size[0], size[1], out).unwrap()
    };
    let near = part(pos2(300.0, 200.0), 1.0);
    let far = part(pos2(200.0, 100.0), 2.0);
    let (mut different, mut darkest, mut lightest) = (0, 255, 0);
    for (x, y, pixel) in near.enumerate_pixels() {
        let there = whole.get_pixel(600 + x, 400 + y);
        let off = (0..3).map(|i| pixel.0[i].abs_diff(there.0[i])).max();
        different += usize::from(off.unwrap() > 8);
        (darkest, lightest) = (darkest.min(there.0[1]), lightest.max(there.0[1]));
    }
    assert!(lightest - darkest > 100, "there is something to see");
    assert!(different < 120, "{different} pixels are others");
    let plain = far.get_pixel(200, 150).0;
    let four =
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(x, y)| whole.get_pixel(800 + x, 500 + y).0[1]);
    let (low, high) = (four.iter().min().unwrap(), four.iter().max().unwrap());
    assert!((low.saturating_sub(4)..=high.saturating_add(4)).contains(&plain[1]));
    drop(window);
    std::fs::remove_dir_all(folder.parent().unwrap()).unwrap();
}
