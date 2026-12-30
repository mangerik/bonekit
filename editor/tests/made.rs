//! Something new that an agent makes: nobody has asked for the small figure on which it builds, so nobody sees it.

mod kit;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonekit_editor::App;
use eframe::egui::{Event, Key, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::own;
use kit::{Window, drop_files, own_folder, programs, root};

/// Where the characters of a test lie.
fn home(test: &str) -> PathBuf {
    let home = own_folder(test).join("characters");
    std::fs::create_dir_all(&home).unwrap();
    home
}

fn open(at: &Path, folder: &Path) -> Window {
    let mut window = Window::open(Some(at.into()));
    let agents = programs(folder, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(agents);
    window.harness.state_mut().show_agent(true);
    window.run(3);
    window.settle();
    window
}

fn there(window: &Window, label: &str) -> bool {
    window.harness.query_all_by_label(label).next().is_some()
}

/// What is written in the window, also where nothing can be pressed.
fn written(window: &Window, begin: &str) -> bool {
    window.harness.output().shapes.iter().any(
        |s| matches!(&s.shape, eframe::egui::Shape::Text(t) if t.galley.text().starts_with(begin)),
    )
}

#[track_caller]
fn wait(window: &mut Window, done: impl Fn(&Window) -> bool) {
    let start = Instant::now();
    while !done(window) {
        assert!(start.elapsed() < Duration::from_secs(30), "it never came");
        std::thread::sleep(Duration::from_millis(5));
        window.run(1);
    }
}

fn type_in(window: &mut Window, field: &str, text: &str) {
    window.harness.get_by_label(field).click();
    window.run(2);
    window.harness.event(Event::Text(text.into()));
    window.run(2);
}

/// Asks for something of this kind on the start screen.
fn make(window: &mut Window, kind: &str, wish: &str, name: &str) {
    window.harness.get_by_label("What should it be?").click();
    window.run(3);
    match kind {
        "Game character" => {}
        "UI component" => {
            window.press("All 19");
            window.press("Make your own");
            window.run(3);
        }
        kind => window.press(kind),
    }
    window.run(2);
    type_in(window, "What should it be?", wish);
    type_in(window, "Its name", name);
    window.press("Make it");
    if there(window, "Go on") {
        window.press("Go on");
    }
    wait(window, |w| w.harness.state().document().is_some());
    window.settle();
}

/// Tells the stand-in what to do next, which works at the word "Grow".
fn order(folder: &Path, n: usize, what: &str) {
    let place = folder.parent().unwrap().join("go");
    std::fs::create_dir_all(&place).unwrap();
    std::fs::write(place.join(n.to_string()), format!("{what}\n")).unwrap();
}

/// Lets the agent write these two files.
fn writes(folder: &Path, n: usize, data: &str, drawing: &str) {
    let place = folder.parent().unwrap().join(format!("state {n}"));
    std::fs::create_dir_all(&place).unwrap();
    std::fs::write(place.join("character.toml"), data).unwrap();
    std::fs::write(place.join("drawing.svg"), drawing).unwrap();
    order(folder, n, &format!("write {}", place.display()));
}

fn files(folder: &Path) -> [String; 2] {
    ["character.toml", "drawing.svg"].map(|f| std::fs::read_to_string(folder.join(f)).unwrap())
}

/// Points on the stage of this colour. The sheet, the blue line and the pointers are none of those that are asked for.
fn points(window: &mut Window, is: impl Fn([i32; 3]) -> bool) -> usize {
    let picture = window.harness.render().unwrap();
    let buttons = ["Try again", "Keep it as it is"].map(|b| window.harness.query_by_label(b));
    let buttons = buttons.map(|b| b.map(|b| b.rect().expand(3.0)));
    let all = picture.enumerate_pixels();
    let all = all.filter(|(x, y, _)| (330..1050).contains(x) && (155..530).contains(y));
    let free = |x: u32, y: u32| {
        let at = pos2(x as f32, y as f32);
        !buttons.iter().flatten().any(|b| b.contains(at))
    };
    all.filter(|(x, y, _)| free(*x, *y))
        .filter(|(_, _, c)| is([0, 1, 2].map(|i| i32::from(c.0[i]))))
        .count()
}

/// Skin, wood and the rest of what the samples are made of. The empty stage is cold.
fn warm([r, _, b]: [i32; 3]) -> bool {
    r > b + 30
}

fn green([r, g, b]: [i32; 3]) -> bool {
    g > r + 60 && g > b + 60
}

fn gone(home: &Path) {
    // An agent that still ends may hold its folder on Windows.
    let _ = own::remove(home.parent().unwrap());
}

fn works(app: &App) -> bool {
    app.agent_works()
}

const KINDS: [(&str, &str, &str); 3] = [
    ("Game character", "game", "Grow a small owl courier"),
    ("Mascot", "mascot", "Grow a shiny blob bot"),
    ("UI component", "ui", "Grow a switch with a moon"),
];

/// One part in another colour, with everything on it.
fn repainted(kind: &str, drawing: &str) -> String {
    let all = match kind {
        "game" => vec!["fill=\"#4C2A66\""],
        "mascot" => vec![
            "fill=\"#F2B33C\"",
            "fill=\"#C9602B\" opacity=\".75\"",
            "stroke=\"#FFE39A\"",
        ],
        _ => vec!["class=\"on\""],
    };
    all.into_iter().fold(drawing.to_string(), |drawing, from| {
        assert!(drawing.contains(from), "{kind}: no {from}");
        let what = if from.starts_with("stroke") {
            "stroke"
        } else {
            "fill"
        };
        drawing.replacen(from, &format!("{what}=\"#00FF40\""), 1)
    })
}

/// From the first moment to the end, for each kind: empty, then what was written and nothing else, then the whole file.
fn grows(at: usize) {
    let (label, kind, wish) = KINDS[at];
    let home = home(&format!("made-{kind}"));
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, label, wish, "new-one");
    wait(&mut window, |w| works(w.harness.state()));
    window.run(40);
    assert!(written(&window, "Making new-one"));
    assert!(written(&window, "Nothing to play yet") && written(&window, "No parts yet."));
    assert_eq!(points(&mut window, warm), 0, "{kind}: the sample is seen");
    for clip in ["idle", "walk", "wave", "hover"] {
        assert!(!there(&window, clip), "{kind}: {clip} is of the sample");
    }
    // Its line moves, so that nobody takes it for something that hangs.
    let blue = |c: [i32; 3]| c[2] > c[0] + 60;
    let line = points(&mut window, blue);
    assert!(line > 200, "{line}");
    window.picture(&format!("made-{kind}-1-empty"));
    window.harness.set_size(bonekit_editor::LEAST);
    window.run(10);
    window.picture(&format!("made-{kind}-1-empty-least"));
    window.harness.set_size(vec2(1440.0, 900.0));
    window.run(10);
    // It can go out of view and come back.
    let [data, drawing] = files(&folder);
    let new = repainted(kind, &drawing);
    writes(&folder, 1, &data, &new);
    wait(&mut window, |w| {
        w.harness.state().document().unwrap().drawing == new
    });
    wait(&mut window, |w| w.harness.state().agent_shows());
    window.run(30);
    window.picture(&format!("made-{kind}-2-line"));
    wait(&mut window, |w| !w.harness.state().agent_shows());
    window.run(120);
    window.picture(&format!("made-{kind}-2-part"));
    assert!(points(&mut window, green) > 100, "{kind}: it was written");
    assert_eq!(points(&mut window, warm), 0, "{kind}: the rest is not");
    assert!(!written(&window, "Making new-one"));
    // Now it is done, and what is in the files is what is seen.
    order(&folder, 2, "end");
    wait(&mut window, |w| !works(w.harness.state()));
    window.run(5);
    window.settle();
    window.run(5);
    window.picture(&format!("made-{kind}-3-done"));
    // What is under the lit half of a switch, or the rest of the figure.
    let rest = |c: [i32; 3]| warm(c) || c == [0x85, 0x8A, 0x94];
    let rest = points(&mut window, rest);
    assert!(rest > 500, "{kind}: all of the file");
    assert!(!written(&window, "Nothing to play yet") && !there(&window, "Try again"));
    assert_eq!(there(&window, "The drawing, to try it"), kind == "ui");
    drop(window);
    // Nor is anything of it hidden the next time.
    let mut window = open(&folder, &folder);
    assert!(!written(&window, "Nothing") && !there(&window, "Try again"));
    assert_eq!(points(&mut window, green) > 100, kind != "ui");
    gone(&home);
}

#[test]
fn a_new_character_is_seen_as_it_is_written() {
    grows(0);
}

#[test]
fn a_new_mascot_is_seen_as_it_is_written() {
    grows(1);
}

#[test]
fn a_new_component_is_seen_as_it_is_written() {
    grows(2);
}

/// However it ends, there is a line about it and a way on.
/// Agents write the drawing a minute before character.toml. What is drawn is seen meanwhile, and only once.
#[test]
fn the_drawing_is_seen_before_it_can_move() {
    let home = home("made-sketch");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "Grow a green lamp", "new-one");
    wait(&mut window, |w| works(w.harness.state()));
    let new = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 800">
<g id="post"><rect x="370" y="380" width="60" height="320" fill="#00C040"/></g>
<g id="shade"><path d="M300 400 L340 260 L460 260 L500 400 Z" fill="#00FF40"/></g>
</svg>
"##;
    let place = folder.parent().unwrap().parent().unwrap();
    std::fs::write(place.join("new.svg"), new).unwrap();
    order(
        &folder,
        1,
        &format!("draw {}", place.join("new.svg").display()),
    );
    wait(&mut window, |w| w.harness.state().agent_shows());
    assert!(
        !window
            .harness
            .state()
            .document()
            .unwrap()
            .problems
            .is_empty()
    );
    window.run(30);
    window.picture("made-sketch-1-line");
    wait(&mut window, |w| !w.harness.state().agent_shows());
    window.run(30);
    window.picture("made-sketch-2-drawing");
    assert!(points(&mut window, green) > 2000, "what is drawn is seen");
    assert_eq!(points(&mut window, warm), 0, "and nothing of the sample");
    assert!(written(&window, "Nothing to play yet") && written(&window, "The bones come next."));
    // Now it gets its bones and a move.
    let data = r#"[character]
kind = "mascot"
origin = [400, 700]
shadow = [90, 12]

[bones]
root = ["", [400, 700]]
post = ["root", [400, 700]]
shade = ["post", [400, 390]]

[parts]
post = { bone = "post" }
shade = { bone = "shade" }

[clip.nod]
length = 2.0
shade = [[0, 0], [1, 8], [2, 0]]
"#;
    writes(&folder, 2, data, new);
    wait(&mut window, |w| there(w, "nod"));
    window.picture("made-sketch-3-bones");
    assert!(
        points(&mut window, green) > 2000,
        "it is not drawn once more"
    );
    order(&folder, 3, "end");
    wait(&mut window, |w| !works(w.harness.state()));
    window.run(5);
    assert!(points(&mut window, green) > 2000 && !there(&window, "Try again"));
    gone(&home);
}

#[test]
fn says_when_nothing_came_and_tries_again() {
    for (wish, says) in [
        ("die now", "Claude Code could not go on. The chat says why."),
        ("hello", "Claude Code has ended before anything was drawn."),
        ("wait", "Claude Code has ended before anything was drawn."),
    ] {
        let name = wish.split(' ').next().unwrap();
        let home = home(&format!("made-not-{name}"));
        let folder = home.join("new-one");
        let mut window = open(&home, &folder);
        make(&mut window, "Mascot", wish, "new-one");
        if wish == "wait" {
            wait(&mut window, |w| there(w, "Stop"));
            window.press("Stop");
        }
        wait(&mut window, |w| there(w, "Try again"));
        window.run(3);
        window.picture(&format!("made-not-{name}"));
        assert!(written(&window, "Nothing is drawn yet"), "{wish}");
        assert!(written(&window, says), "{wish}");
        assert!(!there(&window, "Keep it as it is"));
        assert_eq!(points(&mut window, warm), 0);
        // Closed and opened, it says so as well, and the start screen shows no figure either.
        drop(window);
        let mut window = open(&home, &folder);
        assert!(there(&window, "new-one") || written(&window, "new-one"));
        window.picture(&format!("made-not-{name}-start"));
        drop(window);
        let mut window = open(&folder, &folder);
        assert!(there(&window, "Try again") && written(&window, "Nothing is drawn yet"));
        assert_eq!(points(&mut window, warm), 0);
        // The same words go out again.
        let count = |folder: &Path| {
            let heard = folder.parent().unwrap().join("heard.jsonl");
            let heard = std::fs::read_to_string(heard).unwrap_or_default();
            heard.matches("\"session/prompt\"").count()
        };
        let before = count(&folder);
        window.press("Try again");
        if there(&window, "Go on") {
            window.press("Go on");
        }
        wait(&mut window, |_| count(&folder) > before);
        let heard = std::fs::read_to_string(home.join("heard.jsonl")).unwrap();
        let last = heard.lines().rfind(|l| l.contains("session/prompt"));
        assert!(last.unwrap().contains(wish), "{last:?}");
        drop(window);
        gone(&home);
    }
}

/// A turn may begin and end between two pictures of the window, on a slow computer.
#[test]
fn a_turn_that_nobody_saw_counts_too() {
    let home = home("made-quick");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "hello", "new-one");
    wait(&mut window, |w| there(w, "Try again"));
    let [data, drawing] = files(&folder);
    writes(&folder, 1, &data, &repainted("mascot", &drawing));
    order(&folder, 2, "end");
    type_in(&mut window, "Say what should change", "Grow");
    // Letting go of the key would be one more picture at once.
    window.harness.event(Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Default::default(),
    });
    for _ in 0..4 {
        window.run(1);
        std::thread::sleep(Duration::from_millis(700));
    }
    wait(&mut window, |w| {
        !there(w, "Try again") && written(w, "idle")
    });
    drop(window);
    gone(&home);
}

/// The window is closed in the middle: what was written is there again, and nothing of the sample.
#[test]
fn half_of_it_stays_half_when_the_window_was_closed() {
    let home = home("made-half");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "Grow a shiny blob bot", "new-one");
    let [data, drawing] = files(&folder);
    let new = repainted("mascot", &drawing);
    writes(&folder, 1, &data, &new);
    wait(&mut window, |w| {
        w.harness.state().document().unwrap().drawing == new
    });
    drop(window);
    let mut window = open(&folder, &folder);
    window.run(5);
    window.picture("made-half");
    assert!(written(&window, "It is not finished"));
    assert!(points(&mut window, green) > 100);
    assert_eq!(points(&mut window, warm), 0);
    // It can also be good as it is, and then it is what the files say.
    window.press("Keep it as it is");
    window.settle();
    window.run(5);
    assert!(!there(&window, "Try again") && points(&mut window, warm) > 500);
    gone(&home);
}

/// Taking everything back does not bring the sample.
#[test]
fn taken_back_there_is_nothing_again() {
    let home = home("made-back");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "Grow a shiny blob bot", "new-one");
    let [data, drawing] = files(&folder);
    let new = repainted("mascot", &drawing);
    writes(&folder, 1, &data, &new);
    order(&folder, 2, "end");
    wait(&mut window, |w| there(w, "Take back"));
    wait(&mut window, |w| written(w, "idle"));
    window.settle();
    window.run(5);
    window.picture("made-back-before");
    assert!(points(&mut window, warm) > 500);
    window.press("Take back");
    window.settle();
    window.run(5);
    window.picture("made-back");
    assert_eq!(files(&folder)[1], drawing);
    assert!(written(&window, "What was made is taken back."));
    assert!(there(&window, "Try again") && points(&mut window, warm) == 0);
    window.press("Bring it back");
    wait(&mut window, |w| written(w, "idle"));
    assert!(!there(&window, "Try again"));
    gone(&home);
}

/// What a person opens on purpose is shown, although it is the same small figure.
#[test]
fn a_sample_that_was_opened_is_shown() {
    let home = home("made-sample");
    let folder = home.join("sample");
    std::fs::create_dir_all(&folder).unwrap();
    for file in ["character.toml", "drawing.svg"] {
        let from = root().join("characters/_mascot").join(file);
        std::fs::copy(from, folder.join(file)).unwrap();
    }
    let mut window = open(&folder, &folder);
    assert!(points(&mut window, warm) > 500);
    assert!(!written(&window, "Nothing is drawn yet") && there(&window, "wave"));
    gone(&home);
}

/// A mascot after a picture begins as this picture, which the person knows: it can be kept without the agent.
#[test]
fn a_picture_can_be_kept_when_the_agent_does_nothing() {
    let home = home("made-picture");
    let folder = home.join("ball");
    let mut window = open(&home, &folder);
    let ball = home.parent().unwrap().join("ball.png");
    image::RgbImage::from_fn(300, 300, |x, y| {
        let from = (f64::from(x) - 150.0).hypot(f64::from(y) - 150.0);
        image::Rgb(match () {
            () if from < 90.0 => [220, 120, 40],
            () if from < 104.0 => [40, 20, 20],
            () => [250, 250, 250],
        })
    })
    .save(&ball)
    .unwrap();
    drop_files(&mut window, &[&ball]);
    wait(&mut window, |w| there_with(w, "ball.png, Picture"));
    make(&mut window, "Mascot", "hello", "ball");
    wait(&mut window, |w| there(w, "Try again"));
    window.run(3);
    window.picture("made-picture");
    assert_eq!(points(&mut window, warm), 0);
    window.press("Keep it as it is");
    window.settle();
    window.run(5);
    window.picture("made-picture-kept");
    assert!(points(&mut window, warm) > 500);
    gone(&home);
}

fn there_with(window: &Window, begin: &str) -> bool {
    let mut all = window
        .harness
        .query_all_by(|n| n.label().is_some_and(|l| l.starts_with(begin)));
    all.next().is_some()
}
