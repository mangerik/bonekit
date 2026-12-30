//! The same show for a drawing that is worked on in Draw: the pointers go to the shapes that the agent has written, along
//! the line of each first, and then comes its colour. What is painted of it is in draw/live.rs.

use eframe::egui::{Pos2, Rect, Vec2, pos2, vec2};

use super::{
    Drawn, FILL, HANDFUL, Hand, Key, LATER, ON_STAGE, ROUND, ROUND_TAG, SPAN, Show, Spot, Way,
    ease, even, length, smooth, spread, trace,
};
use crate::pointer::{HIGH, Pointer, Side};

/// What the agent has done to a shape.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Does {
    Draws,
    Changes,
    Removes,
}

impl Does {
    /// While its line is drawn, and while its colour comes.
    fn words(self, name: &str) -> [String; 2] {
        let says = |does: &str| format!("{does} {name}");
        match self {
            Does::Draws => [says("draws"), says("colours")],
            Does::Changes => [says("changes"), says("changes")],
            Does::Removes => [says("removes"), says("removes")],
        }
    }
}

/// One write of the agent on its way onto the canvas.
pub(super) struct Sketch {
    pub drawn: Vec<Drawn>,
    does: Vec<Does>,
    /// None until every shape has its place in the window.
    pub end: Option<f64>,
}

/// Where the shapes of a sketch and everything around them are in the window.
#[derive(Default)]
pub struct Canvas {
    /// The whole of each shape.
    pub shapes: Vec<Rect>,
    /// What the agent has been given, or the drawing: the pointer rests beside it.
    pub around: Option<Rect>,
    /// The box with its answer. No tag may lie there.
    pub taken: Option<Rect>,
}

/// Between a tag and what it is about.
const AIR: f32 = 12.0;
/// The tools and the buttons at the edges of the canvas.
const EDGE: [Vec2; 2] = [vec2(60.0, 56.0), vec2(14.0, 56.0)];
/// From the tip of a pointer to the corner of the tag that hangs on it, see [`crate::pointer::tag`].
const HANGS: Vec2 = vec2(12.0, 13.0);

/// How much of `r` these cover, and how much of it lies outside of the canvas.
fn covered(r: Rect, by: &[Rect], free: Rect) -> f32 {
    let area = |r: Rect| if r.is_positive() { r.area() } else { 0.0 };
    let over: f32 = by.iter().map(|b| area(r.intersect(*b))).sum();
    over + area(r) - area(r.intersect(free))
}

/// The place of a tag this wide beside something, and whether it covers nothing there.
fn beside(of: Rect, wide: f32, by: &[Rect], sky: Rect) -> (Pos2, bool) {
    let free = Rect::from_min_max(sky.min + EDGE[0], sky.max - EDGE[1]);
    let size = vec2(wide, HIGH);
    let last = (free.max - size).max(free.min);
    let (up, down) = (of.top() - AIR - HIGH, of.bottom() + AIR);
    let (right, left) = (of.right() + AIR, of.left() - AIR - wide);
    let inner = of.center().x - wide * 0.3;
    let middle = of.center().y - HIGH / 2.0;
    let corners = [
        free.left_top(),
        pos2(last.x, free.top()),
        pos2(free.left(), last.y),
        last,
    ];
    let near = [
        pos2(inner, up),
        pos2(inner, down),
        pos2(right, middle),
        pos2(left, middle),
        pos2(right, up),
        pos2(right, down),
    ];
    let near = near.map(|p| p.clamp(free.min, last));
    let bad = |at: &Pos2| covered(Rect::from_min_size(*at, size), by, free);
    let all = near.into_iter().chain(corners);
    let best = all.min_by(|a, b| bad(a).total_cmp(&bad(b)));
    let best = best.expect("there are always some places");
    (best, bad(&best) < 1.0)
}

impl Show {
    /// The agent has written these shapes: how each is called, and what became of it.
    pub fn sketch(&mut self, shapes: Vec<(String, Does)>) {
        let (names, does): (Vec<_>, Vec<_>) = shapes.into_iter().unzip();
        let drawn = names.into_iter().map(|name| Drawn {
            keys: vec![Key::Part(name)],
            rings: vec![],
            line: [f64::INFINITY; 2],
            fill: [f64::INFINITY; 2],
        });
        self.sketch = Some(Sketch {
            drawn: drawn.collect(),
            does,
            end: None,
        });
        self.scene = None;
        self.places.rings.clear();
        self.hurry = false;
        self.away = false;
        self.enter();
    }

    /// Whether shapes are on their way onto the canvas.
    pub fn sketches(&self) -> bool {
        self.sketch.is_some()
    }

    /// Whether a pointer is there.
    pub fn points(&self) -> bool {
        !self.hands.is_empty()
    }

    /// Where everything is on the canvas now, with the lines of each shape, the longest one first.
    pub fn lay(&mut self, canvas: Canvas, rings: Vec<Vec<Vec<Pos2>>>, sky: Rect) {
        let places = &mut self.places;
        (places.sky, places.rings) = (sky, rings);
        places.rows.clear();
        places.layers.clear();
        places.figure = Rect::NOTHING;
        places.ready = true;
        let around = canvas
            .around
            .filter(|r| r.is_positive() && r.intersects(sky));
        let around = around.unwrap_or(Rect::from_center_size(sky.center(), Vec2::splat(120.0)));
        let mut by = vec![around];
        by.extend(canvas.taken);
        // Wide enough for what it says most of the time.
        let (at, _) = beside(around, 170.0, &by, sky);
        places.home = at - HANGS;
        places.canvas = Some(canvas);
    }

    /// Nothing of a drawing is in view any more.
    pub fn leave_canvas(&mut self) {
        if self.places.canvas.take().is_some() {
            self.sketch = None;
            self.places.rings.clear();
            self.places.ready = false;
        }
    }

    /// The lines of each shape in the window.
    pub fn lines(&self) -> &[Vec<Vec<Pos2>>] {
        &self.places.rings
    }

    /// How far a shape is there: its line, its colour, and how clear the line is.
    pub fn there(&self, i: usize) -> [f32; 3] {
        let Some(s) = &self.sketch else {
            return [1.0, 1.0, 0.0];
        };
        let Some(d) = s.drawn.get(i).filter(|_| s.end.is_some()) else {
            return [0.0; 3];
        };
        let now = self.clock;
        let line = even((now - ROUND / 2.0 - d.line[0]) / (d.line[1] - d.line[0]));
        let fill = ease((now - d.fill[0]) / (d.fill[1] - d.fill[0]));
        let clear = 1.0 - ((now - d.fill[1]) / 0.15).clamp(0.0, 1.0);
        [line, fill, clear].map(|n| n as f32)
    }

    /// Sends the pointers along the lines, once these have their places.
    pub fn plan_sketch(&mut self) {
        let now = self.clock;
        if self.hands.is_empty() {
            self.enter();
        }
        let Some(sketch) = self.sketch.as_mut().filter(|s| s.end.is_none()) else {
            return;
        };
        let places = &self.places;
        if places.rings.len() != sketch.drawn.len() || self.hands.is_empty() {
            return;
        }
        // What is out of view is there at once.
        let seen = |i: &usize| {
            let shape = places.canvas.as_ref().and_then(|c| c.shapes.get(*i));
            shape.is_some_and(|r| r.intersects(places.sky))
                && places.rings[*i].first().is_some_and(|r| length(r) > 0.0)
        };
        let (order, away): (Vec<_>, Vec<_>) = (0..sketch.drawn.len()).partition(seen);
        for i in away {
            sketch.drawn[i].line = [now, now + 0.01];
            sketch.drawn[i].fill = [now, now + FILL];
        }
        let mut done = now + FILL;
        let jobs = spread(places, order, ON_STAGE.min(HANDFUL));
        let from = smooth(places, &self.hands[0], now, ROUND);
        for (n, stops) in jobs.into_iter().enumerate() {
            let begin = now + LATER * n as f64;
            let main = n == 0;
            if !main {
                let taken = |n: &usize| self.hands.iter().any(|h| h.tint == *n);
                let tint = (1..HANDFUL).find(|n| !taken(n)).unwrap_or(1);
                self.hands.push(Hand::new(begin, Spot::At(from), tint));
            }
            let at = if main { 0 } else { self.hands.len() - 1 };
            let hand = &mut self.hands[at];
            // The first way of all is cut short, or a change would take longer than it may.
            if main && let Some(last) = hand.legs.last_mut().filter(|l| l.end > now + 0.3) {
                last.end = last.end.min(now + 0.3).max(last.start);
            }
            let begin = hand.free(begin);
            let does = &sketch.does;
            let says = |i: usize, name: &str| match main {
                true => does[i].words(name).map(Some),
                false => [Some(name.to_string()), Some(name.to_string())],
            };
            let (_, glide) = places.way(from, Spot::Ring(stops[0][0]), 30.0);
            let left = now + SPAN - begin - glide;
            let end = trace(
                &stops,
                hand,
                [begin, glide, left],
                &mut sketch.drawn,
                places,
                &says,
            );
            done = done.max(end);
            if main {
                let at = super::goes_to(hand, places);
                let long = super::pace(at.distance(places.home));
                hand.then(end, long, Way::Glide(Spot::Home, 30.0), None);
                hand.rest(end);
            } else {
                // Gone before the shapes are, because its tag knows their places.
                hand.leaves = end - 0.05;
            }
        }
        sketch.end = Some(done.min(now + SPAN) + 0.2);
    }

    /// Puts the tags where they cover nothing. `wide` measures one.
    pub fn hang_tags(&self, all: &mut [Pointer], wide: &dyn Fn(Option<&str>, &str) -> f32) {
        for one in all {
            let wide = wide(one.name.as_deref(), &one.words);
            let hand = self.hands.iter().find(|h| h.tint == one.tint);
            let place = hand.and_then(|h| self.hangs(h, wide, self.clock));
            if let Some((at, seen)) = place {
                (one.hangs, one.tagged, one.side) = (at, seen, Side::default());
                // It draws on the canvas and not over the lists beside it, however near the view is.
                if self.sketches() {
                    one.tip = self.places.sky.clamp(one.tip);
                }
            }
        }
    }

    /// Where the tag of a pointer hangs so that it covers nothing that is drawn, and how much of it is seen: nothing if
    /// there is no such place, and it fades from one place to the next instead of going there over a shape.
    fn hangs(&self, hand: &Hand, wide: f32, now: f64) -> Option<(Pos2, f32)> {
        const TURNS: f64 = 0.15;
        let canvas = self.places.canvas.as_ref()?;
        let sketch = self.sketch.as_ref();
        let sky = self.places.sky;
        let mut by: Vec<Rect> = canvas.taken.into_iter().collect();
        // The shape that it is at, and since when it goes there.
        let at = |t: f64| {
            let leg = hand.legs.iter().rposition(|l| l.start <= t).unwrap_or(0);
            let mut since = None;
            for l in hand.legs[..=leg].iter().rev() {
                match (&l.way, since) {
                    (Way::Trace(i) | Way::Glide(Spot::Ring(i), _), None) => {
                        since = Some((*i, l.start));
                    }
                    (Way::Glide(Spot::Ring(i), _), Some((of, _))) if *i == of => {
                        since = Some((of, l.start));
                    }
                    (Way::Rest, None) => {}
                    _ => break,
                }
            }
            since.filter(|(i, _)| *i < canvas.shapes.len())
        };
        let of = |t: f64| at(t).map(|a| a.0);
        // Only what is still to come, or has just come when it began there: a tag stays where it is until the next shape.
        let since = at(now).map_or(now, |a| a.1);
        let fresh = |i: usize| {
            let own = sketch.and_then(|s| s.drawn.get(i));
            own.is_some_and(|d| !d.fill[1].is_finite() || since < d.fill[1] + 0.4)
        };
        let shapes = canvas.shapes.iter().enumerate();
        by.extend(
            shapes
                .filter(|(i, _)| fresh(*i))
                .map(|(_, r)| r.expand(3.0)),
        );
        let then = now - TURNS;
        let here = of(then);
        const PARTS: i32 = 8;
        let far = (-PARTS..=PARTS)
            .map(|n| TURNS * f64::from(n) / f64::from(PARTS))
            .filter(|by| of(then + by) != here)
            .map(|by| by.abs() / TURNS)
            .fold(1.0, f64::min);
        let (at, free) = match here {
            Some(i) => {
                let (at, free) = beside(canvas.shapes[i].intersect(sky), wide, &by, sky);
                (at - HANGS, free)
            }
            None => {
                let tip = smooth(&self.places, hand, now, ROUND_TAG);
                let r = Rect::from_min_size(tip + HANGS, vec2(wide, HIGH));
                (tip, covered(r, &by, Rect::EVERYTHING) < 1.0)
            }
        };
        Some((at, if free { ease(far) as f32 } else { 0.0 }))
    }
}
