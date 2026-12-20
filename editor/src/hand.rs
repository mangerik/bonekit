//! The mode in which the character is posed by hand: bones turn, feet and trunk move, the face is set on a card. Every
//! change goes into the text of the file at the second that is shown.

use std::f32::consts::PI;

use bonekit_play::{Character, Pose, Slot, stays};
use eframe::egui::{
    Align2, Color32, CursorIcon, Key, Modifiers, Painter, Pos2, Rect, Response, ScrollArea, Sense,
    Shape, Stroke, StrokeKind, Ui, UiBuilder, Vec2, pos2, vec2,
};
use kurbo::{Affine, Vec2 as Way};

use crate::bench::Bench;
use crate::document::{Document, Finished};
use crate::earth::Touch;
use crate::joints::Kind;
use crate::look::{
    self, BRIGHT, EDGE, FIELD, GOLD, HOVER, INK, LINE, MEDIUM, MUTED, RAISED, SIZE, SMALL, SOFT,
    TEXT, Weight,
};
use crate::motion::{self, Form, Spot, Start};
use crate::stage::Place;

const REACH: f32 = 15.0;
/// Of the panel on the right: its title, its rim, and one row with a number.
const TITLE: f32 = 30.0;
const RIM: f32 = 10.0;
const ROW: f32 = 28.0;
const FACE: [(&str, &str, [f64; 2]); 5] = [
    ("lid", "Lids", [0.0, 1.0]),
    ("lid_bend", "Smile in them", [0.0, 1.0]),
    ("brow", "Eyebrows", [-1.0, 1.0]),
    ("mouth", "Mouth", [0.0, 1.0]),
    ("pupil", "Pupils", [0.5, 1.5]),
];

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Bone(String),
    Foot(String),
    Face,
}

/// What the hand does with what it holds.
#[derive(Clone, Copy, PartialEq)]
enum Grip {
    Turn,
    Move,
}

struct Held {
    grip: Grip,
    /// Values of the channel when the hand took it.
    start: Vec<f64>,
    press: Pos2,
    /// For turning: where the pointer was last, and how far it has come around.
    last: f32,
    turned: f32,
}

/// What a channel had when a change of it began.
struct Before {
    channel: String,
    clip: usize,
    second: f64,
    values: Vec<f64>,
    rest: Vec<f64>,
    built_in: Option<String>,
}

#[derive(Default)]
pub struct Hand {
    pub chosen: Option<Pick>,
    held: Option<Held>,
    /// What the hand did and the compiler has not seen yet.
    over: Vec<(usize, [f64; 2])>,
    before: Option<Before>,
    /// The easing that is being bent, as it was.
    bend: Option<f64>,
    /// The length of the clip before it was changed, and what was built in then.
    from: Option<f64>,
    stretched: Vec<(String, String)>,
    /// The key whose time is being changed: which one it is, and its second as it was.
    moving: Option<(usize, f64)>,
    /// Channel, values and easing.
    copied: Vec<(String, Vec<f64>, Option<f64>)>,
    /// From each joint to the end of its bone, for one version of the character.
    ends: Vec<Way>,
    version: u64,
}

/// The clip and the second that is worked on.
#[derive(Clone, Copy)]
pub struct Moment<'a> {
    pub finished: &'a Finished,
    pub clip: usize,
    pub second: f64,
}

impl<'a> Moment<'a> {
    fn c(&self) -> &'a Character {
        &self.finished.character
    }

    pub fn name(&self) -> &'a str {
        &self.c().clips[self.clip].name
    }

    /// The channels that the file calls by this name: one, or one per bone of a chain.
    fn channels(&self, name: &str) -> Vec<usize> {
        let c = self.c();
        let find = |name: &str| c.channels.iter().position(|x| x.name == name);
        match c.file.head.chains.iter().find(|x| x.name == name) {
            Some(chain) => chain.bones.iter().filter_map(|b| find(b)).collect(),
            None => find(name).into_iter().collect(),
        }
    }

    /// All numbers the file would write for a channel at this second.
    fn values(&self, name: &str, over: &[(usize, [f64; 2])]) -> Vec<f64> {
        let channels = self.channels(name);
        let mut out = vec![];
        for i in channels {
            let held = over.iter().find(|o| o.0 == i).map(|o| o.1);
            let value = held.unwrap_or_else(|| self.c().value(self.clip, i, self.second));
            let count = if self.c().channels[i].two { 2 } else { 1 };
            out.extend(&value[..count]);
        }
        out
    }
}

impl Hand {
    pub fn refresh(&mut self, finished: &Finished, version: u64, current: bool) {
        if self.version != version {
            self.version = version;
            self.ends = ends(&finished.character);
        }
        if current && self.held.is_none() {
            self.over.clear();
        }
    }

    /// The channel whose keys belong to what is chosen.
    pub fn channel(&self, c: &Character) -> Option<String> {
        self.channels(c).into_iter().next()
    }

    /// All channels of what is chosen, the most important first.
    fn channels(&self, c: &Character) -> Vec<String> {
        let known = |name: &String| {
            c.channels.iter().any(|x| x.name == *name)
                || c.file.head.chains.iter().any(|x| x.name == *name)
        };
        let names: Vec<String> = match &self.chosen {
            None => vec![],
            Some(Pick::Bone(name)) => {
                let chains = &c.file.head.chains;
                let chain = chains.iter().find(|x| x.bones.contains(name));
                let own = chain.map_or(name, |x| &x.name).clone();
                match is_trunk(c, name) {
                    true => vec![own, format!("{name}.pos"), "root.scale".into()],
                    false => vec![own],
                }
            }
            Some(Pick::Foot(leg)) => vec![format!("{leg}.foot"), format!("{leg}.roll")],
            Some(Pick::Face) => {
                let values = FACE.iter().map(|f| f.0.to_string());
                ["look".to_string()].into_iter().chain(values).collect()
            }
        };
        names.into_iter().filter(known).collect()
    }

    /// What is chosen and how it stands, in words for somebody who does not see it, and its channels.
    pub fn words(&self, at: Moment) -> Option<(String, Vec<String>)> {
        let c = at.c();
        let channels = self.channels(c);
        let values = |name: &String| at.values(name, &self.over);
        let short = |x: f64| format!("{}", (x * 100.0).round() / 100.0 + 0.0);
        let list = |v: &[f64]| match v {
            [one] => short(*one),
            more => format!(
                "[{}]",
                more.iter()
                    .map(|x| short(*x))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        };
        let text = match self.chosen.as_ref()? {
            Pick::Bone(name) => {
                let main = channels.first()?;
                let turned = short(*values(main).get(self.part(c))?);
                let chain = if main == name {
                    String::new()
                } else {
                    format!(" of the chain {main}")
                };
                let mut text = format!("bone {name}{chain}: {turned} degrees");
                for more in &channels[1..] {
                    text += &format!(", {more} {}", list(&values(more)));
                }
                text
            }
            Pick::Foot(leg) if c.gait(at.name()).is_some() => {
                format!("foot {leg}, which steps by itself here")
            }
            Pick::Foot(leg) => {
                let values: Vec<String> = channels.iter().map(|n| list(&values(n))).collect();
                let roll = values
                    .get(1)
                    .map_or(String::new(), |r| format!(", roll {r}"));
                format!("foot {leg}: {} from where it stands{roll}", values.first()?)
            }
            Pick::Face => {
                let all = channels.iter().map(|n| format!("{n} {}", list(&values(n))));
                format!("face: {}", all.collect::<Vec<_>>().join(", "))
            }
        };
        Some((text, channels))
    }

    /// Chooses what a layer of the timeline moves.
    pub fn choose_layer(&mut self, c: &Character, layer: &str) {
        let bone = layer.split('.').next().unwrap_or(layer);
        let chain = c.file.head.chains.iter().find(|x| x.name == layer);
        self.chosen = if let Some(chain) = chain {
            chain.bones.first().cloned().map(Pick::Bone)
        } else if c.legs.iter().any(|l| l.name == bone) {
            Some(Pick::Foot(bone.into()))
        } else if layer == "root.scale" {
            let trunk = (0..c.parents.len()).find(|i| c.parents[*i] == Some(0));
            trunk.map(|i| Pick::Bone(c.file.head.bones[i].name.clone()))
        } else if c.bone(bone).is_some() {
            Some(Pick::Bone(bone.into()))
        } else {
            let face = layer == "look" || FACE.iter().any(|f| f.0 == layer);
            face.then_some(Pick::Face)
        };
    }

    pub fn pose(&self, at: Moment) -> Pose {
        at.c().pose_with(at.clip, at.second, &self.over)
    }

    /// What lies under the pointer, and what pulling there would do.
    fn under(&self, at: Pos2, moment: Moment, pose: &Pose, place: Place) -> Option<(Pick, Grip)> {
        let c = moment.c();
        let placed = c.placed(pose);
        if let Some(Pick::Bone(name)) = &self.chosen
            && let Some(i) = c.bone(name)
            && self.ring(i, &placed, place).1.distance(at) < REACH
        {
            return Some((Pick::Bone(name.clone()), Grip::Turn));
        }
        for (leg, foot) in c.legs.iter().zip(&pose.feet) {
            if place.posed(foot.at).distance(at) < REACH {
                return Some((Pick::Foot(leg.name.clone()), Grip::Move));
            }
        }
        let names = |i: usize| c.file.head.bones[i].name.clone();
        let trunk = (0..c.parents.len()).find(|i| c.parents[*i] == Some(0));
        if let Some(i) = trunk
            && place.posed(placed[i].translation()).distance(at) < 11.0
        {
            return Some((Pick::Bone(names(i)), Grip::Move));
        }
        let mut nearest: Option<(f32, usize)> = None;
        for i in (0..c.parents.len()).filter(|i| self.can_turn(c, pose, *i)) {
            let [a, b] = self.segment(i, &placed, place);
            let along = ((at - a).dot(b - a) / (b - a).length_sq().max(1.0)).clamp(0.0, 1.0);
            let far = (a + (b - a) * along).distance(at);
            // Close to a joint it is the bone that ends there which is meant: it can be pulled, the other one hardly.
            let cost = far + 7.0 * (1.0 - along);
            if far < REACH && nearest.is_none_or(|n| cost < n.0) {
                nearest = Some((cost, i));
            }
        }
        let i = nearest?.1;
        let leg = c.legs.iter().find(|l| l.bones.contains(&i));
        Some(match leg {
            Some(leg) => (Pick::Foot(leg.name.clone()), Grip::Move),
            None => (Pick::Bone(names(i)), Grip::Turn),
        })
    }

    /// Root only squashes, and what is hidden cannot be taken.
    fn can_turn(&self, c: &Character, pose: &Pose, i: usize) -> bool {
        if c.parents[i].is_none() || c.parents.contains(&Some(i)) {
            return c.parents[i].is_some();
        }
        let skins = c.skins.iter();
        let mut own = skins
            .filter(|s| s.weights.iter().any(|w| w.0 == i))
            .peekable();
        own.peek().is_none() || own.any(|s| s.switch.is_none_or(|part| pose.shown[part]))
    }

    fn segment(&self, i: usize, placed: &[Affine], place: Place) -> [Pos2; 2] {
        let end = placed[i] * self.ends[i].to_point();
        [placed[i].translation(), end.to_vec2()].map(|p| place.posed(p))
    }

    /// The joint and the knob that turns the bone around it.
    fn ring(&self, i: usize, placed: &[Affine], place: Place) -> (Pos2, Pos2) {
        let [a, b] = self.segment(i, placed, place);
        let way = b - a;
        let long = way.length().max(1.0);
        (a, a + way / long * long.clamp(58.0, 170.0))
    }

    /// Where a limb or a foot can be taken.
    pub fn grip(&self, name: &str, at: Moment, place: Place) -> Option<Pos2> {
        let (c, pose) = (at.c(), self.pose(at));
        if let Some(i) = c.legs.iter().position(|l| l.name == name) {
            return Some(place.posed(pose.feet[i].at));
        }
        let [a, b] = self.segment(c.bone(name)?, &c.placed(&pose), place);
        Some(a + (b - a) * 0.7)
    }

    /// Whether the hand is on something, so that the view stays where it is.
    pub fn holds(&self, ui: &Ui, at: Moment, place: Place) -> bool {
        let pointer = ui.input(|i| i.pointer.press_origin().or(i.pointer.latest_pos()));
        let pose = self.pose(at);
        self.held.is_some() || pointer.is_some_and(|p| self.under(p, at, &pose, place).is_some())
    }

    pub fn interact(
        &mut self,
        ui: &Ui,
        stage: &Response,
        place: Place,
        at: Moment,
        document: &mut Document,
    ) {
        let (press, latest, alt) = ui.input(|i| {
            (
                i.pointer.press_origin(),
                i.pointer.latest_pos(),
                i.modifiers.alt,
            )
        });
        let c = at.c();
        let pose = self.pose(at);
        let down = stage.is_pointer_button_down_on();
        if let Some(p) = stage.hover_pos().filter(|_| !down)
            && let Some((_, grip)) = self.under(p, at, &pose, place)
        {
            ui.set_cursor_icon(match grip {
                Grip::Turn => CursorIcon::Grab,
                Grip::Move => CursorIcon::Move,
            });
        }
        if down && self.held.is_none() {
            let found = press.and_then(|p| Some((self.under(p, at, &pose, place)?, p)));
            if let Some(((pick, grip), p)) = found {
                self.chosen = Some(pick);
                let steps =
                    matches!(self.chosen, Some(Pick::Foot(_))) && c.gait(at.name()).is_some();
                if let Some(channel) = self.held_channel(c, grip).filter(|_| !steps) {
                    let pivot = self.pivot(c, &pose, place);
                    self.held = Some(Held {
                        grip,
                        start: at.values(&channel, &self.over),
                        press: p,
                        last: (p - pivot).angle(),
                        turned: 0.0,
                    });
                }
            }
        } else if stage.clicked() && self.held.is_none() {
            let nothing = stage
                .interact_pointer_pos()
                .is_none_or(|p| self.under(p, at, &pose, place).is_none());
            if nothing {
                self.chosen = None;
            }
        }
        let pivot = self.pivot(c, &pose, place);
        let Some(held) = &mut self.held else { return };
        ui.set_cursor_icon(CursorIcon::Grabbing);
        let grip = held.grip;
        if let Some(p) = latest.filter(|_| stage.dragged()) {
            let grain = if alt { 10.0 } else { 1.0 };
            let snap = |x: f64| (x * grain).round() / grain;
            let mut values = held.start.clone();
            match grip {
                Grip::Turn => {
                    let now = (p - pivot).angle();
                    held.turned += (now - held.last + 3.0 * PI).rem_euclid(2.0 * PI) - PI;
                    held.last = now;
                    let by = f64::from(held.turned.to_degrees());
                    let part = self.part(c);
                    values[part] = snap(values[part] + by);
                }
                Grip::Move => {
                    let by = (p - held.press) / place.scale;
                    values[0] = snap(values[0] + f64::from(by.x));
                    values[1] = snap(values[1] + f64::from(by.y));
                }
            }
            if let Some(channel) = self.held_channel(c, grip) {
                self.write(at, &channel, values, usize::from(alt), document);
            }
        }
        if !down {
            self.held = None;
            document.end_gesture();
        }
    }

    fn held_channel(&self, c: &Character, grip: Grip) -> Option<String> {
        let all = self.channels(c);
        match (&self.chosen, grip) {
            (Some(Pick::Bone(name)), Grip::Move) => {
                let pos = format!("{name}.pos");
                all.into_iter().find(|n| *n == pos)
            }
            _ => all.into_iter().next(),
        }
    }

    /// Which number of its channel the chosen bone is: its place in the chain.
    fn part(&self, c: &Character) -> usize {
        let Some(Pick::Bone(name)) = &self.chosen else {
            return 0;
        };
        let mut chains = c.file.head.chains.iter();
        chains
            .find_map(|x| x.bones.iter().position(|b| b == name))
            .unwrap_or(0)
    }

    fn pivot(&self, c: &Character, pose: &Pose, place: Place) -> Pos2 {
        let Some(Pick::Bone(name)) = &self.chosen else {
            return Pos2::ZERO;
        };
        let bone = c.bone(name).map(|i| c.placed(pose)[i].translation());
        bone.map_or(Pos2::ZERO, |p| place.posed(p))
    }

    /// Writes new values into the file, and shows them before the compiler has them.
    fn write(
        &mut self,
        at: Moment,
        channel: &str,
        values: Vec<f64>,
        fine: usize,
        document: &mut Document,
    ) {
        self.put(at, channel, values, fine, false, document);
    }

    fn put(
        &mut self,
        at: Moment,
        channel: &str,
        values: Vec<f64>,
        fine: usize,
        key: bool,
        document: &mut Document,
    ) {
        let c = at.c();
        let clip = &c.clips[at.clip];
        let channels = at.channels(channel);
        let Some(first) = channels.first() else {
            return;
        };
        let section = document.section_of(at.name());
        let digits = match c.channels[*first].slot {
            Slot::Face(_) => 2,
            _ if channel.ends_with(".scale") => 2,
            // Files write angles with a point, distances and lists of angles without one.
            Slot::Bone(..) | Slot::Foot(..) if values.len() == 1 => 1,
            _ => fine,
        };
        let spot = Spot {
            clip: &section,
            channel,
            part: self.part(c),
            digits,
        };
        // Every step of a drag starts from the text and the values before it, because the character is compiled again in
        // between. Something else is another step to undo.
        let same = |b: &Before| b.channel == channel && b.clip == at.clip && b.second == at.second;
        let goes_on = document.in_gesture() && self.before.as_ref().is_some_and(same);
        if key || !goes_on {
            if !key {
                document.end_gesture();
            }
            let values = at.values(channel, &self.over);
            let resting = |i: &usize| {
                let (rest, two) = (c.channels[*i].rest, c.channels[*i].two);
                rest[..if two { 2 } else { 1 }].to_vec()
            };
            let rest = match motion::form(&document.text, spot) {
                Form::Absent if !clip.looped => values.clone(),
                _ => channels.iter().flat_map(resting).collect(),
            };
            let built_in = at.finished.built_in(&section, channel);
            self.before = Some(Before {
                channel: channel.into(),
                clip: at.clip,
                second: at.second,
                values,
                rest,
                built_in: built_in.map(String::from),
            });
        }
        let before = self.before.as_ref().expect("set above");
        let start = Start {
            built_in: before.built_in.as_deref(),
            rest: &before.rest,
            length: clip.length,
            looped: clip.looped,
            holds: stays(clip),
        };
        let new = match key {
            true => motion::add_key(&document.text, spot, at.second, &values, &start),
            false => {
                let text = document.before_gesture();
                motion::set(text, spot, at.second, &before.values, &values, &start)
            }
        };
        let Some(new) = new else { return };
        let mut numbers = values.into_iter();
        for i in channels {
            let mut value = [numbers.next().unwrap_or(0.0), 0.0];
            if c.channels[i].two {
                value[1] = numbers.next().unwrap_or(0.0);
            }
            self.over.retain(|o| o.0 != i);
            self.over.push((i, value));
        }
        document.drag(new);
    }
}

/// The small title of a section in the panel.
fn heading(p: &Painter, at: Pos2, text: &str) {
    look::text(p, at, Align2::LEFT_TOP, text, MEDIUM, SMALL, SOFT);
}

/// A line between two sections. Gives where the next one begins.
fn divider(p: &Painter, r: Rect, y: f32) -> f32 {
    p.hline(r.x_range(), y + 4.0, Stroke::new(1.0, LINE));
    y + 13.0
}

/// Easing of a key that says nothing.
fn usual_easing(c: &Character, clip: usize) -> f64 {
    if c.clips[clip].looped { -1.8 } else { 1.0 }
}

fn is_trunk(c: &Character, bone: &str) -> bool {
    c.bone(bone).is_some_and(|i| c.parents[i] == Some(0))
}

/// Where each bone ends: at the joint that goes on in its direction, or where what hangs on it reaches farthest.
fn ends(c: &Character) -> Vec<Way> {
    let mut out: Vec<Way> = vec![];
    for i in 0..c.joints.len() {
        let here = c.joints[i];
        let from = c.parents[i].map_or(Way::new(0.0, -1.0), |p| here - c.joints[p]);
        let straight = |w: &Way| w.dot(from) / (w.hypot() * from.hypot()).max(1e-6);
        let children = (0..c.joints.len()).filter(|j| c.parents[*j] == Some(i));
        let ways = children
            .map(|j| c.joints[j] - here)
            .filter(|w| w.hypot() > 6.0);
        let next = ways.max_by(|a, b| straight(a).total_cmp(&straight(b)));
        let tip = || {
            let chains = c.chains.iter();
            let mut last = chains.filter(|x| x.bones.last() == Some(&i));
            last.find_map(|x| x.tips.last().copied())
        };
        let farthest = || {
            let mut best = Way::ZERO;
            for skin in &c.skins {
                for (_, first, values) in skin.weights.iter().filter(|w| w.0 == i) {
                    for (n, _) in values.iter().enumerate().filter(|(_, w)| **w > 0.5) {
                        let p = skin.mesh.points[first + n];
                        let way = Way::new(p[0].into(), p[1].into()) - here;
                        if way.hypot() > best.hypot() {
                            best = way;
                        }
                    }
                }
            }
            (best.hypot() > 6.0).then_some(best)
        };
        let end = next.or_else(tip).or_else(farthest);
        out.push(end.unwrap_or(Way::new(0.0, 40.0)));
    }
    out
}

// --- drawing -----------------------------------------------------------------

impl Hand {
    pub fn draw(&self, ui: &Ui, sky: Rect, place: Place, at: Moment, pose: &Pose) {
        let p = ui.painter().with_clip_rect(sky);
        let c = at.c();
        let placed = c.placed(pose);
        let hover = ui.input(|i| i.pointer.hover_pos());
        let hover = hover.filter(|p| sky.contains(*p) && self.held.is_none());
        let hover = hover.and_then(|p| self.under(p, at, pose, place));
        let legs: Vec<usize> = c.legs.iter().flat_map(|l| l.bones).collect();
        let turns = (0..c.parents.len()).filter(|i| self.can_turn(c, pose, *i));
        let turns: Vec<usize> = turns.filter(|i| !legs.contains(i)).collect();
        let name = |i: usize| &c.file.head.bones[i].name;
        for i in &turns {
            look::bone(&p, self.segment(*i, &placed, place), 1.6, Color32::WHITE);
        }
        for leg in &c.legs {
            let joints = leg.bones.map(|i| place.posed(placed[i].translation()));
            for ends in joints.windows(2) {
                look::bone(&p, [ends[0], ends[1]], 1.6, Color32::WHITE);
            }
        }
        for i in &turns {
            let at = place.posed(placed[*i].translation());
            let trunk = c.parents[*i] == Some(0);
            look::pin(&p, at, if trunk { 5.0 } else { 2.8 }, Color32::WHITE);
        }
        for (leg, foot) in c.legs.iter().zip(&pose.feet) {
            let on = self.chosen == Some(Pick::Foot(leg.name.clone()));
            let way = Vec2::angled(foot.angle as f32) * if on { 15.0 } else { 11.0 };
            let at = place.posed(foot.at);
            let color = if on { GOLD } else { Color32::WHITE };
            look::bone(&p, [at - way, at + way], 3.6, color);
        }
        if let Some((Pick::Bone(bone), grip)) = &hover
            && let Some(i) = c.bone(bone)
        {
            let line = self.segment(i, &placed, place);
            look::bone(&p, line, 3.6, GOLD);
            let spot = line[usize::from(*grip == Grip::Turn)] + vec2(14.0, -12.0);
            look::tag(&p, spot, Align2::LEFT_BOTTOM, name(i));
        }
        if let Some((Pick::Foot(leg), _)) = &hover
            && let Some(i) = c.legs.iter().position(|l| l.name == *leg)
        {
            let spot = place.posed(pose.feet[i].at) + vec2(18.0, -10.0);
            look::tag(&p, spot, Align2::LEFT_BOTTOM, leg);
        }
        if let Some(Pick::Bone(bone)) = &self.chosen
            && let Some(i) = c.bone(bone)
        {
            self.draw_ring(&p, at, i, &placed, place);
        }
    }

    /// The arc, the knob and the angle of the bone in hand.
    fn draw_ring(&self, p: &Painter, at: Moment, i: usize, placed: &[Affine], place: Place) {
        let c = at.c();
        let (joint, knob) = self.ring(i, placed, place);
        let way = knob - joint;
        // A dial around the joint. The knob on it turns the bone.
        let far = way.length();
        let edge = Stroke::new(3.6, INK.gamma_multiply(0.5));
        p.circle_stroke(joint, far, edge);
        let dial = Color32::WHITE.gamma_multiply(0.9);
        p.circle_stroke(joint, far, Stroke::new(1.2, dial));
        for k in 0..24 {
            let ray = Vec2::angled(PI * k as f32 / 12.0);
            let long = if k % 6 == 0 { 8.0 } else { 4.0 };
            let ends = [joint + ray * (far - long), joint + ray * far];
            p.line_segment(ends, Stroke::new(1.0, dial));
        }
        look::bone(p, self.segment(i, placed, place), 3.4, GOLD);
        look::bone(p, [joint, knob], 1.4, GOLD);
        look::pin(p, joint, 5.0, GOLD);
        look::pin(p, knob, 6.5, GOLD);
        if let Some(channel) = self.channel(c) {
            let values = at.values(&channel, &self.over);
            if let Some(angle) = values.get(self.part(c)) {
                let spot = knob + way.normalized() * 36.0;
                let text = format!("{}°", look::figure(*angle, 1));
                look::tag(p, spot, Align2::CENTER_CENTER, &text);
            }
        }
    }

    /// The numbers of what is in hand, or of the clip when nothing is. Gives the second to go to.
    pub fn panel(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        at: Moment,
        document: &mut Document,
        bench: &Bench,
    ) -> Option<f64> {
        let c = at.c();
        let (picture, title, about) = match &self.chosen {
            Some(Pick::Bone(name)) => {
                let i = c.bone(name).and_then(|i| c.parents[i]);
                let parent = i.map(|i| format!("turns in {}", c.file.head.bones[i].name));
                ("bone", name.clone(), parent.unwrap_or_default())
            }
            Some(Pick::Foot(leg)) => ("footprints", format!("foot {leg}"), String::new()),
            Some(Pick::Face) => ("smile", "Face".into(), String::new()),
            None => ("play", at.name().into(), String::new()),
        };
        let head = r.with_max_y(r.top() + TITLE);
        look::title(
            &ui.painter().with_clip_rect(r),
            head,
            Some(picture),
            &title,
            &about,
        );
        if c.file.head.face.is_some() {
            let on = self.chosen == Some(Pick::Face);
            let corner = pos2(r.right() - 30.0, r.top() + 3.0);
            let place = Rect::from_min_size(corner, vec2(24.0, TITLE - 6.0));
            if look::tool(ui, place, "smile", "Face", "", Some(on)).clicked() {
                self.chosen = (!on).then_some(Pick::Face);
            }
        }
        // Low windows have less room than there is to say.
        let field = r.with_min_y(head.bottom());
        let mut inside = ui.new_child(UiBuilder::new().max_rect(field).id_salt("numbers"));
        inside.shrink_clip_rect(field);
        let area = ScrollArea::vertical().auto_shrink(false);
        let shown = area.show(&mut inside, |ui| {
            let top = ui.cursor().min;
            let r = Rect::from_min_size(top, field.size());
            let (bottom, second) = match self.chosen {
                Some(_) => self.card(ui, r, at, document, bench),
                None => (self.clip_card(ui, r, at, document), None),
            };
            ui.allocate_rect(r.with_max_y(bottom), Sense::hover());
            second
        });
        shown.inner
    }

    /// Gives where it ends, and the second to go to.
    fn card(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        at: Moment,
        document: &mut Document,
        bench: &Bench,
    ) -> (f32, Option<f64>) {
        let nothing = (r.top(), None);
        let Some(chosen) = self.chosen.clone() else {
            return nothing;
        };
        let c = at.c();
        let channels = self.channels(c);
        let Some(main) = channels.first().cloned() else {
            return nothing;
        };
        let section = document.section_of(at.name());
        let part = self.part(c);
        let spot = |channel: &'_ str| -> (Form, Option<f64>) {
            let spot = Spot {
                clip: &section,
                channel,
                part,
                digits: 0,
            };
            let form = motion::form(&document.text, spot);
            (form, motion::key_at(&document.text, spot, at.second))
        };
        let gait = matches!(chosen, Pick::Foot(_)) && c.gait(at.name()).is_some();
        let built_in = at.finished.built_in(&section, &main).is_some();
        let about = match spot(&main) {
            _ if gait => "It steps by itself, and these say how.",
            _ if chosen == Pick::Face => "Every change is a key at this second.",
            (Form::Absent, _) if built_in => "Built in. A change writes it down.",
            (Form::Absent, _) => "Not moved in this clip so far.",
            (Form::Fixed, _) => "One value for the whole clip.",
            (Form::Waves, _) => "A wave. A change shifts all of it.",
            (Form::Keys, Some(_)) => "On a key of your file.",
            (Form::Keys, None) => "Between keys. A change adds one.",
        };
        let keyed: Vec<String> = channels
            .iter()
            .filter(|n| spot(n).1.is_some())
            .cloned()
            .collect();
        let form = spot(&main).0;
        let smooth = {
            let first = at.channels(&main).first().copied();
            let tracks = &c.clips[at.clip].tracks;
            tracks.iter().any(|t| Some(t.channel) == first && t.smooth)
        };
        let wave = !gait && chosen != Pick::Face && smooth && form != Form::Keys;
        let can_key = !gait && !wave && (chosen != Pick::Face || !keyed.is_empty());
        let rows = self.rows(c, &chosen, &channels, gait);
        let p = ui.painter().with_clip_rect(ui.clip_rect());
        let (left, wide) = (r.left() + RIM, r.width() - 2.0 * RIM);
        let mut y = r.top() + 8.0;
        if !gait {
            let title = format!("Pose at {:.2} s", at.second);
            heading(&p, pos2(left, y), &title);
            if can_key {
                let on = !keyed.is_empty();
                let name = if on { "Remove key" } else { "Key here" };
                let corner = pos2(r.right() - 32.0, y - 4.0);
                let place = Rect::from_min_size(corner, vec2(24.0, 22.0));
                let response = look::tool(ui, place, "diamond", name, "", None);
                if on {
                    let edge = Stroke::new(1.0, GOLD);
                    look::key(&p, place.center(), 5.5, GOLD, edge);
                }
                if response.clicked() {
                    document.end_gesture();
                    match on {
                        true => self.remove(at, &keyed, &section, document),
                        false => {
                            for channel in channels.iter().take(2) {
                                let values = at.values(channel, &self.over);
                                self.put(at, channel, values, 0, true, document);
                            }
                        }
                    }
                    document.end_gesture();
                }
            }
            y += 18.0;
        }
        look::text(
            &p,
            pos2(left, y),
            Align2::LEFT_TOP,
            about,
            TEXT,
            SMALL,
            MUTED,
        );
        y += 20.0;
        if chosen == Pick::Face {
            let pad = Rect::from_min_size(pos2(left, y), vec2(wide, 88.0));
            self.look_pad(ui, pad, at, document);
            y += 98.0;
        }
        let mut done = false;
        for row in rows {
            let place = Rect::from_min_size(pos2(left, y), vec2(wide, ROW - 2.0));
            done |= self.row(ui, place, &row, at, document);
            y += ROW;
        }
        if done {
            document.end_gesture();
        }
        if wave {
            let place = Rect::from_min_size(pos2(left, y + 4.0), vec2(wide, 28.0));
            if look::button(ui, place, None, "Turn into keys", Weight::Ghost).clicked() {
                self.wave_to_keys(at, &main, &section, document);
            }
            y += 38.0;
        }
        let mut second = None;
        if can_key && chosen != Pick::Face {
            (y, second) = self.key(ui, r, y, at, &main, &channels, document);
        }
        if let Pick::Bone(name) = &chosen {
            y = self.joint(ui, r, y, at, name, document, bench);
        }
        (y + 8.0, second)
    }

    /// The key at this second, or the one before it: its value, when it is, and the way to it.
    #[allow(clippy::too_many_arguments)]
    fn key(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: f32,
        at: Moment,
        main: &str,
        channels: &[String],
        document: &mut Document,
    ) -> (f32, Option<f64>) {
        let c = at.c();
        let section = document.section_of(at.name());
        // Only keys that the file has. A change of the pose writes the others down.
        let keys = motion::written(&document.text, self.spot(c, &section, main));
        let until = keys.iter().rposition(|k| k.0 < at.second + motion::SAME);
        // One that is moved past the moment in view stays the one in hand.
        let n = self.moving.map(|m| m.0).or(until);
        let Some((n, (key, values))) = n.and_then(|n| Some((n, keys.get(n)?.clone()))) else {
            return (y, None);
        };
        let there = Moment { second: key, ..at };
        let (left, wide) = (r.left() + RIM, r.width() - 2.0 * RIM);
        let p = ui.painter().with_clip_rect(ui.clip_rect());
        let mut y = divider(&p, r, y);
        heading(&p, pos2(left, y), &format!("Key at {key:.2} s"));
        let mut go = None;
        for (i, (picture, name, back)) in [
            ("chevron-left", "Key before", true),
            ("chevron-right", "Key after", false),
        ]
        .into_iter()
        .enumerate()
        {
            let corner = pos2(r.right() - 56.0 + 24.0 * i as f32, y - 4.0);
            let place = Rect::from_min_size(corner, vec2(24.0, 22.0));
            let keys = if back { "Shift+←" } else { "Shift+→" };
            if look::tool(ui, place, picture, name, keys, None).clicked() {
                go = self.step(if back { there } else { at }, back);
            }
        }
        y += 20.0;
        let on = (key - at.second).abs() < motion::SAME;
        if !on && let Some(value) = values.get(self.part(c)).copied() {
            // Beside the pose it is another number, which can be changed without going there.
            let first = at.channels(main).first().copied();
            let two = first.is_some_and(|i| c.channels[i].two);
            if !two {
                let place = Rect::from_min_size(pos2(left, y), vec2(wide, ROW - 2.0));
                let mut new = value;
                let response = look::number(ui, place, "Turn at the key", "°", &mut new, 1);
                if new != value {
                    let mut values = values.clone();
                    values[self.part(c)] = new;
                    self.write(there, main, values, 1, document);
                    // It belongs to another moment than the one on the stage.
                    self.over.clear();
                }
                if response.drag_stopped() || response.lost_focus() {
                    document.end_gesture();
                }
                y += ROW;
            }
        }
        let place = Rect::from_min_size(pos2(left, y), vec2(wide, ROW - 2.0));
        let mut new = key;
        let response = look::number(ui, place, "Time", "s", &mut new, 2);
        if (new - key).abs() > 1e-9 {
            let (_, from) = *self.moving.get_or_insert((n, key));
            let touch = Touch::Key {
                layer: main.into(),
                from,
                to: new,
                all: false,
            };
            let to = self.touch(touch, at, document);
            go = to.filter(|_| on).or(go);
        }
        if response.drag_stopped() || response.lost_focus() {
            self.moving = None;
            document.end_gesture();
        }
        y += ROW;
        let keyed: Vec<&String> = channels
            .iter()
            .filter(|n| {
                let spot = self.spot(c, &section, n);
                motion::key_at(&document.text, spot, key).is_some()
            })
            .collect();
        let usual = usual_easing(c, at.clip);
        let mut easings = keyed.iter().filter_map(|n| {
            let spot = self.spot(c, &section, n);
            motion::easing(&document.text, spot, key, usual)
        });
        if let Some(easing) = easings.next() {
            let place = Rect::from_min_size(pos2(left, y + 6.0), vec2(wide, 70.0));
            if let Some(new) = self.ways(ui, place, easing) {
                match new {
                    Some(new) => {
                        let text = document.before_gesture();
                        let new = keyed.iter().fold(text.to_string(), |text, n| {
                            let spot = self.spot(c, &section, n);
                            motion::set_easing(&text, spot, key, new).unwrap_or(text)
                        });
                        document.drag(new);
                    }
                    None => document.end_gesture(),
                }
            }
            y += 80.0;
        }
        (y, go)
    }

    /// Where the joint of the bone lies in the drawing, and what hangs on it.
    #[allow(clippy::too_many_arguments)]
    fn joint(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: f32,
        at: Moment,
        name: &str,
        document: &mut Document,
        bench: &Bench,
    ) -> f32 {
        let Some(joint) = bench.joint(name).cloned() else {
            return y;
        };
        let (left, wide) = (r.left() + RIM, r.width() - 2.0 * RIM);
        let p = ui.painter().with_clip_rect(ui.clip_rect());
        let mut y = divider(&p, r, y);
        heading(&p, pos2(left, y), "Joint, in the units of the drawing");
        y += 20.0;
        let mut to = joint.at;
        let mut done = false;
        for (i, label) in ["Place across", "Place down"].into_iter().enumerate() {
            let place = Rect::from_min_size(pos2(left, y), vec2(wide, ROW - 2.0));
            let response = look::number(ui, place, label, "", &mut to[i], 1);
            done |= response.drag_stopped() || response.lost_focus();
            y += ROW;
        }
        if to != joint.at {
            document.drag(joint.moved(&document.text, to));
        }
        if done {
            document.end_gesture();
        }
        let bone = at.c().bone(name);
        let long = bone.map_or(0.0, |i| self.ends[i].hypot().round());
        let mut say = |label: &str, what: &str, more: &str| {
            let place = Rect::from_min_size(pos2(left, y), vec2(wide, ROW - 2.0));
            let side = Align2::LEFT_CENTER;
            look::text(&p, place.left_center(), side, label, TEXT, SIZE, SOFT);
            let at = place.left_center() + vec2(112.0, 0.0);
            let end = look::text(&p, at, side, what, TEXT, SIZE, BRIGHT);
            let at = end.right_center() + vec2(8.0, 0.0);
            let p = p.with_clip_rect(p.clip_rect().intersect(place));
            look::text(&p, at, side, more, TEXT, SMALL, MUTED);
            y += ROW - 2.0;
        };
        say("Length", &look::figure(long, 0), "");
        if let Some((_, parts)) = joint.about.split_once("moves ") {
            // The heights at which its first part bends, which belong to the bones after the first.
            let part = parts.split(", ").next().unwrap_or(parts);
            let bends = bench.joints().filter(|j| j.kind == Kind::Bend);
            let own = bends.filter(|j| j.name.starts_with(&format!("{part} at ")));
            let heights: Vec<String> = own.map(|j| look::figure(j.at[1], 1)).collect();
            let more = match &heights[..] {
                [] => String::new(),
                all => format!("bends at {}", all.join(", ")),
            };
            say("Draws", parts, &more);
        }
        y
    }

    fn remove(&mut self, at: Moment, channels: &[String], section: &str, document: &mut Document) {
        let mut text = document.text.clone();
        for channel in channels {
            let spot = Spot {
                clip: section,
                channel,
                part: self.part(at.c()),
                digits: 0,
            };
            text = motion::remove_key(&text, spot, at.second).unwrap_or(text);
        }
        self.over.clear();
        document.edit(text);
    }

    fn spot<'a>(&self, c: &Character, clip: &'a str, channel: &'a str) -> Spot<'a> {
        Spot {
            clip,
            channel,
            part: self.part(c),
            digits: 1,
        }
    }

    /// The four shapes of the way to a key. Pulling one up or down bends it. Gives the new easing, and None at its end.
    fn ways(&mut self, ui: &Ui, r: Rect, now: f64) -> Option<Option<f64>> {
        let p = ui.painter();
        look::text(
            p,
            r.left_top(),
            Align2::LEFT_TOP,
            "Way to this key",
            TEXT,
            SMALL,
            SOFT,
        );
        let shapes = [
            ("straight", 1.0),
            ("shoots off", 0.35),
            ("starts slowly", 2.4),
            ("slow ends", -1.8),
        ];
        let kind = |e: f64| match e {
            e if (e - 1.0).abs() < 1e-6 => 0,
            e if e < 0.0 => 3,
            e if e < 1.0 => 1,
            _ => 2,
        };
        let mut out = None;
        for (i, (name, usual)) in shapes.into_iter().enumerate() {
            let wide = (r.width() - 12.0) / 4.0;
            let corner = r.min + vec2(i as f32 * (wide + 4.0), 18.0);
            let cell = Rect::from_min_size(corner, vec2(wide, 52.0));
            let on = kind(now) == i;
            let response = look::press_and_drag(ui, cell, name, Some(on));
            let easing = if on { now } else { usual };
            let (fill, edge) = match (on, response.hovered()) {
                (true, _) => (HOVER, GOLD),
                (_, true) => (RAISED, EDGE),
                _ => (FIELD, LINE),
            };
            p.rect(cell, 5.0, fill, Stroke::new(1.0, edge), StrokeKind::Inside);
            let long = wide - 24.0;
            let curve = (0..=24).map(|k| {
                let t = f64::from(k) / 24.0;
                let way = bonekit_play::ease(t, easing) as f32;
                cell.left_top() + vec2(12.0 + long * t as f32, 30.0 - 21.0 * way)
            });
            let color = if on { GOLD } else { SOFT };
            p.add(Shape::line(curve.collect(), Stroke::new(1.6, color)));
            let at = cell.center_bottom() - vec2(0.0, 9.0);
            let color = if on { BRIGHT } else { SOFT };
            // The number says how strongly, and its name is beside the pointer.
            let label = if on && i > 0 {
                format!("ease {easing}")
            } else {
                name.into()
            };
            look::text(p, at, Align2::CENTER_CENTER, &label, TEXT, 10.0, color);
            look::focus(p, &response, cell, 5.0);
            let response = response.on_hover_text(name);
            if response.clicked() && !on {
                out = Some(Some(usual));
            }
            if response.drag_started() {
                self.bend = Some(easing);
            }
            if let Some(start) = self.bend.filter(|_| response.dragged() && i > 0) {
                let press = ui.input(|i| i.pointer.press_origin());
                let here = response.interact_pointer_pos();
                let up = press.zip(here).map_or(0.0, |(a, b)| f64::from(a.y - b.y));
                // Up shoots off more, down starts more slowly.
                let size = start.abs() * libm::exp(if i == 3 { up } else { -up } / 60.0);
                let size = match i {
                    1 => size.clamp(0.1, 0.95),
                    2 => size.clamp(1.05, 6.0),
                    _ => size.clamp(1.05, 6.0),
                };
                let size = (size * 20.0).round() / 20.0;
                out = Some(Some(if i == 3 { -size } else { size }));
            }
            if response.drag_stopped() || response.clicked() && on {
                self.bend = None;
                out = out.or(Some(None));
            }
        }
        out
    }

    fn wave_to_keys(&mut self, at: Moment, channel: &str, clip: &str, document: &mut Document) {
        let c = at.c();
        let length = c.clips[at.clip].length;
        let sample = |n: i32| {
            // Just before the end, which is the beginning again.
            let second = length * f64::from(n) / 480.0;
            let inside = Moment {
                second: second.min(length * (1.0 - 1e-9)),
                ..at
            };
            (second, inside.values(channel, &[]))
        };
        let samples: Vec<_> = (0..=480).map(sample).collect();
        let spot = Spot {
            digits: if channel.ends_with(".scale") { 2 } else { 1 },
            ..self.spot(c, clip, channel)
        };
        let built_in = at.finished.built_in(clip, channel);
        let text = motion::own(&document.text, spot, built_in);
        if let Some(text) = text.and_then(|t| motion::wave_to_keys(&t, spot, &samples)) {
            document.edit(text);
        }
    }

    /// What a hand did in the earth. Gives the second to go to.
    pub fn touch(&mut self, touch: Touch, at: Moment, document: &mut Document) -> Option<f64> {
        let c = at.c();
        let section = document.section_of(at.name());
        match touch {
            Touch::Done => {
                document.end_gesture();
                None
            }
            Touch::Choose(layer, second) => {
                self.choose_layer(c, &layer);
                second
            }
            Touch::Add(layer, second) => {
                self.choose_layer(c, &layer);
                let second = (second * 100.0).round() / 100.0;
                let there = Moment { second, ..at };
                let values = there.values(&layer, &[]);
                document.end_gesture();
                self.put(there, &layer, values, 0, true, document);
                document.end_gesture();
                Some(second)
            }
            Touch::Key {
                layer,
                from,
                to,
                all,
            } => {
                self.choose_layer(c, &layer);
                self.over.clear();
                // What was built in when the hand took the key is in the file by now.
                if !document.in_gesture() {
                    self.before = Some(Before {
                        channel: layer.clone(),
                        clip: at.clip,
                        second: from,
                        values: vec![],
                        rest: vec![],
                        built_in: at.finished.built_in(&section, &layer).map(String::from),
                    });
                }
                let built_in = self.before.as_ref().and_then(|b| b.built_in.clone());
                let length = c.clips[at.clip].length;
                let spot = self.spot(c, &section, &layer);
                let text = document.before_gesture();
                let text = motion::own(text, spot, built_in.as_deref())?;
                let (mut text, to) = motion::move_key(&text, spot, from, to, length)?;
                let others = if all {
                    document.clip_lines(&section)
                } else {
                    vec![]
                };
                for name in others.iter().filter(|n| **n != layer) {
                    let spot = Spot {
                        part: 0,
                        ..self.spot(c, &section, name)
                    };
                    if let Some((new, _)) = motion::move_key(&text, spot, from, to, length) {
                        text = new;
                    }
                }
                document.drag(text);
                Some(to)
            }
            Touch::Value {
                layer,
                part,
                second,
                value,
            } => {
                let chain = c.file.head.chains.iter().find(|x| x.name == layer);
                match chain.and_then(|x| x.bones.get(part)) {
                    Some(bone) => self.chosen = Some(Pick::Bone(bone.clone())),
                    None => self.choose_layer(c, &layer),
                }
                let there = Moment { second, ..at };
                let mut values = there.values(&layer, &[]);
                let first = at.channels(&layer).first().map(|i| c.channels[*i].slot);
                let fine = matches!(first, Some(Slot::Face(_))) || layer.ends_with(".scale");
                let grain = if fine { 100.0 } else { 1.0 };
                *values.get_mut(part)? = (value * grain).round() / grain;
                self.write(there, &layer, values, 0, document);
                Some(second)
            }
            Touch::Span(name, value) => {
                let text = motion::span(document.before_gesture(), &section, name, value)?;
                document.drag(text);
                None
            }
            Touch::Length { from, to, stretch } => {
                self.set_length(at, &section, from, to, stretch, document);
                None
            }
        }
    }

    /// Makes the clip end elsewhere. Without `stretch` it cannot end before its last key.
    fn set_length(
        &mut self,
        at: Moment,
        section: &str,
        from: f64,
        to: f64,
        stretch: bool,
        document: &mut Document,
    ) {
        self.over.clear();
        if !document.in_gesture() {
            let all = at.finished.built_in_of(section);
            self.stretched = all.map(|(a, b)| (a.into(), b.into())).collect();
        }
        let clip = &at.c().clips[at.clip];
        let text = document.before_gesture();
        let new = if stretch {
            let built_in = self.stretched.iter().map(|(a, b)| (&a[..], &b[..]));
            motion::stretch(text, section, from, to, &built_in.collect::<Vec<_>>())
        } else {
            let keys = clip.tracks.iter().filter(|t| !t.smooth);
            let last = keys.filter_map(|t| t.times.last().copied());
            let spans = clip.action.iter().flat_map(|a| [a.active, a.combo]);
            let ends = spans.flatten().map(|s| s[1]);
            let least = last.chain(ends).fold(0.05, f64::max);
            let to = (to.max(least) * 100.0).ceil() / 100.0;
            motion::setting(text, section, "length", to, None)
        };
        if let Some(new) = new {
            document.drag(new);
        }
    }

    /// The card of the clip itself, when nothing in it is chosen.
    fn clip_card(&mut self, ui: &mut Ui, r: Rect, at: Moment, document: &mut Document) -> f32 {
        let c = at.c();
        let gait = c.gait(at.name()).is_some();
        let rows: &[&str] = match gait {
            true => &["Stride", "Seconds", "On the ground"],
            false => &["Length", "With all keys"],
        };
        let units = if gait { ["", "s", ""] } else { ["s", "s", ""] };
        let p = ui.painter().with_clip_rect(ui.clip_rect());
        let (left, wide) = (r.left() + RIM, r.width() - 2.0 * RIM);
        let about = match gait {
            true => "Its length follows from the steps.",
            false => "Nothing in it is chosen.",
        };
        let under = pos2(left, r.top() + 8.0);
        look::text(&p, under, Align2::LEFT_TOP, about, TEXT, SMALL, MUTED);
        let section = document.section_of(at.name());
        let mut y = r.top() + 28.0;
        let names = ["stride", "cycle", "duty"];
        for (i, label) in rows.iter().enumerate() {
            let place = Rect::from_min_size(pos2(left, y), vec2(wide, ROW - 2.0));
            let old = match gait {
                true => at.setting(names[i]),
                false => c.clips[at.clip].length,
            };
            let mut new = old;
            let response = look::number(ui, place, label, units[i], &mut new, 2);
            if (new - old).abs() > 1e-9 {
                if gait {
                    let built_in = at.finished.built_in(&section, names[i]);
                    let text = &document.text;
                    let text = motion::setting(text, &section, names[i], new, built_in);
                    document.drag(text.unwrap_or_else(|| document.text.clone()));
                } else {
                    let from = match self.from.filter(|_| document.in_gesture()) {
                        Some(from) => from,
                        None => *self.from.insert(old),
                    };
                    self.set_length(at, &section, from, new.max(0.05), i == 1, document);
                }
            }
            if response.drag_stopped() || response.lost_focus() {
                document.end_gesture();
            }
            y += ROW;
        }
        let hint = match gait {
            true => "Take a limb to pose it. The feet step by themselves.",
            false => "Take a limb to pose it, or a key in the timeline to move it.",
        };
        let hint = p.layout(hint.into(), look::font(TEXT, SMALL), MUTED, wide);
        p.galley(pos2(left, y + 4.0), hint, MUTED);
        y + 40.0
    }

    /// Copies what is chosen at this second, as a file would write it.
    pub fn copy(&mut self, at: Moment, document: &Document) -> Option<String> {
        let c = at.c();
        let section = document.section_of(at.name());
        let usual = usual_easing(c, at.clip);
        self.copied = vec![];
        for name in self.channels(c) {
            let spot = self.spot(c, &section, &name);
            if motion::key_at(&document.text, spot, at.second).is_some() {
                let easing = motion::easing(&document.text, spot, at.second, usual);
                let values = at.values(&name, &self.over);
                self.copied.push((name, values, easing));
            }
        }
        let line = |(name, values, _): &(String, Vec<f64>, Option<f64>)| {
            format!("{name} = {}", motion::write_values(values, 2))
        };
        let lines: Vec<String> = self.copied.iter().map(line).collect();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }

    /// Puts what was copied at this second. One thing alone may also go to another limb.
    pub fn paste(&mut self, at: Moment, document: &mut Document) {
        let c = at.c();
        let chosen = self.channel(c);
        let section = document.section_of(at.name());
        document.end_gesture();
        let copied = std::mem::take(&mut self.copied);
        for (name, values, easing) in &copied {
            let other = chosen
                .as_ref()
                .filter(|n| copied.len() == 1 && at.values(n, &[]).len() == values.len());
            let name = other.unwrap_or(name);
            self.put(at, name, values.clone(), 0, true, document);
            let spot = self.spot(c, &section, name);
            if let Some(easing) = easing {
                let text = motion::set_easing(&document.text, spot, at.second, *easing);
                document.drag(text.unwrap_or_else(|| document.text.clone()));
            }
        }
        self.copied = copied;
        document.end_gesture();
    }

    /// Takes the keys of what is chosen at this second away.
    pub fn delete(&mut self, at: Moment, document: &mut Document) {
        let c = at.c();
        let section = document.section_of(at.name());
        let keyed = self.channels(c).into_iter().filter(|n| {
            let spot = self.spot(c, &section, n);
            motion::key_at(&document.text, spot, at.second).is_some()
        });
        let keyed: Vec<String> = keyed.collect();
        if !keyed.is_empty() {
            document.end_gesture();
            self.remove(at, &keyed, &section, document);
        }
    }

    fn rows(&self, c: &Character, chosen: &Pick, channels: &[String], gait: bool) -> Vec<Row> {
        let has = |name: &str| channels.iter().any(|n| n == name);
        let number = |label, channel: &str, part, digits| Row {
            label,
            channel: channel.into(),
            part,
            kind: RowKind::Number(digits),
        };
        match chosen {
            Pick::Face => {
                let row = |(channel, label, range): (&str, &'static str, [f64; 2])| Row {
                    label,
                    channel: channel.into(),
                    part: 0,
                    kind: RowKind::Slider(range),
                };
                FACE.into_iter().map(row).collect()
            }
            Pick::Foot(_) if gait => {
                let row = |(label, name): (&'static str, &str)| Row {
                    label,
                    channel: name.into(),
                    part: 0,
                    kind: RowKind::Setting,
                };
                let names = [
                    ("Stride", "stride"),
                    ("Seconds", "cycle"),
                    ("On the ground", "duty"),
                ];
                names.into_iter().map(row).collect()
            }
            Pick::Foot(leg) => vec![
                number("Across", &format!("{leg}.foot"), 0, 0),
                number("Down", &format!("{leg}.foot"), 1, 0),
                number("Roll", &format!("{leg}.roll"), 0, 0),
            ],
            Pick::Bone(name) => {
                let mut out = vec![number("Turn", &channels[0], self.part(c), 0)];
                let pos = format!("{name}.pos");
                if has(&pos) {
                    out.push(number("Across", &pos, 0, 0));
                    out.push(number("Down", &pos, 1, 0));
                }
                if has("root.scale") {
                    out.push(number("Wide", "root.scale", 0, 2));
                    out.push(number("High", "root.scale", 1, 2));
                }
                out
            }
        }
    }

    /// True when a change has come to its end.
    fn row(
        &mut self,
        ui: &mut Ui,
        place: Rect,
        row: &Row,
        at: Moment,
        document: &mut Document,
    ) -> bool {
        let mut values = match row.kind {
            RowKind::Setting => vec![at.setting(&row.channel)],
            _ => at.values(&row.channel, &self.over),
        };
        let Some(old) = values.get(row.part).copied() else {
            return false;
        };
        let mut new = old;
        let response = match row.kind {
            RowKind::Number(digits) => {
                // Shown as the file will say it, not with the digits of something in between.
                let grain = 10f64.powi(digits.max(1) as i32);
                new = (old * grain).round() / grain;
                let shown = new;
                let response =
                    look::number(ui, place, row.label, row.unit(), &mut new, digits.max(1));
                if new == shown {
                    new = old;
                }
                response
            }
            RowKind::Slider(range) => slider(ui, place, row.label, &mut new, range),
            RowKind::Setting => look::number(ui, place, row.label, row.unit(), &mut new, 2),
        };
        if new != old {
            if let RowKind::Setting = row.kind {
                let section = document.section_of(at.name());
                let built_in = at.finished.built_in(&section, &row.channel);
                let text = motion::setting(&document.text, &section, &row.channel, new, built_in);
                document.drag(text.unwrap_or_else(|| document.text.clone()));
            } else {
                values[row.part] = new;
                self.write(at, &row.channel, values, 1, document);
            }
        }
        response.drag_stopped() || response.lost_focus() || response.clicked()
    }

    /// Where the eyes look and the head turns: two numbers at once.
    fn look_pad(&mut self, ui: &Ui, r: Rect, at: Moment, document: &mut Document) {
        let values = at.values("look", &self.over);
        let &[x, y] = &values[..] else { return };
        let response = ui.interact(r, ui.scope_id().with("look"), Sense::click_and_drag());
        let inner = r.shrink2(vec2(14.0, 12.0));
        let p = ui.painter();
        look::well(p, r);
        let line = Stroke::new(1.0, LINE);
        p.hline(inner.x_range(), inner.center().y, line);
        p.vline(inner.center().x, inner.y_range(), line);
        let corner = r.left_top() + vec2(8.0, 5.0);
        look::text(
            p,
            corner,
            Align2::LEFT_TOP,
            "Looks here",
            TEXT,
            SMALL,
            MUTED,
        );
        let half = inner.size() / 2.0;
        let spot = inner.center() + vec2(x as f32, y as f32) * half;
        look::pin(p, spot, 5.0, GOLD);
        look::focus(p, &response, r, 5.0);
        let response = response.on_hover_cursor(CursorIcon::Grab);
        let moved = response.dragged() || response.clicked();
        if let Some(to) = response.interact_pointer_pos().filter(|_| moved) {
            let to = (to - inner.center()) / half;
            let snap = |n: f32| (f64::from(n.clamp(-1.0, 1.0)) * 20.0).round() / 20.0;
            self.write(at, "look", vec![snap(to.x), snap(to.y)], 2, document);
        }
        if response.drag_stopped() || response.clicked() {
            document.end_gesture();
        }
    }

    pub fn keys(&mut self, ui: &Ui, at: Moment) -> Option<f64> {
        if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.chosen = None;
        }
        // To the key before or after, of what is chosen or of anything.
        let pressed = |key| ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, key));
        let (back, on) = (pressed(Key::ArrowLeft), pressed(Key::ArrowRight));
        (back || on).then(|| self.step(at, back)).flatten()
    }

    /// The second of the key before or after.
    fn step(&self, at: Moment, back: bool) -> Option<f64> {
        let c = at.c();
        let chosen = self.channels(c);
        let own: Vec<usize> = chosen.iter().flat_map(|n| at.channels(n)).collect();
        let tracks = c.clips[at.clip].tracks.iter();
        let tracks = tracks.filter(|t| !t.smooth && (own.is_empty() || own.contains(&t.channel)));
        let times = tracks.flat_map(|t| t.times.iter().copied());
        match back {
            true => times
                .filter(|t| *t < at.second - motion::SAME)
                .reduce(f64::max),
            false => times
                .filter(|t| *t > at.second + motion::SAME)
                .reduce(f64::min),
        }
    }

    /// The second of the key before this moment, whose pose is shown as a shadow.
    pub fn before(&self, at: Moment) -> Option<f64> {
        let c = at.c();
        let own: Vec<usize> = at.channels(&self.channel(c)?);
        let tracks = c.clips[at.clip].tracks.iter();
        let tracks = tracks.filter(|t| !t.smooth && own.contains(&t.channel));
        let times = tracks.flat_map(|t| t.times.iter().copied());
        times
            .filter(|t| *t < at.second - motion::SAME)
            .reduce(f64::max)
    }
}

impl Moment<'_> {
    /// A number of the steps, as the character has it now.
    fn setting(&self, name: &str) -> f64 {
        let gaits = &self.c().file.head.gaits;
        let gait = if self.name() == "run" {
            &gaits.run
        } else {
            &gaits.walk
        };
        match name {
            "stride" => gait.stride,
            "cycle" => gait.cycle,
            _ => gait.duty,
        }
    }
}

struct Row {
    label: &'static str,
    channel: String,
    part: usize,
    kind: RowKind,
}

impl Row {
    fn unit(&self) -> &'static str {
        match self.label {
            "Turn" | "Roll" => "°",
            "Seconds" => "s",
            _ => "",
        }
    }
}

#[derive(Clone, Copy)]
enum RowKind {
    Number(usize),
    Slider([f64; 2]),
    /// A number of the clip itself.
    Setting,
}

fn slider(ui: &Ui, row: Rect, name: &str, value: &mut f64, [low, high]: [f64; 2]) -> Response {
    let p = ui.painter();
    look::text(
        p,
        row.left_center(),
        Align2::LEFT_CENTER,
        name,
        TEXT,
        SIZE,
        SOFT,
    );
    let r = row.with_min_x(row.left() + 104.0);
    let response = ui.interact(r, ui.scope_id().with(name), Sense::click_and_drag());
    let line = r.shrink2(vec2(8.0, 0.0));
    let x = |v: f64| line.left() + line.width() * ((v - low) / (high - low)) as f32;
    if let Some(to) = response.interact_pointer_pos() {
        let part = f64::from((to.x - line.left()) / line.width()).clamp(0.0, 1.0);
        *value = ((low + (high - low) * part) * 50.0).round() / 50.0;
    }
    let mut step = 0.0;
    if response.has_focus() {
        step = ui.input_mut(|i| {
            let mut count = |key| i.count_and_consume_key(Modifiers::NONE, key) as f64;
            count(Key::ArrowRight) - count(Key::ArrowLeft)
        });
        ui.memory_mut(|m| {
            let filter = eframe::egui::EventFilter {
                horizontal_arrows: true,
                ..Default::default()
            };
            m.set_focus_lock_filter(response.id, filter);
        });
    }
    if step != 0.0 {
        *value = (*value + step * (high - low) / 20.0).clamp(low, high);
    }
    let shown = *value;
    response.widget_info(|| eframe::egui::WidgetInfo::slider(true, shown, name));
    let y = row.center().y;
    let whole = [pos2(line.left(), y), pos2(line.right(), y)];
    p.line_segment(whole, Stroke::new(4.0, LINE));
    let from = x(0f64.clamp(low, high));
    let filled = [pos2(from, y), pos2(x(shown.clamp(low, high)), y)];
    p.line_segment(filled, Stroke::new(4.0, GOLD.gamma_multiply(0.6)));
    look::pin(p, filled[1], 5.0, GOLD);
    look::focus(p, &response, r, 5.0);
    response.on_hover_cursor(CursorIcon::Grab)
}
