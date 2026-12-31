//! Something new that an agent makes: nobody has asked for the small figure on which it builds, so nobody sees it.

mod kit;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonekit_editor::App;
use eframe::egui::{Event, Key, Modifiers, Rect, ViewportEvent, ViewportId, pos2, vec2};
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

/// What fits none of the samples: other groups, so that the old character.toml is wrong until it is written too.
const LAMP: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 800 800">
<g id="post"><rect x="370" y="380" width="60" height="320" fill="#00C040"/></g>
<g id="shade"><path d="M300 400 L340 260 L460 260 L500 400 Z" fill="#00FF40"/></g>
</svg>
"##;

const LAMP_DATA: &str = r#"[character]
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

/// Agents write the drawing a minute before character.toml. What is drawn is seen meanwhile, and only once.
#[test]
fn the_drawing_is_seen_before_it_can_move() {
    let home = home("made-sketch");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "Grow a green lamp", "new-one");
    wait(&mut window, |w| works(w.harness.state()));
    let new = LAMP;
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
    let data = LAMP_DATA;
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

/// However it ends, there is a line about it and a way on.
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

/// Lets the agent write this drawing alone.
fn draws(folder: &Path, n: usize, drawing: &str) {
    let file = folder.parent().unwrap().join(format!("new {n}.svg"));
    std::fs::write(&file, drawing).unwrap();
    order(folder, n, &format!("draw {}", file.display()));
}

fn drawn(window: &Window, drawing: &str) -> bool {
    let document = window.harness.state().document().unwrap();
    document.drawing == drawing && document.current()
}

/// Closed while the drawing and character.toml do not fit together, which is how most of the time passes: what is there
/// is seen, there is a way on, and whoever keeps it never sees the sample.
fn closed_in_the_middle(at: usize) {
    for ends in ENDS {
        closed_so(at, ends);
    }
}

/// The editor ends without a word, or the person closes it and says so when it asks.
const ENDS: [&str; 2] = ["crash", "close"];

fn ends(mut window: Window, how: &str) {
    if how == "close" {
        let input = window.harness.input_mut();
        let events = &mut input.viewports.entry(ViewportId::ROOT).or_default().events;
        events.push(ViewportEvent::Close);
        window.run(3);
        window.press("Stop it");
        window.run(3);
        eframe::App::on_exit(window.harness.state_mut());
    }
}

fn closed_so(at: usize, how: &str) {
    let (label, kind, wish) = KINDS[at];
    let home = home(&format!("made-closed-{kind}-{how}"));
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, label, wish, "new-one");
    let sample = files(&folder);
    draws(&folder, 1, LAMP);
    wait(&mut window, |w| drawn(w, LAMP));
    ends(window, how);
    let seen = |window: &mut Window, when: &str| {
        window.run(60);
        window.picture(&format!("made-closed-{kind}-{when}"));
        // A small red sign stands at what is wrong.
        assert!(points(window, warm) < 100, "{kind}, {when}: the sample");
        // Of a control nobody knows yet which part is seen when.
        let green = points(window, green);
        assert!(kind == "ui" || green > 2000, "{kind}, {when}: {green}");
    };
    let mut window = open(&folder, &folder);
    seen(&mut window, "1-again");
    assert!(written(&window, "It is not finished"), "{kind}");
    assert!(there(&window, "Try again"), "{kind}");
    // In the smallest window both have their place too.
    let usual = window.harness.ctx.content_rect().size();
    window.harness.set_size(bonekit_editor::LEAST);
    window.run(60);
    window.picture(&format!("made-closed-{kind}-least"));
    let buttons = ["Try again", "Keep it as it is"];
    let [again, keep] = buttons.map(|b| window.harness.get_by_label(b).rect());
    let least = Rect::from_min_size(pos2(0.0, 0.0), bonekit_editor::LEAST);
    assert!(least.contains_rect(again) && least.contains_rect(keep) && !again.intersects(keep));
    // Neither touches what is drawn.
    let picture = window.harness.render().unwrap();
    let across = again.left() as u32..keep.right() as u32;
    let first = (again.top() as u32 - 60..picture.height()).find(|y| {
        let mut row = across.clone().map(|x| picture.get_pixel(x, *y).0);
        row.any(|c| green([0, 1, 2].map(|i| i32::from(c[i]))))
    });
    // A control shows nothing yet.
    assert!(
        kind == "ui" || first.is_some_and(|y| again.bottom() + 3.0 < y as f32),
        "{kind}: {again} {first:?}"
    );
    window.harness.set_size(usual);
    window.run(10);
    window.press("Keep it as it is");
    seen(&mut window, "2-kept");
    assert!(!there(&window, "Try again") && !there(&window, "Keep it as it is"));
    // What is wrong stands behind its count, and not over what was kept.
    let count = window.harness.state().document().unwrap().problems.len();
    assert!(!written(&window, "character.toml:"));
    window.press(&format!("{count} mistakes"));
    assert!(written(&window, "character.toml:"));
    window.press("Close");
    assert!(!written(&window, "character.toml:"));
    drop(window);
    let mut window = open(&folder, &folder);
    seen(&mut window, "3-kept-again");
    assert!(!there(&window, "Try again"), "{kind}: it was kept");
    // Somebody makes it fit. Then it is what the files say, also the next time.
    let whole = match kind {
        "ui" => [sample[0].clone(), repainted(kind, &sample[1])],
        _ => [LAMP_DATA.to_string(), LAMP.to_string()],
    };
    std::fs::write(folder.join("drawing.svg"), &whole[1]).unwrap();
    std::fs::write(folder.join("character.toml"), &whole[0]).unwrap();
    wait(&mut window, |w| {
        !written(w, "Nothing to play yet") && drawn(w, &whole[1])
    });
    drop(window);
    let window = open(&folder, &folder);
    assert!(!written(&window, "Nothing") && !there(&window, "Try again"));
    gone(&home);
}

#[test]
fn a_character_closed_in_the_middle_can_go_on() {
    closed_in_the_middle(0);
}

#[test]
fn a_mascot_closed_in_the_middle_can_go_on() {
    closed_in_the_middle(1);
}

#[test]
fn a_component_closed_in_the_middle_can_go_on() {
    closed_in_the_middle(2);
}

/// The fourth kind has no sample, but a drawing of the person. After a crash that comes back as it was, what the agent had
/// drawn is one step away, and the file stays until somebody saves. Whoever closed it keeps both, as the question says.
#[test]
fn an_own_drawing_closed_in_the_middle_is_as_it_was_drawn() {
    for how in ENDS {
        own_drawing_closed_so(how);
    }
}

fn own_drawing_closed_so(how: &str) {
    let home = home(&format!("made-closed-own-{how}"));
    let folder = home.join("lamp");
    std::fs::create_dir_all(&folder).unwrap();
    let shade = LAMP.lines().position(|l| l.contains("shade")).unwrap();
    let lines = LAMP.lines().enumerate().filter(|(i, _)| *i != shade);
    let post: String = lines.map(|(_, l)| format!("{l}\n")).collect();
    std::fs::write(folder.join("drawing.svg"), &post).unwrap();
    let mut window = open(&folder, &folder);
    window.press("Chat");
    type_in(&mut window, "Say what should change", "Grow a shade");
    window.key(Key::Enter);
    if there(&window, "Go on") {
        window.press("Go on");
    }
    wait(&mut window, |w| works(w.harness.state()));
    draws(&folder, 1, LAMP);
    // It works in the files, and the window takes them as its own when it is done.
    wait(&mut window, |w| {
        std::fs::read_to_string(folder.join("drawing.svg")).unwrap() == LAMP && there(w, "shade")
    });
    ends(window, how);
    let mut window = open(&folder, &folder);
    window.run(60);
    window.picture(&format!("made-closed-own-{how}"));
    let drawing = |w: &Window| w.harness.state().document().unwrap().drawing.clone();
    let crash = how == "crash";
    assert_eq!(drawing(&window), if crash { &*post } else { LAMP });
    let says = written(&window, "The editor closed while the AI was at work.");
    assert_eq!(says, crash);
    assert!(!written(&window, "It is not finished") && !there(&window, "Try again"));
    assert!(there(&window, "Say what should change"));
    let on_disk = std::fs::read_to_string(folder.join("drawing.svg")).unwrap();
    assert_eq!(on_disk, LAMP);
    if crash {
        window.command(Modifiers::COMMAND, Key::Z);
        assert_eq!(drawing(&window), LAMP);
    }
    drop(window);
    gone(&home);
}

/// The same without closing: the agent ends with a drawing that nothing fits.
#[test]
fn what_is_kept_is_not_the_sample() {
    let home = home("made-keep");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "Grow a green lamp", "new-one");
    draws(&folder, 1, LAMP);
    order(&folder, 2, "end");
    wait(&mut window, |w| there(w, "Keep it as it is"));
    window.press("Keep it as it is");
    window.run(60);
    assert!(
        points(&mut window, warm) < 100,
        "only the sign at what is wrong"
    );
    assert!(points(&mut window, green) > 2000);
    // The agent is asked in the chat, and makes it fit.
    writes(&folder, 1, LAMP_DATA, LAMP);
    type_in(&mut window, "Say what should change", "Grow");
    window.key(Key::Enter);
    wait(&mut window, |w| {
        there(w, "nod") && !works(w.harness.state()) && !w.harness.state().agent_shows()
    });
    window.run(10);
    window.picture("made-keep-fits");
    assert!(!there(&window, "Try again") && points(&mut window, green) > 2000);
    gone(&home);
}

/// A colour of the sample first, and then a whole new drawing.
#[test]
fn a_new_drawing_is_seen_after_a_small_change_too() {
    let home = home("made-twice");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "Grow a green lamp", "new-one");
    let new = repainted("mascot", &files(&folder)[1]);
    draws(&folder, 1, &new);
    wait(&mut window, |w| drawn(w, &new));
    window.settle();
    draws(&folder, 2, LAMP);
    wait(&mut window, |w| drawn(w, LAMP));
    wait(&mut window, |w| written(w, "The bones come next."));
    drop(window);
    gone(&home);
}

/// The keys go through the moves that the list shows, and to none of the sample.
#[test]
fn the_keys_find_no_move_of_the_sample() {
    let home = home("made-keys");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "Grow a waving lamp", "new-one");
    let [data, drawing] = files(&folder);
    let new = data.replacen(
        "[clip.cheer]\nlength = 1.6",
        "[clip.cheer]\nlength = 1.7",
        1,
    );
    assert_ne!(new, data);
    writes(&folder, 1, &new, &repainted("mascot", &drawing));
    wait(&mut window, |w| there(w, "cheer"));
    window.run(60);
    for key in [Key::ArrowUp, Key::ArrowDown, Key::ArrowDown] {
        window.key(key);
        window.run(3);
        assert!(!written(&window, "Nothing to play yet"), "{key:?}");
    }
    drop(window);
    gone(&home);
}

/// A flash that the agent has drawn is seen with its move, before the agent is done.
#[test]
fn an_effect_is_seen_with_its_move() {
    let home = home("made-effect");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "Grow a flash", "new-one");
    let [data, drawing] = files(&folder);
    let data = data.replacen(
        "[clip.cheer]\nlength = 1.6",
        "[clip.cheer]\nlength = 1.7",
        1,
    ) + "\n[effects]\nflash = { frames = [\"flash1\"], clips = [\"cheer\"], at = [400, 400], step = 0.5, loop = true }\n";
    let flash = "<g id=\"flash1\"><rect x=\"300\" y=\"300\" width=\"200\" height=\"200\" fill=\"#00FF40\"/></g></svg>";
    let drawing = drawing.replacen("</svg>", flash, 1);
    writes(&folder, 1, &data, &drawing);
    wait(&mut window, |w| there(w, "cheer"));
    window.run(60);
    window.picture("made-effect");
    let problems = &window.harness.state().document().unwrap().problems;
    assert!(problems.is_empty(), "{problems:?}");
    assert!(points(&mut window, green) > 1000);
    drop(window);
    gone(&home);
}

/// The words stay readable when the light sheet is pulled away from under them.
#[test]
fn the_words_have_a_light_ground_everywhere() {
    let home = home("made-moved");
    let folder = home.join("new-one");
    let mut window = open(&home, &folder);
    make(&mut window, "Mascot", "hello", "new-one");
    wait(&mut window, |w| there(w, "Try again"));
    let (from, to) = (pos2(500.0, 250.0), pos2(500.0, 900.0));
    window.harness.drag_at(from);
    window.run(2);
    window.harness.hover_at(to);
    window.run(2);
    window.harness.drop_at(to);
    window.run(10);
    window.picture("made-moved");
    let said = window
        .harness
        .output()
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            eframe::egui::Shape::Text(t) if t.galley.text() == "Nothing is drawn yet" => {
                Some(t.visual_bounding_rect())
            }
            _ => None,
        });
    let said = said.expect("it is said").expand(3.0);
    let picture = window.harness.render().unwrap();
    let light = picture.enumerate_pixels().filter(|(x, y, c)| {
        said.contains(pos2(*x as f32, *y as f32)) && c.0[..3].iter().all(|n| *n > 180)
    });
    let part = light.count() as f32 / said.area();
    assert!(part > 0.5, "{part}");
    gone(&home);
}

/// The pictures that went along go along again, also after the window was closed.
#[test]
fn tries_again_with_the_same_pictures() {
    let home = home("made-pictures");
    let folder = home.join("ball");
    let mut window = open(&home, &folder);
    let files = ["first.png", "second.png"].map(|n| home.parent().unwrap().join(n));
    for (file, shade) in files.iter().zip([90, 200]) {
        let all = image::RgbImage::from_pixel(60, 60, image::Rgb([shade, 40, 40]));
        all.save(file).unwrap();
        drop_files(&mut window, &[file]);
    }
    wait(&mut window, |w| {
        there_with(w, "first.png, Picture") && there_with(w, "second.png, Picture")
    });
    make(&mut window, "Game character", "hello", "ball");
    wait(&mut window, |w| there(w, "Try again"));
    let sent = || -> Vec<usize> {
        let heard = std::fs::read_to_string(home.join("heard.jsonl")).unwrap();
        let all = heard.lines().filter(|l| l.contains("session/prompt"));
        all.map(|l| l.matches("\"type\":\"image\"").count())
            .collect()
    };
    assert_eq!(sent(), [2]);
    drop(window);
    let mut window = open(&folder, &folder);
    window.press("Try again");
    if there(&window, "Go on") {
        window.press("Go on");
    }
    wait(&mut window, |_| sent().len() == 2);
    assert_eq!(sent(), [2, 2]);
    // The same ones in the same order.
    let heard = std::fs::read_to_string(home.join("heard.jsonl")).unwrap();
    let prompts = heard.lines().filter(|l| l.contains("session/prompt"));
    let pictures = |line: &str| -> Vec<serde_json::Value> {
        let all: serde_json::Value = serde_json::from_str(line).unwrap();
        let blocks = all["params"]["prompt"].as_array().unwrap().clone();
        blocks
            .into_iter()
            .filter(|b| b["type"] == "image")
            .collect()
    };
    let [first, second] = &prompts.map(pictures).collect::<Vec<_>>()[..] else {
        panic!("two messages")
    };
    assert!(first == second && first[0] != first[1]);
    // One that cannot be read any more is missing, and that is said.
    wait(&mut window, |w| there(w, "Try again"));
    drop(window);
    // No other test has a picture with this name.
    let ours = |f: &PathBuf| {
        let text = std::fs::read_to_string(f).unwrap_or_default();
        f.extension().is_some_and(|e| e == "pictures") && text.contains("first.png")
    };
    let notes = std::fs::read_dir(kit::settings().join("made")).unwrap();
    // One that failed before may have left its own.
    for file in notes.map(|f| f.unwrap().path()).filter(ours) {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut all: serde_json::Value = serde_json::from_str(&text).unwrap();
        all["pictures"][0]["data"] = "AAAA".into();
        std::fs::write(&file, all.to_string()).unwrap();
    }
    let mut window = open(&folder, &folder);
    window.press("Try again");
    if there(&window, "Go on") {
        window.press("Go on");
    }
    wait(&mut window, |_| sent().len() == 3);
    assert_eq!(sent(), [2, 2, 1]);
    let says = "Some of the pictures that went along the first time";
    wait(&mut window, |w| written(w, says));
    drop(window);
    gone(&home);
}

/// They are also there when something was made with them already and is taken back, whether the window was closed before
/// it was made or afterwards.
#[test]
fn taken_back_the_pictures_go_along_again() {
    for closed in ["before", "after"] {
        let home = home(&format!("made-back-pictures-{closed}"));
        let folder = home.join("ball");
        let mut window = open(&home, &folder);
        for (name, shade) in [("one.png", 90), ("two.png", 200)] {
            let file = home.parent().unwrap().join(name);
            let all = image::RgbImage::from_pixel(60, 60, image::Rgb([shade, 40, 40]));
            all.save(&file).unwrap();
            drop_files(&mut window, &[&file]);
            wait(&mut window, |w| there_with(w, &format!("{name}, Picture")));
        }
        make(&mut window, "Game character", "Grow a small owl", "ball");
        let sent = || -> Vec<usize> {
            let heard = std::fs::read_to_string(home.join("heard.jsonl")).unwrap_or_default();
            let all = heard.lines().filter(|l| l.contains("session/prompt"));
            all.map(|l| l.matches("\"type\":\"image\"").count())
                .collect()
        };
        wait(&mut window, |_| sent().len() == 1);
        let again = |window: Window| {
            drop(window);
            let mut window = open(&folder, &folder);
            window.press("Try again");
            if there(&window, "Go on") {
                window.press("Go on");
            }
            window
        };
        if closed == "before" {
            window = again(window);
            wait(&mut window, |_| sent().len() == 2);
        }
        let [data, drawing] = files(&folder);
        writes(&folder, 1, &data, &repainted("game", &drawing));
        order(&folder, 2, "end");
        wait(&mut window, |w| there(w, "Take back"));
        wait(&mut window, |w| written(w, "idle"));
        window.settle();
        window.press("Take back");
        wait(&mut window, |w| there(w, "Try again"));
        let before = sent().len();
        if closed == "before" {
            window.press("Try again");
        } else {
            window = again(window);
        }
        wait(&mut window, |_| sent().len() > before);
        assert_eq!(sent(), vec![2; before + 1], "closed {closed}");
        drop(window);
        gone(&home);
    }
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
    window.press("Start screen");
    wait(&mut window, |w| written(w, "Nothing drawn yet"));
    window.press("ball");
    window.press("Keep it as it is");
    window.settle();
    window.run(5);
    window.picture("made-picture-kept");
    assert!(points(&mut window, warm) > 500);
    // The start screen has looked at it before.
    window.press("Start screen");
    wait(&mut window, |w| !written(w, "Nothing drawn yet"));
    gone(&home);
}

fn there_with(window: &Window, begin: &str) -> bool {
    let mut all = window
        .harness
        .query_all_by(|n| n.label().is_some_and(|l| l.starts_with(begin)));
    all.next().is_some()
}
