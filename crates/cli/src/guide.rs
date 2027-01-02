//! `bonekit guide`: how to make a character, for agents and for people. skills/bonekit/SKILL.md has the way of working.
//! What has to be looked up is cut out of docs/guide.md, so that nothing is written down twice.

use std::path::Path;

pub const SKILL: &str = include_str!("../../../skills/bonekit/SKILL.md");
const GUIDE: &str = include_str!("../../../docs/guide.md");
/// Five finished characters and the finished components, see tools/examples.sh.
pub const EXAMPLES: &[u8] = include_bytes!("../../../skills/bonekit/examples.png");
pub const ABOUT_EXAMPLES: &str = "\
Above, five finished characters: Kirana, Gupala, Oren, Jalak and Naga, and Kirana again in her attack. That is the finish of
a character for a game. By mangerik, CC BY 4.0.
Below, ten finished things for a web page, at rest and under it in their answer. That is the finish of a drawn switch, loader or
icon: flat, without outlines, ordinary at rest. They are under MIT OR Apache-2.0, and bonekit new --from takes one.
They show what is expected, not what to draw.
";

/// What to do for one kind of wish, with numbers and a worked example. Only the one that fits is read.
const RECIPES: [(&str, &str); 9] = [
    (
        "wish",
        include_str!("../../../skills/bonekit/recipes/wish.md"),
    ),
    (
        "face",
        include_str!("../../../skills/bonekit/recipes/face.md"),
    ),
    (
        "gesture",
        include_str!("../../../skills/bonekit/recipes/gesture.md"),
    ),
    (
        "walk",
        include_str!("../../../skills/bonekit/recipes/walk.md"),
    ),
    (
        "strike",
        include_str!("../../../skills/bonekit/recipes/strike.md"),
    ),
    (
        "leap",
        include_str!("../../../skills/bonekit/recipes/leap.md"),
    ),
    (
        "character",
        include_str!("../../../skills/bonekit/recipes/character.md"),
    ),
    (
        "cut",
        include_str!("../../../skills/bonekit/recipes/cut.md"),
    ),
    (
        "peek",
        include_str!("../../../skills/bonekit/recipes/peek.md"),
    ),
];

/// The recipe for a character as a small model can follow it: smaller edits, a whole face to begin with, and an earlier end.
/// A large one draws less with it.
const CHARACTER_SMALL: &str = include_str!("../../../skills/bonekit/recipes/character-small.md");

/// What takes the place of a topic for a small model.
pub fn for_a_small_model(topic: Option<&str>) -> Option<String> {
    (topic == Some("character")).then(|| CHARACTER_SMALL.into())
}

/// Each topic with the heading in docs/guide.md it begins with, and the one it ends before.
const TOPICS: [(&str, &str, &str); 11] = [
    (
        "drawing",
        "## Rules for drawing.svg",
        "### From drawing programs",
    ),
    ("data", "## What is in character.toml", "### Clips"),
    ("movement", "### Clips", "## Putting it into a game"),
    (
        "game",
        "## Putting it into a game",
        "### In a button or a link",
    ),
    ("button", "### In a button or a link", "## Checking"),
    ("mascot", "## A mascot", "## Finished ones to take"),
    (
        "take",
        "## Finished ones to take",
        "## A drawn switch, a loader, an icon",
    ),
    (
        "ui",
        "## A drawn switch, a loader, an icon",
        "### Follow the pointer",
    ),
    ("follow", "### Follow the pointer", "## After a picture"),
    (
        "picture",
        "## After a picture",
        "## Bringing a drawing alive",
    ),
    ("alive", "## Bringing a drawing alive", "## The program"),
];

pub const NO_SUCH_TOPIC: &str = "guide knows the topics drawing, data, movement, example, game, mascot, button, take, ui, follow, picture and alive, and for a wish the recipes wish, face, gesture, walk, strike, leap, character, cut and peek";

pub fn topics() -> impl Iterator<Item = &'static str> {
    let recipes = RECIPES.iter().map(|r| r.0);
    recipes.chain(TOPICS.iter().map(|t| t.0)).chain(["example"])
}

/// Whether `bonekit look` is asked for the five characters, and not for a folder that happens to have this name.
pub fn are_examples(folder: &Path) -> bool {
    folder == Path::new("examples") && !folder.exists()
}

/// Name and value of every line at the top of the skill.
pub fn head() -> impl Iterator<Item = (&'static str, &'static str)> {
    let head = SKILL.split("---\n").nth(1).unwrap_or_default();
    head.lines().filter_map(|line| line.split_once(": "))
}

/// Without a topic the way of working. None if there is no such topic.
pub fn guide(topic: Option<&str>) -> Option<String> {
    let Some(topic) = topic else {
        return Some(way_of_working().into());
    };
    if topic == "example" {
        return Some(format!(
            "# One whole character: Jalak, a starling\n\n\
             A body of its own with legs, wings, a face and things that swing. Read how it is written, and draw \
             something else, the dust (`puff`) too. By mangerik, CC BY 4.0.\n\n\
             ## character.toml\n\n```toml\n{}```\n\n## drawing.svg\n\n```svg\n{}```\n",
            include_str!("../../../characters/jalak/character.toml"),
            include_str!("../../../characters/jalak/drawing.svg"),
        ));
    }
    if let Some((_, text)) = RECIPES.iter().find(|r| r.0 == topic) {
        return Some((*text).into());
    }
    let (_, from, to) = TOPICS.iter().find(|t| t.0 == topic)?;
    Some(without_links(between(from, to)?))
}

/// The skill without the lines about itself at its top, which are for programs that collect skills.
fn way_of_working() -> &'static str {
    let body = SKILL.splitn(3, "---\n").last().unwrap_or(SKILL);
    body.trim_start()
}

fn between(from: &str, to: &str) -> Option<&'static str> {
    let line = |heading: &str| GUIDE.find(&format!("\n{heading}\n")).map(|at| at + 1);
    GUIDE.get(line(from)?..line(to)?)
}

/// Links lead into the page that the text was cut from. Only those to the web stay.
fn without_links(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(middle) = rest.find("](") {
        let end = rest[middle..].find(')').map(|n| middle + n);
        let start = rest[..middle].rfind('[');
        let (Some(start), Some(end)) = (start, end) else {
            break;
        };
        match rest[middle + 2..end].starts_with("http") {
            true => out += &rest[..=end],
            false => {
                out += &rest[..start];
                out += &rest[start + 1..middle];
            }
        }
        rest = &rest[end + 1..];
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pieces of the skill and its recipes between backticks.
    fn code() -> impl Iterator<Item = &'static str> {
        let texts = [way_of_working()].into_iter();
        let lines = texts
            .chain(RECIPES.iter().map(|r| r.1))
            .chain([CHARACTER_SMALL])
            .flat_map(str::lines);
        lines.flat_map(|line| line.split('`').skip(1).step_by(2))
    }

    #[test]
    fn every_topic_is_cut_out_of_the_guide() {
        let expected = [
            ("drawing", &["data-line", "clipPath", "Not supported"][..]),
            (
                "data",
                &[
                    "`[bones]`",
                    "`[legs]`",
                    "`[chains]`",
                    "`[eyes]`",
                    "### A skeleton of your own",
                    "### Facing left",
                ],
            ),
            (
                "movement",
                &[
                    "Names of channels",
                    "### Attacks",
                    "### Block and stun",
                    "### Your own clips",
                ],
            ),
            (
                "game",
                &[
                    "bonekit-godot-addon.zip",
                    "attack_started",
                    "### An example to copy",
                    "Stage.on(canvas",
                ],
            ),
            ("example", &["[bones]", "<svg", "CC BY 4.0"]),
            (
                "mascot",
                &["kind = \"mascot\"", "play(\"wave\")", "Stage.on(canvas"],
            ),
            (
                "button",
                &[
                    "<bonekit-view src=",
                    "[clip.hover]",
                    "id=\"plane\"",
                    "When CSS is the better choice",
                ],
            ),
            (
                "take",
                &[
                    "bonekit new light --from switch",
                    "drawn.css",
                    "bonekit.wasm",
                    "aria-busy",
                    "MIT OR Apache-2.0",
                ],
            ),
            (
                "ui",
                &[
                    "kind = \"ui\"",
                    "A plain button is made with CSS",
                    "[state.on]",
                    "### States that last",
                    "### Reactions in the file",
                    "double_click",
                    "aria-checked",
                ],
            ),
            (
                "follow",
                &[
                    "### Follow the pointer",
                    "[follow]",
                    "### Follow a number",
                    "[value.scroll]",
                    "type=\"range\"",
                ],
            ),
            (
                "picture",
                &["--picture", "clip-path=\"url(#", "no arms", "picture.png"],
            ),
            (
                "alive",
                &[
                    "Keep the drawing",
                    "high inside of the body",
                    "slight dark tint",
                    "matrix(-1 0 0 1 <width> 0)",
                    "ignore the hint `flat`",
                ],
            ),
        ];
        for (topic, pieces) in expected {
            let text =
                guide(Some(topic)).unwrap_or_else(|| panic!("{topic} is not in docs/guide.md"));
            for piece in pieces {
                assert!(text.contains(piece), "{topic} has no {piece}");
            }
            // Not an open example, and what an agent reads goes to the maker of its model.
            assert!(!text.contains("Raka"), "{topic} names Raka");
            assert!(!text.contains("](#"), "{topic} has links that lead nowhere");
            assert!(
                text.len() < 20_000,
                "{topic} has grown to {} bytes",
                text.len()
            );
        }
        assert!(guide(Some("drawings")).is_none());
    }

    #[test]
    fn links_become_their_text() {
        let text = "a [b](#c) [d](x.md#e) [f](https://g) `h[0]` (i)";
        assert_eq!(without_links(text), "a b d [f](https://g) `h[0]` (i)");
    }

    /// https://agentskills.io/specification
    #[test]
    fn the_skill_has_the_standard_form() {
        assert!(SKILL.starts_with("---\n"));
        let field = |name: &str| {
            let line = head().find(|(n, _)| *n == name);
            line.unwrap_or_else(|| panic!("no {name}")).1
        };
        assert_eq!(field("name"), "bonekit");
        assert!((1..=1024).contains(&field("description").len()));
        // A longer one would not be read to its end.
        let words = way_of_working().split_whitespace().count();
        assert!(words <= 1000, "{words} words");
        assert!(way_of_working().starts_with("# "));
        assert!(!SKILL.contains("Raka"));
    }

    /// A long recipe is read no better than a long skill, and costs the person more.
    #[test]
    fn recipes_are_short_and_say_when_to_look() {
        let small = ("character-small", CHARACTER_SMALL);
        for (topic, text) in RECIPES.into_iter().chain([small]) {
            let words = text.split_whitespace().count();
            assert!((200..=1000).contains(&words), "{topic}: {words} words");
            assert!(text.starts_with("# "), "{topic}");
            assert!(!text.contains("Raka"), "{topic} names Raka");
            let looks = |l: &str| l.starts_with("## ") && l.contains("Look");
            assert!(topic == "wish" || text.lines().any(looks), "{topic}");
        }
        for (topic, text) in RECIPES {
            assert_eq!(guide(Some(topic)).as_deref(), Some(text));
        }
    }

    /// Otherwise whoever was asked for a sneeze also redraws the mouth of an older clip.
    #[test]
    fn nobody_is_sent_after_an_older_hint() {
        let line = "no hint left about what you changed; leave older ones";
        assert!(way_of_working().contains(line), "{line}");
    }

    /// What may not be traced is ours. What a person brings may be, and whose it is they answer for.
    #[test]
    fn the_skill_says_who_answers_for_a_picture() {
        for line in [
            "The person answers for the rights to what they bring.",
            "Never recolour or trace one of our examples",
            "A person's picture may always be traced.",
        ] {
            assert!(way_of_working().contains(line), "{line}");
        }
    }

    /// Whatever the skill tells to type has to exist.
    #[test]
    fn the_skill_names_only_what_there_is() {
        let mut seen = 0;
        for command in code().filter_map(|c| c.strip_prefix("bonekit ")) {
            let words: Vec<&str> = command.split(' ').collect();
            let line = format!("\n  bonekit {} ", words[0]);
            assert!(crate::HELP.contains(&line), "bonekit {command}");
            for option in words.iter().filter(|w| w.starts_with('-')) {
                assert!(
                    crate::HELP.contains(&format!("{option} ")),
                    "bonekit {command}"
                );
            }
            match words[..] {
                ["guide", topic] => assert!(guide(Some(topic)).is_some(), "{topic}"),
                ["look", ref rest @ ..] if !rest.is_empty() => {
                    assert!(crate::look::Order::read(rest).is_ok(), "bonekit {command}");
                }
                _ => {}
            }
            seen += 1;
        }
        assert!(seen > 8);
        // Every topic is named in the skill itself, or nobody would find it.
        for topic in topics() {
            let command = format!("`bonekit guide {topic}`");
            assert!(way_of_working().contains(&command), "{topic} is not named");
        }
        // Sections of character.toml stand in the guide too.
        let named = |c: &&str| c.starts_with('[') && c[1..].starts_with(char::is_alphabetic);
        for section in code().filter(named) {
            assert!(GUIDE.contains(&format!("`{section}`")), "{section}");
        }
    }

    /// The part in the recipe takes the place of the body in the template, and the neck stays.
    #[test]
    fn the_drawing_in_the_recipe_builds() {
        for text in [guide(Some("character")).unwrap(), CHARACTER_SMALL.into()] {
            let example = text.split("```svg\n").nth(1).unwrap();
            let example = example.split("```").next().unwrap();
            let [(_, drawing), (_, data)] = bonekit_core::TEMPLATE;
            let from = drawing.find("<g id=\"body\"").unwrap();
            let end = from + drawing[from..].find("\n</g>").unwrap() + "\n</g>".len();
            let neck = |d: &str| d.contains("<path id=\"neck\"");
            assert!(neck(&drawing[from..end]) && neck(example));
            let text = [&drawing[..from], example, &drawing[end..]].concat();
            let built = bonekit_core::compile_text("skill", data, &text);
            let problems = built.err().unwrap_or_default();
            assert!(problems.is_empty(), "{}", problems[0]);
        }
    }
}
