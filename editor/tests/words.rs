//! Words in Draw, used the way a person uses them: typed on the stage and in the panel, and changed later. Every test
//! looks at the text of drawing.svg afterwards.

mod kit;

use std::path::{Path, PathBuf};
use std::time::Instant;

use bonekit_core::Scene;
use bonekit_core::edit::{self, words::Made};
use eframe::egui::{Event, ImeEvent, Key, Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::own;
use kit::{Window, copy_of, own_folder};

const SIZE: Vec2 = vec2(1440.0, 900.0);
const BUTTON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 240 156">
  <defs><linearGradient id="sky" x2="1" y2="1"><stop stop-color="#5B5BFF"/><stop offset="1" stop-color="#A86BFF"/></linearGradient></defs>
  <rect id="rectangle-1" x="56" y="56" width="127" height="41" rx="13" fill="url(#sky)"/>
</svg>
"##;

fn drawing(test: &str, text: &str) -> PathBuf {
    let folder = own_folder(&format!("words-{test}")).join("my-game/button");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("drawing.svg"), text).unwrap();
    folder
}

fn gone(folder: &Path) {
    own::remove(folder.ancestors().nth(2).unwrap()).unwrap();
}

fn text(window: &Window) -> String {
    window.harness.state().document().unwrap().drawing.clone()
}

fn chosen(window: &Window) -> Vec<String> {
    window.harness.state().chosen_shapes()
}

/// What the words in a drawing say, and whether they are as they were written.
fn said(drawing: &str) -> Vec<(String, Made)> {
    let scene = Scene::read(drawing, None).unwrap();
    let all = scene.elements.iter().filter_map(|e| e.words.clone());
    all.map(|(w, made)| (w.text, made)).collect()
}

fn whole(text: &str) -> Vec<(String, Made)> {
    vec![(text.into(), Made::Whole)]
}

fn there(window: &Window, x: f64, y: f64) -> Pos2 {
    let whole = Rect::from_min_size(pos2(0.0, 0.0), SIZE);
    window.harness.state().place_of_drawing([x, y], whole)
}

fn click(window: &mut Window, at: Pos2) {
    window.harness.hover_at(at);
    window.run(1);
    window.harness.drag_at(at);
    window.run(1);
    window.harness.drop_at(at);
    window.run(3);
}

fn twice(window: &mut Window, at: Pos2) {
    window.run(40);
    click(window, at);
    click(window, at);
}

fn types(window: &mut Window, says: &str) {
    for c in says.chars() {
        window.harness.event(Event::Text(c.into()));
        window.run(1);
    }
    window.run(2);
}

/// Words with these letters in the button, written by the program and not by hand.
fn with_words(says: &str, font: &str) -> String {
    let words = bonekit_words::Words {
        text: says.into(),
        font: font.into(),
        size: 22.0,
        weight: 600.0,
        spacing: 0.0,
        align: bonekit_words::Align::Center,
    };
    let at = (119.5, 84.0).into();
    let mut written = words.clone();
    written.font = "Fredoka".into();
    let new = bonekit_words::add(BUTTON, 0, "words-1", "#FFFFFF", at, &written);
    let new = new.unwrap().0;
    new.replace("data-font=\"Fredoka\"", &format!("data-font=\"{font}\""))
}

#[test]
fn words_are_typed_on_the_stage_and_written_again() {
    let folder = drawing("typed", BUTTON);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    let at = there(&window, 80.0, 76.0);
    click(&mut window, at);
    assert_eq!(text(&window), BUTTON, "nothing is written before a letter");
    types(&mut window, "Click Hare");
    assert_eq!(said(&text(&window)), whole("Click Hare"));
    assert!(
        text(&window).contains("fill=\"#FFFFFF\""),
        "seen on the button"
    );
    // The arrow keys, taking away, a new line and what is chosen.
    window.key(Key::ArrowLeft);
    window.key(Key::ArrowLeft);
    window.key(Key::Backspace);
    types(&mut window, "e");
    assert_eq!(said(&text(&window)), whole("Click Here"));
    window.command(Modifiers::COMMAND, Key::Z);
    assert_ne!(
        said(&text(&window)),
        whole("Click Here"),
        "typing has an undo of its own"
    );
    window.command(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(said(&text(&window)), whole("Click Here"));
    window.picture("words-typing");
    window.key(Key::End);
    window.key(Key::Enter);
    types(&mut window, "now");
    window.key(Key::ArrowUp);
    types(&mut window, "!");
    let says = &said(&text(&window))[0].0;
    assert!(says.ends_with("\nnow") && says.contains('!'), "{says}");
    window.command(Modifiers::COMMAND, Key::A);
    window.harness.event(Event::Copy);
    window.run(1);
    window.harness.event(Event::Paste("Buy now".into()));
    window.run(3);
    assert_eq!(said(&text(&window)), whole("Buy now"));
    window.key(Key::Escape);
    assert_eq!(chosen(&window), ["Buy now"]);
    window.picture("words-typed");
    // All of it is one step.
    let bought = text(&window);
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(text(&window), BUTTON);
    window.command(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(text(&window), bought);

    // Twice on it writes it again, and everything else in the file stays as it is.
    let word = window
        .harness
        .state()
        .shape("Buy now", Rect::from_min_size(Pos2::ZERO, SIZE));
    let word = word.unwrap() - vec2(6.0, 0.0);
    twice(&mut window, word);
    types(&mut window, "Sold out");
    assert_eq!(said(&text(&window)), whole("Sold out"));
    let line = |s: &str| {
        s.lines()
            .find(|l| l.contains("rectangle-1"))
            .unwrap()
            .to_string()
    };
    assert_eq!(line(&text(&window)), line(BUTTON));
    // A press beside it ends the typing, and nothing is left of words without a letter.
    let beside = there(&window, 20.0, 20.0);
    click(&mut window, beside);
    window.picture("words-beside");
    assert!(chosen(&window).is_empty());
    let word = there(&window, 84.0, 77.0);
    twice(&mut window, word);
    window.key(Key::Backspace);
    window.key(Key::Escape);
    assert!(said(&text(&window)).is_empty(), "{}", text(&window));
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(said(&text(&window)), whole("Sold out"));
    gone(&folder);
}

#[test]
fn a_press_puts_the_caret_and_a_pull_chooses_letters() {
    let folder = drawing("caret", &with_words("Buy now", "Fredoka"));
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    // Between the y and the n.
    let at = there(&window, 117.0, 78.0);
    click(&mut window, at);
    window.picture("words-caret-0");
    window.run(30);
    click(&mut window, at);
    window.picture("words-caret-1");
    types(&mut window, "X");
    let says = said(&text(&window))[0].0.clone();
    assert!(says == "BuyX now" || says == "Buy Xnow", "{says}");
    window.key(Key::Backspace);
    window.run(30);
    let [from, to] = [70.0, 170.0].map(|x| there(&window, x, 78.0));
    window.harness.hover_at(from);
    window.run(1);
    // From before the first letter to behind the last one.
    let from = from.max(there(&window, 79.0, 78.0));
    window.pull(from, to - from);
    window.release(to);
    window.run(2);
    types(&mut window, "Go");
    assert_eq!(said(&text(&window)), whole("Go"));
    gone(&folder);
}

#[test]
fn the_panel_says_how_words_are_written() {
    let folder = drawing("panel", &with_words("Buy now", "Fredoka"));
    let mut window = Window::open(Some(folder.clone()));
    window.press("Buy now");
    window.picture("words-chosen");
    window.press("Font: Fredoka");
    window.picture("words-fonts");
    window.press("Caveat");
    window.settle();
    assert!(text(&window).contains("data-font=\"Caveat\""));
    assert_eq!(said(&text(&window)), whole("Buy now"));
    window.picture("words-caveat");
    window.press("Weight: Semibold");
    window.picture("words-weights");
    // Escape closes the list only.
    window.key(Key::Escape);
    assert_eq!(chosen(&window).len(), 1);
    window.press("Weight: Semibold");
    window.press("Bold");
    window.settle();
    assert!(text(&window).contains("data-weight=\"700\""));
    window.press("Align right");
    assert!(text(&window).contains("data-align=\"right\""));
    window.press("Size of the words");
    window.command(Modifiers::COMMAND, Key::A);
    types(&mut window, "30");
    window.command(Modifiers::NONE, Key::Enter);
    assert!(
        text(&window).contains("data-size=\"30\""),
        "{}",
        text(&window)
    );
    // What they say, typed here.
    window.press("What the words say");
    window.command(Modifiers::COMMAND, Key::A);
    types(&mut window, "Sell");
    assert_eq!(said(&text(&window)), whole("Sell"));
    window.picture("words-in-panel");
    window.key(Key::Escape);
    assert_eq!(chosen(&window), ["Sell"]);
    // One colour and one gradient for all of it.
    window.press("Straight");
    window.settle();
    let new = text(&window);
    assert_eq!(said(&new), whole("Sell"));
    assert_eq!(new.matches("url(#").count(), 2, "{new}");
    assert!(new.contains("userSpaceOnUse"));
    window.picture("words-gradient");
    let mut small = Window::sized(Some(folder.clone()), vec2(1100.0, 700.0), 1.0);
    small.press("Buy now");
    small.press("Font: Fredoka");
    small.picture("words-1100");
    gone(&folder);
}

#[test]
fn nothing_of_a_letter_is_lost_without_a_question() {
    let start = with_words("Buy now", "Fredoka");
    let scene = Scene::read(&start, None).unwrap();
    let words = scene
        .elements
        .iter()
        .position(|e| e.words.is_some())
        .unwrap();
    // The n is red.
    let red = edit::set(&start, &[words + 4], "fill", "#FF0000").unwrap();
    let folder = drawing("look", &red);
    let mut window = Window::open(Some(folder.clone()));
    window.press("Buy now");
    window.press("What the words say");
    window.command(Modifiers::COMMAND, Key::A);
    types(&mut window, "Buy it now");
    window.key(Key::Escape);
    assert!(
        text(&window).contains("#FF0000"),
        "it goes where the n goes"
    );
    assert!(window.harness.query_by_label("Keep mine").is_none());
    let kept = text(&window);
    window.press("What the words say");
    window.command(Modifiers::COMMAND, Key::A);
    types(&mut window, "Buy it");
    window.key(Key::Escape);
    window.run(3);
    window.picture("words-lost");
    window.press("Keep mine");
    assert_eq!(text(&window), kept);
    window.press("What the words say");
    window.command(Modifiers::COMMAND, Key::A);
    types(&mut window, "Buy it");
    window.key(Key::Escape);
    window.press("Let it go");
    assert_eq!(said(&text(&window)), whole("Buy it"));
    gone(&folder);

    // A letter whose form was changed: nothing is written before the answer.
    let bent = start.replacen("d=\"M", "d=\"M1,1 L2,2 L3,1ZM", 1);
    assert_eq!(said(&bent)[0].1, Made::ByHand);
    let folder = drawing("bent", &bent);
    let mut window = Window::open(Some(folder.clone()));
    window.press("Buy now");
    window.press("Font: Fredoka");
    window.press("Inter");
    window.run(3);
    window.picture("words-by-hand");
    assert_eq!(text(&window), bent);
    window.press("Keep mine");
    assert_eq!(text(&window), bent);
    window.press("Font: Fredoka");
    window.press("Inter");
    window.press("Write again");
    window.settle();
    assert_eq!(said(&text(&window)), whole("Buy now"));
    gone(&folder);

    // A font that is not here.
    let other = with_words("Buy now", "Baloo");
    let folder = drawing("font", &other);
    let mut window = Window::open(Some(folder.clone()));
    let word = there(&window, 84.0, 77.0);
    click(&mut window, word);
    twice(&mut window, word);
    window.picture("words-no-font");
    window.press("Leave it");
    assert_eq!(text(&window), other);
    window.run(40);
    twice(&mut window, word);
    window.press("Use Fredoka");
    types(&mut window, "Sold");
    // Nothing stands where the next letter goes.
    assert!(window.harness.query_by_label("Ask the AI").is_none());
    assert_eq!(said(&text(&window)), whole("Sold"));
    assert!(text(&window).contains("data-font=\"Fredoka\""));
    gone(&folder);
}

#[test]
fn words_become_shapes_only_when_somebody_agrees() {
    let folder = drawing("shapes", &with_words("Buy now", "Fredoka"));
    let mut window = Window::open(Some(folder.clone()));
    let start = text(&window);
    window.press("rectangle-1");
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::SHIFT));
    let label = window.harness.get_by_label("Buy now");
    label.click_modifiers(Modifiers::SHIFT);
    window.run(3);
    window
        .harness
        .event(Event::ModifiersChanged(Modifiers::NONE));
    assert_eq!(chosen(&window).len(), 2);
    window.press("Subtract");
    window.run(3);
    window.picture("words-subtract");
    assert_eq!(text(&window), start);
    window.press("Leave them");
    assert_eq!(text(&window), start);
    window.press("Subtract");
    window.run(2);
    // That of the card stands lower than the one in the panel.
    let all = window.harness.get_all_by_label("Subtract");
    all.max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap()
        .click();
    window.run(2);
    window.settle();
    let new = text(&window);
    assert!(said(&new).is_empty() && !new.contains("data-text"));
    let line = new.lines().find(|l| l.contains("\"rectangle-1\"")).unwrap();
    assert!(line.trim().starts_with("<path"), "{line}");
    window.picture("words-subtracted");
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(text(&window), start);
    window.press("Buy now");
    window.press("Make plain shapes");
    window.settle();
    assert!(said(&text(&window)).is_empty() && text(&window).matches("<path").count() == 6);
    gone(&folder);
}

/// What the system of a computer sends while somebody types Japanese, and letters with accents.
#[test]
fn what_an_input_method_sends_is_typed() {
    let folder = drawing("method", BUTTON);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    let at = there(&window, 80.0, 76.0);
    click(&mut window, at);
    types(&mut window, "Caf");
    let ime = |window: &mut Window, event| {
        window.harness.event(Event::Ime(event));
        window.run(2);
    };
    let half = |text: &str| ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: Some(text.chars().count()..text.chars().count()),
    };
    ime(&mut window, half("\u{b4}"));
    assert_eq!(said(&text(&window))[0].0, "Caf\u{b4}");
    ime(&mut window, half(""));
    ime(&mut window, ImeEvent::Commit("\u{e9}".into()));
    assert_eq!(said(&text(&window)), whole("Caf\u{e9}"));
    // Signs that none of the fonts has: a sentence, and no boxes.
    window.with_system_fonts();
    ime(&mut window, half("\u{306b}"));
    ime(&mut window, ImeEvent::Commit("\u{65e5}\u{672c}".into()));
    assert_eq!(said(&text(&window)), whole("Caf\u{e9}\u{65e5}\u{672c}"));
    assert_eq!(text(&window).matches("<path").count(), 4);
    window.picture("words-no-letters");
    gone(&folder);
}

/// In a drawing of a character too, the picture after a letter comes at once.
#[test]
fn how_long_a_letter_takes() {
    for id in ["naga", "kirana"] {
        let folder = copy_of(id, "words-speed");
        let mut window = Window::open(Some(folder.clone()));
        window.press("Draw");
        window.settle();
        window.key(Key::T);
        click(&mut window, pos2(620.0, 640.0));
        let mut each = vec![];
        for c in "Everything is quick enough".chars() {
            window.harness.event(Event::Text(c.into()));
            let start = Instant::now();
            window.run(1);
            each.push(start.elapsed().as_secs_f64() * 1e3);
        }
        each.sort_by(f64::total_cmp);
        println!(
            "{id}: a letter takes {:.1} ms in the middle, {:.1} ms at most",
            each[each.len() / 2],
            each[each.len() - 1]
        );
        window.picture(&format!("words-in-{id}"));
        assert_eq!(said(&text(&window)), whole("Everything is quick enough"));
        // As a measure: any other change of the same drawing, which nobody has found slow.
        window.key(Key::Escape);
        let mut others = vec![];
        for _ in 0..12 {
            window.harness.key_press(Key::ArrowRight);
            let start = Instant::now();
            window.run(1);
            others.push(start.elapsed().as_secs_f64() * 1e3);
        }
        others.sort_by(f64::total_cmp);
        println!("{id}: an arrow key takes {:.1} ms in the middle", others[6]);
        own::remove(folder.parent().unwrap()).unwrap();
    }
}

#[test]
fn about_shows_the_licences_of_the_fonts() {
    let folder = drawing("licences", BUTTON);
    let mut window = Window::open(Some(folder.clone()));
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("About");
    window.press("Licences of the fonts");
    window.settle();
    window.picture("words-licences");
    let shown = window
        .harness
        .get_all_by_label_contains("The Caveat Project Authors");
    assert_eq!(shown.count(), 1);
    gone(&folder);
}

#[test]
fn copies_are_words_and_a_line_lies_behind_the_letters() {
    let folder = drawing("copies", &with_words("Buy now", "Fredoka"));
    let mut window = Window::open(Some(folder.clone()));
    window.press("Buy now");
    window.command(Modifiers::COMMAND, Key::D);
    window.settle();
    assert_eq!(
        said(&text(&window)),
        [whole("Buy now"), whole("Buy now")].concat()
    );
    window.harness.event(Event::Copy);
    window.run(1);
    let copied = window.copied().unwrap();
    window.harness.event(Event::Paste(copied));
    window.settle();
    assert_eq!(said(&text(&window)).len(), 3);
    assert_eq!(chosen(&window), ["Buy now"]);
    let new = text(&window);
    let scene = Scene::read(&new, None).unwrap();
    let all: Vec<usize> = (0..scene.elements.len())
        .filter(|i| scene.elements[*i].words.is_some())
        .collect();
    let lined = edit::set(&new, &all[..1], "stroke", "#17181B").unwrap();
    let lined = edit::set(&lined, &all[..1], "stroke-width", "3").unwrap();
    assert_eq!(said(&lined).len(), 3);
    gone(&folder);
    let folder = drawing("line", &lined);
    let mut window = Window::open(Some(folder.clone()));
    window.picture("words-line");
    gone(&folder);
}

const MOVES: &str = r#"[character]
kind = "ui"
box = [0, 0, 240, 156]

[parts]
plate = { at = [119, 76] }
label = { at = [119, 76], on = "plate" }

[clip.click]
length = 0.8
"label" = [[0.0, 0], [0.2, -14], [0.5, 10], [0.8, 0]]
"label.pos" = [[0.0, [0, 0]], [0.3, [0, -12]], [0.8, [0, 0]]]
"#;

/// The movement belongs to the group and not to its letters.
#[test]
fn a_label_that_moves_says_something_else() {
    let text_of = |text: &str| {
        let text = text.replace("  <rect id=\"rectangle-1\"", "<g id=\"plate\"><rect");
        let text = text.replacen(
            "rx=\"13\" fill=\"url(#sky)\"/>",
            "rx=\"13\" fill=\"url(#sky)\"/></g>",
            1,
        );
        let text = text.replacen("<g id=\"words-1\"", "<g id=\"label\"><g id=\"words-1\"", 1);
        text.replace("</svg>", "</g></svg>")
    };
    let folder = drawing("moves", &text_of(&with_words("Buy now", "Fredoka")));
    std::fs::write(folder.join("character.toml"), MOVES).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    window.press("Draw");
    window.settle();
    let word = there(&window, 84.0, 77.0);
    click(&mut window, word);
    twice(&mut window, word);
    types(&mut window, "Sold out");
    window.key(Key::Escape);
    window.picture("words-of-a-part");
    assert_eq!(said(&text(&window)), whole("Sold out"));
    window.command(Modifiers::COMMAND, Key::S);
    window.settle();
    let kept = std::fs::read_to_string(folder.join("character.toml")).unwrap();
    assert_eq!(kept, MOVES);
    let film = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/pictures/words-moving.mp4");
    let place = film.clone();
    window.harness.state_mut().film = Box::new(move |_| Some(place.clone()));
    window.press("Film");
    let start = Instant::now();
    let until = |window: &mut Window, words: &str| {
        while window.harness.query_by_label_contains(words).is_none() {
            assert!(start.elapsed().as_secs() < 120, "never: {words}");
            std::thread::sleep(std::time::Duration::from_millis(20));
            window.run(1);
        }
        window.run(2);
    };
    until(&mut window, " s, no sound");
    window.picture("words-film");
    window.press("Click");
    window.run(5);
    window.press("Save the film");
    until(&mut window, "Saved ");
    assert_eq!(&std::fs::read(film).unwrap()[4..8], b"ftyp");
    gone(&folder);
}

/// The drawing with one more circle, as an agent leaves it.
fn with_circle(text: &str) -> String {
    let circle = "<circle id=\"theirs\" cx=\"20\" cy=\"20\" r=\"9\" fill=\"#FF0000\"/>\n</svg>";
    text.replace("</svg>", circle)
}

fn agent_writes(window: &mut Window, folder: &Path, text: &str) {
    std::fs::write(folder.join("drawing.svg"), text).unwrap();
    window.until(|app| app.document().unwrap().drawing.contains("theirs"));
}

/// Every field keeps what was typed in it for the keys that take a step back.
#[test]
fn a_step_back_brings_no_other_words() {
    let two = with_words("Sell", "Fredoka")
        .replace("words-1", "words-2")
        .replace("119.5 84", "119.5 30");
    let one = with_words("Buy", "Fredoka");
    let from = one.find("<g id=\"words-1\"").unwrap();
    let both = two.replace("</svg>", &one[from..]);
    let all = |window: &Window| {
        let mut all: Vec<_> = said(&text(window)).into_iter().map(|w| w.0).collect();
        all.sort();
        all
    };
    // On the stage.
    let folder = drawing("other-steps", &both);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    let at = there(&window, 119.0, 78.0);
    click(&mut window, at);
    types(&mut window, "Rent");
    window.key(Key::Escape);
    window.run(40);
    window.key(Key::T);
    let at = there(&window, 119.0, 24.0);
    click(&mut window, at);
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(all(&window), ["Rent", "Sell"]);
    // Their own steps are still there.
    window.key(Key::End);
    types(&mut window, "er");
    assert_eq!(all(&window), ["Rent", "Seller"]);
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(all(&window), ["Rent", "Sell"]);
    window.key(Key::Escape);
    // In the panel.
    window.press("Rent");
    window.press("What the words say");
    window.key(Key::End);
    types(&mut window, "al");
    window.press("Sell");
    window.press("What the words say");
    window.command(Modifiers::COMMAND, Key::Z);
    assert_eq!(all(&window), ["Rental", "Sell"]);
    gone(&folder);
}

#[test]
fn an_agent_loses_nothing_to_words_without_a_letter() {
    // New ones, before the first letter.
    let folder = drawing("agent-new", BUTTON);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    let at = there(&window, 80.0, 130.0);
    click(&mut window, at);
    let theirs = with_circle(BUTTON);
    agent_writes(&mut window, &folder, &theirs);
    window.key(Key::Escape);
    assert_eq!(text(&window), theirs);
    drop(window);
    gone(&folder);
    // And those of which every letter was taken away.
    let before = with_words("Buy now", "Fredoka");
    let folder = drawing("agent-empty", &before);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    let at = there(&window, 119.0, 78.0);
    click(&mut window, at);
    window.command(Modifiers::COMMAND, Key::A);
    window.key(Key::Backspace);
    assert_eq!(said(&text(&window))[0].0, "");
    agent_writes(&mut window, &folder, &with_circle(&before));
    window.key(Key::Escape);
    assert!(text(&window).contains("theirs"), "{}", text(&window));
    assert!(said(&text(&window)).is_empty(), "{}", text(&window));
    drop(window);
    gone(&folder);
}

#[test]
fn a_step_back_is_not_taken_back_by_words_without_a_letter() {
    let folder = drawing("undo-new", BUTTON);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::R);
    let [from, to] = [5.0, 30.0].map(|x| there(&window, x, x));
    window.pull(from, to - from);
    window.release(to);
    let made = text(&window);
    assert_ne!(made, BUTTON);
    window.key(Key::T);
    let at = there(&window, 80.0, 130.0);
    click(&mut window, at);
    window.press("Undo");
    assert_eq!(text(&window), BUTTON);
    window.press("Redo");
    assert_eq!(text(&window), made);
    drop(window);
    gone(&folder);
    // Words that came back stay.
    let before = with_words("Buy now", "Fredoka");
    let folder = drawing("undo-empty", &before);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    let at = there(&window, 119.0, 78.0);
    click(&mut window, at);
    window.command(Modifiers::COMMAND, Key::A);
    window.key(Key::Backspace);
    window.press("Undo");
    assert_eq!(text(&window), before);
    drop(window);
    gone(&folder);
}

#[test]
fn words_without_a_letter_go_when_somebody_comes_back() {
    let folder = drawing("other-tab", &with_words("Buy now", "Fredoka"));
    let second = folder.with_file_name("second");
    std::fs::create_dir_all(&second).unwrap();
    std::fs::write(second.join("drawing.svg"), BUTTON).unwrap();
    let mut window = Window::open(Some(folder.clone()));
    kit::drop_files(&mut window, &[&second]);
    window.settle();
    window.press("button");
    window.key(Key::T);
    let at = there(&window, 119.0, 78.0);
    click(&mut window, at);
    window.command(Modifiers::COMMAND, Key::A);
    window.key(Key::Backspace);
    window.press("second");
    window.press("button, not saved");
    window.run(3);
    assert!(said(&text(&window)).is_empty(), "{}", text(&window));
    drop(window);
    gone(&folder);
}

#[test]
fn the_smallest_size_in_a_large_group_still_has_letters() {
    let words = with_words("Buy now", "Fredoka");
    let from = words.find("<g id=\"words-1\"").unwrap();
    let large = words.replace("</svg>", "</g>\n</svg>");
    let large = format!(
        "{}<g id=\"large\" transform=\"scale(500)\">{}",
        &large[..from],
        &large[from..]
    );
    let folder = drawing("smallest", &large);
    let mut window = Window::open(Some(folder.clone()));
    window.press("Open large");
    window.press("Buy now");
    window.press("Size of the words");
    window.command(Modifiers::COMMAND, Key::A);
    types(&mut window, "0.1");
    window.command(Modifiers::NONE, Key::Enter);
    let new = text(&window);
    assert!(new.contains("data-size=\"0.01\""), "{new}");
    drop(window);
    gone(&folder);
}

#[test]
fn words_in_a_very_large_drawing_can_be_written_again() {
    let large = BUTTON.replace("0 0 240 156", "0 0 1000000 1000000");
    let folder = drawing("very-large", &large);
    let mut window = Window::open(Some(folder.clone()));
    window.key(Key::T);
    let at = there(&window, 200_000.0, 500_000.0);
    click(&mut window, at);
    types(&mut window, "Hi");
    assert_eq!(said(&text(&window)), whole("Hi"));
    drop(window);
    gone(&folder);
}

#[test]
fn what_does_not_fit_into_words_is_said() {
    let folder = drawing("cut", BUTTON);
    let mut window = Window::open(Some(folder.clone()));
    let says = |window: &Window| {
        let mut all = window
            .harness
            .query_all_by_label_contains("Words can have 2000 letters");
        all.next().is_some()
    };
    window.key(Key::T);
    let at = there(&window, 80.0, 76.0);
    click(&mut window, at);
    let paste = |window: &mut Window, text: String| {
        window.harness.event(Event::Paste(text));
        window.run(3);
    };
    let long = |window: &Window| said(&text(window))[0].0.chars().count();
    paste(&mut window, "word ".repeat(400));
    assert_eq!(long(&window), 2000);
    assert!(!says(&window), "all of it is there");
    // What is chosen makes room for as much.
    window.command(Modifiers::COMMAND, Key::A);
    paste(&mut window, "ward ".repeat(400));
    assert!(!says(&window) && long(&window) == 2000);
    window.command(Modifiers::COMMAND, Key::A);
    paste(&mut window, "word ".repeat(401));
    assert!(says(&window) && long(&window) == 2000);
    window.picture("words-cut");
    // The same in the panel, once the first has gone.
    window.key(Key::Escape);
    window.run(700);
    assert!(!says(&window));
    window.press("What the words say");
    window.command(Modifiers::COMMAND, Key::A);
    paste(&mut window, "more ".repeat(500));
    assert!(says(&window) && long(&window) == 2000);
    drop(window);
    gone(&folder);
}
