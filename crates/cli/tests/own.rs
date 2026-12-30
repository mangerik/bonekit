//! What keeps the files of a person who runs the tests.

#[path = "../../../tests/own.rs"]
mod own;

use std::path::{Path, PathBuf};

#[test]
fn a_test_removes_only_what_it_made() {
    let temp = std::env::temp_dir();
    let mine = temp.join(format!("bonekit-own-{}", std::process::id()));
    let inside = mine.join("a/b");
    std::fs::create_dir_all(&inside).unwrap();
    // Folders that are not there, so that nothing is lost if this ever fails.
    let nowhere = temp.join("bonekit-own-of-somebody-else");
    for other in [
        temp.join("no such folder"),
        nowhere.join("a"),
        mine.join("../no such folder"),
        Path::new(env!("CARGO_TARGET_TMPDIR")).join("../no such folder"),
        PathBuf::from("no such folder"),
        PathBuf::from("/no such folder"),
    ] {
        let tried = std::panic::catch_unwind(|| own::remove(&other));
        assert!(tried.is_err(), "{}", other.display());
    }
    assert!(inside.exists());
    own::remove(&inside).unwrap();
    assert!(mine.join("a").exists());
    own::remove(&mine).unwrap();
    assert!(!mine.exists());
}

/// The settings of a person may stand behind a link, and the tests write into them and take away.
#[cfg(unix)]
#[test]
fn settings_behind_a_link_are_not_ours() {
    let ours = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/settings");
    let here = ours.join(format!("bonekit-{}", std::process::id()));
    std::fs::create_dir_all(&here).unwrap();
    own::settings(&here);
    own::settings(&here.join("not there yet"));
    let away = here.join("away");
    std::os::unix::fs::symlink(std::env::temp_dir(), &away).unwrap();
    let nowhere = here.join("nowhere");
    std::os::unix::fs::symlink("/no such folder", &nowhere).unwrap();
    let tried = [
        away.join("settings"),
        away.clone(),
        nowhere.join("settings"),
    ]
    .map(|folder| std::panic::catch_unwind(|| own::settings(&folder)).is_err());
    // A link is taken away as a file, never with what lies behind it.
    std::fs::remove_file(away).unwrap();
    std::fs::remove_file(nowhere).unwrap();
    own::remove(&here).unwrap();
    assert_eq!(tried, [true; 3]);
}

/// The tests in the file of a program: the module for them at its end, and those that stand alone.
fn tests_in(text: &str) -> String {
    let (before, module) = text.split_once("#[cfg(test)]\nmod ").unwrap_or((text, ""));
    let alone = before.match_indices("#[test]").map(|(at, _)| {
        let line = before[..at].rfind('\n').map_or(0, |n| n + 1);
        let rest = &before[at..];
        // To the bracket that stands as far in as the test does.
        let end = rest.find(&format!("\n{}}}", &before[line..at]));
        &rest[..end.unwrap_or(rest.len())]
    });
    alone.chain([module]).collect()
}

#[test]
fn a_test_that_stands_alone_is_looked_at_too() {
    let text = "fn a() { one }\nmod b {\n    #[test]\n    fn c() {\n        two\n    }\n    three\n}\n#[cfg(test)]\nmod tests { four }";
    let found = tests_in(text);
    assert!(found.contains("two") && found.contains("four"), "{found}");
    assert!(
        !found.contains("one") && !found.contains("three"),
        "{found}"
    );
}

/// Whoever writes the next test finds the way here.
#[test]
fn no_test_removes_a_folder_without_asking() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut left = vec![root.join("editor/tests"), root.join("editor/src")];
    for one in std::fs::read_dir(root.join("crates")).unwrap() {
        let one = one.unwrap().path();
        left.extend(
            [one.join("tests"), one.join("src")]
                .into_iter()
                .filter(|t| t.is_dir()),
        );
    }
    while let Some(folder) = left.pop() {
        for file in std::fs::read_dir(folder).unwrap() {
            let file = file.unwrap().path();
            if file.is_dir() {
                left.push(file);
            } else if file.extension().is_some_and(|e| e == "rs")
                && !file.ends_with("cli/tests/own.rs")
            {
                let text = std::fs::read_to_string(&file).unwrap();
                // A program removes what it has to. Its tests may not.
                let within = file.strip_prefix(&root).unwrap();
                let program = within.iter().any(|p| p == "src") && !file.ends_with("tests.rs");
                let text = match program {
                    true => tests_in(&text),
                    false => text,
                };
                let says = "removes a folder by itself. Use `remove` of tests/own.rs";
                assert!(
                    !text.contains("remove_dir_all"),
                    "{} {says}",
                    file.display()
                );
            }
        }
    }
}
