//! The same character in two or three windows while an agent works in the first.

use std::path::PathBuf;

use eframe::egui::Context;

use super::Document;
use crate::document::FILES;

const DATA: &str =
    "[bones]\narm = [\"body\", [10, 20]]\nhead = [\"body\", [10, 5]]\n\n[walk]\nlength = 1\n";
const DRAWING: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 90 90\"><path id=\"a\" d=\"M1 1h9v9z\"/><path id=\"b\" d=\"M5 5h9v9z\"/></svg>";
const DOT: &str = "<path id=\"dot\" d=\"M3 3h9v9z\"/></svg>";

fn arm(text: &str, at: u32) -> String {
    text.replace("[10, 20]", &format!("[{at}, 20]"))
}

fn head(text: &str, at: u32) -> String {
    text.replace("[10, 5]", &format!("[10, {at}]"))
}

fn slower(text: &str) -> String {
    text.replace("length = 1\n", "length = 2\n")
}

/// The first one is the window with the agent.
struct Windows {
    folder: PathBuf,
    all: Vec<Document>,
}

impl Windows {
    fn open(test: &str) -> Windows {
        let folder = format!("bonekit-two-{test}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let _ = crate::own::remove(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        for (file, text) in FILES.iter().zip([DATA, DRAWING]) {
            std::fs::write(folder.join(file), text).unwrap();
        }
        let open = |_| Document::open(&folder, &Context::default());
        let mut all: Vec<Document> = (0..3).map(open).collect();
        all[0].watch();
        Windows { folder, all }
    }

    /// Nobody saves it yet.
    fn changes(&mut self, window: usize, text: String) {
        self.all[window].edit(text);
        self.all[window].end_gesture();
    }

    fn saves(&mut self, window: usize, text: String) {
        self.changes(window, text);
        self.all[window].save();
    }

    fn draws(&mut self, window: usize, text: String) {
        self.all[window].draw(text);
        self.all[window].end_gesture();
    }

    fn look(&mut self) {
        for _ in 0..3 {
            for one in &mut self.all {
                one.look_now();
                one.ask_around();
            }
        }
    }

    fn agent(&mut self, file: usize, text: &str) {
        std::fs::write(self.folder.join(FILES[file]), text).unwrap();
        self.look();
    }

    fn disk(&self, file: usize) -> String {
        std::fs::read_to_string(self.folder.join(FILES[file])).unwrap()
    }

    fn asks(&self) -> Option<String> {
        self.all[0].clash.as_ref().and_then(|c| c.about())
    }

    /// Nobody is asked any more, and all have what is on the disk.
    #[track_caller]
    fn agree_on(&mut self, want: &str) {
        self.look();
        assert_eq!(self.disk(0), want);
        for one in &self.all {
            assert_eq!([&one.text, &one.drawing], [want, &self.disk(1)]);
            assert!(one.clash.is_none() && one.replaced.is_none());
        }
    }

    fn end(self) {
        drop(self.all);
        crate::own::remove(&self.folder).unwrap();
    }
}

#[test]
fn a_change_that_is_not_saved_yet_stays_beside_a_save_of_another_window() {
    for looks in [true, false] {
        let mut w = Windows::open("unsaved");
        w.changes(0, arm(DATA, 11));
        w.saves(1, head(DATA, 7));
        if looks {
            w.look();
            assert!(w.all[0].unsaved() && w.asks().is_none());
        }
        w.all[0].save();
        w.agree_on(&arm(&head(DATA, 7), 11));
        w.end();
    }
    // The same thing in both: the person is asked, also after the agent has changed it too.
    for agent in [false, true] {
        let mut w = Windows::open("unsaved-same");
        w.changes(0, head(DATA, 8));
        w.saves(1, arm(&head(DATA, 7), 11));
        w.look();
        w.all[0].save();
        assert!(w.all[0].clash.is_some() && w.disk(0) == arm(&head(DATA, 7), 11));
        if agent {
            w.agent(0, &arm(DATA, 12));
            assert_eq!(w.asks().unwrap(), "the joint arm and the joint head");
            w.all[0].settle_clash(true);
            w.agree_on(&arm(&head(DATA, 8), 11));
        }
        w.end();
    }
}

#[test]
fn an_answer_after_the_end_of_the_agent_is_one_for_all() {
    let mut w = Windows::open("end");
    w.saves(1, head(DATA, 7));
    w.look();
    w.agent(0, &slower(&head(DATA, 9)));
    w.all[0].watch_ends();
    w.look();
    assert_eq!(w.asks().unwrap(), "the joint head");
    w.all[1].settle_replaced(true);
    // The rest of the work of the agent stays.
    w.agree_on(&slower(&head(DATA, 7)));
    w.end();
}

#[test]
fn the_window_is_asked_that_has_saved_it() {
    let mut w = Windows::open("whose");
    w.saves(1, head(DATA, 7));
    w.look();
    w.saves(2, arm(&head(DATA, 7), 11));
    w.look();
    let now = arm(&head(DATA, 7), 11);
    w.saves(0, slower(&now));
    w.agent(0, &slower(&arm(&head(DATA, 9), 11)));
    assert_eq!(w.all[1].replaced_in_words(), "the joint head");
    assert!(w.all[2].replaced.is_none());
    // Both have something to say to the next one.
    w.agent(0, &slower(&arm(&head(DATA, 9), 12)));
    assert_eq!(w.all[1].replaced_in_words(), "the joint head");
    assert_eq!(w.all[2].replaced_in_words(), "the joint arm");
    // One answers its own, and the other question stays.
    w.all[1].settle_replaced(false);
    w.look();
    assert!(w.asks().is_some() && w.all[2].replaced.is_some());
    w.all[2].settle_replaced(true);
    w.look();
    assert_eq!(w.asks().unwrap(), "the joint head");
    w.all[0].settle_clash(false);
    w.agree_on(&slower(&arm(&head(DATA, 9), 11)));
    w.end();
}

/// Whatever is saved elsewhere while the question stands is there with every answer.
#[test]
fn a_save_while_the_question_stands_stays() {
    for ends in [false, true] {
        for answer in 0..4 {
            let mut w = Windows::open("stands");
            w.saves(1, head(DATA, 7));
            w.look();
            w.agent(0, &head(DATA, 9));
            if ends {
                w.all[0].watch_ends();
            }
            let text = w.all[2].text.clone();
            w.saves(2, arm(&text, 11));
            w.draws(2, DRAWING.replace("M5 5", "M6 6"));
            w.all[2].save();
            w.look();
            assert_eq!(w.asks().unwrap(), "the joint head");
            match answer {
                0 | 3 => w.all[1].settle_replaced(answer == 0),
                one => w.all[0].settle_clash(one == 1),
            }
            w.agree_on(&arm(&head(DATA, if answer >= 2 { 9 } else { 7 }), 11));
            assert!(w.disk(1).contains("M6 6"));
            w.end();
        }
    }
}

#[test]
fn what_is_drawn_and_not_saved_stays_when_mine_comes_back() {
    let mut w = Windows::open("stroke");
    w.saves(1, head(DATA, 7));
    w.look();
    w.draws(1, DRAWING.replace("M1 1", "M2 2"));
    w.agent(0, &head(DATA, 9));
    w.all[1].settle_replaced(true);
    assert!(w.all[1].drawing.contains("M2 2"));
    w.agree_on(&head(DATA, 7));
    w.end();
}

#[test]
fn a_shape_is_asked_about_as_a_joint_is() {
    for (ends, answer) in [(false, 0), (true, 0), (false, 1), (true, 1), (true, 2)] {
        let mut w = Windows::open("shape");
        let drawn = |to: &str| DRAWING.replace("M1 1", to);
        w.draws(1, drawn("M2 2"));
        w.all[1].save();
        w.look();
        w.agent(1, &drawn("M4 4").replace("</svg>", DOT));
        assert!(w.asks().is_some());
        if ends {
            w.all[0].watch_ends();
        }
        let other = w.all[2].drawing.replace("M5 5", "M6 6");
        w.draws(2, other);
        w.all[2].save();
        w.look();
        assert!(w.all[1].replaced.is_some() && w.all[2].replaced.is_none());
        match answer {
            0 => w.all[1].settle_replaced(true),
            one => w.all[0].settle_clash(one == 1),
        }
        w.agree_on(DATA);
        let now = w.disk(1);
        let want = if answer == 2 { "M4 4" } else { "M2 2" };
        assert!(now.contains(want) && now.contains("M6 6"), "{now}");
        // The first window goes back to what it had before this file, as it always did.
        assert!(answer == 1 || now.contains("M3 3"), "{now}");
        w.end();
    }
}

#[test]
fn a_save_just_before_the_message_is_the_persons() {
    let mut w = Windows::open("before");
    w.all[0].watch_ends();
    w.saves(1, head(DATA, 7));
    w.all[0].watch();
    w.agent(0, &slower(&head(DATA, 7)));
    let before = w.all[0].watch_ends().before.unwrap();
    assert_eq!(before[0], head(DATA, 7));
    w.end();
}

#[cfg(unix)]
#[test]
fn a_window_that_cannot_be_told_is_named_beside_saved() {
    use std::os::unix::fs::PermissionsExt;
    let mut w = Windows::open("untold");
    let inbox = crate::settings::beside_lock(&w.all[0].path, w.all[0].place.number, "saves");
    let inbox = inbox.unwrap();
    let may = |mode| std::fs::set_permissions(&inbox, std::fs::Permissions::from_mode(mode));
    may(0o555).unwrap();
    w.saves(1, head(DATA, 7));
    may(0o755).unwrap();
    let says = w.all[1].notice.clone().unwrap();
    assert!(says.starts_with("Saved, but an agent in another window"));
    w.end();
}
