//! Joins two changes of one drawing, element by element: that of the hand, and that of an agent or another program. Never
//! by lines, because an agent often writes the whole file anew with other spaces and in another order.

use std::collections::{HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};

use roxmltree::{Document, Node, NodeId};

use super::edit::words::is_words;
use super::parse;
use super::scene::{Scene, listed};

/// The drawing with both changes, and what the hand has kept although the other side changed it too. `base` is what both
/// started from. None if it cannot be joined, and then nothing of `mine` may be written over.
pub fn merge(base: &str, mine: &str, theirs: &str) -> Option<(String, Vec<String>)> {
    if mine == base || mine == theirs {
        return Some((theirs.into(), vec![]));
    }
    if theirs == base {
        return Some((mine.into(), vec![]));
    }
    join(base, mine, theirs, &[])
}

/// The same for the answer to a request. It always begins with the text of the hand, so a file that was only written in
/// another way changes nothing, and spaces and comments stay as they were. If the request was about some parts, given by
/// their ids, then nothing else goes away by it: an agent that writes the whole file anew may leave something out.
pub fn join(
    base: &str,
    mine: &str,
    theirs: &str,
    given: &[String],
) -> Option<(String, Vec<String>)> {
    let (b, m, t) = (parse(base).ok()?, parse(mine).ok()?, parse(theirs).ok()?);
    let roots = [b.root_element(), m.root_element(), t.root_element()];
    if roots.iter().any(|r| r.tag_name().name() != "svg") {
        return None;
    }
    let mut join = Join {
        texts: [base, mine, theirs],
        forms: [&b, &m, &t].map(forms),
        ids: m
            .descendants()
            .filter_map(|n| Some(n.attribute("id")?.to_string()))
            .collect(),
        gone: HashSet::new(),
        kept: vec![],
        given,
        there: there(&t),
    };
    let mut whole = join.group(roots);
    // What the other side has moved into another group is the same thing there and keeps its name, by which
    // character.toml knows it. Which of mine go is known only now.
    if !join.gone.is_empty() {
        let ids = m.descendants().filter_map(|n| n.attribute("id"));
        join.ids = ids
            .filter(|id| !join.gone.contains(*id))
            .map(String::from)
            .collect();
        join.kept.clear();
        whole = join.group(roots);
    }
    let place = roots[1].range();
    let out = format!("{}{whole}{}", &mine[..place.start], &mine[place.end..]);
    // The same id twice would make one of the two shapes unknown to the compiler, unless the hand had it so already.
    let twice = |doc: &Document| {
        let mut ids = HashSet::new();
        let all = doc.descendants().filter_map(|n| n.attribute("id"));
        all.filter(|id| !ids.insert(id.to_string())).count()
    };
    (twice(&parse(&out).ok()?) <= twice(&m)).then_some((out, join.kept))
}

/// The ids and the forms of everything in a drawing.
fn there(doc: &Document) -> (HashSet<String>, HashSet<u64>) {
    let ids = doc.descendants().filter_map(|n| n.attribute("id"));
    (
        ids.map(String::from).collect(),
        forms(doc).into_values().collect(),
    )
}

type Same<'f> = &'f dyn Fn(&Node, &Node) -> bool;
/// A number for each element. Two with the same one say the same, however they are written.
type Forms = HashMap<NodeId, u64>;

/// A value without what only its writer likes: spaces and commas beside a letter, and capitals in a colour.
fn plain(name: &str, value: &str) -> String {
    if ["class", "id"].contains(&name) {
        return value.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    let mut out = String::with_capacity(value.len());
    let mut gap = false;
    for c in value.trim().chars() {
        if c.is_whitespace() || c == ',' {
            gap = true;
            continue;
        }
        let number = |c: char| c.is_ascii_digit() || c == '.';
        if gap && out.ends_with(number) && (number(c) || c == '-') {
            out.push(' ');
        }
        gap = false;
        out.push(c);
    }
    match out.starts_with('#') {
        true => out.to_ascii_lowercase(),
        false => out,
    }
}

fn form_of_tag(el: Node) -> u64 {
    let mut all: Vec<_> = el
        .attributes()
        .map(|a| (a.namespace(), a.name(), plain(a.name(), a.value())))
        .collect();
    all.sort();
    let mut out = DefaultHasher::new();
    (el.tag_name().name(), all).hash(&mut out);
    out.finish()
}

fn forms(doc: &Document) -> Forms {
    let mut out = Forms::new();
    // What lies inside comes later in the document, so it is known first this way round.
    let all: Vec<Node> = doc.descendants().filter(|n| n.is_element()).collect();
    for el in all.into_iter().rev() {
        let mut form = DefaultHasher::new();
        form_of_tag(el).hash(&mut form);
        for kid in el.children() {
            if kid.is_element() {
                out[&kid.id()].hash(&mut form);
            } else if let Some(text) = kid.text().filter(|t| kid.is_text() && !t.trim().is_empty())
            {
                plain("", text).hash(&mut form);
            }
        }
        out.insert(el.id(), form.finish());
    }
    out
}

/// Which of `from` is which of `to`: the same id, else the same form, else the same kind in the same order.
fn pairs(from: (&Forms, &[Node]), to: (&Forms, &[Node])) -> Vec<Option<usize>> {
    let mut out: Vec<Option<usize>> = vec![None; from.1.len()];
    let mut free: Vec<bool> = vec![true; to.1.len()];
    let ways: [Same; 3] = [
        &|a, b| a.has_attribute("id") && a.attribute("id") == b.attribute("id"),
        &|a, b| from.0[&a.id()] == to.0[&b.id()],
        &|a, b| a.tag_name() == b.tag_name() && !(a.has_attribute("id") && b.has_attribute("id")),
    ];
    for same in ways {
        for (i, a) in from.1.iter().enumerate() {
            if out[i].is_some() {
                continue;
            }
            let mut all = to.1.iter().enumerate();
            if let Some((n, _)) = all.find(|(n, b)| free[*n] && same(a, b)) {
                free[n] = false;
                out[i] = Some(n);
            }
        }
    }
    out
}

/// What a person sees differently: the elements of the drawing before and of the one after it, by their numbers, each as
/// far out as all of it has changed. Both are given with what was read from them.
pub fn changes(before: (&str, &Scene), after: (&str, &Scene)) -> [Vec<usize>; 2] {
    let (Ok(a), Ok(b)) = (parse(before.0), parse(after.0)) else {
        return [vec![], vec![]];
    };
    let sides = [(&a, before.1), (&b, after.1)].map(|(doc, scene)| Side {
        nodes: listed(doc).into_iter().map(|n| n.0).collect(),
        forms: forms(doc),
        scene,
    });
    let mut out = [vec![], vec![]];
    compare(&sides, [0, 0], &mut out);
    out.map(|mut all| {
        all.sort_unstable();
        all.dedup();
        all
    })
}

struct Side<'a> {
    nodes: Vec<Node<'a, 'a>>,
    forms: Forms,
    scene: &'a Scene,
}

/// Two groups that are the same one before and after. Says whether nothing in them has stayed as it was.
fn compare(sides: &[Side; 2], groups: [usize; 2], out: &mut [Vec<usize>; 2]) -> bool {
    let kids = [0, 1].map(|s| sides[s].scene.kids(groups[s]).collect::<Vec<_>>());
    let nodes = [0, 1].map(|s| {
        let all = kids[s].iter().map(|i| sides[s].nodes[*i]);
        all.collect::<Vec<_>>()
    });
    let which = pairs((&sides[0].forms, &nodes[0]), (&sides[1].forms, &nodes[1]));
    let had = [out[0].len(), out[1].len()];
    let mut stays = false;
    let mut gone: Vec<usize> = vec![];
    let common: Vec<usize> = which.iter().flatten().copied().collect();
    let mut order = common.clone();
    order.sort_unstable();
    for (n, i) in kids[0].iter().enumerate() {
        let Some(other) = which[n] else {
            gone.push(*i);
            continue;
        };
        let j = kids[1][other];
        let (a, b) = (&sides[0].scene.elements[*i], &sides[1].scene.elements[j]);
        let at = common.iter().position(|c| *c == other);
        let moved = at.is_some_and(|at| order[at] != other);
        if a.kind != b.kind
            || a.hidden != b.hidden
            || moved
            || (!a.is_group() && a.looks != b.looks)
            // Words are one thing, whichever of their letters are others now.
            || ([a, b].iter().any(|e| e.words.is_some())
                && sides[0].forms[&nodes[0][n].id()] != sides[1].forms[&nodes[1][other].id()])
        {
            out[0].push(*i);
            out[1].push(j);
        } else if !a.is_group() || !compare(sides, [*i, j], out) {
            stays = true;
        }
    }
    let new = (0..kids[1].len()).filter(|n| !common.contains(n));
    out[0].extend(gone);
    out[1].extend(new.map(|n| kids[1][n]));
    let whole = !stays && groups[0] != 0 && (out[0].len(), out[1].len()) != (had[0], had[1]);
    if whole {
        for s in [0, 1] {
            out[s].truncate(had[s]);
            out[s].push(groups[s]);
        }
    }
    whole
}

struct Join<'a> {
    texts: [&'a str; 3],
    forms: [Forms; 3],
    /// Every id of mine that stays.
    ids: HashSet<String>,
    /// The ids of what is not taken from mine, because the other side has deleted, moved or changed it.
    gone: HashSet<String>,
    kept: Vec<String>,
    /// The parts that the request was about, or none if it was about no part.
    given: &'a [String],
    /// What the other side has anywhere.
    there: (HashSet<String>, HashSet<u64>),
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

    fn form(&self, side: usize, el: Node) -> u64 {
        self.forms[side][&el.id()]
    }

    /// Whether it is one of the parts that were given.
    fn is_given(&self, el: Node) -> bool {
        el.attribute("id")
            .is_some_and(|id| self.given.iter().any(|g| g == id))
    }

    /// Whether the other side has left out something that was not its to take away, and has not put it somewhere else.
    fn left_out(&self, el: Node) -> bool {
        let elsewhere = match el.attribute("id") {
            Some(id) => self.there.0.contains(id),
            None => self.there.1.contains(&self.form(1, el)),
        };
        !self.given.is_empty() && !self.is_given(el) && !elsewhere
    }

    fn goes(&mut self, el: Node) {
        let ids = el.descendants().filter_map(|n| n.attribute("id"));
        self.gone.extend(ids.map(String::from));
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
        let of_mine = pairs((&self.forms[0], &base), (&self.forms[1], &mine));
        let of_theirs = pairs((&self.forms[0], &base), (&self.forms[2], &theirs));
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
            let (before, own) = (self.form(0, base[was]), self.form(1, *el));
            let new = match of_theirs[was].map(|i| theirs[i]) {
                None if own == before && !self.left_out(*el) => {
                    self.goes(*el);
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
                    let now = self.form(2, other);
                    if now == before || now == own {
                        text.to_string()
                    } else if (own != before || !self.given.is_empty())
                        && !self.is_given(*el)
                        && ["g", "defs"].contains(&el.tag_name().name())
                        && el.tag_name() == other.tag_name()
                        // The letters of two different words must not be mixed.
                        && !is_words(*el)
                        && !is_words(other)
                    {
                        self.group([base[was], *el, other])
                    } else if own == before {
                        self.goes(*el);
                        self.text(2, other).to_string()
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
        let [my, their] = [(1, m), (2, t)].map(|(side, el)| tag(self.texts[side], el));
        let mut open = my;
        let [was, mine, theirs] = [b, m, t].map(form_of_tag);
        if theirs != was && theirs != mine {
            if mine == was {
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
                } else if self.form(0, base[was]) != self.form(2, *el) {
                    // The hand has deleted it, and that counts.
                    self.keep(*el);
                }
                continue;
            }
            let text = self.text(2, *el);
            if mine.iter().any(|m| self.form(1, *m) == self.form(2, *el)) {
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
    fn letters_of_two_words_are_not_mixed() {
        let words = |says: &str, d: &str, at: &str| {
            let letters: String = d
                .chars()
                .map(|c| format!("<path d=\"M{c} 0H9V9Z\"/>"))
                .collect();
            format!("<circle r=\"4\"/><g id=\"label\" data-text=\"{says}\"{at}>{letters}</g>")
        };
        let base = words("abc", "123", "");
        let mine = words("abc", "123", " fill=\"red\"");
        let theirs = words("abd", "124", "");
        // The hand has coloured it and the agent has written other words: one of both, and it is said.
        let to = |s: &str| merge(&svg(&base), &svg(s), &svg(&theirs)).unwrap();
        assert_eq!(to(&mine), (svg(&mine), vec!["label".to_string()]));
        assert_eq!(to(&base).0, svg(&theirs));
        // Also in the answer to a request about something else.
        let (text, kept) =
            join(&svg(&base), &svg(&mine), &svg(&theirs), &["other".into()]).unwrap();
        assert_eq!((text, kept), (svg(&mine), vec!["label".into()]));
        // And seen as one thing.
        let [a, b] = [&base, &theirs].map(|s| (svg(s), Scene::read(&svg(s), None).unwrap()));
        assert_eq!(changes((&a.0, &a.1), (&b.0, &b.1)), [vec![2], vec![2]]);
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

    #[test]
    fn a_file_that_is_only_written_in_another_way_changes_nothing() {
        let mine = svg(
            "<path d=\"M1,1 L 2 -3\" fill=\"#D98A45\" id=\"a\"/>\n<!-- mine -->\n<g id=\"b\"><rect width=\"3\"/></g>",
        );
        let theirs = svg(
            "<path id=\"a\" fill=\"#d98a45\" d=\"M 1 1 L 2,-3\"></path><g id=\"b\">\n\n<rect  width=\"3\" /></g>",
        );
        assert_eq!(
            join(&mine, &mine, &theirs, &[]),
            Some((mine.clone(), vec![]))
        );
        // One shape of it is really another one.
        let (text, kept) = join(&mine, &mine, &theirs.replace("\"3\"", "\"4\""), &[]).unwrap();
        assert!(kept.is_empty());
        assert!(
            text.contains("<!-- mine -->") && text.contains("M1,1 L 2 -3"),
            "{text}"
        );
        assert!(text.contains("width=\"4\""), "{text}");
    }

    #[test]
    fn what_was_done_can_be_taken_back_after_more_was_drawn() {
        let before = svg(BASE);
        let answer = svg(&BASE
            .replace("M0 0", "M3 3")
            .replace("M2 2", "M4 4")
            .replace(
                "<circle r=\"4\"/>",
                "<circle r=\"4\"/>\n<path id=\"hat\" d=\"M6 6\"/>",
            ));
        // The hand goes on: another belly, a new shape, and one of those of the agent.
        let now = answer
            .replace("M1 1", "M9 9")
            .replace("M4 4", "M5 5")
            .replace("</svg>", "<rect id=\"new\"/>\n</svg>");
        let (text, kept) = join(&answer, &now, &before, &[]).unwrap();
        assert_eq!(kept, ["back"]);
        for part in ["M0 0", "M9 9", "M5 5", "\"new\""] {
            assert!(text.contains(part), "{part}: {text}");
        }
        assert!(!text.contains("hat") && !text.contains("M3 3"), "{text}");
    }

    #[test]
    fn what_the_other_side_has_moved_keeps_its_name() {
        // The agent has put everything into one group, and the hand has drawn on.
        let base = svg("<path id=\"leg\" d=\"M1 1\"/>\n<path id=\"eye\" d=\"M2 2\"/>");
        let mine = base.replace("</svg>", "<rect id=\"new\"/>\n</svg>");
        let theirs = svg(
            "<g id=\"all\"><path id=\"eye\" d=\"M2 2\"/><g id=\"hind\"><path id=\"leg\" d=\"M1 1\"/></g></g>",
        );
        let (text, kept) = join(&base, &mine, &theirs, &[]).unwrap();
        assert!(kept.is_empty());
        for id in ["leg", "eye", "all", "hind", "new"] {
            assert_eq!(text.matches(&format!("id=\"{id}\"")).count(), 1, "{text}");
        }
        assert!(!text.contains("-2"), "{text}");
        // And back again, with one more shape.
        let more = text.replace("</svg>", "<rect id=\"sun\"/>\n</svg>");
        let (back, _) = join(&theirs, &more, &base, &[]).unwrap();
        assert!(!back.contains("-2") && !back.contains("\"all\""), "{back}");
        assert!(
            ["leg", "eye", "new", "sun"]
                .iter()
                .all(|id| back.contains(id))
        );
        // What the hand has changed in the meantime stays, and only then there are two of one name.
        let mine = base.replace("M1 1", "M9 9");
        let (text, kept) = join(&base, &mine, &theirs, &[]).unwrap();
        assert_eq!(kept, ["leg"]);
        assert!(
            text.contains("M9 9") && text.contains("\"leg-2\""),
            "{text}"
        );
    }

    #[test]
    fn what_has_changed_is_found_by_what_can_be_seen() {
        let base = "<style>.a{fill:#ff0000}</style><path id=\"ear\" class=\"a\" d=\"M0 0h9v9z\"/><g id=\"legs\"><path d=\"M20 0h9v9z\"/><path d=\"M40 0h9v9z\"/></g><path id=\"tail\" d=\"M60 0h9v9z\"/>";
        let found = |new: &str| {
            let (a, b) = (svg(base), svg(new));
            let read = |text: &str| Scene::read(text, None).unwrap();
            let (x, y) = (read(&a), read(&b));
            let name = |s: &Scene, i: &usize| match &s.elements[*i] {
                e if e.name.is_empty() => format!("{} {i}", e.kind),
                e => e.name.clone(),
            };
            let [was, is] = changes((&a, &x), (&b, &y));
            [
                was.iter()
                    .map(|i| name(&x, i))
                    .collect::<Vec<_>>()
                    .join(","),
                is.iter().map(|i| name(&y, i)).collect::<Vec<_>>().join(","),
            ]
        };
        assert_eq!(found(base), ["", ""]);
        // Its colour stands in <style>, and nothing in the shape itself is another text.
        assert_eq!(found(&base.replace("#ff0000", "#00ff00")), ["ear", "ear"]);
        // One leg, and both.
        assert_eq!(found(&base.replace("M20 0", "M22 0")), ["path 3", "path 3"]);
        let both = base.replace("M20 0", "M22 0").replace("M40 0", "M42 0");
        assert_eq!(found(&both), ["legs", "legs"]);
        let group = "<g id=\"tail\"><path d=\"M60 0h9v9z\"/><path d=\"M70 0h9v9z\"/></g>";
        let tail = "<path id=\"tail\" d=\"M60 0h9v9z\"/>";
        assert_eq!(found(&base.replace(tail, group)), ["tail", "tail"]);
        assert_eq!(
            found(&format!("{base}<circle id=\"hat\" r=\"9\"/>")),
            ["", "hat"]
        );
        assert_eq!(found(&base.replace(tail, "")), ["tail", ""]);
        // Written in another way, it looks the same.
        assert_eq!(
            found(&base.replace("M60 0h9v9z", "M60 0 L69 0 L69 9 Z")),
            ["", ""]
        );
    }

    #[test]
    fn a_request_for_one_part_takes_no_other_part_away() {
        let given = ["tail".to_string()];
        // The agent has written the whole file anew, without the circle and the belly, and with the back at another place.
        let theirs = svg(
            "<g id=\"body\"/><g id=\"tail\"><path d=\"M7 7\"/></g><path id=\"back\" d=\"M2 2\"/>",
        );
        let (text, kept) = join(&svg(BASE), &svg(BASE), &theirs, &given).unwrap();
        assert!(text.contains("M7 7") && !text.contains("M0 0"), "{text}");
        assert!(
            text.contains("<circle r=\"4\"/>") && text.contains("belly"),
            "{text}"
        );
        assert_eq!(text.matches("M2 2").count(), 1, "{text}");
        assert_eq!(kept, ["belly", "circle"]);
        // The part itself may go, for that is what may have been asked for.
        let theirs = svg(&BASE.replace("<g id=\"tail\"><path d=\"M0 0\"/></g>\n", ""));
        let (text, kept) = join(&svg(BASE), &svg(BASE), &theirs, &given).unwrap();
        assert!(!text.contains("tail") && kept.is_empty(), "{text}");
    }
}
