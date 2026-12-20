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
        type_in(&mut window, "Who is it?", &words);
        type_in(&mut window, "Name of the character", &name);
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

/// One film of a recorded run, see `replay` in examples/stand_in.rs for the form of the record.
struct Run {
    window: Window,
    into: std::process::ChildStdin,
    /// What the camera has to know, one line for each picture.
    notes: std::fs::File,
    rate: f64,
    frames: u32,
    hand: Option<Pos2>,
    /// Over a field for words.
    beam: bool,
    presses: bool,
}

impl Run {
    fn picture(&mut self) {
        self.window.run(1);
        let picture = self.window.harness.render().unwrap();
        self.into.write_all(&picture).unwrap();
        let app = self.window.harness.state();
        let pointers = app.agent_pointers().iter();
        let pointers: Vec<Value> = pointers
            .map(|(at, _, says)| json!([at.x, at.y, says]))
            .collect();
        let hand = self
            .hand
            .map(|h| json!([h.x, h.y, self.beam, self.presses]));
        let second = f64::from(self.frames) / self.rate;
        let note =
            json!({ "t": second, "pointers": pointers, "hand": hand, "shows": app.agent_shows() });
        writeln!(self.notes, "{note}").unwrap();
        self.frames += 1;
    }

    fn stay(&mut self, seconds: f64) {
        for _ in 0..(seconds * self.rate).round() as u32 {
            self.picture();
        }
    }

    /// The hand goes there softly, on a slight bow.
    fn go(&mut self, to: Pos2, seconds: f64) {
        let from = self.hand.unwrap_or(to);
        let count = (seconds * self.rate).round() as u32;
        let side = (to - from).rot90() * 0.08;
        for n in 1..=count {
            let t = n as f32 / count as f32;
            let soft = t * t * t * (t * (6.0 * t - 15.0) + 10.0);
            let at = from + (to - from) * soft + side * (4.0 * soft * (1.0 - soft));
            self.hand = Some(at);
            self.window.harness.hover_at(at);
            self.picture();
        }
    }

    fn press(&mut self, name: &str, seconds: f64) {
        self.beam = false;
        let to = self.window.harness.get_by_label(name).rect().center();
        self.go(to, seconds);
        self.stay(0.12);
        self.window.harness.drag_at(to);
        self.presses = true;
        self.stay(0.1);
        self.window.harness.event(Event::PointerButton {
            pos: to,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        self.presses = false;
    }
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
/// is the record, BONEKIT_FILM_PICTURES the pictures that went along, one in each line. BONEKIT_FILM_FASTER is how much
/// faster the waiting passes, BONEKIT_FILM_EACH for how many seconds each write is seen at least before the next one comes
/// and the editor hurries, BONEKIT_FILM_SCALE how many pixels a point of the window gets, and BONEKIT_FILM_PLAYS the
/// clips that the person looks at in the end, each with its seconds.
#[test]
#[ignore = "only paints, and needs ffmpeg and a record"]
fn films_a_recorded_run() {
    let given = |name: &str| std::env::var(format!("BONEKIT_FILM{name}")).ok();
    let film = PathBuf::from(given("").expect("the film to make"));
    let record = PathBuf::from(given("_RECORD").expect("the record"));
    let number = |name: &str, usual: f64| given(name).map_or(usual, |n| n.parse().unwrap());
    let (faster, each) = (number("_FASTER", 20.0), number("_EACH", 2.5));
    let scale = number("_SCALE", 2.0);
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
    let (words, about) = said.split_once("\n\n[").unwrap();
    let mascot = about.contains("a mascot");
    // The first states are those of the template, and come with the press.
    let begins = sent["t"].as_f64().unwrap();
    let writes: Vec<f64> = lines
        .iter()
        .filter(|l| l["file"].is_string())
        .map(|l| l["t"].as_f64().unwrap())
        .filter(|t| *t > begins)
        .collect();
    let end = lines.last().unwrap()["t"].as_f64().unwrap();

    let top = std::env::temp_dir().join(format!("bonekit-film-{}", std::process::id()));
    let home = top.join("my-page/characters");
    std::fs::create_dir_all(home.join("go")).unwrap();
    std::fs::copy(&record, home.join("go/record.jsonl")).unwrap();
    let size = vec2(1600.0, 900.0);
    let mut window = Window::sized(Some(home.clone()), size, scale as f32);
    let agents = programs(&home, &["codex-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(agents);
    window.harness.state_mut().show_agent(true);
    window.run(1);
    window.harness.state_mut().told_about_agent();
    window.harness.set_render_cursor(false);
    let blink = |style: &mut egui::Style| style.visuals.text_cursor.blink = true;
    window.harness.ctx.all_styles_mut(blink);
    window.run(3);
    if mascot {
        window.press("A mascot");
    }
    window.harness.get_by_label("Who is it?").click();
    window.run(30);
    let pixels = [size.x, size.y].map(|n| (n * scale as f32) as usize);
    let mut ffmpeg = ffmpeg(&film, "rgba", pixels, rate, false);
    let notes = std::fs::File::create(film.with_extension("notes")).unwrap();
    let mut run = Run {
        into: ffmpeg.stdin.take().unwrap(),
        window,
        notes,
        rate: f64::from(rate),
        frames: 0,
        hand: Some(pos2(560.0, 150.0)),
        beam: true,
        presses: false,
    };
    run.window.harness.hover_at(pos2(560.0, 150.0));
    run.stay(0.6);
    let mut due = f64::from(run.frames);
    for (letter, rest) in words.chars().zip(rhythm(words, 0.043)) {
        due += rest * run.rate;
        while f64::from(run.frames) < due {
            run.picture();
        }
        run.window.harness.event(Event::Text(letter.into()));
    }
    run.stay(0.5);
    let pictures = given("_PICTURES").unwrap_or_default();
    for (n, picture) in pictures.lines().enumerate() {
        drop_files(&mut run.window, &[Path::new(picture)]);
        let count = |run: &Run| {
            let all = run
                .window
                .harness
                .query_all_by_label_contains(", Picture, ");
            all.count()
        };
        while count(&run) <= n {
            run.window.run(1);
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        run.stay(0.18);
    }
    run.stay(0.3);
    std::fs::write(home.join("go/clock"), format!("{begins}\n")).unwrap();
    run.press("Make it", 0.75);
    let rests = pos2(1410.0, 826.0);
    let left = run.hand.unwrap();
    let (mut real, mut next, mut since, mut away) = (begins, 0, 0.0, 0);
    loop {
        // The hand goes out of the way and then rests.
        if away < 70 {
            away += 1;
            let t = away as f32 / 70.0;
            let at = left + (rests - left) * (t * t * (3.0 - 2.0 * t));
            run.hand = Some(at);
            run.window.harness.hover_at(at);
        }
        run.picture();
        since += 1.0 / run.rate;
        let shows = run.window.harness.state().agent_shows();
        // The moment after a write passes as it did, and the waiting for the next one faster.
        let quick = ((since - 0.4) / 0.3).clamp(0.0, 1.0);
        let mut new = real + (1.0 + (faster - 1.0) * quick) / run.rate;
        // Never past a write before the last one was in view for long enough, or is shown to its end.
        if let Some(write) = writes.get(next).filter(|w| **w <= new) {
            if since >= each || !shows && since > 0.5 {
                new = *write;
                next += writes[next..]
                    .iter()
                    .take_while(|w| **w < write + 0.5)
                    .count();
                since = 0.0;
            } else {
                new = real.max(write - 0.002);
            }
        }
        real = new.min(end);
        std::fs::write(home.join("go/clock.new"), format!("{real}\n")).unwrap();
        std::fs::rename(home.join("go/clock.new"), home.join("go/clock")).unwrap();
        let seconds = (real - begins) as u64;
        run.window.harness.state_mut().set_agent_seconds(seconds);
        if real >= end && !shows && !run.window.harness.state().agent_works() {
            break;
        }
    }
    let worked = f64::from(run.frames) / run.rate;
    run.stay(0.9);
    for play in given("_PLAYS").unwrap_or_default().split_whitespace() {
        let (clip, seconds) = play.split_once('=').unwrap();
        run.press(clip, 0.55);
        run.stay(seconds.parse().unwrap());
    }
    println!(
        "{} pictures, the agent had finished at {worked:.1} s",
        run.frames
    );
    println!(
        "{} states of files after the first, {:.0} s",
        writes.len(),
        end - begins
    );
    for label in ["Moves", "Say what should change"] {
        let some = run.window.harness.query_all_by_label_contains(label).next();
        println!("{label}: {:?}", some.map(|n| n.rect()));
    }
    let kept = ["drawing.svg", "character.toml"].map(|f| {
        let state = |l: &&Value| l["file"] == f;
        let last = lines.iter().rev().find(state).unwrap()["text"].as_str();
        std::fs::read_to_string(home.join(&name).join(f)).unwrap() == last.unwrap()
    });
    drop(run);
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
    bonekit_core::make_folder(&folder, true).unwrap();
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
