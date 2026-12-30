//! The timeline under the stage. Every channel of a clip is a row of it, a layer, and layers that belong together stand
//! in a group. Beside the rows it shows either their keys or their values as curves.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use bonekit_play::{Character, Clip, Property, Slot, Track};
use eframe::egui::{
    Align2, Color32, CursorIcon, Painter, Pos2, Rect, Role, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::clicks;
use crate::curves;
use crate::document::{Document, Finished};
use crate::icons::icon;
use crate::look::{
    self, ACCENT_LIGHT, BOLD, BRIGHT, FAINT, HIT, HOVER, LINE, MEDIUM, MUTED, NEXT, PANEL, SIZE,
    SMALL, SOFT, TEXT,
};
use crate::playback::Playback;
use crate::show::Coming;

/// Time begins a little after the names and ends a little before the edge, so that the keys there can be taken.
const MARGIN: f32 = 22.0;
/// The bar with what plays, the ruler, and a row.
const BAR: f32 = 40.0;
const RULER: f32 = 24.0;
const LAYER: f32 = look::LANE;
/// Keys: of a row, of the row in hand, and of a group that stands for its rows.
pub const KEY: Color32 = Color32::from_rgb(0x8a, 0x8a, 0x90);
const KEY_HELD: Color32 = Color32::from_rgb(0xd9, 0xd9, 0xdc);
const KEY_GROUP: Color32 = Color32::from_rgb(0x5a, 0x5a, 0x60);

/// What the numbers of a layer count.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
    Degrees,
    /// Units of the drawing.
    Px,
    Size,
    Face,
    Shown,
    /// How much of it is seen, from 0 to 1.
    Opacity,
}

/// A channel of the file: one track, or one per bone of a chain.
pub struct Layer<'c> {
    pub name: String,
    pub tracks: Vec<&'c Track>,
    pub unit: Unit,
    /// Its values are pairs.
    pub two: bool,
}

pub struct Group<'c> {
    pub title: String,
    pub layers: Vec<Layer<'c>>,
}

const BODY: &str = "Body";

/// The layers of a clip, with those together that a person would work on together. What belongs to what follows from
/// the skeleton: the trunk goes from the ground to the bone that carries the face, and what branches off it is a limb.
pub fn groups<'c>(c: &'c Character, clip: &'c Clip) -> Vec<Group<'c>> {
    let face = c.file.head.face.as_ref().and_then(|f| c.bone(&f.bone));
    let trunk: Vec<usize> = std::iter::successors(face, |i| c.parents[*i]).collect();
    let name = |i: usize| &c.file.head.bones[i].name;
    let title = |slot: Slot| -> String {
        let bone = match slot {
            Slot::Foot(..) => return "Legs".into(),
            Slot::Face(_) => return "Face".into(),
            Slot::Part(_) | Slot::Fade(_) => return "Shown".into(),
            Slot::Bone(bone, _) => bone,
        };
        if c.legs.iter().any(|l| l.bones.contains(&bone)) {
            return "Legs".into();
        }
        if c.file
            .head
            .chains
            .iter()
            .any(|x| x.bones.contains(name(bone)))
        {
            return "Hair and cloth".into();
        }
        if trunk.is_empty() || trunk.contains(&bone) {
            return BODY.into();
        }
        // The bone with which its limb leaves the trunk.
        let way = std::iter::successors(Some(bone), |i| c.parents[*i]);
        let limb = way.take_while(|i| !trunk.contains(i)).last();
        match &name(limb.unwrap_or(bone))[..] {
            "an_u" => "Near arm".into(),
            "af_u" => "Far arm".into(),
            other => other.into(),
        }
    };
    let mut out: Vec<Group> = vec![];
    for track in &clip.tracks {
        let channel = &c.channels[track.channel];
        let chains = &c.file.head.chains;
        let chain = chains.iter().find(|x| x.bones.contains(&channel.name));
        let layer = chain.map_or(&channel.name, |x| &x.name);
        let title = title(channel.slot);
        let group = match out.iter().position(|g| g.title == title) {
            Some(i) => &mut out[i],
            None => {
                out.push(Group {
                    title,
                    layers: vec![],
                });
                out.last_mut().expect("just added")
            }
        };
        match group.layers.iter_mut().find(|l| l.name == *layer) {
            Some(layer) => layer.tracks.push(track),
            None => group.layers.push(Layer {
                name: layer.clone(),
                tracks: vec![track],
                unit: match channel.slot {
                    Slot::Bone(_, Property::Angle) | Slot::Foot(_, Property::Angle) => {
                        Unit::Degrees
                    }
                    Slot::Bone(_, Property::At) | Slot::Foot(_, Property::At) => Unit::Px,
                    Slot::Bone(_, Property::Scale) | Slot::Foot(_, Property::Scale) => Unit::Size,
                    Slot::Face(_) => Unit::Face,
                    Slot::Part(_) => Unit::Shown,
                    Slot::Fade(_) => Unit::Opacity,
                },
                two: channel.two,
            }),
        }
    }
    // A limb of one layer needs no heading of its own.
    let mut body = vec![];
    let known = [
        "Near arm",
        "Far arm",
        "Legs",
        "Hair and cloth",
        "Face",
        "Shown",
    ];
    out.retain_mut(|g| {
        let stays = g.title != BODY && (g.layers.len() > 1 || known.contains(&&g.title[..]));
        if !stays {
            body.append(&mut g.layers);
        }
        stays
    });
    if !body.is_empty() {
        let title = BODY.into();
        out.insert(
            0,
            Group {
                title,
                layers: body,
            },
        );
    }
    let last = ["Legs", "Hair and cloth", "Face", "Shown"];
    out.sort_by_key(|g| last.iter().position(|l| *l == g.title).map_or(0, |i| i + 1));
    out
}

/// What a hand does in the earth.
pub enum Touch {
    /// A layer, and the second where it was pressed.
    Choose(String, Option<f64>),
    /// A key on its way to another second. With `all`, every key of that second goes along.
    Key {
        layer: String,
        from: f64,
        to: f64,
        all: bool,
    },
    /// Another value for a key, or for one number of it.
    Value {
        layer: String,
        part: usize,
        second: f64,
        value: f64,
    },
    /// A new key.
    Add(String, f64),
    /// The end of the clip. `stretch` takes everything in it along.
    Length { from: f64, to: f64, stretch: bool },
    /// "active" or "combo".
    Span(&'static str, [f64; 2]),
    /// The hand let go.
    Done,
}

/// What the hand holds in the earth.
pub enum Grab {
    Key {
        layer: String,
        from: f64,
    },
    /// A key on its curve.
    Point {
        layer: String,
        part: usize,
        from: f64,
        value: f64,
        press: Pos2,
        /// Once it has moved: up and down for its value, or left and right for its second.
        up: Option<bool>,
    },
    End {
        from: f64,
        press: f32,
    },
    Span {
        name: &'static str,
        start: [f64; 2],
        ends: [bool; 2],
        press: f64,
    },
}

#[derive(Default)]
pub struct Soil {
    pub grab: Option<Grab>,
    /// The length the ruler keeps while the end of the clip is moved.
    still: Option<f64>,
    /// The values stand as curves and not as keys.
    pub curves: bool,
    /// The lowest and highest value of the curves, which stay while a key is pulled.
    pub range: Option<[f64; 2]>,
    /// Groups that are folded.
    closed: HashSet<String>,
    /// The layer that came into view last.
    seen: Option<String>,
    /// Layers in which an agent is setting keys.
    pub coming: HashMap<String, Coming>,
    /// The character before that, these layers of it, and how much of them is still there.
    pub fading: Option<(Arc<Finished>, BTreeSet<String>, f32)>,
    /// Where each layer stands, for who wants to point at it.
    pub watched: bool,
    pub places: HashMap<String, f32>,
    pub ruler: Option<Ruler>,
}

/// From seconds to the window.
#[derive(Clone, Copy)]
pub struct Ruler {
    left: f32,
    right: f32,
    length: f64,
}

impl Ruler {
    pub fn x(&self, second: f64) -> f32 {
        self.left + (self.right - self.left) * (second / self.length) as f32
    }

    pub fn second(&self, x: f32) -> f64 {
        f64::from((x - self.left) / (self.right - self.left)) * self.length
    }

    /// A distance between marks that leaves room for their numbers.
    pub fn step(&self) -> f64 {
        let room = f64::from(90.0 / (self.right - self.left)) * self.length;
        let steps = [0.05, 0.1, 0.2, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0];
        steps.into_iter().find(|s| *s >= room).unwrap_or(30.0)
    }
}

/// The timeline while there is no move yet.
pub fn empty(ui: &Ui, r: Rect, names: f32) {
    let p = ui.painter();
    let bar = r.with_max_y(r.top() + BAR);
    p.rect_filled(r, 0.0, PANEL);
    look::hair_across(p, r.x_range(), bar.bottom() - 1.0, LINE);
    look::hair_down(p, names - 1.0, bar.bottom()..=r.bottom(), LINE);
    let y = bar.top() + 19.5;
    let why = "There is no move yet";
    let tools = [
        ("skip-back", "To the beginning"),
        ("chevron-left", "One frame back"),
        ("play", "Play"),
        ("chevron-right", "One frame on"),
    ];
    for (n, (picture, name)) in tools.into_iter().enumerate() {
        let at = pos2(bar.left() + 22.0 + 32.0 * n as f32, y);
        let place = Rect::from_center_size(at, vec2(28.0, 28.0));
        look::idle_tool(ui, place, picture, name, why);
    }
    let at = pos2(bar.left() + 151.0, y);
    look::text(p, at, Align2::LEFT_CENTER, "0.00", TEXT, SIZE, MUTED);
    let at = pos2((names + r.right()) / 2.0, (bar.bottom() + r.bottom()) / 2.0);
    let says = "The first move puts its keys here.";
    look::text(p, at, Align2::CENTER_CENTER, says, TEXT, SIZE, MUTED);
}

/// The names stand left of `names`. `chosen` is the layer in hand. With `editing`, keys, spans and the end of the clip can be moved.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    r: Rect,
    names: f32,
    c: &Character,
    document: &Document,
    play: &mut Playback,
    soil: &mut Soil,
    chosen: Option<&str>,
    editing: bool,
) -> Option<Touch> {
    let mut touch = None;
    let p = ui.painter().clone();
    let clip = &c.clips[play.clip];
    let ruler = Ruler {
        left: names + MARGIN,
        right: r.right() - MARGIN,
        length: soil.still.unwrap_or(clip.length),
    };
    let bar = r.with_max_y(r.top() + BAR);
    let head = r.with_min_y(bar.bottom()).with_max_y(bar.bottom() + RULER);
    let bed = r.with_min_y(head.bottom());
    let follows = strike_after(c, clip);
    p.rect_filled(r, 0.0, PANEL);
    look::hair_across(&p, r.x_range(), bar.bottom() - 1.0, LINE);
    look::hair_across(&p, names..=r.right(), head.bottom() - 1.0, LINE);
    look::hair_down(&p, names - 1.0, head.top()..=r.bottom(), LINE);
    scrub(ui, head, ruler, c, play);
    let right = views(ui, bar, soil);
    head_of(ui, bar.with_max_x(right), c, play, follows);
    let x = ruler.x(play.at(c));
    marks(&p, head, ruler, x);
    spans(&p, head, r.bottom(), ruler, clip, follows);
    if editing {
        touch = grab_spans(ui, head, ruler, clip, follows, soil);
        if c.gait(&clip.name).is_none() {
            let end = grab_end(ui, head, ruler, clip, soil);
            touch = touch.or(end);
        }
    }
    soil.places.clear();
    soil.ruler = Some(ruler);
    // What was there goes while what is new comes.
    let fading = soil.fading.take();
    let fading = fading.as_ref().and_then(|(old, layers, there)| {
        let old = &old.character;
        let clip = &old.clips[old.clip(&clip.name)?];
        let was = groups(old, clip).into_iter().flat_map(|g| g.layers);
        let was: Vec<Layer> = was.filter(|l| layers.contains(&l.name)).collect();
        Some((clip, was, *there))
    });
    let groups = groups(c, clip);
    // A layer that was chosen somewhere else comes into view, once.
    let fresh = soil.seen.as_deref() != chosen;
    if fresh {
        soil.seen = chosen.map(String::from);
        let has = |g: &&Group| g.layers.iter().any(|l| Some(&l.name[..]) == chosen);
        if let Some(group) = groups.iter().find(has) {
            soil.closed.remove(&group.title);
        }
    }
    let lines = match soil.curves {
        true => curves::lines(c, clip, &groups, chosen),
        false => vec![],
    };
    let list = match soil.curves {
        true => bed.with_max_x(names - 1.0),
        false => bed,
    };
    let mut inside = ui.new_child(UiBuilder::new().max_rect(list).id_salt("layers"));
    inside.shrink_clip_rect(list);
    let area = ScrollArea::vertical().auto_shrink(false);
    let shown = area.show(&mut inside, |ui| {
        let effects: Vec<usize> = (0..c.file.head.effects.len())
            .filter(|i| c.file.head.effects[*i].clips.contains(&clip.name))
            .collect();
        let open = |soil: &Soil, g: &Group| !soil.closed.contains(&g.title);
        let count: usize = groups
            .iter()
            .map(|g| 1 + if open(soil, g) { g.layers.len() } else { 0 })
            .sum();
        let high = LAYER * (count + effects.len()) as f32 + 4.0;
        let (whole, _) = ui.allocate_exact_size(vec2(list.width(), high), Sense::hover());
        let mut y = whole.top();
        let mut next = || {
            let row = Rect::from_min_max(pos2(r.left(), y), pos2(list.right(), y + LAYER));
            y += LAYER;
            row
        };
        for group in &groups {
            let row = next();
            let head = row
                .with_min_x(r.left() + 10.0)
                .with_max_x(names - look::RIM + 1.0);
            let unfolded = open(soil, group);
            if !unfolded {
                let rest = row.with_min_x(names);
                ui.painter().rect_filled(rest, 0.0, look::white(0.012));
            }
            if look::fold(ui, head, &group.title, group.layers.len(), unfolded)
                && !soil.closed.remove(&group.title)
            {
                soil.closed.insert(group.title.clone());
            }
            if !soil.curves {
                group_keys(ui.painter(), row, ruler, group, &soil.coming);
            }
            if !unfolded {
                continue;
            }
            for layer in &group.layers {
                let row = next();
                let on = chosen == Some(&layer.name);
                if on && fresh {
                    look::into_view(ui, row);
                }
                if editing {
                    let taken = grab_layer(ui, row, ruler, layer, on, soil, play, c);
                    touch = taken.or(touch.take());
                }
                if !ui.is_rect_visible(row) {
                    continue;
                }
                let seen = list.contains(row.center_bottom() - vec2(0.0, 1.0));
                if soil.watched && seen && !soil.curves {
                    let y = row.center().y - 0.5;
                    soil.places.insert(layer.name.clone(), y);
                }
                let coming = soil.coming.get(&layer.name);
                let news = document.news.clips.get(&clip.name);
                let news = news.is_some_and(|n| n.contains(&layer.name)) && coming.is_none();
                let own = !document.is_folder() || document.writes(&clip.name, &layer.name);
                let now = play.at(c);
                let p = ui.painter();
                let name = row.with_max_x(names - 1.0);
                if on {
                    p.rect_filled(row, 0.0, HOVER);
                }
                let color = lines.iter().find(|l| l.layer == layer.name);
                let says = value_of(layer, now, clip);
                draw_name(p, name, layer, &says, own, on, color.map(|l| l.color), news);
                if soil.curves {
                    continue;
                }
                let mut q = p.clone();
                if let Some((was, layers, there)) = &fading
                    && coming.is_some()
                {
                    q.multiply_opacity(*there);
                    if let Some(old) = layers.iter().find(|l| l.name == layer.name) {
                        draw_layer(&q, row, ruler, was, old, own, None, None);
                    }
                    q = p.clone();
                    q.multiply_opacity(1.0 - there);
                }
                draw_layer(&q, row, ruler, clip, layer, own, on.then_some(now), coming);
                let held =
                    matches!(&soil.grab, Some(Grab::Key { layer: l, .. }) if *l == layer.name);
                if held {
                    let edge = Stroke::new(1.0, ACCENT_LIGHT.gamma_multiply(0.5));
                    p.rect_stroke(row, 0.0, edge, StrokeKind::Inside);
                }
            }
        }
        for i in effects {
            effect(
                ui.painter(),
                next(),
                names,
                ruler,
                clip,
                &c.file.head.effects[i],
            );
        }
    });
    look::fade(inside.painter(), &shown, PANEL);
    if soil.curves {
        let field = bed.with_min_x(names);
        let taken = curves::show(ui, field, ruler, c, play, soil, &lines, chosen, editing);
        touch = taken.or(touch);
    }
    now(&p, r.with_min_y(head.top()), x, play.at(c));
    touch
}

/// Keys or curves. Gives how far the other things in the bar may reach.
fn views(ui: &Ui, bar: Rect, soil: &mut Soil) -> f32 {
    const NAMES: [&str; 2] = ["Keys", "Curves"];
    let wide = look::choices_width(ui.painter(), &NAMES, true);
    let at = pos2(bar.right() - 10.0 - wide, bar.top() + 5.5);
    let r = Rect::from_min_size(at, vec2(wide, 28.0));
    let pictures = ["diamond", "curve"];
    let pressed = look::choices(ui, r, &NAMES, &pictures, &[], usize::from(soil.curves));
    if let Some(i) = pressed {
        soil.curves = i == 1;
    }
    r.left() - 12.0
}

/// Whether another strike can follow this one, so that it matters when the next press counts.
fn strike_after(c: &Character, clip: &Clip) -> bool {
    let number = match clip.name.strip_prefix("attack") {
        Some("") => 1,
        Some(n) => n.parse().unwrap_or(0),
        None => 0,
    };
    number > 0 && c.clip(&format!("attack{}", number + 1)).is_some()
}

#[allow(clippy::too_many_arguments)]
fn grab_layer(
    ui: &Ui,
    row: Rect,
    ruler: Ruler,
    layer: &Layer,
    on: bool,
    soil: &mut Soil,
    play: &mut Playback,
    c: &Character,
) -> Option<Touch> {
    let name = &layer.name;
    let response = look::press_and_drag(ui, row, name, Some(on));
    let pointer = response.interact_pointer_pos().map(|at| at.x);
    let press = ui.input(|i| i.pointer.press_origin()).map(|at| at.x);
    if let Some(x) = response.hover_pos().map(|at| at.x)
        && key_at(layer, ruler, x).is_some()
    {
        ui.set_cursor_icon(CursorIcon::Grab);
    }
    if response.drag_started() {
        let key = press.and_then(|x| key_at(layer, ruler, x));
        soil.grab = key.map(|from| Grab::Key {
            layer: name.clone(),
            from,
        });
    }
    if response.drag_stopped() {
        return soil.grab.take().map(|_| Touch::Done);
    }
    if let (true, Some(x)) = (response.dragged(), pointer) {
        return match &soil.grab {
            Some(Grab::Key { layer, from }) if layer == name => {
                ui.set_cursor_icon(CursorIcon::Grabbing);
                Some(Touch::Key {
                    layer: layer.clone(),
                    from: *from,
                    to: ruler.second(x),
                    all: ui.input(|i| i.modifiers.shift),
                })
            }
            _ => {
                if x > ruler.left - 10.0 {
                    play.seek(c, ruler.second(x));
                }
                None
            }
        };
    }
    if clicks::twice(&response)
        && let Some(x) = pointer.filter(|x| *x > ruler.left - 10.0)
    {
        return Some(Touch::Add(name.clone(), ruler.second(x)));
    }
    let second = pointer.and_then(|x| key_near(layer, ruler, x));
    response
        .clicked()
        .then(|| Touch::Choose(name.clone(), second))
}

/// The end of the clip, a small mark on the ruler.
fn grab_end(ui: &Ui, head: Rect, ruler: Ruler, clip: &Clip, soil: &mut Soil) -> Option<Touch> {
    let at = pos2(ruler.x(clip.length), head.top() + 11.5);
    let r = Rect::from_center_size(at, vec2(16.0, 23.0));
    let response = ui.interact(r, ui.scope_id().with("end"), Sense::drag());
    let name = "End of the clip";
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name));
    let response = response.on_hover_cursor(CursorIcon::ResizeHorizontal);
    let p = ui.painter();
    let light = response.hovered() || response.dragged();
    let size = if light {
        vec2(5.0, 14.0)
    } else {
        vec2(3.0, 10.0)
    };
    let color = if light { BRIGHT } else { FAINT };
    p.rect_filled(Rect::from_center_size(at, size), 2.0, color);
    if response.drag_started() {
        let press = ui.input(|i| i.pointer.press_origin()).map_or(at.x, |p| p.x);
        let from = clip.length;
        soil.grab = Some(Grab::End { from, press });
        soil.still = Some(from);
    }
    let Some(Grab::End { from, press }) = &soil.grab else {
        return None;
    };
    let (from, press) = (*from, *press);
    if response.drag_stopped() {
        soil.grab = None;
        soil.still = None;
        return Some(Touch::Done);
    }
    let x = response
        .interact_pointer_pos()
        .filter(|_| response.dragged())?
        .x;
    let by = ruler.second(x) - ruler.second(press);
    let to = ((from + by).max(0.05) * 100.0).round() / 100.0;
    look::tag(
        p,
        at + vec2(0.0, -14.0),
        Align2::CENTER_BOTTOM,
        &format!("{to} s"),
    );
    let stretch = ui.input(|i| i.modifiers.alt);
    Some(Touch::Length { from, to, stretch })
}

fn grab_spans(
    ui: &Ui,
    head: Rect,
    ruler: Ruler,
    clip: &Clip,
    follows: bool,
    soil: &mut Soil,
) -> Option<Touch> {
    let mut touch = None;
    for (name, value, r, _) in bars(head, ruler, clip, follows) {
        let wide = r.expand2(vec2(7.0, 3.0));
        let response = ui.interact(wide, ui.scope_id().with(name), Sense::drag());
        response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name));
        // Its ends by themselves, its middle as a whole.
        let edge = |x: f32| {
            let near = (wide.width() / 4.0).min(12.0);
            let ends = [x < wide.left() + near, x > wide.right() - near];
            if ends == [false, false] {
                [true, true]
            } else {
                ends
            }
        };
        if let Some(at) = response.hover_pos() {
            ui.set_cursor_icon(match edge(at.x) {
                [true, true] => CursorIcon::Grab,
                _ => CursorIcon::ResizeHorizontal,
            });
        }
        if response.drag_started()
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
        {
            soil.grab = Some(Grab::Span {
                name,
                start: value,
                ends: edge(at.x),
                press: ruler.second(at.x),
            });
        }
        let Some(Grab::Span {
            name: held,
            start,
            ends,
            press,
        }) = &soil.grab
        else {
            continue;
        };
        if *held != name {
            continue;
        }
        if response.drag_stopped() {
            soil.grab = None;
            return Some(Touch::Done);
        }
        if let Some(at) = response
            .interact_pointer_pos()
            .filter(|_| response.dragged())
        {
            let by = ruler.second(at.x) - press;
            let [mut a, mut b] = *start;
            match ends {
                [true, true] => {
                    let by = by.clamp(-a, clip.length - b);
                    (a, b) = (a + by, b + by);
                }
                [true, false] => a = (a + by).clamp(0.0, b - 0.01),
                _ => b = (b + by).clamp(a + 0.01, clip.length),
            }
            let whole = [a, b].map(|s| (s * 100.0).round() / 100.0);
            touch = Some(Touch::Span(name, whole));
        }
    }
    touch
}

fn key_at(layer: &Layer, ruler: Ruler, x: f32) -> Option<f64> {
    let track = layer.tracks.first().filter(|t| !t.smooth);
    let times = track.into_iter().flat_map(|t| t.times.iter().copied());
    let far = |t: &f64| (ruler.x(*t) - x).abs();
    let key = times.min_by(|a, b| far(a).total_cmp(&far(b)));
    key.filter(|t| far(t) < 9.0)
}

/// The second under the pointer, or that of a key close to it. Nothing over the names.
fn key_near(layer: &Layer, ruler: Ruler, x: f32) -> Option<f64> {
    let free = || ruler.second(x).clamp(0.0, ruler.length);
    (x > ruler.left - 10.0).then(|| key_at(layer, ruler, x).unwrap_or_else(free))
}

/// Pressing or dragging on the ruler goes to that second.
fn scrub(ui: &Ui, head: Rect, ruler: Ruler, c: &Character, play: &mut Playback) {
    let r = Rect::from_min_max(pos2(ruler.left - 12.0, head.top()), head.max);
    let response = ui.interact(r, ui.scope_id().with("ruler"), Sense::click_and_drag());
    let name = "Second in the clip";
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name));
    let response = response.on_hover_cursor(CursorIcon::ResizeHorizontal);
    if let Some(at) = response.interact_pointer_pos() {
        play.seek(c, ruler.second(at.x));
    }
    look::focus(ui.painter(), &response, r, 0.0);
}

/// Playing and stopping, the second, the speed, and when an attack hits.
fn head_of(ui: &Ui, bar: Rect, c: &Character, play: &mut Playback, follows: bool) {
    let p = ui.painter();
    let y = bar.top() + 19.5;
    let mut x = bar.left() + 8.0;
    let mut place = |wide: f32, high: f32| {
        let r = Rect::from_min_size(pos2(x, y - high / 2.0), vec2(wide, high));
        x += wide + 4.0;
        r
    };
    let r = place(28.0, 28.0);
    if look::tool(ui, r, "skip-back", "To the beginning", "", None).clicked() {
        play.seek(c, 0.0);
    }
    let r = place(28.0, 28.0);
    if look::tool(ui, r, "chevron-left", "One frame back", "←", None).clicked() {
        play.nudge(c, -1.0);
    }
    let r = place(28.0, 28.0);
    let name = if play.playing { "Pause" } else { "Play" };
    // One thing with two names, so that it keeps the keyboard.
    let response = ui.interact(r, ui.scope_id().with("play"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let light = match response.hovered() {
        true => look::CHOSEN,
        false => look::RAISED,
    };
    p.rect_filled(r, 6.0, light);
    look::icon_of(p, r.center(), &name.to_lowercase(), 15.0, BRIGHT);
    look::focus(p, &response, r, 6.0);
    if response.on_hover_text(format!("{name}   Space")).clicked() {
        play.playing = !play.playing;
    }
    let r = place(28.0, 28.0);
    if look::tool(ui, r, "chevron-right", "One frame on", "→", None).clicked() {
        play.nudge(c, 1.0);
    }
    let text = |s: String, color| p.layout_no_wrap(s, look::font(TEXT, SIZE), color);
    let second = text(format!("{:.2}", play.at(c)), BRIGHT);
    let of = text(format!("/ {:.2} s", play.length(c)), MUTED);
    // As wide as its longest second.
    let wide = second.size().x.max(28.0) + of.size().x + 24.0;
    let r = place(wide + 6.0, LAYER).with_min_x(bar.left() + 8.0 + 4.0 * 32.0 + 6.0);
    look::well(p, r);
    let high = second.size().y / 2.0;
    let next = r.left() + 9.0 + second.size().x + 6.0;
    p.galley(pos2(r.left() + 9.0, y - high), second, BRIGHT);
    p.galley(pos2(next, y - high), of, MUTED);
    // Names that say it in words, for who does not see the number.
    let (short, name) = match play.speed {
        s if s > 0.9 => ("1×", "Full speed"),
        s if s > 0.4 => ("½×", "Half speed"),
        _ => ("¼×", "Quarter speed"),
    };
    let r = place(32.0, LAYER);
    let slow = play.speed < 0.9;
    let response = look::press(ui, r, name, Some(slow));
    if slow || response.hovered() {
        p.rect_filled(r, 6.0, if slow { look::RAISED } else { HOVER });
    }
    let color = if slow || response.hovered() {
        BRIGHT
    } else {
        SOFT
    };
    let middle = Align2::CENTER_CENTER;
    look::text(p, r.center(), middle, short, TEXT, SIZE, color);
    look::focus(p, &response, r, 6.0);
    if response.on_hover_text(format!("{name}   S")).clicked() {
        play.slower();
    }
    let clip = &c.clips[play.clip];
    let Some(active) = clip.action.as_ref().and_then(|a| a.active) else {
        return;
    };
    let mut x = x + 10.0;
    let p = p.with_clip_rect(p.clip_rect().intersect(bar));
    let mut says = |says: String, color: Color32| {
        let words = text(says, SOFT);
        let wide = 21.0 + words.size().x;
        // Half a sentence says nothing.
        if x + wide > bar.right() {
            return;
        }
        let dash = Rect::from_center_size(pos2(x + 7.0, y), vec2(14.0, 3.0));
        p.rect_filled(dash, 2.0, color);
        p.galley(pos2(x + 21.0, y - high), words, SOFT);
        x += wide + 16.0;
    };
    says(
        format!("Hits from {:.2} to {:.2} s", active[0], active[1]),
        HIT,
    );
    let combo = clip.action.as_ref().and_then(|a| a.combo);
    if follows || combo.is_some() {
        let [from, to] = combo.unwrap_or([active[0], clip.length]);
        says(format!("Next strike from {from:.2} to {to:.2} s"), NEXT);
    }
}

/// The seconds on the ruler, but for the one that lies under the second in view at `now`.
fn marks(p: &Painter, head: Rect, ruler: Ruler, now: f32) {
    let step = ruler.step();
    let mut n = 0;
    while f64::from(n) * step / 2.0 <= ruler.length + 1e-9 {
        let t = f64::from(n) * step / 2.0;
        let x = ruler.x(t);
        if n % 2 == 0 {
            look::hair_down(p, x, head.top()..=head.bottom(), look::EDGE);
            let at = pos2(x + 6.0, head.top() + 12.5);
            let text = p.layout_no_wrap(format!("{t:.2}"), look::font(TEXT, 11.0), MUTED);
            let wide = text.size().x;
            // The last one would lie under the mark at the end of the clip.
            let at = match at.x + wide > ruler.x(ruler.length) - 4.0 {
                true => pos2(x - 6.0 - wide, at.y),
                false => at,
            };
            if at.x > now + 21.0 || at.x + wide < now - 21.0 {
                p.galley(pos2(at.x, at.y - text.size().y / 2.0), text, MUTED);
            }
        } else {
            let y = (head.bottom() - 6.0)..=head.bottom();
            look::hair_down(p, x, y, LINE);
        }
        n += 1;
    }
}

/// The spans of an attack: name in the file, seconds, place, and whether the file leaves it to the usual.
type Bar = (&'static str, [f64; 2], Rect, bool);

/// When an attack hits, and when the next strike may be asked for.
fn bars(head: Rect, ruler: Ruler, clip: &Clip, follows: bool) -> Vec<Bar> {
    let Some((action, active)) = clip.action.as_ref().and_then(|a| Some((a, a.active?))) else {
        return vec![];
    };
    let place = |[a, b]: [f64; 2], down: f32| {
        let y = head.top() + down;
        Rect::from_min_max(pos2(ruler.x(a), y), pos2(ruler.x(b), y + 3.0))
    };
    let mut out = vec![("active", active, place(active, 19.0), false)];
    if follows || action.combo.is_some() {
        let usual = [active[0], clip.length];
        let combo = action.combo.unwrap_or(usual);
        out.push(("combo", combo, place(combo, 1.0), action.combo.is_none()));
    }
    out
}

fn spans(p: &Painter, head: Rect, bottom: f32, ruler: Ruler, clip: &Clip, follows: bool) {
    for (name, _, r, usual) in bars(head, ruler, clip, follows) {
        let color = if name == "active" { HIT } else { NEXT };
        if usual {
            p.rect_stroke(r, 1.5, Stroke::new(1.0, color), StrokeKind::Inside);
        } else {
            p.rect_filled(r, 1.5, color);
        }
        if name == "active" {
            let band = r.with_min_y(head.bottom()).with_max_y(bottom);
            p.rect_filled(band, 0.0, color.gamma_multiply(0.045));
            for x in [band.left(), band.right() - 1.0] {
                look::hair_down(p, x, band.y_range(), color.gamma_multiply(0.22));
            }
        }
    }
}

/// The value of a layer at a second, as a person reads it. Nothing for a chain, which has several.
fn value_of(layer: &Layer, second: f64, clip: &Clip) -> String {
    let [track] = &layer.tracks[..] else {
        return String::new();
    };
    let value = track.at(second, clip.length, clip.looped);
    let decimals = match layer.unit {
        Unit::Degrees => 1,
        Unit::Px => 0,
        Unit::Size | Unit::Face | Unit::Opacity => 2,
        Unit::Shown => return if value[0] > 0.5 { "shown" } else { "hidden" }.into(),
    };
    let one = |n: f64| look::fixed(n, decimals);
    match (layer.two, layer.unit) {
        (true, _) => format!("{}, {}", one(value[0]), one(value[1])),
        (false, Unit::Degrees) => format!("{}°", one(value[0])),
        _ => one(value[0]),
    }
}

/// The left end of a row. `color` is that of its curve, if one is shown.
#[allow(clippy::too_many_arguments)]
fn draw_name(
    p: &Painter,
    r: Rect,
    layer: &Layer,
    says: &str,
    own: bool,
    on: bool,
    color: Option<Color32>,
    news: bool,
) {
    let y = r.center().y;
    let at = pos2(r.left() + 36.5, y);
    match color {
        Some(color) => {
            let square = Rect::from_center_size(at, vec2(8.0, 8.0));
            p.rect_filled(square, 2.0, color);
        }
        None => {
            let picture = match layer.unit {
                Unit::Face => "smile",
                Unit::Shown | Unit::Opacity => "eye",
                _ if layer.tracks.len() > 1 => "waves",
                _ => "bone",
            };
            icon(p, at, picture, 13.0, if on { ACCENT_LIGHT } else { FAINT });
        }
    }
    let weight = if on { MEDIUM } else { TEXT };
    let words = if on { ACCENT_LIGHT } else { MUTED };
    let at = pos2(r.right() - 12.0, y);
    let mut end = look::text(p, at, Align2::RIGHT_CENTER, says, weight, SIZE, words).left();
    if news {
        p.circle_filled(pos2(end - 11.0, y), 3.0, look::NEWS);
        end -= 14.0;
    }
    let color = match (on, own) {
        (true, _) => BRIGHT,
        (false, true) => SOFT,
        (false, false) => MUTED,
    };
    let p = p.with_clip_rect(p.clip_rect().intersect(r.with_max_x(end - 6.0)));
    let at = pos2(r.left() + 51.0, y);
    let side = Align2::LEFT_CENTER;
    look::text(&p, at, side, &layer.name, weight, SIZE, color);
}

/// All keys of a group in one row.
fn group_keys(
    p: &Painter,
    row: Rect,
    ruler: Ruler,
    group: &Group,
    coming: &HashMap<String, Coming>,
) {
    let layers = group.layers.iter();
    let tracks = layers.filter_map(|l| Some((coming.get(&l.name), l.tracks.first()?)));
    let there = |coming: Option<&Coming>, t: f64| match coming {
        Some(Coming::Keys(all)) => all.iter().all(|k| (k.0 - t).abs() > 1e-6 || k.1 > 0.5),
        Some(Coming::Wave(_)) => false,
        None => true,
    };
    let tracks = tracks.filter(|(_, t)| !t.smooth);
    let mut times: Vec<f64> = tracks
        .flat_map(|(coming, track)| {
            let times = track.times.iter().copied();
            times.filter(move |t| there(coming, *t))
        })
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 0.001);
    for t in times {
        p.circle_filled(pos2(ruler.x(t), row.center().y - 0.5), 2.0, KEY_GROUP);
    }
}

/// The pictures of an effect, each as long as it is in view. They are only shown here; character.toml has them.
fn effect(
    p: &Painter,
    row: Rect,
    names: f32,
    ruler: Ruler,
    clip: &Clip,
    effect: &bonekit_play::file::Effect,
) {
    let y = row.center().y;
    icon(p, pos2(row.left() + 16.0, y), "sparkle", 12.0, FAINT);
    let at = pos2(row.left() + 28.0, y);
    look::text(p, at, Align2::LEFT_CENTER, &effect.name, TEXT, SIZE, SOFT);
    let at = pos2(names - 13.0, y);
    let count = effect.frames.len();
    let says = match (effect.looped, count) {
        (true, _) => "effect, repeats".to_string(),
        (false, 1) => "effect".into(),
        (false, n) => format!("effect, {n} pictures"),
    };
    look::text(p, at, Align2::RIGHT_CENTER, &says, TEXT, SMALL, MUTED);
    if row.right() <= names + 1.0 {
        return;
    }
    let add = |from: f64, to: f64, text: &str| {
        let (from, to) = (from.max(0.0), to.min(clip.length));
        if to <= from {
            return;
        }
        let x = [from, to].map(|t| ruler.x(t));
        let r = Rect::from_min_max(pos2(x[0], y - 7.0), pos2(x[1] - 1.0, y + 7.0));
        p.rect_filled(r, 4.0, look::CHOSEN);
        if r.width() > 12.0 {
            look::text(p, r.center(), Align2::CENTER_CENTER, text, TEXT, 10.0, SOFT);
        }
    };
    if effect.looped {
        return add(effect.start, clip.length, "");
    }
    for n in 0..count {
        let from = effect.start + effect.step * n as f64;
        add(from, from + effect.step, &(n + 1).to_string());
    }
}

/// `now` is the second in view if this is the chosen layer.
#[allow(clippy::too_many_arguments)]
fn draw_layer(
    p: &Painter,
    row: Rect,
    ruler: Ruler,
    clip: &Clip,
    layer: &Layer,
    own: bool,
    now: Option<f64>,
    coming: Option<&Coming>,
) {
    let y = row.center().y;
    let Some(track) = layer.tracks.first() else {
        return;
    };
    // What swings by itself has no keys, so its way is drawn.
    if track.smooth {
        for (n, track) in layer.tracks.iter().enumerate() {
            let mut line = wave(track, clip, row, ruler);
            if let Some(Coming::Wave(part)) = coming {
                let end = ruler.x(clip.length * f64::from(*part));
                line.retain(|at| at.x <= end);
            }
            let color = if own { SOFT } else { MUTED };
            let strength = if n == 0 { 1.0 } else { 0.4 };
            p.add(Shape::line(
                line,
                Stroke::new(1.2, color.gamma_multiply(strength)),
            ));
        }
        return;
    }
    let ends = [track.times.first(), track.times.last()].map(|t| t.copied().unwrap_or(0.0));
    if layer.unit == Unit::Shown {
        // A bar for as long as the part can be seen.
        for (n, _) in track.values.iter().enumerate().filter(|(_, v)| v[0] > 0.5) {
            let from = if n == 0 { 0.0 } else { track.times[n] };
            let to = track.times.get(n + 1).copied().unwrap_or(clip.length);
            let ends = [pos2(ruler.x(from), y), pos2(ruler.x(to), y)];
            p.line_segment(ends, Stroke::new(6.0, look::CHOSEN));
        }
    } else {
        let x = ruler.x(ends[0])..=ruler.x(ends[1]);
        look::hair_across(p, x, y - 0.5, look::white(0.13));
    }
    for t in &track.times {
        let at = pos2(ruler.x(*t), y - 0.5);
        let set = match coming {
            Some(Coming::Keys(all)) => all.iter().find(|k| (k.0 - t).abs() < 1e-6),
            Some(Coming::Wave(_)) => continue,
            None => None,
        };
        if let Some((_, there, ago)) = set {
            // It comes in the colour of the agent and takes on that of every key.
            let new = if *ago < 0.0 {
                0.0
            } else {
                1.0 - ((ago - 0.5) / 0.6).clamp(0.0, 1.0)
            };
            let color = KEY.lerp_to_gamma(look::NEWS, new).gamma_multiply(*there);
            look::diamond(p, at, 11.5, color);
        } else if now.is_some_and(|now| (now - t).abs() < 0.005) {
            look::diamond(p, at, 18.0, ACCENT_LIGHT.gamma_multiply(0.22));
            look::diamond(p, at, 11.5, ACCENT_LIGHT);
        } else if own {
            let color = if now.is_some() { KEY_HELD } else { KEY };
            look::diamond(p, at, 11.5, color);
        } else {
            // Built in: the line does not go through it.
            look::diamond(p, at, 11.5, if now.is_some() { HOVER } else { PANEL });
            icon(p, at, "diamond", 11.5, MUTED);
        }
    }
}

/// The value of a track over the clip, as high as the row. Of a pair only the number that moves more.
fn wave(track: &Track, clip: &Clip, row: Rect, ruler: Ruler) -> Vec<Pos2> {
    const POINTS: usize = 160;
    let second = |k: usize| clip.length * k as f64 / POINTS as f64;
    // The very end of a loop is its beginning again.
    let end = clip.length * (1.0 - 1e-6);
    let value = |k| track.at(second(k).min(end), clip.length, clip.looped);
    let values: Vec<[f64; 2]> = (0..=POINTS).map(value).collect();
    let ends = |i: usize| {
        let all = values.iter().map(|v| v[i]);
        all.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)))
    };
    let [x, y] = [ends(0), ends(1)];
    let i = usize::from(y.1 - y.0 > x.1 - x.0);
    let (low, high) = if i == 1 { y } else { x };
    let height = |v: f64| {
        let part = if high - low > 1e-6 {
            (v - low) / (high - low)
        } else {
            0.5
        };
        row.bottom() - 5.0 - (row.height() - 10.0) * part as f32
    };
    let points = values.iter().enumerate();
    points
        .map(|(k, v)| pos2(ruler.x(second(k)), height(v[i])))
        .collect()
}

/// The line through all layers, with the second on it.
fn now(p: &Painter, r: Rect, x: f32, second: f64) {
    look::hair_down(p, x - 0.5, r.y_range(), ACCENT_LIGHT);
    let flag = Rect::from_center_size(pos2(x, r.top() + 12.0), vec2(39.0, 18.0));
    p.rect_filled(flag, 5.0, look::ACCENT);
    let text = format!("{second:.2}");
    let color = look::ON_ACCENT;
    look::text(
        p,
        flag.center(),
        Align2::CENTER_CENTER,
        &text,
        BOLD,
        SMALL,
        color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn titles(id: &str, clip: &str) -> Vec<(String, Vec<String>)> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../godot/characters");
        let bytes = std::fs::read(root.join(format!("{id}.bonekit"))).unwrap();
        let c = Character::read(&bytes).unwrap();
        let clip = &c.clips[c.clip(clip).unwrap()];
        let groups = groups(&c, clip);
        let count: usize = groups
            .iter()
            .flat_map(|g| &g.layers)
            .map(|l| l.tracks.len())
            .sum();
        assert_eq!(count, clip.tracks.len(), "every track has its place");
        let names = |g: &Group| g.layers.iter().map(|l| l.name.clone()).collect();
        groups.iter().map(|g| (g.title.clone(), names(g))).collect()
    }

    #[test]
    fn groups_follow_the_skeleton() {
        let found = titles("kirana", "attack");
        let group = |title: &str| found.iter().find(|g| g.0 == title).map(|g| &g.1);
        assert!(found[0].0 == "Body" && found[0].1.contains(&"chest".to_string()));
        assert_eq!(
            group("Near arm").unwrap(),
            &["an_u", "an_l", "an_h", "staff"]
        );
        assert!(group("Legs").unwrap().contains(&"ln.foot".to_string()));
        assert!(group("Face").is_some() && group("Shown").is_some());
        // Wings and necks have no names that we could know, and everything has a place all the same.
        for (id, clip) in [
            ("jalak", "attack_air"),
            ("naga", "hiss"),
            ("oren", "attack"),
            ("gupala", "walk"),
        ] {
            assert!(!titles(id, clip).is_empty(), "{id}");
        }
    }
}
