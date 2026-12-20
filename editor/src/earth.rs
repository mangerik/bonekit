//! The timeline under the stage. Every channel of a clip is a row of it, a layer, and layers that belong together stand
//! in a group. Beside the rows it shows either their keys or their values as curves.

use std::collections::HashSet;

use bonekit_play::{Character, Clip, Property, Slot, Track};
use eframe::egui::{
    Align2, Color32, CursorIcon, Painter, Pos2, Rect, Role, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::curves;
use crate::document::Document;
use crate::icons::icon;
use crate::look::{
    self, BOLD, BRIGHT, GOLD, HIT, HOVER, LINE, MEDIUM, MUTED, NEXT, PANEL, SIZE, SMALL, SOFT, TEXT,
};
use crate::playback::Playback;

/// Where the names of the channels end and time begins.
const NAMES: f32 = 220.0;
/// Time begins a little after the names, so that a key at 0 can be taken.
const BEFORE: f32 = 16.0;
const MARGIN: f32 = 34.0;
const BAR: f32 = 36.0;
const RULER: f32 = 30.0;
const LAYER: f32 = 23.0;
/// The ground of the ruler, between panel and stage.
const STRIP: Color32 = Color32::from_rgb(0x1d, 0x1e, 0x22);
pub const KEY: Color32 = Color32::from_rgb(0xb9, 0xbc, 0xc4);
const GROUP: Color32 = Color32::from_rgb(0x1e, 0x1f, 0x23);

/// What the numbers of a layer count.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Unit {
    Degrees,
    /// Units of the drawing.
    Px,
    Size,
    Face,
    Shown,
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
            Slot::Part(_) => return "Shown".into(),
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

/// `chosen` is the layer in hand. With `editing`, keys, spans and the end of the clip can be moved.
#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut Ui,
    r: Rect,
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
        left: r.left() + NAMES + BEFORE,
        right: r.right() - MARGIN,
        length: soil.still.unwrap_or(clip.length),
    };
    let bar = r.with_max_y(r.top() + BAR);
    let head = r.with_min_y(bar.bottom()).with_max_y(bar.bottom() + RULER);
    let bed = r.with_min_y(head.bottom());
    let follows = strike_after(c, clip);
    p.rect_filled(r, 0.0, PANEL);
    p.rect_filled(head.with_min_x(r.left() + NAMES), 0.0, STRIP);
    p.hline(r.x_range(), head.bottom() - 0.5, Stroke::new(1.0, LINE));
    scrub(ui, head, ruler, c, play);
    let right = views(ui, bar, soil);
    head_of(ui, bar.with_max_x(right), c, play, follows, !editing);
    marks(&p, head, ruler);
    spans(&p, head, r.bottom(), ruler, clip, follows);
    if editing {
        touch = grab_spans(ui, head, ruler, clip, follows, soil);
        if c.gait(&clip.name).is_none() {
            let end = grab_end(ui, head, ruler, clip, soil);
            touch = touch.or(end);
        }
    }
    // What comes after the end of the clip.
    let after = r
        .with_min_x(ruler.x(clip.length) + 0.5)
        .with_min_y(head.bottom());
    p.rect_filled(after, 0.0, Color32::BLACK.gamma_multiply(0.22));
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
        true => bed.with_max_x(r.left() + NAMES),
        false => bed,
    };
    let mut inside = ui.new_child(UiBuilder::new().max_rect(list).id_salt("layers"));
    inside.shrink_clip_rect(list);
    let area = ScrollArea::vertical().auto_shrink(false);
    area.show(&mut inside, |ui| {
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
            let row = Rect::from_min_max(pos2(r.left(), y), pos2(list.right(), y + LAYER - 1.0));
            y += LAYER;
            row
        };
        for group in &groups {
            let row = next();
            let names = row.with_max_x(r.left() + NAMES);
            // The time in which it hits shines through.
            ui.painter()
                .rect_filled(row, 0.0, Color32::BLACK.gamma_multiply(0.16));
            let line = Stroke::new(1.0, LINE);
            ui.painter().hline(row.x_range(), row.bottom() + 0.5, line);
            let unfolded = open(soil, group);
            if look::fold(ui, names, &group.title, group.layers.len(), unfolded)
                && !soil.closed.remove(&group.title)
            {
                soil.closed.insert(group.title.clone());
            }
            if !soil.curves {
                group_keys(ui.painter(), row, ruler, group);
            }
            if !unfolded {
                continue;
            }
            for layer in &group.layers {
                let row = next();
                let on = chosen == Some(&layer.name);
                if on && fresh {
                    ui.scroll_to_rect(row, None);
                }
                if editing {
                    let taken = grab_layer(ui, row, ruler, layer, on, soil, play, c);
                    touch = taken.or(touch.take());
                }
                if !ui.is_rect_visible(row) {
                    continue;
                }
                let news = document.news.clips.get(&clip.name);
                let news = news.is_some_and(|n| n.contains(&layer.name));
                let own = !document.is_folder() || document.writes(&clip.name, &layer.name);
                let now = play.at(c);
                let p = ui.painter();
                let names = row.with_max_x(r.left() + NAMES);
                let color = lines.iter().find(|l| l.layer == layer.name);
                let says = value_of(layer, now, clip);
                draw_name(
                    p,
                    names,
                    layer,
                    &says,
                    own,
                    on,
                    color.map(|l| l.color),
                    news,
                );
                if soil.curves {
                    continue;
                }
                if on {
                    let rest = row.with_min_x(names.right());
                    p.rect_filled(rest, 0.0, GOLD.gamma_multiply(0.07));
                }
                p.hline(row.x_range(), row.bottom() + 0.5, line);
                draw_layer(p, row, ruler, clip, layer, own, on.then_some(now));
                let held =
                    matches!(&soil.grab, Some(Grab::Key { layer: l, .. }) if *l == layer.name);
                if held {
                    let edge = Stroke::new(1.0, GOLD);
                    p.rect_stroke(row, 0.0, edge, StrokeKind::Inside);
                }
            }
        }
        for i in effects {
            effect(
                ui.painter(),
                next(),
                r.left() + NAMES,
                ruler,
                clip,
                &c.file.head.effects[i],
            );
        }
    });
    if soil.curves {
        let field = bed.with_min_x(r.left() + NAMES + 1.0);
        let taken = curves::show(ui, field, ruler, c, play, soil, &lines, chosen, editing);
        touch = taken.or(touch);
    }
    p.vline(
        r.left() + NAMES,
        head.top()..=r.bottom(),
        Stroke::new(1.0, LINE),
    );
    now(
        &p,
        r.with_min_y(head.top()),
        ruler.x(play.at(c)),
        play.at(c),
    );
    touch
}

/// Keys or curves. Gives how far the other things in the bar may reach.
fn views(ui: &Ui, bar: Rect, soil: &mut Soil) -> f32 {
    let p = ui.painter();
    p.rect_filled(bar, 0.0, PANEL);
    let field = Rect::from_min_size(
        pos2(bar.right() - 158.0, bar.center().y - 13.0),
        vec2(150.0, 26.0),
    );
    look::well(p, field);
    for (i, (name, picture, curves)) in [("Keys", "diamond", false), ("Curves", "spline", true)]
        .into_iter()
        .enumerate()
    {
        let at = field.min + vec2(2.0 + 73.0 * i as f32, 2.0);
        let cell = Rect::from_min_size(at, vec2(73.0, 22.0));
        let on = soil.curves == curves;
        let response = look::press(ui, cell, name, Some(on));
        if on {
            p.rect_filled(cell, 4.0, look::RAISED);
        }
        let color = if on || response.hovered() {
            BRIGHT
        } else {
            SOFT
        };
        icon(
            p,
            cell.left_center() + vec2(13.0, 0.0),
            picture,
            13.0,
            color,
        );
        let at = cell.left_center() + vec2(24.0, 0.0);
        look::text(p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, color);
        look::focus(p, &response, cell, 4.0);
        if response.clicked() {
            soil.curves = curves;
        }
    }
    field.left() - 6.0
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
    if response.double_clicked()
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
    let at = pos2(ruler.x(clip.length), head.bottom() - 9.0);
    let r = Rect::from_center_size(at, vec2(18.0, 18.0));
    let response = ui.interact(r, ui.scope_id().with("end"), Sense::drag());
    let name = "End of the clip";
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name));
    let response = response.on_hover_cursor(CursorIcon::ResizeHorizontal);
    let p = ui.painter();
    let light = response.hovered() || response.dragged();
    let half = if light { 6.5 } else { 5.0 };
    let bar = Rect::from_center_size(at, vec2(half, 16.0));
    let color = if light { BRIGHT } else { SOFT };
    p.rect(bar, 2.0, color, Stroke::new(1.0, LINE), StrokeKind::Outside);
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
fn head_of(ui: &Ui, bar: Rect, c: &Character, play: &mut Playback, follows: bool, watching: bool) {
    let p = ui.painter();
    let y = bar.center().y;
    let mut x = bar.left() + 8.0;
    let mut place = |wide: f32, after: f32| {
        let r = Rect::from_min_size(pos2(x, y - 13.0), vec2(wide, 26.0));
        x += wide + after;
        r
    };
    let first = look::tool(
        ui,
        place(26.0, 2.0),
        "skip-back",
        "To the beginning",
        "",
        None,
    );
    let back = look::tool(
        ui,
        place(26.0, 4.0),
        "chevron-left",
        "One frame back",
        "←",
        None,
    );
    if first.clicked() {
        play.seek(c, 0.0);
    }
    if back.clicked() {
        play.nudge(c, -1.0);
    }
    let r = place(28.0, 4.0);
    let name = if play.playing { "Pause" } else { "Play" };
    // One thing with two names, so that it keeps the keyboard.
    let response = ui.interact(r, ui.scope_id().with("play"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let light = if response.hovered() {
        look::EDGE
    } else {
        look::RAISED
    };
    let edge = Stroke::new(1.0, look::EDGE);
    p.rect(r, 6.0, light, edge, StrokeKind::Inside);
    icon(p, r.center(), &name.to_lowercase(), 15.0, BRIGHT);
    look::focus(p, &response, r, 6.0);
    if response.clicked() {
        play.playing = !play.playing;
    }
    let on = look::tool(
        ui,
        place(26.0, 8.0),
        "chevron-right",
        "One frame on",
        "→",
        None,
    );
    if on.clicked() {
        play.nudge(c, 1.0);
    }
    let r = place(108.0, 6.0).shrink2(vec2(0.0, 1.0));
    look::well(p, r);
    let at = r.left_center() + vec2(8.0, 0.0);
    let second = format!("{:.2}", play.at(c));
    let end = look::text(p, at, Align2::LEFT_CENTER, &second, MEDIUM, SIZE, BRIGHT);
    let of = format!("of {:.2} s", play.length(c));
    let at = pos2(end.right() + 6.0, y);
    look::text(p, at, Align2::LEFT_CENTER, &of, TEXT, SIZE, MUTED);
    // Names that say it in words, for who does not see the number.
    let (short, name) = match play.speed {
        s if s > 0.9 => ("1×", "Full speed"),
        s if s > 0.4 => ("½×", "Half speed"),
        _ => ("¼×", "Quarter speed"),
    };
    let r = place(38.0, 6.0).shrink2(vec2(0.0, 1.0));
    let response = look::press(ui, r, name, Some(play.speed < 0.9));
    look::well(p, r);
    let color = if play.speed < 0.9 { GOLD } else { BRIGHT };
    look::text(
        p,
        r.center(),
        Align2::CENTER_CENTER,
        short,
        MEDIUM,
        SIZE,
        color,
    );
    look::focus(p, &response, r, 5.0);
    if response.on_hover_text(format!("{name}   S")).clicked() {
        play.slower();
    }
    let clip = &c.clips[play.clip];
    let once = clip.action.as_ref().is_some_and(|a| !a.air);
    if watching && once {
        let moving = Some(play.moving);
        let r = place(26.0, 6.0);
        if look::tool(ui, r, "footprints", "On the move", "M", moving).clicked() {
            play.moving = !play.moving;
        }
    }
    let Some(active) = clip.action.as_ref().and_then(|a| a.active) else {
        return;
    };
    let mut x = x + 8.0;
    let p = p.with_clip_rect(p.clip_rect().intersect(bar));
    let mut says = |text: String, color: Color32| {
        // Half a sentence says nothing.
        let font = look::font(TEXT, SMALL);
        let wide = p.layout_no_wrap(text.clone(), font, color).size().x;
        if x + 9.0 + wide > bar.right() {
            return;
        }
        p.circle_filled(pos2(x, y), 3.0, color);
        let light = color.lerp_to_gamma(Color32::WHITE, 0.35);
        let end = look::text(
            &p,
            pos2(x + 9.0, y),
            Align2::LEFT_CENTER,
            &text,
            TEXT,
            SMALL,
            light,
        );
        x = end.right() + 18.0;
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

fn marks(p: &Painter, head: Rect, ruler: Ruler) {
    let step = ruler.step();
    let bottom = head.bottom() - 1.0;
    let mut n = 0;
    while f64::from(n) * step / 5.0 <= ruler.length + 1e-9 {
        let t = f64::from(n) * step / 5.0;
        let x = ruler.x(t);
        let whole = n % 5 == 0;
        let top = bottom - if whole { 16.0 } else { 4.0 };
        p.vline(x, top..=bottom, Stroke::new(1.0, look::EDGE));
        if whole {
            let at = pos2(x + 4.0, head.top() + 2.0);
            let text = format!("{t:.2}");
            look::text(p, at, Align2::LEFT_TOP, &text, TEXT, 10.0, MUTED);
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
    let place = |[a, b]: [f64; 2], up: f32| {
        let y = head.bottom() - up;
        Rect::from_min_max(pos2(ruler.x(a), y - 5.0), pos2(ruler.x(b), y))
    };
    let mut out = vec![("active", active, place(active, 8.0), false)];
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
            p.rect_filled(band, 0.0, color.gamma_multiply(0.07));
            for x in [band.left(), band.right()] {
                let line = Stroke::new(1.0, color.gamma_multiply(0.5));
                p.vline(x, band.y_range(), line);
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
        Unit::Size | Unit::Face => 2,
        Unit::Shown => return if value[0] > 0.5 { "shown" } else { "hidden" }.into(),
    };
    let one = |n: f64| look::figure(n, decimals);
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
    if on {
        p.rect_filled(r, 0.0, HOVER);
    }
    p.hline(r.x_range(), r.bottom() + 0.5, Stroke::new(1.0, LINE));
    match color {
        Some(color) => {
            let square = Rect::from_center_size(pos2(r.left() + 31.0, y), vec2(8.0, 8.0));
            p.rect_filled(square, 2.0, color);
        }
        None => {
            let picture = match layer.unit {
                Unit::Face => "smile",
                Unit::Shown => "eye",
                _ if layer.tracks.len() > 1 => "waves",
                _ => "bone",
            };
            let color = if on { GOLD } else { MUTED };
            icon(p, pos2(r.left() + 31.0, y), picture, 11.0, color);
        }
    }
    let mut right = r.right() - 10.0;
    if news {
        p.circle_filled(pos2(right - 3.0, y), 3.0, look::NEWS);
        right -= 14.0;
    }
    let words = if on { GOLD } else { MUTED };
    let at = pos2(right, y);
    let end = look::text(p, at, Align2::RIGHT_CENTER, says, TEXT, SMALL, words);
    let color = match (on, own) {
        (true, _) => GOLD,
        (false, true) => BRIGHT,
        (false, false) => MUTED,
    };
    let weight = if on { MEDIUM } else { TEXT };
    let room = r.with_max_x(end.left() - 6.0);
    let p = p.with_clip_rect(p.clip_rect().intersect(room));
    let at = pos2(r.left() + 42.0, y);
    look::text(
        &p,
        at,
        Align2::LEFT_CENTER,
        &layer.name,
        weight,
        SIZE,
        color,
    );
}

/// All keys of a group in one row.
fn group_keys(p: &Painter, row: Rect, ruler: Ruler, group: &Group) {
    let tracks = group.layers.iter().filter_map(|l| l.tracks.first());
    let times = tracks.filter(|t| !t.smooth).flat_map(|t| &t.times);
    let mut times: Vec<f64> = times.copied().collect();
    times.sort_by(f64::total_cmp);
    times.dedup_by(|a, b| (*a - *b).abs() < 0.001);
    let color = Color32::from_rgb(0x70, 0x74, 0x7d);
    for t in times {
        let at = pos2(ruler.x(t), row.center().y);
        look::key(p, at, 4.6, color, Stroke::new(1.5, GROUP));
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
    p.hline(row.x_range(), row.bottom() + 0.5, Stroke::new(1.0, LINE));
    icon(p, pos2(row.left() + 14.0, y), "sparkle", 12.0, MUTED);
    let at = pos2(row.left() + 24.0, y);
    look::text(p, at, Align2::LEFT_CENTER, &effect.name, TEXT, SIZE, BRIGHT);
    let at = pos2(names - 10.0, y);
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
        let edge = Stroke::new(1.0, Color32::from_rgb(0x57, 0x70, 0x6e));
        let fill = Color32::from_rgb(0x3a, 0x4a, 0x4a);
        p.rect(r, 3.0, fill, edge, StrokeKind::Inside);
        if r.width() > 12.0 {
            let color = Color32::from_rgb(0xbf, 0xe3, 0xdf);
            look::text(p, r.center(), Align2::CENTER_CENTER, text, TEXT, 9.5, color);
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
fn draw_layer(
    p: &Painter,
    row: Rect,
    ruler: Ruler,
    clip: &Clip,
    layer: &Layer,
    own: bool,
    now: Option<f64>,
) {
    let y = row.center().y;
    let Some(track) = layer.tracks.first() else {
        return;
    };
    // What swings by itself has no keys, so its way is drawn.
    if track.smooth {
        for (n, track) in layer.tracks.iter().enumerate() {
            let line = wave(track, clip, row, ruler);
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
            p.line_segment(ends, Stroke::new(6.0, Color32::from_rgb(0x5b, 0x5f, 0x69)));
        }
    } else {
        let line = Stroke::new(2.0, look::EDGE);
        p.hline(ruler.x(ends[0])..=ruler.x(ends[1]), y, line);
    }
    for t in &track.times {
        let at = pos2(ruler.x(*t), y);
        let dark = Stroke::new(1.5, PANEL);
        if now.is_some_and(|now| (now - t).abs() < 0.005) {
            look::key(p, at, 6.5, GOLD, Stroke::new(1.5, Color32::WHITE));
        } else if own {
            look::key(p, at, 6.0, KEY, dark);
        } else {
            look::key(p, at, 6.0, PANEL, dark);
            look::key(p, at, 4.5, PANEL, Stroke::new(1.2, MUTED));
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
    p.vline(x, r.y_range(), Stroke::new(1.0, GOLD));
    let flag = Rect::from_center_size(pos2(x, r.top() + 10.0), vec2(36.0, 16.0));
    p.rect_filled(flag, 4.0, GOLD);
    let text = format!("{second:.2}");
    let color = look::ON_GOLD;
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
