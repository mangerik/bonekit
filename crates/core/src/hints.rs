//! Looks for what can be built and is still likely an oversight in the drawing. Each of these was made by somebody.

use crate::problem::{At, Log, Problem};
use crate::svg::Point;

/// A part of the body as it was drawn, with its bones.
pub struct Part<'a> {
    pub name: &'a str,
    pub at: At<'a>,
    pub bones: Vec<&'a str>,
    /// For a part that bends along its bones: from the first joint over the others to the tip.
    pub along: Option<Vec<Point>>,
    pub points: &'a [Point],
    /// Coloured shapes in it.
    pub shapes: usize,
}

pub struct Joint<'a> {
    pub name: &'a str,
    pub at: At<'a>,
    pub place: Point,
}

/// `[parts]` is where hints about more than one part point to. Flat colours and turning round a far point are usual in
/// what is drawn for a page. `lined` is there only for that: its parts that have an outline.
pub fn find(
    parts: &[Part],
    joints: &[Joint],
    section: At,
    lined: Option<&Vec<&str>>,
) -> Vec<Problem> {
    let mut log = Log::default();
    let all = parts.iter().flat_map(|p| p.points);
    let whole = size(reach(all));
    for part in parts {
        across(part, &mut log);
    }
    if let Some(lined) = lined {
        if !lined.is_empty() {
            let text = format!(
                "[parts] {}: with an outline. In a page a drawn thing looks modern as a few flat shapes without one: bonekit guide ui. If the outline is wanted, leave it",
                lined.join(", ")
            );
            log.hint(section, "outline", lined, text);
        }
        return log.0;
    }
    for joint in joints {
        outside(joint, parts, whole, &mut log);
    }
    flat(parts, whole, section, &mut log);
    log.0
}

/// The lowest and the highest corner.
fn reach<'p>(points: impl Iterator<Item = &'p Point>) -> [Point; 2] {
    let none = [[f64::INFINITY; 2], [f64::NEG_INFINITY; 2]];
    points.fold(none, |[low, high], p| {
        let low = [low[0].min(p[0]), low[1].min(p[1])];
        [low, [high[0].max(p[0]), high[1].max(p[1])]]
    })
}

fn size([low, high]: [Point; 2]) -> Point {
    [0, 1].map(|i| (high[i] - low[i]).max(0.0))
}

/// The bones can only bend a part that lies along them. Drawn across, it tears instead.
fn across(part: &Part, log: &mut Log) {
    let Some(line) = &part.along else {
        return;
    };
    let (from, to) = (line[0], line[line.len() - 1]);
    let way = [to[0] - from[0], to[1] - from[1]];
    let long = libm::hypot(way[0], way[1]);
    if long == 0.0 {
        return;
    }
    let turned: Vec<Point> = part
        .points
        .iter()
        .map(|p| {
            let p = [p[0] - from[0], p[1] - from[1]];
            let on = (p[0] * way[0] + p[1] * way[1]) / long;
            [on, (p[1] * way[0] - p[0] * way[1]) / long]
        })
        .collect();
    let reach = reach(turned.iter());
    let [on, over] = size(reach);
    let name = part.name;
    if over > on * 1.5 {
        let text = format!(
            "[parts] {name}: it is drawn across its bones, {over:.0} wide and {on:.0} along them. It tears when they bend. Turn the drawing, or the joints, so that it lies along them"
        );
        log.hint(part.at, "across-bones", &[name], text);
        return;
    }
    let covered = (reach[1][0].min(long) - reach[0][0].max(0.0)).max(0.0);
    if covered < long * 0.25 {
        let text = format!(
            "[parts] {name}: its bones and its tip lie beside the drawing, which covers {covered:.0} of their {long:.0}. Put the joints and the tip into it"
        );
        log.hint(part.at, "beside-bones", &[name], text);
    }
}

/// A part turns round its joint. If that lies somewhere else, the part swings away from the body.
fn outside(joint: &Joint, parts: &[Part], whole: Point, log: &mut Log) {
    let own = parts.iter().filter(|p| p.bones.contains(&joint.name));
    let own: Vec<&Part> = own.collect();
    if own.is_empty() {
        return;
    }
    let [low, high] = reach(own.iter().flat_map(|p| p.points));
    let off = [0, 1].map(|i| {
        let x = joint.place[i];
        (low[i] - x).max(x - high[i]).max(0.0)
    });
    let off = libm::hypot(off[0], off[1]);
    if off > whole[1] * 0.1 {
        let mut names: Vec<&str> = own.iter().map(|p| p.name).collect();
        names.dedup();
        let text = format!(
            "[bones] {}: the joint lies {off:.0} away from what it turns ({})",
            joint.name,
            names.join(", ")
        );
        log.hint(joint.at, "joint-outside", &names, text);
    }
}

/// Large parts of one colour look unfinished.
fn flat(parts: &[Part], whole: Point, section: At, log: &mut Log) {
    let large = |p: &&Part| {
        let [w, h] = size(reach(p.points.iter()));
        w * h > whole[0] * whole[1] * 0.08
    };
    let mut names: Vec<&str> = vec![];
    // Far limbs use the drawing of the near ones, which come later, so each drawing is named once.
    let mut seen = vec![];
    for part in parts.iter().rev().filter(large).filter(|p| p.shapes == 1) {
        let size = size(reach(part.points.iter())).map(|n| n.round() as u64);
        if !seen.contains(&size) {
            seen.push(size);
            names.push(part.name);
        }
    }
    // One quiet part among others is a choice.
    if names.len() > 1 {
        names.reverse();
        let text = format!(
            "[parts] {}: one flat shape each. A shadow, a light and a pattern make them look finished",
            names.join(", ")
        );
        log.hint(section, "flat", &names, text);
    }
}
