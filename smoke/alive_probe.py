"""The press of Take back as Window::press does it, step by step, with the place of the button at the look and after each frame."""
f = 'editor/tests/alive.rs'; s = open(f, encoding='utf8').read()
a = '        test.window.press("Take back");\n        test.window.run(5);\n'; i = s.index(a, s.index('fn nothing_is_lost_and_nothing_half_made'))
new = '''        let card = |t: &Test| t.window.harness.query_by_label("Take back").map(|n| n.rect());
        test.window.harness.get_by_label("Take back").scroll_to_me();
        test.window.run(20);
        let look = card(&test);
        let note = test.said("Another character is in");
        test.window.harness.get_by_label("Take back").click();
        let mut seen = Vec::new();
        for _ in 0..3 {
            test.window.run(1);
            seen.push((card(&test), test.said("Another character is in")));
        }
        test.window.run(5);
        if test.text() != DOG.before {
            eprintln!("LEFT {how}: look {look:?} note {note}; frames {seen:?}; asks {} {}", test.said("You have changed"), test.said("Take all of it back"));
            test.window.picture(&format!("alive-after-{how}"));
            test.window.press("Take back");
            test.window.run(5);
            eprintln!("LEFT {how}: a second press takes it back: {} {}", test.text() == DOG.before, test.disk() == DOG.before);
            panic!("LEFT {how}");
        }
'''
open(f, 'w', encoding='utf8').write(s[:i] + new + s[i + len(a):])
