//! The timeline under the stage. Every channel of a clip is a row of it, a layer.

use bonekit_play::{Character, Clip, Track};
use eframe::egui::{
    Align2, Color32, CursorIcon, Painter, Pos2, Rect, Role, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::document::Document;
use crate::icons::icon;
use crate::look::{
    self, BOLD, BRIGHT, FAINT, GAP, GOLD, GOLDEN, HEAD, HIT, MEDIUM, NEXT, PANEL, ROW, SOFT, TEXT,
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
const KEY: Color32 = Color32::from_rgb(0xb9, 0xbc, 0xc4);

/// A channel of the file: one track, or one per bone of a chain.
struct Layer<'c> {
    name: String,
    tracks: Vec<&'c Track>,
}

fn layers<'c>(c: &'c Character, clip: &'c Clip) -> Vec<Layer<'c>> {
    let mut out: Vec<Layer> = vec![];
    for track in &clip.tracks {
        let name = &c.channels[track.channel].name;
        let chains = &c.file.head.chains;
        let chain = chains.iter().find(|chain| chain.bones.contains(name));
        let name = chain.map_or(name, |chain| &chain.name);
        match out.iter_mut().find(|l| l.name == *name) {
            Some(layer) => layer.tracks.push(track),
            None => out.push(Layer {
                name: name.clone(),
                tracks: vec![track],
            }),
        }
    }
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
enum Grab {
    Key {
        layer: String,
        from: f64,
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
    grab: Option<Grab>,
    /// The length the ruler keeps while the end of the clip is moved.
    still: Option<f64>,
}

/// What can be changed, and the layer that is chosen.
pub struct Editing<'e> {
    pub soil: &'e mut Soil,
    pub chosen: Option<&'e str>,
}

/// From seconds to the window.
#[derive(Clone, Copy)]
struct Ruler {
    left: f32,
    right: f32,
    length: f64,
}

impl Ruler {
    fn x(&self, second: f64) -> f32 {
        self.left + (self.right - self.left) * (second / self.length) as f32
    }

    fn second(&self, x: f32) -> f64 {
        f64::from((x - self.left) / (self.right - self.left)) * self.length
    }

    /// A distance between marks that leaves room for their numbers.
    fn step(&self) -> f64 {
        let room = f64::from(90.0 / (self.right - self.left)) * self.length;
        let steps = [0.05, 0.1, 0.2, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0];
        steps.into_iter().find(|s| *s >= room).unwrap_or(30.0)
    }
}

/// With `editing`, keys, spans and the end of the clip can be moved.
pub fn show(
    ui: &mut Ui,
    r: Rect,
    c: &Character,
    document: &Document,
    play: &mut Playback,
    mut editing: Option<Editing>,
) -> Option<Touch> {
    let mut touch = None;
    let p = ui.painter().clone();
    let clip = &c.clips[play.clip];
    let still = editing.as_ref().and_then(|e| e.soil.still);
    let ruler = Ruler {
        left: r.left() + NAMES + BEFORE,
        right: r.right() - MARGIN,
        length: still.unwrap_or(clip.length),
    };
    let bar = r.with_max_y(r.top() + BAR);
    let head = r.with_min_y(bar.bottom()).with_max_y(bar.bottom() + RULER);
    let bed = r.with_min_y(head.bottom());
    let follows = strike_after(c, clip);
    p.rect_filled(r, 0.0, PANEL);
    p.rect_filled(head.with_min_x(r.left() + NAMES), 0.0, STRIP);
    p.hline(r.x_range(), head.bottom() - 0.5, Stroke::new(1.0, GAP));
    scrub(ui, head, ruler, c, play);
    head_of(ui, bar, c, play, follows, editing.is_none());
    marks(&p, head, ruler);
    spans(&p, head, r.bottom(), ruler, clip, follows);
    if let Some(editing) = &mut editing {
        touch = grab_spans(ui, head, ruler, clip, follows, editing.soil);
        if c.gait(&clip.name).is_none() {
            let end = grab_end(ui, head, ruler, clip, editing.soil);
            touch = touch.or(end);
        }
    }
    // What comes after the end of the clip.
    let after = r
        .with_min_x(ruler.x(clip.length) + 0.5)
        .with_min_y(head.bottom());
    p.rect_filled(after, 0.0, Color32::BLACK.gamma_multiply(0.22));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(bed).id_salt("layers"));
    inside.shrink_clip_rect(bed);
    let layers = layers(c, clip);
    let area = ScrollArea::vertical().auto_shrink(false);
    area.show(&mut inside, |ui| {
        let high = LAYER * layers.len() as f32 + 4.0;
        let size = vec2(bed.width(), high);
        let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
        for (i, layer) in layers.iter().enumerate() {
            let y = whole.top() + LAYER * i as f32;
            let row = Rect::from_min_max(pos2(r.left(), y), pos2(r.right(), y + LAYER - 1.0));
            let on = editing.as_ref().and_then(|e| e.chosen) == Some(&layer.name);
            let mut held = None;
            if let Some(editing) = &mut editing {
                let taken = grab_layer(ui, row, ruler, layer, on, editing.soil, play, c);
                if taken.is_some() {
                    touch = taken;
                }
                held = match &editing.soil.grab {
                    Some(Grab::Key { layer: name, .. }) if *name == layer.name => Some(()),
                    _ => None,
                };
            }
            if ui.is_rect_visible(row) {
                let news = document.news.clips.get(&clip.name);
                let news = news.is_some_and(|n| n.contains(&layer.name));
                let own = !document.is_folder() || document.writes(&clip.name, &layer.name);
                let now = on.then(|| play.at(c));
                draw_layer(ui.painter(), row, ruler, clip, layer, own, now);
                if news {
                    let at = pos2(r.left() + NAMES - 14.0, row.center().y);
                    ui.painter().circle_filled(at, 3.0, look::NEWS);
                }
                if held.is_some() {
                    let edge = Stroke::new(1.0, GOLD);
                    p.rect_stroke(row, 0.0, edge, StrokeKind::Inside);
                }
            }
        }
    });
    p.vline(
        r.left() + NAMES,
        head.top()..=r.bottom(),
        Stroke::new(1.0, GAP),
    );
    now(
        &p,
        r.with_min_y(head.top()),
        ruler.x(play.at(c)),
        play.at(c),
    );
    touch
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
    p.rect(bar, 2.0, color, Stroke::new(1.0, GAP), StrokeKind::Outside);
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
    p.rect_filled(bar, 0.0, HEAD);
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
    let end = look::text(p, at, Align2::LEFT_CENTER, &second, MEDIUM, 12.0, BRIGHT);
    let of = format!("of {:.2} s", play.length(c));
    let at = pos2(end.right() + 6.0, y);
    look::text(p, at, Align2::LEFT_CENTER, &of, TEXT, 12.0, FAINT);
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
        12.0,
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
        p.circle_filled(pos2(x, y), 3.0, color);
        let light = color.lerp_to_gamma(Color32::WHITE, 0.35);
        let end = look::text(
            &p,
            pos2(x + 9.0, y),
            Align2::LEFT_CENTER,
            &text,
            TEXT,
            11.0,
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
            look::text(p, at, Align2::LEFT_TOP, &text, TEXT, 10.0, FAINT);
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
    let names = row.with_max_x(ruler.left - BEFORE);
    if now.is_some() {
        p.rect_filled(names, 0.0, GOLDEN);
        p.rect_filled(
            row.with_min_x(names.right()),
            0.0,
            GOLD.gamma_multiply(0.07),
        );
    }
    p.hline(row.x_range(), row.bottom() + 0.5, Stroke::new(1.0, ROW));
    let color = match (now, own) {
        (Some(_), _) => GOLD,
        (None, true) => BRIGHT,
        (None, false) => FAINT,
    };
    let weight = if now.is_some() { MEDIUM } else { TEXT };
    let inside = p.with_clip_rect(
        p.clip_rect()
            .intersect(names.with_max_x(names.right() - 24.0)),
    );
    let at = pos2(row.left() + 14.0, y);
    look::text(
        &inside,
        at,
        Align2::LEFT_CENTER,
        &layer.name,
        weight,
        12.0,
        color,
    );
    let Some(track) = layer.tracks.first() else {
        return;
    };
    // What swings by itself has no keys, so its way is drawn.
    if track.smooth {
        for (n, track) in layer.tracks.iter().enumerate() {
            let line = wave(track, clip, row, ruler);
            let color = if own { SOFT } else { FAINT };
            let strength = if n == 0 { 1.0 } else { 0.4 };
            p.add(Shape::line(
                line,
                Stroke::new(1.2, color.gamma_multiply(strength)),
            ));
        }
        return;
    }
    let ends = [track.times.first(), track.times.last()].map(|t| t.copied().unwrap_or(0.0));
    let line = Stroke::new(2.0, look::EDGE);
    p.hline(ruler.x(ends[0])..=ruler.x(ends[1]), y, line);
    for t in &track.times {
        let at = pos2(ruler.x(*t), y);
        let dark = Stroke::new(1.5, PANEL);
        if now.is_some_and(|now| (now - t).abs() < 0.005) {
            look::key(p, at, 6.5, GOLD, Stroke::new(1.5, Color32::WHITE));
        } else if own {
            look::key(p, at, 6.0, KEY, dark);
        } else {
            look::key(p, at, 6.0, PANEL, dark);
            look::key(p, at, 4.5, PANEL, Stroke::new(1.2, FAINT));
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
        11.0,
        color,
    );
}
