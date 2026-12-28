//! Joins two changes of one drawing, element by element: that of the hand, and that of an agent or another program. Never
//! by lines, because an agent often writes the whole file anew with other spaces and in another order.

use std::collections::{HashMap, HashSet};

use roxmltree::Node;

use super::parse;

/// The drawing with both changes, and what the hand has kept although the other side changed it too. `base` is what both
/// started from. None if it cannot be joined, and then nothing of `mine` may be written over.
pub fn merge(base: &str, mine: &str, theirs: &str) -> Option<(String, Vec<String>)> {
    if mine == base || mine == theirs {
        return Some((theirs.into(), vec![]));
    }
    if theirs == base {
        return Some((mine.into(), vec![]));
    }
    let (b, m, t) = (parse(base).ok()?, parse(mine).ok()?, parse(theirs).ok()?);
    let roots = [b.root_element(), m.root_element(), t.root_element()];
    if roots.iter().any(|r| r.tag_name().name() != "svg") {
        return None;
    }
    let mut join = Join {
        texts: [base, mine, theirs],
        ids: m
            .descendants()
            .filter_map(|n| Some(n.attribute("id")?.to_string()))
            .collect(),
        kept: vec![],
    };
    let whole = join.group(roots);
    let place = roots[1].range();
    let out = format!("{}{whole}{}", &mine[..place.start], &mine[place.end..]);
    // The same id twice would make one of the two shapes unknown to the compiler.
    let doc = parse(&out).ok()?;
    let mut ids = HashSet::new();
    let mut all = doc.descendants().filter_map(|n| n.attribute("id"));
    all.all(|id| ids.insert(id)).then_some(())?;
    Some((out.clone(), join.kept))
}

type Same<'f> = &'f dyn Fn(&Node, &Node) -> bool;

struct Join<'a> {
    texts: [&'a str; 3],
    /// Every id of mine.
    ids: HashSet<String>,
    kept: Vec<String>,
}

/// One element that has a place in the result: the text before it, and its own.
struct Slot<'a> {
    gap: &'a str,
    text: String,
    /// The number of the element in the base, if it was there.
    of: Option<usize>,
}

fn kids<'a>(el: Node<'a, 'a>) -> Vec<Node<'a, 'a>> {
    el.children().filter(Node::is_element).collect()
}

/// `<g id="arm">`, without what is inside.
fn tag<'a>(text: &'a str, el: Node) -> &'a str {
    let whole = &text[el.range()];
    let inside = el
        .children()
        .next()
        .map(|k| k.range().start - el.range().start);
    whole[..inside.unwrap_or(whole.len())]
        .trim_end_matches("/>")
        .trim_end_matches('>')
        .trim_end()
}

impl<'a> Join<'a> {
    fn text(&self, side: usize, el: Node) -> &'a str {
        &self.texts[side][el.range()]
    }

    /// Which of `from` is which of `to`: the same id, else the same text, else the same kind in the same order.
    fn pairs(&self, from: (usize, &[Node]), to: (usize, &[Node])) -> Vec<Option<usize>> {
        let mut out: Vec<Option<usize>> = vec![None; from.1.len()];
        let mut free: Vec<bool> = vec![true; to.1.len()];
        let ways: [Same; 3] = [
            &|a, b| a.has_attribute("id") && a.attribute("id") == b.attribute("id"),
            &|a, b| self.text(from.0, *a) == self.text(to.0, *b),
            &|a, b| {
                a.tag_name() == b.tag_name() && !(a.has_attribute("id") && b.has_attribute("id"))
            },
        ];
        for same in ways {
            for (i, a) in from
                .1
                .iter()
                .enumerate()
                .filter(|(i, _)| out[*i].is_none())
                .collect::<Vec<_>>()
            {
                let found =
                    to.1.iter()
                        .enumerate()
                        .position(|(n, b)| free[n] && same(a, b));
                if let Some(n) = found {
                    free[n] = false;
                    out[i] = Some(n);
                }
            }
        }
        out
    }

    fn keep(&mut self, el: Node) {
        let name = super::scene::shown(el);
        let name = if name.is_empty() {
            el.tag_name().name()
        } else {
            name
        };
        if !self.kept.iter().any(|k| k == name) {
            self.kept.push(name.into());
        }
    }

    /// A group that both sides have changed, as base, mine and theirs.
    fn group(&mut self, [b, m, t]: [Node<'a, 'a>; 3]) -> String {
        let (base, mine, theirs) = (kids(b), kids(m), kids(t));
        let of_mine = self.pairs((0, &base), (1, &mine));
        let of_theirs = self.pairs((0, &base), (2, &theirs));
        let mut slots: Vec<Slot> = vec![];
        let whole = m.range();
        let mut at = m.children().next().map_or(whole.end, |k| k.range().start);
        for (n, el) in mine.iter().enumerate() {
            let gap = &self.texts[1][at..el.range().start];
            at = el.range().end;
            let was = of_mine.iter().position(|x| *x == Some(n));
            let text = self.text(1, *el);
            let Some(was) = was else {
                slots.push(Slot {
                    gap,
                    text: text.into(),
                    of: None,
                });
                continue;
            };
            let before = self.text(0, base[was]);
            let new = match of_theirs[was].map(|i| theirs[i]) {
                None if text == before => {
                    // What stands around it is not theirs to delete.
                    let left = gap.trim_end();
                    if !left.is_empty() {
                        slots.push(Slot {
                            gap: left,
                            text: String::new(),
                            of: None,
                        });
                    }
                    continue;
                }
                None => {
                    self.keep(*el);
                    text.to_string()
                }
                Some(other) => {
                    let now = self.text(2, other);
                    if now == before || now == text {
                        text.to_string()
                    } else if text == before {
                        now.to_string()
                    } else if ["g", "defs"].contains(&el.tag_name().name())
                        && el.tag_name() == other.tag_name()
                    {
                        self.group([base[was], *el, other])
                    } else {
                        self.keep(*el);
                        text.to_string()
                    }
                }
            };
            slots.push(Slot {
                gap,
                text: new,
                of: Some(was),
            });
        }
        self.reorder(&mut slots, &of_theirs);
        self.bring_new(&mut slots, &base, &theirs, &of_theirs, &mine);
        let own = self.text(1, m);
        let end = match m.children().next() {
            Some(_) => &self.texts[1][at..whole.end],
            None => "",
        };
        // The tag of the group itself is one more thing that both may have changed.
        let [was, my, their] = [(0, b), (1, m), (2, t)].map(|(side, el)| tag(self.texts[side], el));
        let mut open = my;
        if their != was && their != my {
            if my == was {
                open = their;
            } else {
                self.keep(m);
            }
        }
        let after_tag = &own[my.len()..];
        let slots: String = slots
            .iter()
            .map(|s| format!("{}{}", s.gap, s.text))
            .collect();
        match m.children().next() {
            Some(first) => {
                let rest = &after_tag[..first.range().start - whole.start - my.len()];
                format!("{open}{rest}{slots}{end}")
            }
            None if slots.is_empty() => format!("{open}{after_tag}"),
            None => {
                let name = own[1..]
                    .split(|c: char| c.is_whitespace() || "/>".contains(c))
                    .next()
                    .unwrap_or("g");
                format!("{open}>{slots}\n</{name}>")
            }
        }
    }

    /// Takes over the order of the other side, if only that one has changed it.
    fn reorder(&self, slots: &mut [Slot], of_theirs: &[Option<usize>]) {
        let common: Vec<usize> = (0..slots.len())
            .filter(|i| slots[*i].of.is_some_and(|b| of_theirs[b].is_some()))
            .collect();
        let mine: Vec<usize> = common.iter().filter_map(|i| slots[*i].of).collect();
        if !mine.is_sorted() {
            return;
        }
        let mut wanted = mine.clone();
        wanted.sort_by_key(|b| of_theirs[*b]);
        if wanted == mine {
            return;
        }
        let texts: HashMap<usize, String> = common
            .iter()
            .map(|i| {
                (
                    slots[*i].of.unwrap_or(0),
                    std::mem::take(&mut slots[*i].text),
                )
            })
            .collect();
        for (i, b) in common.into_iter().zip(wanted) {
            slots[i].text.clone_from(&texts[&b]);
            slots[i].of = Some(b);
        }
    }

    /// What only the other side has, each after the one that it follows there.
    fn bring_new(
        &mut self,
        slots: &mut Vec<Slot<'a>>,
        base: &[Node<'a, 'a>],
        theirs: &[Node<'a, 'a>],
        of_theirs: &[Option<usize>],
        mine: &[Node<'a, 'a>],
    ) {
        let mut after: Option<usize> = None;
        // Numbers of the slots move while new ones come in, so the place is kept as a number too.
        for (n, el) in theirs.iter().enumerate() {
            let was = of_theirs.iter().position(|x| *x == Some(n));
            if let Some(was) = was {
                if let Some(at) = slots.iter().position(|s| s.of == Some(was)) {
                    after = Some(at);
                } else if self.text(0, base[was]) != self.text(2, *el) {
                    // The hand has deleted it, and that counts.
                    self.keep(*el);
                }
                continue;
            }
            let text = self.text(2, *el);
            if mine.iter().any(|m| self.text(1, *m) == text) {
                continue;
            }
            // Both may have called something new by the same name.
            let mut text = text.to_string();
            for id in el.descendants().filter_map(|n| n.attribute("id")) {
                if self.ids.contains(id) {
                    let new = super::edit::fresh(id, &mut self.ids);
                    text = text.replace(&format!("id=\"{id}\""), &format!("id=\"{new}\""));
                    for end in ['"', '\'', ')'] {
                        text = text.replace(&format!("#{id}{end}"), &format!("#{new}{end}"));
                    }
                }
            }
            let at = after.map_or(0, |a| a + 1);
            let space = slots.get(at.saturating_sub(1)).map_or("\n", |s| {
                let blank = &s.gap[s.gap.trim_end().len()..];
                if blank.is_empty() { "\n" } else { blank }
            });
            slots.insert(
                at,
                Slot {
                    gap: space,
                    text,
                    of: None,
                },
            );
            after = Some(at);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svg(inside: &str) -> String {
        format!("<svg xmlns=\"http://www.w3.org/2000/svg\">\n{inside}\n</svg>\n")
    }

    const BASE: &str = "<!-- a dog -->\n<g id=\"tail\"><path d=\"M0 0\"/></g>\n<g id=\"body\">\n  <path id=\"belly\" d=\"M1 1\"/>\n  <path id=\"back\" d=\"M2 2\"/>\n</g>\n<circle r=\"4\"/>";

    fn joined(mine: &str, theirs: &str) -> (String, Vec<String>) {
        merge(&svg(BASE), &svg(mine), &svg(theirs)).unwrap()
    }

    #[test]
    fn each_side_keeps_what_only_it_has_changed() {
        let mine = BASE.replace("M1 1", "M9 9");
        // The agent has written the whole file anew, and changed the tail and the back.
        let theirs = "<g   id=\"body\"><path id=\"belly\" d=\"M1 1\"/><path id=\"back\" d=\"M5 5\"/></g><g id=\"tail\"><path d=\"M7 7\"/></g><circle r=\"4\"/>";
        let (text, kept) = joined(&mine, theirs);
        assert!(kept.is_empty(), "{kept:?}");
        for part in [
            "<!-- a dog -->",
            "M9 9",
            "M5 5",
            "M7 7",
            "\n  <path id=\"back\"",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("M1 1") && !text.contains("M2 2") && !text.contains("M0 0"));
        // Its order counts too, for nobody else has changed that.
        assert!(text.find("\"body\"") < text.find("\"tail\""));
    }

    #[test]
    fn the_hand_wins_and_what_it_kept_is_named() {
        let mine = BASE.replace("M1 1", "M9 9").replace("r=\"4\"", "r=\"5\"");
        let theirs = BASE
            .replace("M1 1", "M8 8")
            .replace("r=\"4\"", "r=\"6\"")
            .replace("M0 0", "M3 3");
        let (text, kept) = joined(&mine, &theirs);
        assert_eq!(kept, ["belly", "circle"]);
        assert_eq!(text, svg(&mine.replace("M0 0", "M3 3")));
    }

    #[test]
    fn new_shapes_of_both_sides_stay_and_deleted_ones_go() {
        let mine = format!("{BASE}\n<rect id=\"mine\"/>");
        let theirs = BASE
            .replace("<circle r=\"4\"/>", "<path id=\"theirs\"/>")
            .replace("\n<g id=\"body\"", "\n<path id=\"ear\"/>\n<g id=\"body\"");
        let (text, kept) = joined(&mine, &theirs);
        assert!(kept.is_empty());
        assert!(
            text.contains("mine") && text.contains("theirs") && !text.contains("circle"),
            "{text}"
        );
        let order =
            ["\"tail\"", "\"ear\"", "\"body\"", "\"theirs\""].map(|id| text.find(id).unwrap());
        assert!(order.is_sorted(), "{text}");
        // Deleted by hand and changed by the agent: gone, and said.
        let mine = BASE.replace("<g id=\"tail\"><path d=\"M0 0\"/></g>\n", "");
        let (text, kept) = joined(&mine, &BASE.replace("M0 0", "M3 3"));
        assert!(!text.contains("tail"));
        assert_eq!(kept, ["tail"]);
        // Deleted by the agent and changed by hand: it stays.
        let (text, kept) = joined(
            &BASE.replace("r=\"4\"", "r=\"5\""),
            &BASE.replace("<circle r=\"4\"/>", ""),
        );
        assert!(text.contains("r=\"5\""));
        assert_eq!(kept, ["circle"]);
    }

    #[test]
    fn an_empty_canvas_takes_what_comes_and_nonsense_is_refused() {
        let blank = svg("");
        let (text, _) = merge(&blank, &svg("<rect/>"), &svg("<path/>")).unwrap();
        assert!(
            text.contains("<rect/>") && text.contains("<path/>"),
            "{text}"
        );
        assert!(merge(&blank, &svg("<rect/>"), "<svg><g>").is_none());
        // Two shapes of one name cannot both have it.
        let new = merge(&blank, &svg("<rect id=\"a\"/>"), &svg("<path id=\"a\"/>"))
            .unwrap()
            .0;
        assert!(
            new.contains("<rect id=\"a\"/>") && new.contains("<path id=\"a-2\"/>"),
            "{new}"
        );
        let group = "<g id=\"a\"/>";
        let (text, _) = merge(
            &svg(group),
            &svg("<g id=\"a\"><rect/></g>"),
            &svg("<g id=\"a\" fill=\"red\"/>"),
        )
        .unwrap();
        assert_eq!(text, svg("<g id=\"a\" fill=\"red\"><rect/></g>"));
    }
}
