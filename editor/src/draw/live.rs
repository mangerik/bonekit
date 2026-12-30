//! The agent at work in Draw. What it has written so far stands on the canvas while it still works, joined with what the
//! hand has drawn meanwhile, and nothing of it is in the drawing before it is done. Each shape comes with its line first
//! and then with its colour; the pointers that go along are in show/sketch.rs.

use std::sync::Arc;

use bonekit_core::Scene;
use bonekit_play::Layer;
use eframe::egui::{Pos2, Rect, Ui};
use eframe::wgpu;

use super::{Draw, Picture, Way, flat, found, hold_of, layers, name_of};
use crate::chat::Chat;
use crate::chat::asked::Came;
use crate::document::Document;
use crate::look::NEWS;
use crate::paint::{Atlas, Canvas, Painter, View, Wipe};
use crate::show::sketch::{self, Does};
use crate::show::{Pen, Show};

/// More shapes than these come in groups, or it would only flicker.
const MOST: usize = 12;
/// So many lines of a group are drawn, the longest ones.
const LINES: usize = 60;
/// How wide a line is while it is drawn, and how soft the edge of the colour is that flows in, in points.
const WIDE: f32 = 2.5;
const SOFT: f32 = 4.0;

/// A drawing as it stands on the canvas.
#[derive(Clone)]
pub(super) struct Stood {
    pub scene: Arc<Scene>,
    pub text: Arc<str>,
    pub picture: Arc<Picture>,
}

impl Stood {
    fn is(&self, i: usize, of: &Stood) -> Option<usize> {
        found(i, (&self.scene, &self.text), (&of.scene, &of.text))
    }
}

/// The drawing of the hand with what the agent has written so far.
pub(super) struct Ahead {
    pub stood: Stood,
    pub order: layers::Order,
    /// Where each element of the hand is in it.
    pub there: Vec<Option<usize>>,
}

/// Something that the agent has changed: the elements before and after.
struct Item {
    old: Vec<usize>,
    new: Vec<usize>,
    name: String,
    does: Does,
}

/// Steps of one of the two pictures that are painted in one go.
struct Slot {
    /// None for what stays as it is.
    item: Option<usize>,
    old: bool,
    steps: Vec<usize>,
}

struct Passing {
    before: Stood,
    items: Vec<Item>,
    slots: Vec<Slot>,
}

#[derive(Default)]
pub struct Live {
    /// The drawing that the agent has written last, and the last one that could be shown.
    tried: Option<String>,
    good: Option<String>,
    /// Which change of the document it was joined with.
    of: (u64, u64),
    pub(super) ahead: Option<Ahead>,
    /// What the canvas showed in the picture before.
    stood: Option<Stood>,
    passing: Option<Passing>,
    /// The agent had the drawing in the picture before.
    lent: bool,
}

/// What somebody sees of these elements.
fn is_seen(scene: &Scene, i: usize) -> bool {
    !scene.is(i, |e| e.hidden)
        && scene
            .whole(i)
            .any(|k| !scene.elements[k].mesh.triangles.is_empty())
}

/// What the agent has changed between the two, from back to front, in groups if it is much.
fn items(before: &Stood, now: &Stood) -> Vec<Item> {
    let [old, new] = bonekit_core::changes((&before.text, &before.scene), (&now.text, &now.scene));
    let seen = |all: Vec<usize>, of: &Stood| -> Vec<usize> {
        let all = all
            .into_iter()
            .filter(|i| *i != 0 && is_seen(&of.scene, *i));
        all.collect()
    };
    let mut out = paired(seen(old, before), seen(new, now), before, now);

    if out.len() > MOST {
        out = in_groups(out, before, now);
    }
    // One shape after the other is seen of a group, as far as there are not too many.
    let mut n = 0;
    while n < out.len() {
        match opened(&out[n], before, now) {
            Some(parts) if out.len() == 1 || out.len() - 1 + parts.len() <= MOST => {
                out.splice(n..=n, parts);
            }
            _ => n += 1,
        }
    }
    if out.len() > MOST {
        let each = out.len().div_ceil(MOST);
        let mut all = out.into_iter().peekable();
        let mut few = vec![];
        while all.peek().is_some() {
            let some: Vec<Item> = all.by_ref().take(each).collect();
            let shapes = |of: &Stood, which: &Vec<usize>| {
                let all = which.iter().flat_map(|i| of.scene.whole(*i));
                all.filter(|k| !of.scene.elements[*k].mesh.triangles.is_empty())
                    .count()
            };
            let count = some
                .iter()
                .map(|i| shapes(before, &i.old).max(shapes(now, &i.new)));
            let name = format!("{} shapes", count.sum::<usize>());
            few.push(together(some, name));
        }
        out = few;
    }
    out
}

/// What is in a group of which all has changed, each for itself.
fn opened(item: &Item, before: &Stood, now: &Stood) -> Option<Vec<Item>> {
    let kids = |of: &Stood, which: &[usize]| -> Option<Vec<usize>> {
        let [one] = which else { return Some(vec![]) };
        let kids = of.scene.elements[*one]
            .is_group()
            .then(|| of.scene.kids(*one));
        Some(kids?.filter(|i| is_seen(&of.scene, *i)).collect())
    };
    if item.old.len() > 1 || item.new.len() > 1 {
        return None;
    }
    let (old, new) = (kids(before, &item.old)?, kids(now, &item.new)?);
    let all = paired(old, new, before, now);
    (!all.is_empty()).then_some(all)
}

/// The same element before and after is one thing, and what has no other is drawn or removed.
fn paired(mut old: Vec<usize>, new: Vec<usize>, before: &Stood, now: &Stood) -> Vec<Item> {
    let mut out: Vec<Item> = vec![];
    for i in new {
        let was = old.iter().position(|o| before.is(*o, now) == Some(i));
        let was = was.map(|at| old.remove(at));
        out.push(Item {
            name: name_of(&now.scene, i),
            does: if was.is_some() {
                Does::Changes
            } else {
                Does::Draws
            },
            old: was.into_iter().collect(),
            new: vec![i],
        });
    }
    out.extend(old.into_iter().map(|i| Item {
        name: name_of(&before.scene, i),
        does: Does::Removes,
        old: vec![i],
        new: vec![],
    }));
    out
}

/// Several as one.
fn together(all: Vec<Item>, name: String) -> Item {
    let same = all.array_windows().all(|[a, b]| a.does == b.does);
    let does = if same { all[0].does } else { Does::Changes };
    let name = match &all[..] {
        [one] => one.name.clone(),
        _ => name,
    };
    let (old, new): (Vec<_>, Vec<_>) = all.into_iter().map(|i| (i.old, i.new)).unzip();
    Item {
        old: old.concat(),
        new: new.concat(),
        name,
        does,
    }
}

/// Those in the same outermost group of the drawing go together.
fn in_groups(all: Vec<Item>, before: &Stood, now: &Stood) -> Vec<Item> {
    let top = |scene: &Scene, i: usize| {
        // A group around the whole drawing is only its paper.
        let paper = match &scene.kids(0).collect::<Vec<_>>()[..] {
            [one] if scene.elements[*one].is_group() => *one,
            _ => 0,
        };
        let mut at = i;
        while ![0, paper].contains(&scene.elements[at].up) {
            at = scene.elements[at].up;
        }
        at
    };
    let mut out: Vec<((bool, usize), Vec<Item>)> = vec![];
    for item in all {
        let key = match item.new.first() {
            Some(i) => (true, top(&now.scene, *i)),
            None => {
                let up = top(&before.scene, item.old[0]);
                before.is(up, now).map_or((false, up), |i| (true, i))
            }
        };
        match out.iter_mut().find(|o| o.0 == key) {
            Some(o) => o.1.push(item),
            None => out.push((key, vec![item])),
        }
    }
    let name = |(new, i): (bool, usize)| {
        let scene = if new { &now.scene } else { &before.scene };
        name_of(scene, i)
    };
    out.into_iter()
        .map(|(key, few)| together(few, name(key)))
        .collect()
}

/// What is painted from back to front: what stays, and each changed thing first as it was and then as it is.
fn slots(before: &Stood, now: &Stood, items: &[Item]) -> Vec<Slot> {
    // An eye is painted through its white, so all of it belongs together.
    let blocks = |of: &Stood, old: bool| -> Vec<(Option<usize>, Vec<usize>)> {
        let owner = |element: usize| {
            items.iter().position(|item| {
                let own = if old { &item.old } else { &item.new };
                own.iter().any(|i| of.scene.within(element, *i))
            })
        };
        let eye = |n: usize| match of.picture.steps[n].layer {
            Layer::Mask(i) | Layer::Inside(i) => Some(i),
            _ => None,
        };
        let mut out: Vec<(Option<usize>, Vec<usize>)> = vec![];
        for (n, step) in of.picture.steps.iter().enumerate() {
            let own = owner(step.element);
            match out.last_mut() {
                Some(last) if eye(n).is_some() && eye(n) == last.1.last().and_then(|l| eye(*l)) => {
                    last.0 = last.0.or(own);
                    last.1.push(n);
                }
                Some(last) if last.0 == own => last.1.push(n),
                _ => out.push((own, vec![n])),
            }
        }
        out
    };
    let (was, is) = (blocks(before, true), blocks(now, false));
    let mut late: Vec<(usize, Vec<usize>)> = vec![];
    let mut first: Vec<(usize, usize, Vec<usize>)> = vec![];
    for i in 0..items.len() {
        let mine = was.iter().filter(|b| b.0 == Some(i));
        let steps: Vec<usize> = mine.flat_map(|b| b.1.iter().copied()).collect();
        let Some(at) = steps.first().copied() else {
            continue;
        };
        if is.iter().any(|b| b.0 == Some(i)) {
            late.push((i, steps));
            continue;
        }
        // Gone. It lies behind the next one that is still there.
        let next = was.iter().filter(|b| b.0.is_none()).flat_map(|b| &b.1);
        let next = next.filter(|n| **n > at).find_map(|n| {
            let there = before.is(before.picture.steps[*n].element, now)?;
            now.picture.steps.iter().position(|s| s.element == there)
        });
        first.push((next.unwrap_or(usize::MAX), i, steps));
    }
    let mut out: Vec<Slot> = vec![];
    let old = |i: usize, steps: Vec<usize>| Slot {
        item: Some(i),
        old: true,
        steps,
    };
    for (own, steps) in is {
        if let Some(i) = own {
            if let Some(at) = late.iter().position(|l| l.0 == i) {
                out.push(old(i, late.remove(at).1));
            }
            out.push(Slot {
                item: own,
                old: false,
                steps,
            });
            continue;
        }
        let mut stays = vec![];
        for n in steps {
            while let Some(at) = first.iter().position(|f| f.0 == n) {
                if !stays.is_empty() {
                    out.push(Slot {
                        item: None,
                        old: false,
                        steps: std::mem::take(&mut stays),
                    });
                }
                let (_, i, steps) = first.remove(at);
                out.push(old(i, steps));
            }
            stays.push(n);
        }
        out.push(Slot {
            item: None,
            old: false,
            steps: stays,
        });
    }
    out.extend(first.into_iter().map(|(_, i, steps)| old(i, steps)));
    out
}

/// A picture on the canvas and where that is.
pub(super) struct Onto<'a> {
    pub painter: &'a Painter,
    pub canvas: &'a mut Canvas,
    pub view: View,
    pub sky: Rect,
    pub zoom: f32,
}

impl Draw {
    /// What stands on the canvas: the drawing of the hand, with what an agent has written so far.
    pub(super) fn stands(&self) -> Option<Stood> {
        if let Some(ahead) = &self.live.ahead {
            return Some(ahead.stood.clone());
        }
        let stood = self.live.stood.as_ref();
        let scene = self.scene.as_ref()?;
        if let Some(stood) = stood.filter(|s| Arc::ptr_eq(&s.scene, scene)) {
            return Some(stood.clone());
        }
        Some(Stood {
            scene: scene.clone(),
            text: self.text.as_str().into(),
            picture: self.picture.clone()?,
        })
    }

    /// The same element in what stands on the canvas.
    pub(super) fn ahead_of(&self, i: usize) -> Option<usize> {
        match &self.live.ahead {
            Some(ahead) => ahead.there.get(i).copied().flatten(),
            None => Some(i),
        }
    }

    /// And the other way round. None for what only the agent has.
    pub(super) fn in_hand(&self, i: usize) -> Option<usize> {
        match &self.live.ahead {
            Some(ahead) => ahead.there.iter().position(|t| *t == Some(i)),
            None => Some(i),
        }
    }

    fn joined(
        &self,
        document: &Document,
        theirs: &str,
        painter: &Painter,
    ) -> Result<Option<Ahead>, ()> {
        let text = document.with_answer(theirs).ok_or(())?;
        let (Some(scene), false) = (&self.scene, text == document.drawing) else {
            return Ok(None);
        };
        let lines = (!document.is_drawing()).then(|| bonekit_core::Lines::of(&document.text));
        let new = Scene::read(&text, lines.as_ref()).map_err(drop)?;
        let (new, _, steps) = self.laid(Arc::new(new));
        let order = self.stand.order(&new, &steps);
        let there = (0..scene.elements.len())
            .map(|i| found(i, (scene, &self.text), (&new, &text)))
            .collect();
        Ok(Some(Ahead {
            stood: Stood {
                picture: Arc::new(Picture::new(painter, &new, steps)),
                scene: new,
                text: text.into(),
            },
            order,
            there,
        }))
    }

    /// Sees what the agent has written, and lets it come before one's eyes. With `shows` off it is there at once.
    pub fn follow_agent(
        &mut self,
        document: &Document,
        chat: &Chat,
        show: &mut Show,
        painter: &Painter,
        shows: bool,
    ) {
        let lent = document.is_lent() && !document.looks_back();
        let had = std::mem::replace(&mut self.live.lent, lent);
        let of = (document.revision, document.version);
        let mut fresh = false;
        if lent {
            let wrote = chat.last_written().map(|w| &w[1]);
            let new = wrote.filter(|w| self.live.tried.as_ref() != Some(w));
            // Nothing changes under a hand that pulls, and one write comes after the other.
            if let Some(new) = new.filter(|_| !self.pulls() && !self.layers.pulls()) {
                if show.sketches() {
                    show.hurry();
                } else {
                    self.live.tried = Some(new.clone());
                    // Half of a file is no drawing, and the one before stays.
                    if let Ok(ahead) = self.joined(document, new, painter) {
                        (self.live.good, self.live.ahead) = (Some(new.clone()), ahead);
                        self.live.of = of;
                        fresh = true;
                    }
                }
            }
            if self.live.of != of {
                self.live.of = of;
                if let Some(good) = self.live.good.clone() {
                    self.live.ahead = self.joined(document, &good, painter).ok().flatten();
                }
            }
        } else if had || self.live.ahead.is_some() {
            (self.live.tried, self.live.good, self.live.ahead) = (None, None, None);
        }

        let Some(now) = self.stands() else { return };
        let same = |s: &Stood| Arc::ptr_eq(&s.scene, &now.scene);
        if self.live.stood.as_ref().is_some_and(same) {
            return;
        }
        let before = self.live.stood.replace(now.clone());
        let Some(before) = before else { return };
        self.layers.moved(|i| before.is(i, &now));
        let took = || {
            let card = chat.answered_last();
            card.is_some_and(|(_, c, a)| {
                matches!(a.came, Came::Fine) && c.after[1] == document.drawing
            })
        };
        let own = match lent {
            true => fresh,
            false if had => took(),
            // Beside a character nothing is lent, and what the agent writes comes with the files.
            false => {
                let files = [document.text.clone(), document.drawing.clone()];
                document.has_news() && chat.wrote(&files)
            }
        };
        if own && shows && !document.looks_back() && !self.pulls() {
            let items = items(&before, &now);
            if !items.is_empty() {
                show.sketch(items.iter().map(|i| (i.name.clone(), i.does)).collect());
                self.live.passing = Some(Passing {
                    slots: slots(&before, &now, &items),
                    items,
                    before,
                });
                return;
            }
        }
        // The hand has changed something else meanwhile, or the answer is in the drawing now.
        let Some(passing) = &mut self.live.passing else {
            return;
        };
        for item in &mut passing.items {
            let had = item.new.len();
            item.new.retain_mut(|i| match before.is(*i, &now) {
                Some(there) => {
                    *i = there;
                    true
                }
                None => false,
            });
            if item.new.len() < had {
                // It was taken back.
                self.live.passing = None;
                return show.stop();
            }
        }
        passing.slots = slots(&passing.before, &now, &passing.items);
    }

    /// Goes out of view, or is a character that moves. What happens there meanwhile is not shown here later.
    pub fn leave(&mut self, show: &mut Show) {
        self.live.stood = None;
        self.live.passing = None;
        show.leave_canvas();
    }

    /// Whether this one of what stands on the canvas has no colour yet, and whether the agent is at it just now.
    pub(super) fn is_coming(&self, i: usize, show: &Show) -> (bool, bool) {
        let passing = self.live.passing.as_ref().filter(|_| show.sketches());
        let (Some(passing), Some(ahead)) = (passing, &self.live.stood) else {
            return (false, false);
        };
        let own = |item: &Item| item.new.iter().any(|n| ahead.scene.within(i, *n));
        let Some(n) = passing.items.iter().position(own) else {
            return (false, false);
        };
        let [line, fill, clear] = show.there(n);
        let new = passing.items[n].does == Does::Draws;
        (new && fill <= 0.0, line > 0.0 && clear > 0.0)
    }

    /// The outline of what was there before, while the new one is on its way.
    pub(super) fn stood_before(&self, show: &Show) -> Option<Stood> {
        let passing = self.live.passing.as_ref().filter(|_| show.sketches())?;
        Some(passing.before.clone())
    }

    /// Tells the show where everything is in the window.
    pub fn lay_show(&self, show: &mut Show, sky: Rect) {
        let way = self.way(sky);
        let Some(now) = &self.live.stood else { return };
        let mut shapes = vec![];
        let mut rings = vec![];
        let passing = self.live.passing.as_ref().filter(|_| show.sketches());
        for item in passing.iter().flat_map(|p| &p.items) {
            let (of, all) = match item.new.is_empty() {
                true => (&passing.expect("it has this one").before, &item.old),
                false => (now, &item.new),
            };
            let (whole, lines) = outline(&of.scene, all, way);
            shapes.push(whole);
            rings.push(lines);
        }
        let around = match (&self.lent[..], &self.scene) {
            ([], _) => {
                let all = now.scene.kids(0).filter(|i| is_seen(&now.scene, *i));
                area(&now.scene, all, way)
            }
            (lent, Some(scene)) => area(scene, lent.iter().copied(), way),
            _ => None,
        };
        let canvas = sketch::Canvas {
            shapes,
            around,
            taken: self.ask.lies(),
        };
        show.lay(canvas, rings, sky);
    }

    /// Paints the canvas while something is on its way. `seen` picks the elements of what stands there.
    pub(super) fn paint_passing(
        &self,
        ui: &Ui,
        show: &Show,
        way: Way,
        seen: &dyn Fn(usize) -> bool,
        onto: &mut Onto,
    ) -> bool {
        let passing = self.live.passing.as_ref().filter(|_| show.sketches());
        let (Some(passing), Some(now)) = (passing, &self.live.stood) else {
            return false;
        };
        let before = &passing.before;
        let there: Vec<[f32; 3]> = (0..passing.items.len()).map(|i| show.there(i)).collect();
        let lines = show.lines();
        // The colour flows from where the line was closed, or from the middle of what goes.
        let flows: Vec<(Pos2, f32)> = passing
            .items
            .iter()
            .enumerate()
            .map(|(i, item)| {
                let mut all = Rect::NOTHING;
                for (of, which) in [(before, &item.old), (now, &item.new)] {
                    if let Some(r) = area(&of.scene, which.iter().copied(), way) {
                        all = all.union(r.expand(4.0));
                    }
                }
                let start = lines.get(i).and_then(|r| r.first()?.first()).copied();
                let from = match item.does {
                    Does::Removes => all.center(),
                    _ => start.unwrap_or(all.center()),
                };
                let ends = [
                    all.left_top(),
                    all.right_top(),
                    all.left_bottom(),
                    all.right_bottom(),
                ];
                let far = ends.iter().map(|e| e.distance(from)).fold(0.0, f32::max);
                (from, far + SOFT)
            })
            .collect();
        let mut clear = Some(wgpu::Color::TRANSPARENT);
        let mut paint = |old: bool, steps: &[usize], wipe: Option<Wipe>| {
            let of = if old { before } else { now };
            let shown = |i: usize| {
                if old {
                    !of.scene.is(i, |e| e.hidden)
                } else {
                    seen(i)
                }
            };
            let frame = of.picture.part(steps.iter().copied(), shown, |_| None);
            if frame.indices.is_empty() && clear.is_none() {
                return;
            }
            let wipe = wipe.map(|w| Wipe {
                middle: ((w.middle - onto.sky.min) * onto.zoom).to_pos2(),
                radius: w.radius * onto.zoom,
                soft: w.soft * onto.zoom,
            });
            let atlas: &Atlas = &of.picture.atlas;
            onto.painter
                .draw_within(&frame, atlas, onto.canvas, onto.view, clear.take(), wipe);
        };
        // Neighbours that are there as a whole are painted together.
        let mut whole: (bool, Vec<usize>) = (false, vec![]);
        for slot in &passing.slots {
            let k = slot.item.map_or(1.0, |i| there[i][1]);
            let wipe = match (slot.item, slot.old) {
                (_, true) if k >= 1.0 => continue,
                (_, false) if k <= 0.0 => continue,
                (Some(i), old) if k > 0.0 && k < 1.0 => {
                    let (from, far) = flows[i];
                    Some(match old {
                        true => Wipe::outside(from, far * k, SOFT),
                        false => Wipe::inside(from, far * k, SOFT),
                    })
                }
                _ => None,
            };
            if whole.0 != slot.old || wipe.is_some() {
                if !whole.1.is_empty() {
                    paint(whole.0, &std::mem::take(&mut whole.1), None);
                }
                whole.0 = slot.old;
            }
            match wipe {
                Some(_) => paint(slot.old, &slot.steps, wipe),
                None => whole.1.extend(&slot.steps),
            }
        }
        paint(whole.0, &whole.1, None);
        ui.ctx().request_repaint();
        true
    }

    /// The lines on their way.
    pub(super) fn pens(&self, show: &Show) -> Vec<Pen> {
        let passing = self.live.passing.as_ref().filter(|_| show.sketches());
        let mut out = vec![];
        for (i, rings) in show
            .lines()
            .iter()
            .enumerate()
            .filter(|_| passing.is_some())
        {
            let [part, _, clear] = show.there(i);
            if part <= 0.0 || clear <= 0.0 {
                continue;
            }
            out.extend(rings.iter().map(|ring| Pen {
                points: crate::show::cut(ring, part),
                width: WIDE,
                color: NEWS.gamma_multiply(clear),
            }));
        }
        out
    }
}

/// Where these are in the window.
fn area(scene: &Scene, which: impl Iterator<Item = usize>, way: Way) -> Option<Rect> {
    let boxes = which.filter(|i| *i < scene.elements.len());
    let boxes = boxes.filter_map(|i| hold_of(scene, i)).map(|h| h.upright());
    let all = boxes.reduce(|a, b| a.union(b))?;
    let [min, max] = [(all.x0, all.y0), (all.x1, all.y1)].map(|p| way.at(p.into()));
    Some(Rect::from_min_max(min, max))
}

/// The whole of these shapes in the window, and their lines, the longest first.
fn outline(scene: &Scene, which: &[usize], way: Way) -> (Rect, Vec<Vec<Pos2>>) {
    let mut lines: Vec<Vec<Pos2>> = vec![];
    for i in which.iter().flat_map(|i| scene.whole(*i)) {
        if !scene.elements[i].path.is_empty() && !scene.is(i, |e| e.hidden) {
            lines.extend(flat(&scene.elements[i].path, way));
        }
    }
    lines.retain(|l| l.len() > 1);
    let mut whole = area(scene, which.iter().copied(), way).unwrap_or(Rect::NOTHING);
    if lines.is_empty() && whole.is_positive() {
        // Something without an edge of its own, such as a copy.
        lines.push(vec![
            whole.left_top(),
            whole.right_top(),
            whole.right_bottom(),
            whole.left_bottom(),
            whole.left_top(),
        ]);
    }
    for at in lines.iter().flatten() {
        whole.extend_with(*at);
    }
    let long = |l: &Vec<Pos2>| crate::show::length(l);
    lines.sort_by(|a, b| long(b).total_cmp(&long(a)));
    lines.truncate(LINES);
    (whole, lines)
}
