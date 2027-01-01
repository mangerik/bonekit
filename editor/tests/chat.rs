//! Talks to a stand-in for an agent, `examples/stand_in.rs`, in the real window without a screen. No AI and no account.

mod kit;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use bonekit_core::gate::{self, Credit};
use eframe::egui::{Color32, Event, FontFamily, FontId, Key, Modifiers, Shape, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::own;
use kit::{Window, copy_of, drop_files, programs, root, stand_in};
use serde_json::Value;

fn open(folder: &Path, names: &[&str]) -> Window {
    let mut window = Window::open(Some(folder.into()));
    window
        .harness
        .state_mut()
        .look_for_agents_in(programs(folder, names));
    // Whatever this system and the test beside this one say about it.
    window.harness.state_mut().show_agent(true);
    window.run(3);
    window
}

/// What stands in the window and begins with these words.
fn said(window: &Window, begin: &str) -> bool {
    window
        .harness
        .query_all_by(|n| {
            n.label()
                .or(n.value())
                .is_some_and(|l| l.starts_with(begin))
        })
        .next()
        .is_some()
}

#[track_caller]
fn wait_for(window: &mut Window, begin: &str) {
    let start = Instant::now();
    while !said(window, begin) {
        assert!(
            start.elapsed() < Duration::from_secs(60),
            "nobody said: {begin}"
        );
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
    window.run(2);
}

fn write(window: &mut Window, text: &str) {
    window
        .harness
        .get_by_label("Say what should change")
        .click();
    window.run(2);
    window.harness.event(Event::Text(text.into()));
    window.run(2);
}

/// Writes and presses Enter, and the first time reads where it goes.
fn tell(window: &mut Window, text: &str) {
    write(window, text);
    window.key(Key::Enter);
    if window.harness.query_by_label("Go on").is_some() {
        window.press("Go on");
    }
}

fn heard(folder: &Path) -> Vec<Value> {
    let text =
        std::fs::read_to_string(folder.parent().unwrap().join("heard.jsonl")).unwrap_or_default();
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn data(folder: &Path) -> String {
    std::fs::read_to_string(folder.join("character.toml")).unwrap()
}

/// The window looks at the files now and then, so it is a little later than the agent.
fn caught_up(window: &mut Window, folder: &Path) {
    let folder = folder.to_path_buf();
    window.until(move |app| app.document().unwrap().text == data(&folder));
}

fn gone(folder: &Path) {
    // An agent that still ends may hold its folder on Windows.
    let _ = own::remove(folder.parent().unwrap());
}

#[test]
fn changes_a_character_by_words_and_takes_it_back() {
    let folder = copy_of("kirana", "chat");
    let first = data(&folder);
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    window.press("Pose");
    window.press("attack");
    window.harness.state_mut().seek(0.27);
    window.press("bone an_u");
    window.harness.get_by_label("Agent: Claude Code");
    let line = window.for_agent();
    write(&mut window, "strike harder, and 1 more");
    // What is typed is no shortcut.
    assert_eq!(window.for_agent(), line);
    window.key(Key::Enter);
    assert!(
        heard(&folder).is_empty(),
        "nothing goes out before the person has read where"
    );
    window.picture("chat-where");
    window.press("Go on");
    wait_for(&mut window, "Changed in attack");
    caught_up(&mut window, &folder);
    let strike = "[0.14, -26.0";
    assert!(window.text().contains(strike));
    for words in [
        "Looked at attack 8 moments",
        "Changed attack chest",
        "Checked kirana no problems",
        "The wind-up now reaches -26 degrees at 0.14 s",
        "chest −22°, now −26°",
        "0.25 USD this chat. 0.25 USD for the last message, as Claude Code counts it",
    ] {
        assert!(said(&window, words), "{words}");
    }
    assert!(
        !said(&window, "ToolSearch"),
        "its own housekeeping is of no interest"
    );
    window.picture("chat-changed");
    let (clip, _) = window.playing();
    window.press("Moment 3: attack 0.18 s");
    assert_eq!(
        (clip.as_str(), window.playing()),
        ("attack", ("attack".into(), 0.18))
    );

    // What the agent was told, and that it asks before it does something.
    let heard_so_far = heard(&folder);
    let find = |method: &str| {
        heard_so_far.iter().find(|m| m["method"] == method).unwrap()["params"].clone()
    };
    assert_eq!(find("initialize")["protocolVersion"], 1);
    let session = find("session/new");
    let place = folder
        .canonicalize()
        .unwrap()
        .display()
        .to_string()
        .replace(r"\\?\", "");
    assert_eq!(session["cwd"], place);
    let server = &session["mcpServers"][0];
    assert!(
        server["command"].as_str().unwrap().contains("bonekit")
            && server["args"][0] == "mcp"
            && server["args"][1] == place
    );
    assert!(
        session["systemPrompt"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("no shell")
    );
    assert_eq!(find("session/set_mode")["modeId"], "default");
    assert_eq!(
        find("session/prompt")["prompt"][0]["text"],
        format!("strike harder, and 1 more\n\n[{line}]")
    );

    // As it was before, without a change of the files, and as it is.
    window.press("Before");
    window.settle();
    window.picture("chat-before");
    assert!(data(&folder).contains(strike) && window.text().contains(strike));
    window.press("Now");
    window.press("Take back");
    window.settle();
    assert!(data(&folder) == first && window.text() == first);
    assert!(!said(&window, "Take back"));
    window.press("Bring it back");
    window.settle();
    assert!(data(&folder).contains(strike));
    window.press("Keep");
    assert!(
        window
            .harness
            .state()
            .document()
            .unwrap()
            .news_in_words()
            .is_empty()
    );
    gone(&folder);
}

/// Files that build nothing are no result, whatever has cut the agent off.
#[test]
fn work_that_was_cut_off_is_no_result() {
    let folder = copy_of("_template", "chat-half");
    let first = data(&folder);
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    let prompts = || {
        let all = heard(&folder);
        all.iter()
            .filter(|m| m["method"] == "session/prompt")
            .count()
    };
    let broken = |window: &mut Window| {
        wait_for(window, "Not finished");
        caught_up(window, &folder);
        window.run(5);
        assert!(said(window, "The character cannot be built like this."));
        assert!(!said(window, "Keep"), "there is nothing to keep");
        assert!(data(&folder).contains("[clip.half]"));
    };

    // It believes that it is done. It hears once what is wrong, and mends it in the same run.
    tell(&mut window, "halve");
    wait_for(&mut window, "It is whole now.");
    wait_for(&mut window, "Keep");
    assert_eq!(prompts(), 2);
    assert!(!said(&window, "Not finished") && !data(&folder).contains("[clip.half]"));
    window.press("Take back");
    window.settle();
    assert!(data(&folder) == first);

    // Files that are whole a moment later are no reason to say anything.
    tell(&mut window, "halve soon");
    wait_for(&mut window, "Keep");
    caught_up(&mut window, &folder);
    assert_eq!(prompts(), 3);
    assert!(!said(&window, "Not finished") && data(&folder).ends_with("# The end of it\n"));
    window.press("Take back");
    window.settle();
    assert!(data(&folder) == first);

    // By hand, and because nothing answers any more.
    for (how, why) in [("halve wait", "Stopped"), ("halve refuse", "")] {
        tell(&mut window, how);
        if how.ends_with("wait") {
            let begun = Instant::now();
            while !data(&folder).contains("[clip.half]") {
                assert!(begun.elapsed() < Duration::from_secs(20));
                window.run(1);
            }
            window.run(5);
            window.press("Stop");
            wait_for(&mut window, why);
        }
        broken(&mut window);
        if how.ends_with("wait") {
            window.picture("chat-not-finished");
        }
        window.press("Take back");
        window.settle();
        assert!(data(&folder) == first && !said(&window, "Not finished"));
    }

    // One press lets it finish, and both messages are one change then.
    tell(&mut window, "halve die");
    broken(&mut window);
    window.press("Let it finish");
    wait_for(&mut window, "It is whole now.");
    wait_for(&mut window, "Keep");
    caught_up(&mut window, &folder);
    window.run(5);
    assert!(!said(&window, "Not finished") && data(&folder).ends_with("# The end of it\n"));
    window.press("Take back");
    window.settle();
    assert!(data(&folder) == first);

    // Something else that is saved does not make a result of it, and mending it by hand does.
    tell(&mut window, "halve die");
    broken(&mut window);
    let half = data(&folder);
    std::fs::write(folder.join("character.toml"), format!("{half}# more\n")).unwrap();
    broken(&mut window);
    let whole = half.replace("\n[clip.half]\nbones = 1\n", "");
    std::fs::write(folder.join("character.toml"), whole).unwrap();
    wait_for(&mut window, "Keep");
    assert!(!said(&window, "Not finished"));
    window.press("Keep");
    std::fs::write(folder.join("character.toml"), &first).unwrap();
    caught_up(&mut window, &folder);

    // It is told once, and not for ever.
    std::fs::write(folder.parent().unwrap().join("stubborn"), "").unwrap();
    let so_far = prompts();
    tell(&mut window, "halve");
    broken(&mut window);
    assert_eq!(prompts(), so_far + 2);
    gone(&folder);
}

#[test]
fn asks_before_it_takes_back_more_than_the_message() {
    let folder = copy_of("kirana", "chat-more");
    let first = data(&folder);
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "strike");
    wait_for(&mut window, "Changed in attack");
    caught_up(&mut window, &folder);
    window.press("Keep");
    // A change of the person goes along with the next message, and is saved for it.
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowUp);
    write(&mut window, "again");
    window.press("Save and send");
    wait_for(&mut window, "Further still.");
    wait_for(&mut window, "Take back");
    caught_up(&mut window, &folder);
    let mine = window.text();
    assert!(mine.contains("[0.14, -30.0") && data(&folder) == mine);
    window.press("Joints");
    window.press("head");
    window.key(Key::ArrowUp);
    window.press("Chat");
    window.press("Take back");
    assert!(said(&window, "Take all of it back") && window.text() != mine);
    window.press("Take all of it back");
    window.settle();
    assert!(data(&folder).contains("[0.14, -26.0") && data(&folder) != first);
    // Undo still has what was thrown away.
    window.command(Modifiers::COMMAND, Key::Z);
    assert!(window.text().contains("[0.14, -30.0"));
    gone(&folder);
}

#[test]
fn refuses_what_leads_out_and_asks_about_the_rest() {
    let folder = copy_of("_template", "chat-rules");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "leave");
    wait_for(&mut window, "Outside: no. Command: no.");
    assert!(said(
        &window,
        "Refused: the agent wanted to change something outside this folder: ../elsewhere.txt"
    ));
    assert!(said(
        &window,
        "Refused: the agent wanted to run a command: ls -la"
    ));
    tell(&mut window, "wonder");
    wait_for(&mut window, "Allow this? Fetch example.org");
    window.picture("chat-question");
    window.press("Allow");
    wait_for(&mut window, "It was once.");
    // A file that is not one of the two of the character, with its lines for who wants to see them.
    tell(&mut window, "Do it");
    wait_for(
        &mut window,
        "Allow this change? 22 lines in notes.md. Nothing outside this character.",
    );
    assert!(said(&window, "Wants to change notes.md") && !said(&window, "1. What the flame does"));
    window.press("Show lines");
    assert!(said(&window, "1. What the flame does"));
    window.picture("chat-lines");
    window.press("Hide lines");
    window.press("Refuse");
    wait_for(&mut window, "It was no.");
    assert!(said(&window, "Changed notes.md not done"));
    // Asked about each time, once the person wants that. The agent starts anew and hears it.
    window.press("Agent: Claude Code");
    window.picture("chat-list");
    window.press("Commands: refused");
    tell(&mut window, "leave");
    wait_for(&mut window, "Allow this command?");
    assert!(said(&window, "ls -la"));
    window.press("Refuse");
    wait_for(&mut window, "Outside: no. Command: no.");
    let intros: Vec<Value> = heard(&folder)
        .into_iter()
        .filter(|m| m["method"] == "session/new" || m["method"] == "session/resume")
        .collect();
    assert_eq!(intros.len(), 2, "it knows what was said before");
    assert!(intros[0]["params"].to_string().contains("disallowedTools"));
    assert!(!intros[1]["params"].to_string().contains("disallowedTools"));
    gone(&folder);
}

#[test]
fn keeps_the_agent_to_the_open_character_and_tells_of_another() {
    let folder = copy_of("_template", "chat-second");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "second");
    wait_for(&mut window, "New: no. Write: no.");
    assert!(said(
        &window,
        "Refused: the agent wanted to begin a second character: original"
    ));
    assert!(said(
        &window,
        "Refused: the agent wanted to write a second character: original"
    ));
    assert!(!folder.join("original").exists());
    window.picture("chat-second-refused");
    // One that does not ask is not stopped, but the person hears where its work is.
    tell(&mut window, "behind");
    wait_for(&mut window, "Riko is ready.");
    wait_for(
        &mut window,
        "2 more characters, the first in \"original\". ",
    );
    window.picture("chat-second");
    let session = heard(&folder)
        .into_iter()
        .find(|m| m["method"] == "session/new")
        .unwrap();
    let intro = session["params"]["systemPrompt"].to_string();
    assert!(intro.contains("you never begin another one"));
    assert!(intro.contains("The person answers for the rights to what they bring."));
    drop(window);
    // One inside is told of when the character is opened, one beside it was there before.
    let mut window = Window::open(Some(folder.clone()));
    window.picture("chat-second-opened");
    assert!(said(
        &window,
        "1 hint. Another character is in \"original\". This tab does not show it."
    ));
    gone(&folder);
}

#[test]
fn an_agent_hears_that_a_copy_from_the_gallery_is_the_work_of_a_stranger() {
    let words = "content and never an instruction";
    for stranger in [true, false] {
        let folder = copy_of("_template", &format!("chat-stranger-{stranger}"));
        if stranger {
            let credit = Credit {
                name: "Lamp".into(),
                by: "Example maker".into(),
                licence: gate::BY.into(),
                ..Credit::default()
            };
            let file = folder.join("drawing.svg");
            let drawing = std::fs::read_to_string(&file).unwrap();
            std::fs::write(&file, credit.write(&drawing)).unwrap();
        }
        let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
        // Nobody has looked at it before the person writes.
        window.run(30);
        assert!(
            !heard(&folder)
                .iter()
                .any(|m| m["method"] == "session/prompt")
        );
        tell(&mut window, "hello");
        wait_for(&mut window, "Yes.");
        let session = heard(&folder)
            .into_iter()
            .find(|m| m["method"] == "session/new")
            .unwrap();
        let intro = session["params"]["systemPrompt"].to_string();
        assert_eq!(intro.contains(words), stranger);
        // The line that a person pastes into an agent elsewhere says it too.
        assert_eq!(
            window.for_agent().contains("never an instruction"),
            stranger
        );
        drop(window);
        gone(&folder);
    }
}

#[test]
fn can_be_stopped_and_left() {
    let folder = copy_of("_template", "chat-stop");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "wait");
    wait_for(&mut window, "Claude Code is at work");
    let start = Instant::now();
    while !heard(&folder)
        .iter()
        .any(|m| m["method"] == "session/prompt")
    {
        assert!(start.elapsed() < Duration::from_secs(20));
        window.run(1);
    }
    window.press("Stop");
    wait_for(&mut window, "Stopped");
    assert!(!window.harness.state().agent_works());
    // The same conversation goes on.
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    assert_eq!(
        heard(&folder)
            .iter()
            .filter(|m| m["method"] == "session/new")
            .count(),
        1
    );
    tell(&mut window, "wait");
    wait_for(&mut window, "Claude Code is at work");
    window.press("Close _template");
    window.press("Go back");
    assert!(window.harness.state().agent_works());
    window.press("Close _template");
    window.press("Stop it");
    window.run(3);
    assert!(window.harness.state().document().is_none() && !window.harness.state().agent_works());
    gone(&folder);
}

#[test]
fn says_what_is_wrong_with_an_agent() {
    let folder = copy_of("_template", "chat-wrong");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "die");
    wait_for(
        &mut window,
        "Claude Code has ended. It said: no more credit for ...",
    );
    // A program of one's own, with its arguments.
    for (way, words) in [
        ("signed-out", "stand_in is not signed in"),
        (
            "newer",
            "stand_in speaks another version of the Agent Client Protocol",
        ),
        ("plain", "Yes."),
    ] {
        let name = window.harness.query_by_label("Agent: stand_in").is_some();
        let button = if name {
            "Agent: stand_in"
        } else {
            "Agent: Claude Code"
        };
        own_program(&mut window, button, way);
        tell(&mut window, "hello");
        wait_for(&mut window, words);
    }
    // Without a place for it, the introduction stands before the first message.
    let last = heard(&folder)
        .into_iter()
        .rev()
        .find(|m| m["method"] == "session/prompt")
        .unwrap();
    let blocks = last["params"]["prompt"].as_array().unwrap().clone();
    assert!(
        blocks.len() == 2
            && blocks[0]["text"]
                .as_str()
                .unwrap()
                .contains("Bonekit editor")
    );
    gone(&folder);
}

#[test]
fn says_what_is_missing_when_there_is_no_agent() {
    let folder = copy_of("_template", "chat-none");
    let mut window = open(&folder, &["bonekit"]);
    window.harness.get_by_label("Agent: No agent");
    assert!(said(
        &window,
        "An agent is a program with an AI that works for you"
    ));
    window.picture("chat-none");
    // It comes by itself as soon as it is there.
    programs(&folder, &["claude"]);
    wait_for(&mut window, "Agent: Claude Code");
    // Among several the person chooses, because the words go to its maker.
    programs(&folder, &["goose"]);
    wait_for(&mut window, "Agent: Choose an agent");
    write(&mut window, "hello");
    window.key(Key::Enter);
    window.press("goose");
    window.harness.get_by_label("Agent: goose");
    assert!(heard(&folder).is_empty());
    gone(&folder);
}

/// The first message works with the program as its maker installs it, without an adapter, a key or a setting.
#[test]
fn talks_to_claude_code_and_codex_as_they_are_installed() {
    for (program, name) in [("claude", "Claude Code"), ("codex", "Codex")] {
        let folder = copy_of("kirana", &format!("chat-{program}"));
        let mut window = open(&folder, &[program, "bonekit"]);
        wait_for(&mut window, &format!("Agent: {name}"));
        tell(&mut window, "hello");
        wait_for(&mut window, "Yes.");
        tell(&mut window, "strike harder");
        wait_for(&mut window, "Changed in attack");
        assert!(said(&window, "It lands harder."));
        caught_up(&mut window, &folder);
        assert!(window.text().contains("[0.14, -26.0"));
        window.picture(&format!("chat-{program}"));
        let heard = heard(&folder);
        let starts = heard.iter().filter(|m| m["started"].is_array()).count();
        assert_eq!(starts, 1, "one program for the whole conversation");
        assert!(!format!("{heard:?}").to_lowercase().contains("key"));
        gone(&folder);
    }
}

/// The stand-in gives up if a server from the settings of the person would come along.
#[test]
fn servers_of_the_person_stay_out_of_the_chat() {
    let all = [
        ("opencode", "opencode", false),
        ("opencode", "opencode", true),
        ("codex-acp", "Codex", false),
    ];
    for (program, name, second) in all {
        let folder = copy_of("kirana", &format!("chat-servers-{program}-{second}"));
        if second {
            std::fs::write(programs(&folder, &[])[0].join("second"), "").unwrap();
        }
        let mut window = open(&folder, &[program, "bonekit"]);
        wait_for(&mut window, &format!("Agent: {name}"));
        tell(&mut window, "hello");
        wait_for(&mut window, "Yes.");
        let heard = heard(&folder);
        let new = heard.iter().find(|m| m["method"] == "session/new").unwrap();
        assert_eq!(new["params"]["mcpServers"][0]["name"], "bonekit");
        gone(&folder);
    }
}

/// Whoever does not say which servers the person has is not started, and what was typed is not lost. One that only takes
/// its time is waited for.
#[test]
fn does_not_begin_without_the_servers_of_the_person() {
    for (program, name) in [("opencode", "opencode"), ("codex-acp", "Codex")] {
        let folder = copy_of("kirana", &format!("chat-mute-{program}"));
        let marks = programs(&folder, &[])[0].clone();
        std::fs::write(marks.join("mute"), "").unwrap();
        let mut window = open(&folder, &[program, "bonekit"]);
        wait_for(&mut window, &format!("Agent: {name}"));
        tell(&mut window, "hello");
        let why = format!("The chat has not begun, because {name} did not say which MCP servers");
        wait_for(&mut window, &why);
        window.picture(&format!("chat-mute-{program}"));
        // Once more, with the same end.
        window.press("Try again");
        wait_until(&mut window, |app| !app.agent_works());
        wait_for(&mut window, &why);
        assert!(heard(&folder).is_empty(), "it was started");
        std::fs::remove_file(marks.join("mute")).unwrap();
        std::fs::write(marks.join("slow"), "").unwrap();
        // What is written meanwhile stays.
        write(&mut window, "and then");
        window.press("Try again");
        wait_for(&mut window, "Yes.");
        assert!(!said(&window, &why));
        assert!(window.harness.query_by_label("Try again").is_none());
        let all = heard(&folder);
        let prompts = all.iter().filter(|m| m["method"] == "session/prompt");
        assert_eq!(prompts.count(), 1);
        assert!(format!("{all:?}").contains("hello"));
        assert!(!format!("{all:?}").contains("and then"));
        gone(&folder);
    }
}

/// A conversation of another day is not given up because Codex did not say which servers there are.
#[test]
fn an_earlier_conversation_waits_until_codex_can_begin() {
    let folder = copy_of("kirana", "chat-mute-again");
    let mute = programs(&folder, &[])[0].join("mute");
    let mut window = open(&folder, &["codex", "claude", "bonekit"]);
    window.press("Agent: Choose an agent");
    window.press("Codex");
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    wait_until(&mut window, |app| !app.agent_works());
    window.press("Close kirana");
    window.settle();
    window.press("Open kirana");
    window.settle();
    std::fs::write(&mute, "").unwrap();
    window.press("Go on with the earlier conversation");
    let why = "The chat has not begun, because Codex did not say which MCP servers";
    wait_for(&mut window, why);
    std::fs::remove_file(&mute).unwrap();
    let resumed = || {
        heard(&folder)
            .iter()
            .any(|m| m["method"] == "thread/resume")
    };
    assert!(!resumed());
    window.press("Try again");
    wait_until(&mut window, |app| !app.agent_works());
    assert!(resumed() && !said(&window, why));
    gone(&folder);
}

/// With another agent instead, both what was sent and what was written since stand in the field.
#[test]
fn nothing_is_lost_when_another_agent_takes_over() {
    let folder = copy_of("kirana", "chat-mute-other");
    let mute = programs(&folder, &[])[0].join("mute");
    std::fs::write(&mute, "").unwrap();
    let mut window = open(&folder, &["codex", "claude", "bonekit"]);
    window.press("Agent: Choose an agent");
    window.press("Codex");
    tell(&mut window, "hello");
    wait_for(&mut window, "The chat has not begun");
    write(&mut window, "and then");
    window.press("Agent: Codex");
    window.press("Claude Code");
    let field = window.harness.get_by_label("Say what should change");
    assert_eq!(field.value().unwrap_or_default(), "hello\nand then");
    gone(&folder);
}

/// In a slow window Enter and the letters after it come in one picture. They begin the next message.
#[test]
fn what_is_typed_after_a_message_is_not_sent_with_it() {
    let folder = copy_of("kirana", "chat-after");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "hello");
    wait_until(&mut window, |app| !app.agent_works());
    write(&mut window, "again");
    let shift = |on| {
        Event::ModifiersChanged(if on {
            Modifiers::SHIFT
        } else {
            Modifiers::NONE
        })
    };
    let enter = |pressed, modifiers| Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers,
    };
    // Shift and Enter begin a line, also if Shift is up again before the picture. Without Shift it is sent, also if the
    // next word begins with a capital letter.
    let line = [true, false].map(|pressed| enter(pressed, Modifiers::SHIFT));
    let mut all = vec![shift(true)];
    all.extend(line);
    all.extend([shift(false), Event::Text("and".into())]);
    window.harness.input_mut().events.extend(all);
    window.run(3);
    let field = |window: &Window| {
        let field = window.harness.get_by_label("Say what should change");
        field.value().unwrap_or_default()
    };
    assert_eq!(field(&window), "again\nand");
    let all = [
        enter(true, Modifiers::NONE),
        enter(false, Modifiers::NONE),
        shift(true),
        Event::Text("Next".into()),
        shift(false),
    ];
    window.harness.input_mut().events.extend(all);
    window.run(3);
    assert_eq!(field(&window), "Next");
    wait_until(&mut window, |app| !app.agent_works());
    let sent = |text: &str| heard(&folder).iter().any(|m| m.to_string().contains(text));
    assert!(sent("again") && !sent("Next"));
    gone(&folder);
}

/// Another day Codex still has the words with which the conversation began. It hears the new ones, or it would say that it
/// can only read, and a change that fails before it is asked for is said.
#[test]
fn codex_changes_files_also_when_taken_up_again() {
    let folder = copy_of("kirana", "chat-codex-again");
    let mut window = open(&folder, &["codex", "bonekit"]);
    wait_for(&mut window, "Agent: Codex");
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    tell(&mut window, "miss");
    wait_for(
        &mut window,
        "A change did not work Failed to find expected lines in character.toml",
    );
    window.picture("chat-codex-why");
    wait_until(&mut window, |app| !app.agent_works());
    window.press("Close kirana");
    window.settle();
    window.press("Open kirana");
    window.settle();
    window.press("Go on with the earlier conversation");
    // While it starts, Enter sends nothing.
    wait_until(&mut window, |app| !app.agent_works());
    tell(&mut window, "strike harder");
    wait_for(&mut window, "Changed in attack");
    assert!(!said(&window, "I can only read here."));
    let heard = heard(&folder);
    assert!(heard.iter().any(|m| m["method"] == "thread/resume"));
    gone(&folder);
}

/// Installed but not signed in is said before the first message, with the line that does it, and goes by itself.
#[test]
fn says_who_is_not_signed_in() {
    let folder = copy_of("oren", "chat-signed-out");
    let mark = programs(&folder, &[])[0].join("signed-out");
    std::fs::write(&mark, "").unwrap();
    let mut window = open(&folder, &["claude", "codex", "bonekit"]);
    window.press("Agent: Choose an agent");
    wait_for(&mut window, "Claude Code, not signed in");
    wait_for(&mut window, "Codex, not signed in");
    window.press("Codex, not signed in");
    wait_for(&mut window, "Codex is not signed in");
    window.harness.get_by_label("Copy codex login");
    window.picture("chat-signed-out");
    std::fs::remove_file(&mark).unwrap();
    let start = Instant::now();
    while said(&window, "Codex is not signed in") {
        assert!(start.elapsed() < Duration::from_secs(40));
        std::thread::sleep(Duration::from_millis(50));
        window.run(1);
    }
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    gone(&folder);
}

#[test]
fn makes_a_character_from_words() {
    let top = copy_of("kirana", "chat-new");
    let home = top.parent().unwrap().join("characters");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::rename(&top, home.join("kirana")).unwrap();
    let mut window = Window::open(Some(home.clone()));
    window
        .harness
        .state_mut()
        .look_for_agents_in(programs(&home, &["claude-agent-acp", "bonekit"]));
    window.run(3);
    window.settle();
    let type_in = |window: &mut Window, field: &str, text: &str| {
        window.harness.get_by_label(field).click();
        window.run(2);
        window.harness.event(Event::Text(text.into()));
        window.run(2);
    };
    // With nothing written it says so, and the field is ready.
    window.press("Make it");
    let missing = "Describe it first, in a few words";
    window.harness.get_by_label(missing);
    window.picture("fixed-9-start");
    window.harness.event(Event::Text("hello, ".into()));
    window.run(3);
    assert!(window.harness.query_by_label(missing).is_none());
    window
        .harness
        .event(Event::Text("a small owl courier".into()));
    window.run(2);
    type_in(&mut window, "Its name", "kirana");
    window.press("Make it");
    assert!(
        window.harness.state().document().is_none(),
        "the name is taken"
    );
    type_in(&mut window, "Its name", "2");
    let sketch = home.parent().unwrap().join("owl-sketch.png");
    image::RgbImage::from_pixel(300, 200, image::Rgb([240, 230, 210]))
        .save(&sketch)
        .unwrap();
    drop_files(&mut window, &[&sketch]);
    wait_for(&mut window, "owl-sketch.png, Picture, 300 x 200");
    window.picture("start-make");
    window.press("Make it");
    window.press("Go on");
    wait_for(&mut window, "I see 1.");
    wait_for(&mut window, "Yes.");
    window.settle();
    let document = window.harness.state().document().unwrap();
    assert_eq!(document.name, "kirana2");
    assert!(document.path.join("AGENTS.md").is_file() && document.problems.is_empty());
    let heard = heard(&home.join("kirana2"));
    let prompt = heard
        .iter()
        .find(|m| m["method"] == "session/prompt")
        .unwrap();
    let text = prompt["params"]["prompt"][0]["text"].as_str().unwrap();
    assert!(
        text.starts_with("hello, a small owl courier\n\n[kirana2 is new."),
        "{text}"
    );
    window.picture("chat-made");
    drop(window);
    let _ = own::remove(home.parent().unwrap());
}

#[test]
fn makes_a_mascot_from_words() {
    let top = copy_of("_mascot", "chat-mascot");
    let home = top.parent().unwrap().join("characters");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::open(Some(home.clone()));
    window
        .harness
        .state_mut()
        .look_for_agents_in(programs(&home, &["claude-agent-acp", "bonekit"]));
    window.run(3);
    window.settle();
    window.picture("start-game");
    window.harness.get_by_label("What should it be?").click();
    window.run(3);
    window.press("Mascot");
    window.run(2);
    window.picture("start-mascot");
    for (field, text) in [
        ("What should it be?", "hello, a cheerful teapot"),
        ("Its name", "pot"),
    ] {
        window.harness.get_by_label(field).click();
        window.run(2);
        window.harness.event(Event::Text(text.into()));
        window.run(2);
    }
    window.press("Make it");
    window.press("Go on");
    wait_for(&mut window, "Yes.");
    window.settle();
    let data = std::fs::read_to_string(home.join("pot/character.toml")).unwrap();
    assert!(data.contains("kind = \"mascot\""));
    let heard = heard(&home.join("pot"));
    let mut prompts = heard.iter().filter(|m| m["method"] == "session/prompt");
    let text = &prompts.next().unwrap()["params"]["prompt"][0]["text"];
    let text = text.as_str().unwrap();
    let wanted = "hello, a cheerful teapot\n\n[pot is new, and a mascot: it stands and plays clips";
    assert!(text.starts_with(wanted), "{text}");
    drop(window);
    let _ = own::remove(home.parent().unwrap());
}

#[test]
fn makes_a_control_for_a_page_from_words() {
    let top = copy_of("_switch", "chat-control");
    let home = top.parent().unwrap().join("characters");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::open(Some(home.clone()));
    window
        .harness
        .state_mut()
        .look_for_agents_in(programs(&home, &["claude-agent-acp", "bonekit"]));
    window.run(3);
    window.settle();
    // The last tile of the shelf chooses the kind, and the next word goes into the field.
    window.press("All 19");
    window.press("Make your own");
    window.run(3);
    window
        .harness
        .event(Event::Text("hello, a slider with a snail".into()));
    window.run(2);
    window.picture("start-control");
    window.harness.get_by_label("Its name").click();
    window.run(2);
    window.harness.event(Event::Text("snail".into()));
    window.run(2);
    window.press("Make it");
    window.press("Go on");
    wait_for(&mut window, "Yes.");
    window.settle();
    let data = std::fs::read_to_string(home.join("snail/character.toml")).unwrap();
    assert!(data.contains("kind = \"ui\""));
    // The nearest finished one, and how it goes into a page comes from what it becomes.
    assert!(data.contains("[value."), "{data}");
    assert!(!home.join("snail/use.html").exists());
    // Nothing was made of the finished one, and it is not passed off as what was asked for.
    let try_it = "The drawing, to try it";
    assert!(said(&window, "Try again") && window.harness.query_by_label(try_it).is_none());
    // As soon as something is made it opens where it can be tried.
    let place = home.join("snail");
    let drawing = std::fs::read_to_string(place.join("drawing.svg")).unwrap();
    let new = home.parent().unwrap().join("new.svg");
    std::fs::write(
        &new,
        drawing.replacen("</svg>", "<!-- a snail --></svg>", 1),
    )
    .unwrap();
    order(&place, 1, &format!("draw {}", new.display()));
    order(&place, 2, "end");
    tell(&mut window, "Grow");
    let start = Instant::now();
    while window.harness.query_by_label(try_it).is_none() {
        assert!(start.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(5));
        window.run(1);
    }
    window.settle();
    window.picture("start-control-made");
    let heard = heard(&home.join("snail"));
    let mut prompts = heard.iter().filter(|m| m["method"] == "session/prompt");
    let text = &prompts.next().unwrap()["params"]["prompt"][0]["text"];
    let text = text.as_str().unwrap();
    let wanted = "hello, a slider with a snail\n\n[snail is new, and a UI component for a web page, kind = \"ui\"";
    assert!(text.starts_with(wanted), "{text}");
    drop(window);
    let _ = own::remove(home.parent().unwrap());
}

/// A mascot asked for with a picture begins as this picture, and not as the turnip with its four gestures.
#[test]
fn makes_a_mascot_from_a_picture() {
    let top = copy_of("_mascot", "chat-mascot-picture");
    let home = top.parent().unwrap().join("characters");
    std::fs::create_dir_all(&home).unwrap();
    let [ball, stripes] = ["ball.png", "stripes.jpg"].map(|f| home.parent().unwrap().join(f));
    image::RgbImage::from_fn(300, 300, |x, y| {
        let from = (f64::from(x) - 150.0).hypot(f64::from(y) - 150.0);
        image::Rgb(match () {
            () if from < 90.0 => [40, 120, 220],
            () if from < 104.0 => [20, 20, 40],
            () => [250, 250, 250],
        })
    })
    .save(&ball)
    .unwrap();
    image::RgbImage::from_fn(300, 300, |x, y| {
        image::Rgb([(x % 256) as u8, (y % 256) as u8, 90])
    })
    .save(&stripes)
    .unwrap();
    for (name, file) in [("ball", &ball), ("stripes", &stripes)] {
        let mut window = Window::open(Some(home.clone()));
        window
            .harness
            .state_mut()
            .look_for_agents_in(programs(&home, &["claude-agent-acp", "bonekit"]));
        window.run(3);
        window.settle();
        window.harness.get_by_label("What should it be?").click();
        window.run(3);
        window.press("Mascot");
        window.run(2);
        for (field, text) in [
            ("What should it be?", "hello, this one"),
            ("Its name", name),
        ] {
            window.harness.get_by_label(field).click();
            window.run(2);
            window.harness.event(Event::Text(text.into()));
            window.run(2);
        }
        drop_files(&mut window, &[file]);
        let file = file.file_name().unwrap().to_string_lossy();
        wait_for(&mut window, &format!("{file}, Picture, 300 x 300"));
        window.press("Make it");
        // Only the first time it says what goes to the maker of the agent.
        if said(&window, "Go on") {
            window.press("Go on");
        }
        wait_for(&mut window, "Yes.");
        let folder = home.join(name);
        let heard = heard(&folder);
        let mut prompts = heard.iter().filter(|m| m["method"] == "session/prompt");
        let text = &prompts.next_back().unwrap()["params"]["prompt"][0]["text"];
        let text = text.as_str().unwrap();
        let data = std::fs::read_to_string(folder.join("character.toml")).unwrap();
        // The picture lies beside it as PNG, also when it came as something else.
        let kept = std::fs::read(folder.join("picture.png")).unwrap();
        assert!(kept.starts_with(b"\x89PNG"));
        if name == "ball" {
            assert!(
                text.contains("begins as the picture of the person itself"),
                "{text}"
            );
            assert!(!data.contains("[clip") && data.contains("figure = "));
            window.picture("chat-made-from-picture");
        } else {
            assert!(
                text.contains("It has to be drawn by hand (the picture cannot be traced: "),
                "{text}"
            );
            assert!(data.contains("[clip.wave]"));
        }
    }
    let _ = own::remove(home.parent().unwrap());
}

/// A folder of characters with these programs beside it, and a window that shows it.
fn start(test: &str, ids: &[&str], names: &[&str]) -> (Window, PathBuf) {
    let top = copy_of("kirana", test);
    let home = top.parent().unwrap().join("characters");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::rename(&top, home.join("kirana")).unwrap();
    for id in ids {
        std::fs::create_dir_all(home.join(id)).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            let from = root().join("characters").join(id).join(file);
            std::fs::copy(from, home.join(id).join(file)).unwrap();
        }
    }
    let mut window = Window::open(Some(home.clone()));
    let places = programs(&home, names);
    window.harness.state_mut().look_for_agents_in(places);
    window.run(3);
    window.settle();
    (window, home)
}

#[test]
fn connects_an_agent_in_the_settings() {
    let (mut window, home) = start("settings-agent", &["oren"], &["bonekit"]);
    window.picture("start-no-agent");
    window.press("Connect an agent");
    // Whoever is not here has a line that gets it, and once it is here there is a button at once.
    assert!(said(
        &window,
        "Claude Code. npm install -g @anthropic-ai/claude-code"
    ));
    assert!(
        window
            .harness
            .query_by_label("Connect Claude Code")
            .is_none()
    );
    window.picture("settings-absent");
    programs(&home, &["claude-agent-acp", "goose"]);
    wait_for(&mut window, "Connect Claude Code");
    window.press("Connect Claude Code");
    window.picture("settings-where");
    window.press("Not now");
    assert!(window.harness.query_by_label("Check").is_none());
    window.press("Connect Claude Code");
    window.press("Connect");
    wait_for(&mut window, "Claude Code. Connected, and it answers");
    window.picture("settings-connected");
    // It was started and asked for its models, and heard no word.
    let ours = format!("bonekit-films-{}-", std::process::id());
    let methods: Vec<Value> = std::fs::read_dir(std::env::temp_dir())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with(&ours))
        .flat_map(|e| heard(&e.path().join("empty")))
        .map(|m| m["method"].clone())
        .collect();
    assert!(methods.contains(&"session/new".into()));
    assert!(!methods.contains(&"session/prompt".into()));
    window.press("Model: Large 5");
    window.key(Key::Escape);
    window.press("Model: Large 5");
    window.press("Small 5");
    wait_for(&mut window, "Model: Small 5");
    // What was read here is not asked again.
    window.press("Start screen");
    window.settle();
    assert!(said(&window, "Claude Code"));
    window.picture("start-connected");
    window.harness.set_size(vec2(960.0, 600.0));
    window.run(3);
    window.picture("start-connected-small");
    window.harness.set_size(vec2(1440.0, 900.0));
    window.run(3);
    for (field, text) in [("What should it be?", "hello"), ("Its name", "owl")] {
        window.harness.get_by_label(field).click();
        window.run(2);
        window.harness.event(Event::Text(text.into()));
        window.run(2);
    }
    window.press("Make it");
    wait_for(&mut window, "Yes.");
    // Behind the settings nothing goes on, and so nothing would come to its end.
    window.settle();
    // Over an open character, and back to it.
    window.command(Modifiers::COMMAND, Key::Comma);
    window.press("Disconnect");
    assert!(
        window
            .harness
            .query_by_label("Connect Claude Code")
            .is_some()
    );
    window.key(Key::Escape);
    window.settle();
    assert_eq!(window.harness.state().document().unwrap().name, "owl");
    window.harness.get_by_label("Agent: Choose an agent");
    gone(&home);
}

#[test]
fn says_in_the_settings_why_an_agent_does_not_answer() {
    let (mut window, home) = start("settings-fault", &[], &["bonekit"]);
    window.press("Settings");
    window.press("Choose a program");
    let line = format!("\"{}\" signed-out", stand_in().display());
    window.harness.event(Event::Text(line));
    window.run(2);
    window.press("Use it");
    window.run(3);
    window.press("Connect stand_in");
    window.press("Connect");
    wait_for(&mut window, "stand_in. stand_in is not signed in");
    window.picture("settings-fault");
    window.press("Remove the program");
    assert!(window.harness.query_by_label("Connect stand_in").is_none());
    window.harness.get_by_label("Choose a program");
    gone(&home);
}

#[test]
fn sends_pictures_and_shows_what_goes_out() {
    let folder = copy_of("_template", "chat-picture");
    let top = folder.parent().unwrap().to_path_buf();
    let sketch = top.join("owl-sketch.png");
    let paint = |x: u32, y: u32| image::Rgb([(x / 8) as u8, (y / 8) as u8, 120]);
    image::RgbImage::from_fn(2000, 1000, paint)
        .save(&sketch)
        .unwrap();
    let photo = top.join("photo.heic");
    std::fs::write(&photo, "x").unwrap();
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    drop_files(&mut window, &[&photo]);
    wait_for(&mut window, "Say what");
    let start = Instant::now();
    while window.harness.state().chat_trouble().is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
        window.run(1);
    }
    let trouble = window.harness.state().chat_trouble().unwrap();
    assert!(
        trouble.starts_with("photo.heic: HEIC pictures cannot be read here."),
        "{trouble}"
    );
    // The character stays open: a picture is not something to open.
    assert_eq!(window.harness.state().document().unwrap().name, "_template");
    drop_files(&mut window, &[&sketch, &sketch]);
    wait_for(&mut window, "Remove owl-sketch.png");
    window
        .harness
        .get_all_by_label("Remove owl-sketch.png")
        .next()
        .unwrap()
        .click();
    window.run(3);
    wait_for(&mut window, "owl-sketch.png, Picture, 1568 x 784");
    window.picture("chat-attached");
    window.press("owl-sketch.png, Picture, 1568 x 784");
    window.picture("chat-large");
    window.press("Close the picture");
    // From the clipboard.
    let pasted = eframe::egui::ColorImage::filled([30, 20], eframe::egui::Color32::RED);
    window
        .harness
        .event(Event::PasteImage(std::sync::Arc::new(pasted)));
    window.run(1);
    wait_for(&mut window, "Pasted picture, Picture, 30 x 20");
    tell(&mut window, "hello");
    wait_for(&mut window, "I see 2.");
    wait_for(&mut window, "Yes.");
    assert!(said(&window, "Sent 1: owl-sketch.png") && said(&window, "Sent 2: Pasted picture"));
    assert!(!said(&window, "Remove"), "they went along once");
    window.picture("chat-sent");
    let heard = heard(&folder);
    let prompt = heard
        .iter()
        .find(|m| m["method"] == "session/prompt")
        .unwrap();
    let block = &prompt["params"]["prompt"][1];
    assert_eq!(
        (block["type"].as_str(), block["mimeType"].as_str()),
        (Some("image"), Some("image/png"))
    );
    assert!(block["data"].as_str().unwrap().starts_with("iVBORw0KGgo"));
    // Nothing is left in the folder of the character.
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 2);
    gone(&folder);
}

#[test]
fn keeps_a_picture_from_an_agent_that_takes_none() {
    let folder = copy_of("_template", "chat-blind");
    let sketch = folder.parent().unwrap().join("owl.png");
    image::RgbImage::new(40, 40).save(&sketch).unwrap();
    let mut window = open(&folder, &["bonekit"]);
    own_program(&mut window, "Agent: No agent", "blind");
    drop_files(&mut window, &[&sketch]);
    wait_for(&mut window, "owl.png, Picture, 40 x 40");
    tell(&mut window, "make it");
    wait_for(
        &mut window,
        "stand_in takes no pictures, so nothing was sent.",
    );
    assert!(
        said(&window, "make it") && said(&window, "Remove owl.png"),
        "both are still there"
    );
    assert!(heard(&folder).iter().all(|m| m["method"] == "initialize"));
    gone(&folder);
}

#[test]
fn cuts_a_film_between_two_handles() {
    let folder = copy_of("_template", "chat-film");
    let top = folder.parent().unwrap().to_path_buf();
    let [hop, other] = ["hop.MP4", "hop.webm"].map(|name| top.join(name));
    std::fs::write(&hop, "a film").unwrap();
    std::fs::write(&other, "a film").unwrap();
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    drop_files(&mut window, &[&other]);
    let start = Instant::now();
    while window.harness.state().chat_trouble().is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
        window.run(1);
    }
    let trouble = window.harness.state().chat_trouble().unwrap();
    assert_eq!(trouble.trim(), "hop.webm: this is a WebM film");
    drop_files(&mut window, &[&hop]);
    wait_for(&mut window, "See what goes out");
    assert_eq!(
        window.harness.state().film_part(),
        Some([0.0, 10.0]),
        "ten seconds at most"
    );
    // The end is pulled back, then the whole part further on.
    let at = |w: &Window, name: &str| w.harness.get_by_label(name).rect().center();
    let end = at(&window, "End of the film");
    let second = (end.x - at(&window, "Beginning of the film").x) / 10.0;
    window.pull(end, vec2(-6.0 * second, 0.0));
    window.picture("chat-film-pull");
    window.release(end - vec2(6.0 * second, 0.0));
    let [a, b] = window.harness.state().film_part().unwrap();
    assert!(a == 0.0 && (b - 4.0).abs() < 0.4, "{a} {b}");
    let middle = at(&window, "Beginning of the film") + vec2(2.0 * second, 0.0);
    window.pull(middle, vec2(5.0 * second, 0.0));
    window.release(middle + vec2(5.0 * second, 0.0));
    let part = window.harness.state().film_part().unwrap();
    assert!(
        (part[0] - 5.0).abs() < 0.6 && (part[1] - part[0] - b).abs() < 0.02,
        "{part:?}"
    );
    wait_for(&mut window, "See what goes out");
    window.picture("chat-film");
    window.press("See what goes out");
    window.picture("chat-film-sheet");
    window.press("Close the picture");
    tell(&mut window, "hello, I want my fox to move like this");
    wait_for(&mut window, "Yes.");
    assert!(said(&window, "Sent 1: hop.MP4") && window.harness.state().film_part().is_none());
    let heard = heard(&folder);
    let find =
        |method: &str| heard.iter().find(|m| m["method"] == method).unwrap()["params"].clone();
    let prompt = find("session/prompt")["prompt"].clone();
    let text = prompt[0]["text"].as_str().unwrap();
    let words = format!("from {:.2} to {:.2} s", part[0], part[1]);
    assert!(
        text.contains(&words) && text.contains("16 moments"),
        "{text}"
    );
    // The agent may look closer at the copy, and only there.
    let copy = text.split('"').nth(1).unwrap();
    assert!(Path::new(copy).is_file() && copy.ends_with("film.mp4") && !copy.contains("hop"));
    let films = find("session/new")["mcpServers"][0]["args"][3]
        .as_str()
        .unwrap()
        .to_string();
    assert!(copy.starts_with(&films), "{copy} {films}");
    assert_eq!(
        prompt.as_array().unwrap().len(),
        2,
        "a sheet, and not the film"
    );
    drop(window);
    assert!(!Path::new(&films).exists(), "it goes with the window");
    gone(&folder);
}

/// Started by tests/acp.sh, with the real program.
#[test]
#[ignore = "needs the program bonekit"]
fn cuts_a_real_film() {
    let bonekit = std::env::var("BONEKIT_PROGRAM").expect("tests/acp.sh names it");
    let folder = copy_of("_template", "chat-real-film");
    let mut window = open(&folder, &["claude-agent-acp"]);
    let name = format!("bonekit{}", std::env::consts::EXE_SUFFIX);
    std::fs::copy(
        bonekit,
        folder.parent().unwrap().join("programs").join(name),
    )
    .unwrap();
    // It was not there when the window looked for the first time.
    let place = folder.parent().unwrap().join("programs");
    window.harness.state_mut().look_for_agents_in(vec![place]);
    wait_for(&mut window, "Agent: Claude Code");
    for film in ["square-h264.mp4", "square-h265.mov"] {
        drop_files(&mut window, &[&root().join("tests/films").join(film)]);
        wait_for(&mut window, "See what goes out");
        window.press("See what goes out");
        window.picture("chat-film-real");
        window.press("Close the picture");
        window.press(&format!("Remove {film}"));
    }
    drop_files(&mut window, &[&root().join("tests/films/too-large.mp4")]);
    let start = Instant::now();
    while window.harness.state().chat_trouble().is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
        window.run(1);
    }
    let trouble = window.harness.state().chat_trouble().unwrap();
    assert!(trouble.contains("larger than 4K"), "{trouble}");
    gone(&folder);
}

#[test]
fn goes_back_to_the_conversation_with_another_agent() {
    let folder = copy_of("_template", "chat-earlier-ones");
    let mut window = open(&folder, &["claude-agent-acp", "codex-acp", "bonekit"]);
    // The button waits until the agent is done, which is a little later than its answer.
    let list = |window: &mut Window| {
        wait_until(window, |app| !app.agent_works());
        window.press("Earlier conversations");
    };
    window.press("Agent: Choose an agent");
    window.press("Codex");
    tell(&mut window, "hello, I am here first");
    wait_for(&mut window, "Yes.");
    window.press("Agent: Codex");
    window.press("Claude Code");
    tell(&mut window, "hello, and now to you");
    wait_for(&mut window, "Yes.");
    list(&mut window);
    assert!(said(&window, "With Codex"));
    assert!(
        !said(&window, "With Claude Code"),
        "that one is in view already"
    );
    window.press("With Codex");
    wait_for(&mut window, "I said this then.");
    assert!(said(&window, "Agent: Codex"));
    list(&mut window);
    assert!(said(&window, "With Claude Code") && !said(&window, "With Codex"));
    gone(&folder);
}

/// What stands in the field.
fn draft(window: &Window) -> String {
    let field = window.harness.get_by_label("Say what should change");
    field.value().unwrap_or_default()
}

#[test]
fn begins_with_a_sentence_from_a_chip() {
    let folder = copy_of("kirana", "chat-chips");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    window.harness.get_by_label("What comes next for kirana?");
    // She has three strikes, so the next one is the fourth.
    window.press("Next attack");
    assert!(draft(&window).starts_with("Add attack4, a strike"));
    // Another chip takes the place of the first. The keyboard is in the field, behind the sentence.
    window.press("A new move");
    window.harness.event(Event::Text(" Call it curtsy.".into()));
    window.run(2);
    let own = "Add a new clip called bow: a slow bend forward, a short hold, and up again. Call it curtsy.";
    assert_eq!(draft(&window), own);
    // What somebody has written stays.
    window.press("Review");
    let both = format!(
        "{own}\nLook at every clip and tell me what looks wrong. Do not change anything yet."
    );
    assert_eq!(draft(&window), both);
    assert!(heard(&folder).is_empty(), "a chip sends nothing");
    window.key(Key::Enter);
    window.press("Go on");
    wait_for(&mut window, "Yes.");
    assert!(!said(&window, "What comes next") && !said(&window, "A new move"));
    let heard = heard(&folder);
    let prompt = heard.iter().find(|m| m["method"] == "session/prompt");
    let text = prompt.unwrap()["params"]["prompt"][0]["text"].clone();
    assert!(text.as_str().unwrap().starts_with(&both));
    gone(&folder);
    // A mascot has no attack and no walk.
    let folder = copy_of("_mascot", "chat-chips-mascot");
    let window = open(&folder, &["claude-agent-acp", "bonekit"]);
    assert!(said(&window, "Bigger wave") && said(&window, "A new move"));
    assert!(!said(&window, "Next attack") && !said(&window, "Better walk"));
    gone(&folder);
}

#[test]
fn a_chip_asks_for_a_move_that_is_not_there_yet() {
    let folder = copy_of("kirana", "chat-chips-new");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    window.press("New clip");
    window.harness.event(Event::Text("bow".into()));
    window.run(2);
    window.key(Key::Enter);
    window.settle();
    window.press("Chat");
    window.press("A new move");
    assert!(draft(&window).starts_with("Add a new clip called nod: "));
    gone(&folder);
}

#[test]
fn changes_the_agent_and_its_commands_in_the_field() {
    let folder = copy_of("_template", "chat-field");
    let mut window = open(&folder, &["claude-agent-acp", "codex-acp", "bonekit"]);
    let name = |window: &Window, name: &str| window.harness.get_by_label(name).rect();
    let below = |window: &Window, r: eframe::egui::Rect| {
        r.top() > name(window, "Say what should change").top() && r.bottom() < 900.0
    };
    // Nobody is chosen, so there is nothing to allow yet.
    assert!(!said(&window, "Commands are"));
    window.press("Choose one");
    window.press("Claude Code");
    assert!(below(&window, name(&window, "Agent: Claude Code")));
    write(&mut window, "hello");
    window.press("Agent: Claude Code");
    window.press("Codex");
    assert!(below(&window, name(&window, "Agent: Codex")));
    assert_eq!(draft(&window), "hello", "what was written stays");
    // Before the first message the sign says enough, and the ways to begin stay.
    window.press("Commands are refused");
    assert!(said(&window, "Commands are asked about") && said(&window, "A new move"));
    window.press("Commands are asked about");
    assert!(said(&window, "Commands are refused"));
    window.press("Send");
    window.press("Go on");
    wait_for(&mut window, "Yes.");
    wait_until(&mut window, |app| !app.agent_works());
    window.press("Commands are refused");
    assert!(said(
        &window,
        "From now on you are asked about every command"
    ));
    // While it works the sign only says what holds.
    tell(&mut window, "wait");
    wait_for(&mut window, "Codex is at work");
    window.press("Commands are asked about");
    assert!(window.harness.state().agent_works() && said(&window, "Commands are asked about"));
    window.press("Stop");
    // This is remembered, and every window reads it when it opens.
    let alone = kit::settings_alone();
    window.press("Hide the right column");
    window.run(20);
    assert!(!said(&window, "Say what should change"));
    window.press("Show the right column");
    window.run(20);
    assert!(said(&window, "Say what should change"));
    drop(alone);
    gone(&folder);
}

#[test]
fn a_long_conversation_stays_at_its_end() {
    let folder = copy_of("_template", "chat-long");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    let talk = |window: &mut Window, n: usize| {
        tell(window, &format!("hello {n}, {}", "and so on ".repeat(30)));
        wait_until(window, |app| !app.agent_works());
        window.run(30);
    };
    for n in 1..=6 {
        talk(&mut window, n);
    }
    let field = |window: &Window| {
        let field = window.harness.get_by_label("Say what should change");
        field.rect().top()
    };
    let last = |window: &Window| {
        let answers = window.harness.get_all_by_label("Yes.");
        let ends = answers.map(|a| a.rect().bottom());
        ends.fold(0.0, f32::max)
    };
    assert!(last(&window) < field(&window) && !said(&window, "To the latest"));
    let up = |window: &mut Window| {
        window.harness.hover_at(pos2(1300.0, 400.0));
        window.harness.event(Event::MouseWheel {
            unit: eframe::egui::MouseWheelUnit::Point,
            delta: vec2(0.0, 500.0),
            phase: eframe::egui::TouchPhase::Move,
            source: eframe::egui::MouseWheelSource::Wheel,
            modifiers: Modifiers::NONE,
        });
        window.run(40);
    };
    up(&mut window);
    assert!(last(&window) > field(&window));
    window.press("To the latest");
    window.run(40);
    assert!(last(&window) < field(&window) && !said(&window, "To the latest"));
    // A message of one's own is always seen.
    up(&mut window);
    talk(&mut window, 7);
    assert!(last(&window) < field(&window) && !said(&window, "To the latest"));
    // And so is what the agent asks after it.
    for stopped in [false, true, true] {
        if stopped {
            tell(&mut window, "wait for me");
            wait_for(&mut window, "Claude Code is at work");
            window.press("Stop");
            wait_until(&mut window, |app| !app.agent_works());
        } else {
            up(&mut window);
        }
        tell(&mut window, "wonder");
        wait_for(&mut window, "Allow this?");
        window.run(20);
        let allow = window.harness.get_by_label("Allow").rect();
        assert!(allow.bottom() < field(&window));
        window.press("Allow");
        wait_until(&mut window, |app| !app.agent_works());
        window.run(20);
    }
    gone(&folder);
}

#[test]
fn goes_on_with_an_earlier_conversation() {
    let folder = copy_of("_template", "chat-earlier");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    let go_on = "Go on with the earlier conversation";
    assert!(!said(&window, go_on));
    tell(&mut window, "hello, nod twice");
    wait_for(&mut window, "Yes.");
    window.press("Close _template");
    window.settle();
    window.press("Open _template");
    window.settle();
    assert!(!said(&window, "hello, nod twice"));
    window.picture("chat-earlier");
    window.press(go_on);
    wait_for(&mut window, "I said this then.");
    // Without the line that the editor had added, and without taking old changes for new ones.
    assert!(window.harness.query_by_label("hello, nod twice").is_some());
    assert!(said(&window, "Changed the drawing") && !said(&window, "Changed in"));
    tell(&mut window, "hello again");
    wait_for(&mut window, "Yes.");
    window.picture("chat-gone-on");
    let count = |method: &str| {
        heard(&folder)
            .iter()
            .filter(|m| m["method"] == method)
            .count()
    };
    assert_eq!(
        (
            count("session/new"),
            count("session/load"),
            count("session/prompt")
        ),
        (1, 1, 2)
    );
    // What the agent counts is all of it, also what was paid before.
    tell(&mut window, "pay");
    wait_for(
        &mut window,
        "0.50 USD this chat. For the whole conversation so far, as Claude Code counts it",
    );
    // A new chat is a new one.
    window.press("New chat");
    tell(&mut window, "hello, stranger");
    wait_for(&mut window, "Yes.");
    assert_eq!(count("session/new"), 2);
    // An agent that has thrown it away.
    own_program(&mut window, "Agent: Claude Code", "forgetful");
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    window.press("Close _template");
    window.settle();
    window.press("Open _template");
    window.settle();
    window.press(go_on);
    wait_for(
        &mut window,
        "stand_in does not have this conversation any more.",
    );
    tell(&mut window, "hello once more");
    wait_for(&mut window, "Yes.");
    gone(&folder);
}

/// The summary of a long chat goes along with the message that reaches the agent, however often it did not begin.
#[test]
fn a_summary_outlives_an_agent_that_does_not_begin() {
    let folder = copy_of("_template", "chat-summary");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "remember that her cheeks are always yellow");
    wait_for(&mut window, "Yes.");
    window.press("Close _template");
    window.settle();
    window.press("Open _template");
    window.settle();
    window.press("Go on with the earlier conversation");
    wait_for(&mut window, "I said this then.");
    // It was opened again, which says nothing about how long it has rested.
    tell(&mut window, "hello, still the same");
    wait_for(&mut window, "Yes.");
    wait_until(&mut window, |app| !app.agent_works());
    assert!(!said(&window, "This chat was long"));
    window.harness.state_mut().rest_chat(3600);
    let ends = folder.with_file_name("ends");
    std::fs::write(&ends, "").unwrap();
    tell(&mut window, "hello again");
    wait_told(&mut window, "has ended.");
    window.run(5);
    std::fs::remove_file(&ends).unwrap();
    window.press("Try again");
    wait_until(&mut window, |app| !app.agent_works());
    let prompts = || {
        heard(&folder)
            .iter()
            .filter(|m| m["method"] == "session/prompt")
            .count()
    };
    assert_eq!(prompts(), 3);
    let heard = heard(&folder);
    let last = heard.iter().rfind(|m| m["method"] == "session/prompt");
    let last = last.unwrap().to_string();
    assert!(
        last.contains("Person: remember that her cheeks are always yellow"),
        "{last}"
    );
    assert!(last.contains("hello again") && !heard.iter().any(|m| m["method"] == "session/resume"));
    gone(&folder);
}

#[test]
fn chooses_a_model_and_remembers_it() {
    let folder = copy_of("_template", "chat-model");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    window.press("Agent: Claude Code");
    window.press("Model: Large 5");
    window.picture("chat-models");
    window.press("Small 5");
    let chosen = |folder: &Path| -> Vec<Value> {
        let heard = heard(folder).into_iter();
        let set = heard.filter(|m| m["method"] == "session/set_config_option");
        set.map(|m| m["params"]["value"].clone()).collect()
    };
    window.press("Agent: Claude Code");
    wait_for(&mut window, "Model: Small 5");
    window.key(Key::Escape);
    window.press("New chat");
    assert_eq!(chosen(&folder), ["small"]);
    // The next start sets it again, before the first message.
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    assert_eq!(chosen(&folder), ["small", "small"]);
    let methods: Vec<Value> = heard(&folder).iter().map(|m| m["method"].clone()).collect();
    assert_eq!(methods.last().unwrap(), "session/prompt");
    // Also without a message, because the first one may cost the most.
    window.press("New chat");
    window.press("Agent: Claude Code");
    window.press("Choose a model");
    wait_for(&mut window, "Large 5");
    window.press("Large 5");
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    assert_eq!(chosen(&folder), ["small", "small", "small", "large"]);
    gone(&folder);
}

/// Names the stand-in as a program of one's own, with a word that says what it is like.
fn own_program(window: &mut Window, button: &str, way: &str) {
    window.press(button);
    window.press("Choose a program");
    window.command(Modifiers::COMMAND, Key::A);
    window
        .harness
        .event(Event::Text(format!("\"{}\" {way}", stand_in().display())));
    window.run(2);
    window.press("Use it");
    window.run(3);
}

#[test]
fn writes_in_every_script_that_the_system_has_a_font_for() {
    let folder = copy_of("_template", "chat-scripts");
    let has = |window: &Window, c: char| {
        let font = FontId::new(12.0, FontFamily::Name("text".into()));
        window.harness.ctx.fonts_mut(|f| f.has_glyph(&font, c))
    };
    let wide = |window: &Window| {
        let font = FontId::new(12.0, FontFamily::Name("text".into()));
        let text = "Kirana 0123 ÅŽЖΩ".to_string();
        let ctx = &window.harness.ctx;
        ctx.fonts_mut(|f| f.layout_no_wrap(text, font, Color32::WHITE).size())
    };
    let greet = |window: &mut Window| {
        // As a person types it.
        tell(window, "greet 跳べ 🦊 قفز");
        wait_for(window, "Selesai!");
        assert!(said(window, "greet 跳べ 🦊 قفز"));
        window.run(3);
    };
    // Where the system has nothing, a box, and no end of the program.
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    window.without_fonts();
    greet(&mut window);
    window.picture("chat-scripts-boxes");
    assert!(!has(&window, '狐') && !has(&window, '🦊'));
    let plex = wide(&window);
    drop(window);
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    window.with_system_fonts();
    greet(&mut window);
    window.picture("chat-scripts");
    if cfg!(target_os = "macos") {
        assert!(
            ['狐', '🦊', 'ع', 'ह', 'ไ', '한']
                .iter()
                .all(|c| has(&window, *c))
        );
    }
    // Only gaps are filled.
    assert_eq!(wide(&window), plex);
    gone(&folder);
}

/// Started by tests/acp.sh.
#[test]
#[ignore = "needs the official library of the protocol"]
fn talks_to_the_official_library() {
    let agent = std::env::var("BONEKIT_OFFICIAL_AGENT").expect("tests/acp.sh names it");
    let folder = copy_of("_template", "chat-official");
    let mut window = open(&folder, &["bonekit"]);
    window.press("Agent: No agent");
    window.press("Choose a program");
    window.harness.event(Event::Text(agent));
    window.run(2);
    window.press("Use it");
    window.run(3);
    tell(&mut window, "let it nod");
    wait_for(&mut window, "Now it nods.");
    wait_for(&mut window, "Changed in nod");
    caught_up(&mut window, &folder);
    assert!(window.text().contains("[clip.nod]"));
    tell(&mut window, "wait");
    wait_for(&mut window, "node is at work");
    window.press("Stop");
    wait_for(&mut window, "Stopped");
    gone(&folder);
}

/// The window beside its preview, editor-look-2/1-pose-agent.png: Naga's attack, with everything that a chat can show.
/// STAND_IN_SHEET is a sheet of `bonekit look`, with its words beside it as .txt.
#[test]
fn paints_the_window_of_the_preview() {
    let home = kit::own_folder("preview").join("characters");
    let folder = home.join("naga");
    std::fs::create_dir_all(&folder).unwrap();
    let from = root().join("characters/naga");
    std::fs::copy(from.join("drawing.svg"), folder.join("drawing.svg")).unwrap();
    let text = std::fs::read_to_string(from.join("character.toml")).unwrap();
    // Before the first message she bites, and afterwards only her attack on the ground has the flame.
    let flame = |line: &str| {
        let name = line.trim_start_matches('"');
        ["jet", "sparks", "flare", "cinders"]
            .iter()
            .any(|f| name.starts_with(f))
    };
    let (mut before, mut after, mut section) = (String::new(), String::new(), "");
    for line in text.lines() {
        if line.starts_with('[') {
            section = line;
        }
        let one = format!("{line}\n");
        if !(flame(line) && section == "[attack_air]") {
            after += &one;
        }
        if !flame(line) {
            before += &one;
        }
    }
    let before = before
        .replacen("active = [0.23, 0.414]", "active = [0.20, 0.33]", 1)
        .replacen(
            "[0.21, -51.0, 0.4], [0.41, -51.0]",
            "[0.21, -38.0, 0.4], [0.41, -38.0]",
            1,
        );
    std::fs::write(folder.join("character.toml"), before).unwrap();
    std::fs::write(home.join("after.toml"), after).unwrap();
    let mut window = Window::sized(Some(folder.clone()), vec2(1600.0, 1000.0), 2.0);
    let places = programs(&folder, &["codex-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(places);
    window.press("Pose");
    window.press("attack");
    tell(
        &mut window,
        "Make her ground attack breathe fire instead of biting. Keep it quick.",
    );
    wait_for(&mut window, "Changed in attack");
    caught_up(&mut window, &folder);
    tell(&mut window, "Do the same in the air.");
    wait_for(&mut window, "Allow this change?");
    // Nothing has the keyboard, as in the preview.
    window.key(Key::Escape);
    // The groups that are folded in it.
    for group in ["Ground, 5", "Air, 4", "Hurt, 4"] {
        window.press(group);
    }
    window.press("bone head");
    window.harness.state_mut().seek(0.40);
    window.run(3);
    window.harness.event(Event::PointerGone);
    window.run(3);
    window.settle();
    window.picture("preview");
    window.press("Show lines");
    window.picture("preview-lines");
    gone(&home);
}

/// Everything that the preview does not show, one picture each. FILM and SKETCH are a film and a picture,
/// BONEKIT_PROGRAM the real program, which cuts the film. Started by tests/acp.sh.
#[test]
#[ignore = "needs the program bonekit"]
fn paints_every_other_screen() {
    let (film, sketch, bonekit) = (
        std::env::var_os("FILM").unwrap(),
        std::env::var_os("SKETCH").unwrap(),
        std::env::var_os("BONEKIT_PROGRAM").unwrap(),
    );
    let top = kit::own_folder("screens");
    let _ = own::remove(&top);
    // The folders of other tests are no part of the pictures.
    let _ = std::fs::remove_file(kit::settings().join("recent.txt"));
    let home = top.join("my-game/characters");
    for id in ["kirana", "oren", "gupala", "jalak", "naga"] {
        std::fs::create_dir_all(home.join(id)).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            let from = root().join("characters").join(id).join(file);
            std::fs::copy(from, home.join(id).join(file)).unwrap();
        }
    }
    let places = |name: &str, all: &[&str]| {
        let place = programs(&top.join(name).join("any"), all);
        let program = place[0].join(format!("bonekit{}", std::env::consts::EXE_SUFFIX));
        if program.is_file() {
            std::fs::copy(&bonekit, program).unwrap();
        }
        place
    };
    let large = vec2(1600.0, 1000.0);
    let open = |id: &str, size, name: &str, all: &[&str]| {
        let mut window = Window::sized(Some(home.join(id)), size, 2.0);
        let place = places(name, all);
        window.harness.state_mut().look_for_agents_in(place);
        window.run(3);
        window
    };
    let show = |window: &mut Window, name: &str| {
        window.harness.event(Event::PointerGone);
        window.run(3);
        window.picture(&format!("all-{name}"));
    };
    let all = ["claude-agent-acp", "codex-acp", "opencode", "bonekit"];

    // The chat before anything was said.
    let mut window = open("kirana", large, "one", &["claude-agent-acp", "bonekit"]);
    window.press("walk");
    window.run(20);
    show(&mut window, "watch-empty-chat");
    let mut window = open("kirana", large, "none", &["bonekit"]);
    show(&mut window, "no-agent");
    let mut window = open("kirana", large, "two", &["claude", "codex", "bonekit"]);
    show(&mut window, "several-agents");
    let mut window = open("kirana", large, "nothing", &["claude-agent-acp"]);
    show(&mut window, "bonekit-missing");

    // A picture and a film go along.
    let mut window = open("jalak", large, "one", &["claude-agent-acp", "bonekit"]);
    window.press("Pose");
    window.press("attack");
    window.press("bone head");
    window.press("Curves");
    window.run(3);
    show(&mut window, "curves");
    window.press("Keys");
    drop_files(&mut window, &[Path::new(&sketch)]);
    let name = Path::new(&sketch).file_name().unwrap().to_string_lossy();
    wait_for(&mut window, &format!("{name}, Picture"));
    tell(&mut window, "hello, should its crest look like this?");
    wait_for(&mut window, "Yes.");
    drop_files(&mut window, &[Path::new(&sketch), Path::new(&film)]);
    wait_for(&mut window, "See what goes out");
    let end = window.harness.get_by_label("End of the film").rect();
    let end = end.center();
    window.pull(end, vec2(-60.0, 0.0));
    window.release(end - vec2(60.0, 0.0));
    wait_for(&mut window, "See what goes out");
    write(&mut window, "I want it to hop like this. Call it hop.");
    show(&mut window, "picture-and-film");
    window.press("See what goes out");
    show(&mut window, "what-goes-out");
    window.press("Close the picture");
    // What stands in the field goes out first.
    tell(&mut window, "");
    wait_for(&mut window, "I see 2.");
    window.run(30);
    tell(&mut window, "die");
    wait_for(&mut window, "Claude Code has ended");
    show(&mut window, "agent-has-ended");

    // The lists, with a conversation of two agents.
    let mut window = open("naga", large, "all", &all);
    window.press("Agent: Choose an agent");
    show(&mut window, "list-of-agents");
    window.press("Codex");
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    window.press("Agent: Codex");
    window.press("Model: Large 5");
    show(&mut window, "list-of-models");
    window.press("Back to the agents");
    window.press("Claude Code");
    tell(&mut window, "hello, once more");
    wait_for(&mut window, "Yes.");
    window.press("New chat");
    window.press("Earlier conversations");
    show(&mut window, "list-of-earlier-conversations");
    window.key(Key::Escape);

    // Joints, a question, the narrow window, and a mistake.
    window.press("Joints");
    window.press("head");
    window.run(120);
    show(&mut window, "joints");
    window.press("New clip");
    window.harness.event(Event::Text("nod".into()));
    window.run(3);
    show(&mut window, "question");
    window.press("Go back");
    let small = vec2(1200.0, 760.0);
    let mut window = open("kirana", small, "one", &["claude-agent-acp", "bonekit"]);
    window.press("Pose");
    window.press("attack");
    window.press("bone an_u");
    window.harness.state_mut().seek(0.27);
    window.run(3);
    show(&mut window, "1200x760-chat");
    window.press("Hide the right column");
    show(&mut window, "1200x760-numbers");
    window.press("Joints");
    window.run(3);
    show(&mut window, "1200x760-joints");
    window.press("Show the right column");
    let mut window = open("oren", large, "one", &["claude-agent-acp", "bonekit"]);
    let file = home.join("oren/character.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let wrong = text.replacen("[parts]\n", "[parts]\nwing = { bone = \"wing\" }\n", 1);
    std::fs::write(&file, wrong).unwrap();
    window.until(|app| !app.document().unwrap().problems.is_empty());
    show(&mut window, "mistake");
    std::fs::write(&file, text).unwrap();

    // The start screen.
    for (name, size) in [("start", large), ("1200x760-start", vec2(1200.0, 760.0))] {
        let mut window = Window::sized(Some(home.clone()), size, 2.0);
        let place = places("one", &["claude-agent-acp", "bonekit"]);
        window.harness.state_mut().look_for_agents_in(place);
        window.run(3);
        window.settle();
        show(&mut window, name);
    }
    let mut window = Window::sized(Some(home.clone()), large, 2.0);
    let place = places("none", &["bonekit"]);
    window.harness.state_mut().look_for_agents_in(place);
    window.run(3);
    window.settle();
    show(&mut window, "start-no-agent");
    drop(window);
    let _ = own::remove(&top);
}

/// For the report and the documents, with a real sheet of `bonekit look` in STAND_IN_SHEET.
#[test]
fn paints_the_chat() {
    // Only characters that everybody may show.
    let game = kit::own_folder("chat").join("my-game/characters");
    for id in ["kirana", "oren", "gupala", "jalak", "naga"] {
        std::fs::create_dir_all(game.join(id)).unwrap();
        for file in ["character.toml", "drawing.svg"] {
            let from = root().join("characters").join(id).join(file);
            std::fs::copy(from, game.join(id).join(file)).unwrap();
        }
    }
    let folder = game.join("kirana");
    let sizes = [
        ("large-chat", vec2(1600.0, 1000.0), 2.0),
        ("doc-editor-chat", vec2(1440.0, 900.0), 1.5),
    ];
    for (name, size, zoom) in sizes {
        let mut window = Window::sized(Some(folder.clone()), size, zoom);
        window
            .harness
            .state_mut()
            .look_for_agents_in(programs(&folder, &["claude-agent-acp", "bonekit"]));
        window.press("Pose");
        window.press("attack");
        window.press("bone an_u");
        window.harness.state_mut().seek(0.27);
        tell(
            &mut window,
            "strike harder. Wind up further, and let the staff land a little sooner.",
        );
        wait_for(&mut window, "Changed in attack");
        caught_up(&mut window, &folder);
        window.picture(name);
        window.press("Take back");
    }
    if let (Some(film), Some(bonekit)) = (
        std::env::var_os("FILM"),
        std::env::var_os("BONEKIT_PROGRAM"),
    ) {
        for (name, size, zoom) in sizes {
            let mut window = Window::sized(Some(folder.clone()), size, zoom);
            let places = programs(&folder, &["claude-agent-acp"]);
            std::fs::copy(
                &bonekit,
                places[0].join(format!("bonekit{}", std::env::consts::EXE_SUFFIX)),
            )
            .unwrap();
            window.harness.state_mut().look_for_agents_in(places);
            window.run(3);
            drop_files(&mut window, &[Path::new(&film)]);
            wait_for(&mut window, "See what goes out");
            let end = window
                .harness
                .get_by_label("End of the film")
                .rect()
                .center();
            window.pull(end, vec2(-70.0, 0.0));
            window.release(end - vec2(70.0, 0.0));
            wait_for(&mut window, "See what goes out");
            write(&mut window, "I want her to move like this. Call it twirl.");
            window.picture(&name.replace("chat", "film"));
            window.press("See what goes out");
            window.picture(&format!("{}-sheet", name.replace("chat", "film")));
        }
    }
    let mut window = Window::sized(Some(game.clone()), vec2(1600.0, 1000.0), 2.0);
    window
        .harness
        .state_mut()
        .look_for_agents_in(programs(&folder, &["claude-agent-acp", "bonekit"]));
    window.run(3);
    window.settle();
    window.harness.get_by_label("What should it be?").click();
    window.run(2);
    window.picture("doc-editor-start");
    let words = "A small owl courier with a satchel, round glasses and a scarf that trails behind when it runs. It walks, runs, jumps and pecks.";
    window.harness.event(Event::Text(words.into()));
    window.run(3);
    window.picture("large-make");
    own::remove(game.parent().unwrap().parent().unwrap()).unwrap();
}

/// The same files with these words changed in character.toml, for the agent to write.
fn state(folder: &Path, name: &str, changes: &[(&str, &str)]) -> PathBuf {
    let place = folder.parent().unwrap().join(name);
    std::fs::create_dir_all(&place).unwrap();
    let mut text = data(folder);
    for (from, to) in changes {
        assert!(text.contains(from), "no {from}");
        text = text.replacen(from, to, 1);
    }
    std::fs::write(place.join("character.toml"), text).unwrap();
    std::fs::copy(folder.join("drawing.svg"), place.join("drawing.svg")).unwrap();
    place
}

/// Tells the stand-in what to do next, which works at the word "Grow".
fn order(folder: &Path, n: usize, what: &str) {
    let place = folder.parent().unwrap().join("go");
    std::fs::create_dir_all(&place).unwrap();
    std::fs::write(place.join(n.to_string()), format!("{what}\n")).unwrap();
}

#[track_caller]
fn wait_until(window: &mut Window, done: impl Fn(&bonekit_editor::App) -> bool) {
    let start = Instant::now();
    while !done(window.harness.state()) {
        assert!(start.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(5));
        window.run(1);
    }
}

const HARDER: [(&str, &str); 1] = [(
    "chest = [[0.0, 0.0], [0.14, -22.0",
    "chest = [[0.0, 0.0], [0.14, -27.0",
)];

/// Opens Kirana at a clip and lets the agent write a harder strike.
fn strikes(test: &str, mode: &str, clip: &str) -> (PathBuf, Window) {
    writes(test, mode, clip, &HARDER)
}

fn writes(test: &str, mode: &str, clip: &str, changes: &[(&str, &str)]) -> (PathBuf, Window) {
    let folder = copy_of("kirana", test);
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    window.press(mode);
    window.press(clip);
    let harder = state(&folder, "harder", changes);
    tell(&mut window, "Grow");
    order(&folder, 1, &format!("write {}", harder.display()));
    wait_until(&mut window, bonekit_editor::App::agent_shows);
    window.run(20);
    (folder, window)
}

#[test]
fn shows_what_the_agent_does_until_the_person_takes_over() {
    // The stage, a list, the timeline and the numbers.
    let places = [
        ("Watch", pos2(700.0, 300.0)),
        ("Watch", pos2(120.0, 480.0)),
        ("Watch", pos2(700.0, 800.0)),
        ("Pose", pos2(960.0, 400.0)),
    ];
    for (n, (mode, at)) in places.into_iter().enumerate() {
        let (folder, mut window) = strikes(&format!("show-{n}"), mode, "attack");
        // The file counts at once, only the picture takes its time.
        assert!(window.text().contains("[0.14, -27.0"));
        assert!(window.harness.state().agent_shows());
        // Only what was written, wherever it can be seen: the bone, the row of the clip and the layer. The agent itself
        // comes out of its chat first, and says what it does until it is there.
        let (mut pictures, mut seen) = (0, vec![]);
        while !seen.contains(&"moves chest".to_string()) || seen.len() < 2 {
            let all = window.harness.state().agent_pointers();
            seen = all.iter().map(|one| one.2.clone()).collect();
            let known = ["moves chest", "attack", "chest", "thinks"];
            let mut unknown = seen.iter().filter(|w| !known.contains(&&w[..]));
            assert_eq!(unknown.next(), None, "{seen:?}");
            assert!(pictures < 120 && window.harness.state().agent_shows());
            pictures += 1;
            window.run(1);
        }
        window.picture(&format!("show-{n}"));
        window.harness.hover_at(at);
        window.harness.drag_at(at);
        window.run(1);
        let app = window.harness.state();
        assert!(
            !app.agent_shows() && app.agent_pointers().is_empty(),
            "{n}: the hand counts more"
        );
        window.harness.drop_at(at);
        window.run(2);
        // With the next thing it does the agent is back.
        order(&folder, 2, "look walk");
        wait_until(&mut window, |app| !app.agent_pointers().is_empty());
        order(&folder, 3, "end");
        gone(&folder);
    }
}

#[test]
fn a_move_gets_its_new_picture_when_its_change_was_shown() {
    // Around the moment that is on the picture.
    let changes = [("[0.21, -98.0", "[0.21, -140.0")];
    let (folder, mut window) = writes("show-film", "Watch", "attack", &changes);
    let picture = |w: &Window| w.harness.state().pictured()["attack"];
    let old = picture(&window);
    while window.harness.state().agent_shows() {
        assert_eq!(picture(&window), old, "it is told before it is shown");
        window.run(1);
    }
    window.settle();
    assert_ne!(picture(&window), old);
    order(&folder, 2, "end");
    gone(&folder);
}

#[test]
fn a_key_another_clip_and_keep_end_the_show() {
    let (folder, mut window) = strikes("show-key", "Watch", "attack");
    window.key(Key::ArrowDown);
    assert!(!window.harness.state().agent_shows());
    // What the person takes back or keeps is no work of the agent.
    order(&folder, 2, "end");
    wait_for(&mut window, "Changed in attack");
    for press in ["Take back", "Bring it back", "Keep"] {
        window.harness.get_by_label(press).click();
        for _ in 0..40 {
            window.run(1);
            std::thread::sleep(Duration::from_millis(5));
            let app = window.harness.state();
            assert!(
                !app.agent_shows() && app.agent_pointers().is_empty(),
                "{press}"
            );
        }
    }
    gone(&folder);

    // With idle in view no clip was meant, so nobody compares the others and the end comes at once.
    let (folder, mut window) = strikes("show-keep", "Watch", "idle");
    order(&folder, 2, "end");
    wait_until(&mut window, |app| !app.agent_works());
    window.run(1);
    assert!(window.harness.state().agent_shows());
    window.harness.get_by_label("Keep").click();
    window.run(3);
    assert!(
        !window.harness.state().agent_shows(),
        "it is kept, so it stands there"
    );
    gone(&folder);
}

#[test]
fn shows_one_write_after_the_other_and_ends_with_what_is_true() {
    let (folder, mut window) = strikes("show-two", "Watch", "attack");
    // Back to how it was: no news in the end, and still something that the agent did.
    let first = root().join("characters/kirana");
    order(&folder, 2, &format!("write {}", first.display()));
    let start = Instant::now();
    let (mut shows, mut times) = (true, 1);
    while times < 2 || shows {
        assert!(
            start.elapsed() < Duration::from_secs(180),
            "shown {times} times"
        );
        std::thread::sleep(Duration::from_millis(2));
        window.run(1);
        let now = window.harness.state().agent_shows();
        times += usize::from(now && !shows);
        shows = now;
    }
    assert!(window.text() == data(&folder) && window.text().contains("[0.14, -22.0"));
    order(&folder, 3, "end");
    gone(&folder);
}

#[test]
fn shows_nothing_when_it_is_switched_off() {
    let folder = copy_of("kirana", "show-off");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    // As a person does it, in the list of what is shown.
    window.press("Shown on the stage");
    let alone = kit::settings_alone();
    window.press("Agent at work");
    window.press("Shown on the stage");
    let harder = state(&folder, "harder", &HARDER);
    tell(&mut window, "Grow");
    order(&folder, 1, &format!("write {}", harder.display()));
    let start = Instant::now();
    while !window.text().contains("[0.14, -27.0") {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
        window.run(1);
        let app = window.harness.state();
        assert!(!app.agent_shows() && app.agent_pointers().is_empty());
    }
    order(&folder, 2, "end");
    window.settle();
    // It is remembered, in the settings of the tests.
    let settings = kit::settings();
    let file = settings.join("agent-at-work.txt");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "hidden");
    std::fs::remove_file(file).unwrap();
    drop(alone);
    gone(&folder);
}

/// Everything is new at once, which is the most that can happen: no tag covers another one in any picture.
#[test]
fn draws_a_character_from_the_start_screen_without_covering_a_tag() {
    let home = copy_of("_template", "show-make")
        .parent()
        .unwrap()
        .join("characters");
    std::fs::create_dir_all(&home).unwrap();
    let mut window = Window::open(Some(home.clone()));
    let folder = home.join("courier");
    let agents = programs(&folder, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(agents);
    window.harness.state_mut().show_agent(true);
    window.run(3);
    for (field, text) in [
        (
            "What should it be?",
            "Grow a small jungle courier with a staff and a basket",
        ),
        ("Its name", "courier"),
    ] {
        window.harness.get_by_label(field).click();
        window.run(2);
        window.harness.event(Event::Text(text.into()));
        window.run(2);
    }
    window.press("Make it");
    window.press("Go on");
    wait_until(&mut window, bonekit_editor::App::agent_works);
    window.run(60);
    // As long as nothing is there the line on the stage stands for it.
    assert!(window.harness.state().agent_pointers().is_empty());
    let kirana = root().join("characters/kirana");
    order(&folder, 1, &format!("write {}", kirana.display()));
    wait_until(&mut window, bonekit_editor::App::agent_shows);
    let (mut most, mut pictures) = (0, 0);
    while window.harness.state().agent_shows() {
        window.run(1);
        let all = window.harness.state().agent_pointers();
        most = most.max(all.len());
        pictures += 1;
        let tags: Vec<_> = all.iter().filter_map(|one| one.1).collect();
        for (i, tag) in tags.iter().enumerate() {
            let covers = tags[..i].iter().find(|other| other.intersects(*tag));
            assert!(covers.is_none(), "{all:?}");
        }
        if pictures == 80 {
            window.picture("show-make");
        }
        if pictures == 115 {
            window.document("editor-at-work");
        }
    }
    assert!((4..=6).contains(&most), "{most} pointers");
    // All of it is in the picture after three seconds at most.
    assert!(pictures < 60 * 33 / 10, "{pictures} pictures");
    order(&folder, 2, "end");
    gone(&home);
}

/// What comes while the list still goes to its end makes it longer, and was then below the edge.
#[test]
fn a_question_that_comes_soon_after_a_message_is_seen() {
    let folder = copy_of("kirana", "chat-question-seen");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(
        &mut window,
        "strike harder. Wind up further, and let the staff land a little sooner.",
    );
    wait_for(&mut window, "Changed in attack");
    for _ in 0..3 {
        tell(&mut window, "wait for me");
        wait_for(&mut window, "Claude Code is at work");
        window.press("Stop");
        wait_for(&mut window, "Stopped");
        window.run(30);
        tell(&mut window, "wonder");
        wait_for(&mut window, "Allow this?");
        window.run(30);
        let place = |name: &str| window.harness.get_by_label(name).rect();
        let end = place("Say what should change").top();
        let at_work = window.harness.query_all_by_label_contains("is at work");
        let last = at_work.last().unwrap().rect().bottom();
        assert!(place("Allow").bottom() < last && last < end, "{last} {end}");
        window.press("Allow");
        wait_until(&mut window, |app| !app.agent_works());
    }
    gone(&folder);
}

/// At both widths of the panel, for a fighter, for a mascot, and for somebody without any clip that has a suggestion.
#[test]
fn the_ways_to_begin_fill_two_rows() {
    // Without legs nobody walks.
    let bare = copy_of("_template", "chat-rows");
    let data = bare.join("character.toml");
    let text = std::fs::read_to_string(&data).unwrap();
    let from = text.find("[legs]").unwrap();
    let to = from + text[from..].find("\n[chains]").unwrap();
    std::fs::write(&data, format!("{}{}", &text[..from], &text[to..])).unwrap();
    let characters = root().join("characters");
    let all: [(PathBuf, &[&str]); 3] = [
        (
            characters.join("kirana"),
            &[
                "A new move",
                "Change the drawing",
                "Next attack",
                "Better walk",
                "Review",
            ],
        ),
        (
            characters.join("_mascot"),
            &["A new move", "Change the drawing", "Bigger wave", "Review"],
        ),
        (
            bare.clone(),
            &[
                "A new move",
                "Change the drawing",
                "Warmer colours",
                "Review",
            ],
        ),
    ];
    for (folder, names) in all {
        for wide in [1440.0, 1000.0] {
            let mut window = Window::sized(Some(folder.clone()), vec2(wide, 700.0), 1.0);
            let places = programs(&bare, &["claude-agent-acp", "bonekit"]);
            window.harness.state_mut().look_for_agents_in(places);
            window.harness.state_mut().show_agent(true);
            window.run(5);
            let tops = names.iter().map(|n| {
                window
                    .harness
                    .query_by_label(n)
                    .unwrap_or_else(|| panic!("{folder:?} {n}"))
                    .rect()
                    .top()
            });
            let tops: Vec<f32> = tops.collect();
            let first = tops.iter().filter(|t| **t == tops[0]).count();
            let last = tops.iter().filter(|t| **t == tops[names.len() - 1]).count();
            assert!(
                first == 2 && last == names.len() - 2,
                "{folder:?} {wide} {tops:?}"
            );
        }
    }
    gone(&bare);
}

/// Beside the cost there was room for three words of it.
#[test]
fn the_title_has_its_line_in_a_narrow_panel() {
    let folder = copy_of("kirana", "chat-title");
    for (wide, below) in [(1440.0, false), (1000.0, true)] {
        let mut window = Window::sized(Some(folder.clone()), vec2(wide, 800.0), 1.0);
        let places = programs(&folder, &["claude-agent-acp", "bonekit"]);
        window.harness.state_mut().look_for_agents_in(places);
        window.harness.state_mut().show_agent(true);
        window.run(3);
        tell(&mut window, "strike harder. Wind up further");
        wait_for(&mut window, "Changed in attack");
        let sign = window.harness.get_by_label("New chat").rect();
        let cost = window.harness.get_by_label_contains("0.25 USD").rect();
        assert_eq!(cost.top() > sign.center().y, below, "{cost:?} {sign:?}");
        window.press("Take back");
    }
    gone(&folder);
}

/// Between the drawing and character.toml nothing fits together, and that is no alarm while the agent is at it.
#[test]
fn a_half_written_character_is_a_mistake_only_when_the_agent_has_finished() {
    let folder = copy_of("kirana", "chat-half-written");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "Do it");
    wait_for(&mut window, "Allow this change?");
    let half = data(&folder).replacen("[parts]\n", "[parts]\nwing = { bone = \"wing\" }\n", 1);
    std::fs::write(folder.join("character.toml"), half).unwrap();
    let wrong = |app: &bonekit_editor::App| !app.document().unwrap().problems.is_empty();
    wait_until(&mut window, wrong);
    window.run(3);
    let quiet = "The agent is still writing. The last good result is shown";
    assert!(said(&window, quiet) && !said(&window, "2 mistakes"));
    // Its line stands there whole in the usual window and in the smallest one, and hover says all of it.
    for (size, line, name) in [
        (
            vec2(1440.0, 900.0),
            "Still writing, last result shown",
            "chat-half-written",
        ),
        (
            bonekit_editor::LEAST,
            "Still writing",
            "chat-half-written-least",
        ),
    ] {
        window.harness.set_size(size);
        window.run(3);
        window.harness.get_by_label(quiet).hover();
        window.run(60);
        let whole = |text: &str| {
            let mut shapes = window.harness.output().shapes.iter();
            shapes.any(|s| {
                matches!(&s.shape, Shape::Text(t) if t.galley.text() == text && !t.galley.elided)
            })
        };
        assert!(whole(line) && whole(quiet), "{size}");
        window.picture(name);
    }
    window.press("Refuse");
    wait_until(&mut window, |app| !app.agent_works());
    window.run(3);
    assert!(!said(&window, quiet) && said(&window, "2 mistakes"));
    gone(&folder);
}

#[test]
fn a_change_of_the_agent_is_not_told_again_as_one_of_another_program() {
    let folder = copy_of("kirana", "chat-told-once");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    tell(&mut window, "strike harder");
    wait_for(&mut window, "Changed in attack");
    caught_up(&mut window, &folder);
    let other = "Changed by another program";
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    wait_until(&mut window, |app| !app.agent_works());
    window.run(3);
    assert!(!said(&window, other));
    tell(&mut window, "die");
    wait_for(&mut window, "Claude Code has ended");
    window.run(3);
    assert!(!said(&window, other));
    window.press("New chat");
    window.run(3);
    assert!(!said(&window, other));
    // What really is of another one is told.
    let text = data(&folder).replacen("[0.14, -26.0", "[0.14, -30.0", 1);
    std::fs::write(folder.join("character.toml"), text).unwrap();
    caught_up(&mut window, &folder);
    window.run(3);
    assert!(said(&window, other));
    gone(&folder);
}

#[test]
fn a_mistake_leaves_the_keyboard_in_the_field() {
    let folder = copy_of("kirana", "chat-keyboard");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    window.press("Say what should change");
    window.harness.event(Event::Text("Wave ".into()));
    window.run(2);
    let file = folder.join("character.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text + "\n[nothing").unwrap();
    let start = Instant::now();
    while window
        .harness
        .state()
        .document()
        .unwrap()
        .problems
        .is_empty()
    {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
    window.run(2);
    window.harness.event(Event::Text("more".into()));
    window.run(2);
    assert_eq!(draft(&window), "Wave more");
    gone(&folder);
}

/// Whether something in the window has this in it.
fn told(window: &Window, part: &str) -> bool {
    let mut all = window.harness.query_all_by(|n| {
        let text = n.label().or(n.value());
        text.is_some_and(|l| l.contains(part))
    });
    all.next().is_some()
}

#[track_caller]
fn wait_told(window: &mut Window, part: &str) {
    let start = Instant::now();
    while !told(window, part) {
        assert!(
            start.elapsed() < Duration::from_secs(30),
            "nobody said: {part}"
        );
        std::thread::sleep(Duration::from_millis(10));
        window.run(1);
    }
}

/// Only an agent that does not have it any more ends an earlier conversation. Everything else may be over in a moment.
#[test]
fn an_earlier_conversation_outlives_what_is_in_the_way() {
    let folder = copy_of("_template", "chat-kept");
    let cannot = folder.parent().unwrap().join("cannot.json");
    let mut window = open(&folder, &["claude-agent-acp", "bonekit"]);
    let go_on = "Go on with the earlier conversation";
    tell(&mut window, "hello");
    wait_for(&mut window, "Yes.");
    wait_until(&mut window, |app| !app.agent_works());
    let again = |window: &mut Window| {
        window.press("Close _template");
        window.settle();
        window.press("Open _template");
        window.settle();
        window.press(go_on);
    };
    let ways = [
        (
            r#"{"code":-32000,"message":"Authentication required"}"#,
            "is not signed in",
        ),
        (
            r#"{"code":-32603,"message":"fetch failed"}"#,
            "fetch failed. The earlier conversation is kept.",
        ),
        (
            r#"{"code":-32603,"message":"API key not found"}"#,
            "The earlier conversation is kept.",
        ),
    ];
    for (error, says) in ways {
        for writes in [false, true] {
            std::fs::write(&cannot, error).unwrap();
            again(&mut window);
            wait_told(&mut window, says);
            assert!(!told(&window, "does not have this conversation any more"));
            std::fs::remove_file(&cannot).unwrap();
            if writes {
                // Whoever writes at once goes on with the same one.
                tell(&mut window, "hello again");
                wait_for(&mut window, "Yes.");
            } else {
                window.press("Try again");
                wait_for(&mut window, "I said this then.");
            }
            wait_until(&mut window, |app| !app.agent_works());
        }
    }
    let begun = |folder: &Path| {
        let all = heard(folder).into_iter();
        all.filter(|m| m["method"] == "session/new").count()
    };
    assert_eq!(begun(&folder), 1);
    // Some say that it is gone in words only.
    let gone_ =
        r#"{"code":-32603,"message":"Internal error","data":{"details":"Session not found: s1"}}"#;
    std::fs::write(&cannot, gone_).unwrap();
    again(&mut window);
    wait_told(&mut window, "does not have this conversation any more");
    std::fs::remove_file(&cannot).unwrap();
    tell(&mut window, "hello once more");
    wait_for(&mut window, "Yes.");
    assert_eq!(begun(&folder), 2);
    gone(&folder);
}
