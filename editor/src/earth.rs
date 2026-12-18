//! The timeline: the earth the character stands on. Every channel of a clip is a layer of it.

use bonekit_play::{Character, Clip, Track};
use eframe::egui::{
    Align2, Color32, CursorIcon, Mesh, Painter, Pos2, Rect, Role, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};

use crate::document::Document;
use crate::look::{self, BEDROCK, BLACK, BOLD, DEEP, HIT, INK, MIST, PIN, SKY_TOP, SOIL, TEXT};
use crate::playback::Playback;

/// Where the names of the channels end and time begins.
const NAMES: f32 = 150.0;
const MARGIN: f32 = 40.0;
const HEAD: f32 = 62.0;
const LAYER: f32 = 34.0;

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

pub fn ground(ui: &Ui, r: Rect) {
    look::gradient(ui.painter(), r, &[(0.0, SOIL), (0.5, DEEP), (1.0, BEDROCK)]);
}

/// `r` starts at the surface.
/// With `chosen` the layers can be pressed: gives the one that was, and its second.
pub fn show(
    ui: &mut Ui,
    r: Rect,
    c: &Character,
    document: &Document,
    play: &mut Playback,
    chosen: Option<Option<&str>>,
) -> Option<(String, Option<f64>)> {
    let mut pressed = None;
    let p = ui.painter().clone();
    let clip = &c.clips[play.clip];
    let ruler = Ruler {
        left: r.left() + NAMES,
        right: r.right() - MARGIN,
        length: clip.length,
    };
    let head = r.with_max_y(r.top() + HEAD);
    let bed = r.with_min_y(head.bottom());
    scrub(ui, head, ruler, c, play);
    head_of(ui, head, c, play);
    marks(&p, head, ruler);
    spans(&p, head, r.bottom(), ruler, clip);
    let mut inside = ui.new_child(UiBuilder::new().max_rect(bed).id_salt("layers"));
    inside.shrink_clip_rect(bed);
    let layers = layers(c, clip);
    ScrollArea::vertical()
        .auto_shrink(false)
        .show(&mut inside, |ui| {
            let high = LAYER * layers.len() as f32 + 10.0;
            let size = vec2(bed.width(), high);
            let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
            for (i, layer) in layers.iter().enumerate() {
                let y = whole.top() + LAYER * i as f32;
                let row = Rect::from_min_max(pos2(r.left(), y), pos2(r.right(), y + LAYER - 3.0));
                if ui.is_rect_visible(row) {
                    let own = !document.is_folder() || document.writes(&clip.name, &layer.name);
                    let on = chosen.flatten() == Some(&layer.name);
                    if chosen.is_some() {
                        let response = look::press(ui, row, &layer.name, Some(on));
                        if response.clicked() {
                            let x = response.interact_pointer_pos().map(|at| at.x);
                            let second = x.and_then(|x| key_near(layer, ruler, x));
                            pressed = Some((layer.name.clone(), second));
                        }
                    }
                    draw_layer(ui.painter(), row, ruler, clip, layer, own, on);
                }
            }
        });
    now(&p, r, ruler.x(play.at(c)), play.at(c));
    pressed
}

/// The second under the pointer, or that of a key close to it. Nothing over the names.
fn key_near(layer: &Layer, ruler: Ruler, x: f32) -> Option<f64> {
    if x < ruler.left - 10.0 {
        return None;
    }
    let track = layer.tracks.first().filter(|t| !t.smooth);
    let times = track.into_iter().flat_map(|t| t.times.iter().copied());
    let far = |t: &f64| (ruler.x(*t) - x).abs();
    let key = times.min_by(|a, b| far(a).total_cmp(&far(b)));
    let key = key.filter(|t| far(t) < 9.0);
    Some(key.unwrap_or_else(|| ruler.second(x).clamp(0.0, ruler.length)))
}

/// Pressing or dragging on the ruler goes to that second.
fn scrub(ui: &Ui, head: Rect, ruler: Ruler, c: &Character, play: &mut Playback) {
    let r = Rect::from_min_max(pos2(ruler.left - 12.0, head.top() - 12.0), head.max);
    let response = ui.interact(r, ui.scope_id().with("ruler"), Sense::click_and_drag());
    let name = "Second in the clip";
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name));
    let response = response.on_hover_cursor(CursorIcon::ResizeHorizontal);
    if let Some(at) = response.interact_pointer_pos() {
        play.seek(c, ruler.second(at.x));
    }
    look::focus(ui.painter(), &response, r, 8.0);
}

fn head_of(ui: &Ui, head: Rect, c: &Character, play: &mut Playback) {
    let p = ui.painter();
    let middle = pos2(head.left() + 44.0, head.top() + 37.0);
    let r = Rect::from_center_size(middle, vec2(40.0, 40.0));
    let name = if play.playing { "Pause" } else { "Play" };
    // One thing with two names, so that it keeps the keyboard.
    let response = ui.interact(r, ui.scope_id().with("play"), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    let big = if response.hovered() { 20.5 } else { 19.0 };
    p.circle_filled(middle, big, PIN);
    if play.playing {
        for x in [-5.5, 5.5] {
            let bar = Rect::from_center_size(middle + vec2(x, 0.0), vec2(5.5, 17.0));
            p.rect_filled(bar, 2.0, INK);
        }
    } else {
        let corners = [vec2(-5.0, -8.5), vec2(9.5, 0.0), vec2(-5.0, 8.5)];
        let corners = corners.map(|v| middle + v).to_vec();
        p.add(Shape::convex_polygon(corners, INK, Stroke::new(2.0, INK)));
    }
    look::focus(p, &response, r, 20.0);
    if response.clicked() {
        play.playing = !play.playing;
    }
    let text = format!("{:.2} s", play.at(c));
    let at = pos2(head.left() + 74.0, middle.y);
    look::text(
        p,
        at,
        Align2::LEFT_CENTER,
        &text,
        BLACK,
        17.0,
        Color32::WHITE,
    );
}

fn marks(p: &Painter, head: Rect, ruler: Ruler) {
    let step = ruler.step();
    let digits = if step < 0.1 || step == 0.25 { 2 } else { 1 };
    let bottom = head.bottom() - 6.0;
    let mut n = 0;
    while f64::from(n) * step / 2.0 <= ruler.length + 1e-9 {
        let t = f64::from(n) * step / 2.0;
        let x = ruler.x(t);
        let whole = n % 2 == 0;
        let top = bottom - if whole { 12.0 } else { 7.0 };
        p.line_segment([pos2(x, top), pos2(x, bottom)], Stroke::new(1.5, MIST));
        if whole {
            let at = pos2(x, bottom - 14.0);
            let text = format!("{t:.digits$}");
            look::text(p, at, Align2::CENTER_BOTTOM, &text, TEXT, 13.0, MIST);
        }
        n += 1;
    }
}

/// When an attack hits, and when the next strike may be asked for.
fn spans(p: &Painter, head: Rect, bottom: f32, ruler: Ruler, clip: &Clip) {
    let Some(action) = &clip.action else { return };
    let spans = [
        (action.combo, SKY_TOP, "next strike", 0.0),
        (action.active, HIT, "hits", 8.0),
    ];
    for (span, color, name, up) in spans {
        let Some([a, b]) = span else { continue };
        let y = head.bottom() - up;
        let r = Rect::from_min_max(pos2(ruler.x(a), y - 7.0), pos2(ruler.x(b), y));
        if name == "hits" {
            p.rect_filled(r.with_max_y(bottom), 0.0, color.gamma_multiply(0.14));
        }
        p.rect_filled(r, 3.5, color);
        let light = color.lerp_to_gamma(Color32::WHITE, 0.5);
        let at = pos2(r.right() + 6.0, r.center().y);
        look::text(p, at, Align2::LEFT_CENTER, name, BOLD, 12.5, light);
    }
}

fn draw_layer(
    p: &Painter,
    row: Rect,
    ruler: Ruler,
    clip: &Clip,
    layer: &Layer,
    own: bool,
    on: bool,
) {
    let ground = if on {
        PIN.gamma_multiply(0.2)
    } else {
        INK.gamma_multiply(0.25)
    };
    p.rect_filled(row, 0.0, ground);
    let at = pos2(row.left() + 24.0, row.center().y);
    let color = match (on, own) {
        (true, _) => PIN,
        (false, true) => Color32::WHITE,
        (false, false) => MIST.gamma_multiply(0.75),
    };
    let weight = if on { BLACK } else { TEXT };
    let names = p.with_clip_rect(p.clip_rect().intersect(row.with_max_x(ruler.left - 12.0)));
    look::text(
        &names,
        at,
        Align2::LEFT_CENTER,
        &layer.name,
        weight,
        15.5,
        color,
    );
    let color = match (on, own) {
        (true, _) => PIN,
        (_, true) => Color32::from_rgb(0xe6, 0xb0, 0x9a),
        (_, false) => Color32::from_rgb(0x9b, 0x78, 0x86),
    };
    // Of a pair only the number that moves more is drawn.
    let part = |t: &Track| {
        let spread = |i: usize| {
            let all = t.values.iter().map(|v| v[i]);
            let (low, high) = all.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
            high - low
        };
        usize::from(spread(1) > spread(0))
    };
    const POINTS: usize = 160;
    let lines: Vec<(usize, Vec<f64>)> = layer
        .tracks
        .iter()
        .map(|t| {
            let i = part(t);
            let at = |k: usize| clip.length * k as f64 / POINTS as f64;
            // The very end of a loop is its beginning again.
            let end = clip.length * (1.0 - 1e-6);
            let value = |k| t.at(at(k).min(end), clip.length, clip.looped)[i];
            (i, (0..=POINTS).map(value).collect())
        })
        .collect();
    let all = lines.iter().flat_map(|l| &l.1);
    let (low, high) = all.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
    let height = |v: f64| {
        let part = if high - low > 1e-6 {
            (v - low) / (high - low)
        } else {
            0.5
        };
        row.bottom() - 6.0 - (row.height() - 12.0) * part as f32
    };
    for (n, ((i, line), track)) in lines.iter().zip(&layer.tracks).enumerate() {
        let at = |k: usize| ruler.x(clip.length * k as f64 / POINTS as f64);
        let points = line.iter().enumerate();
        let points: Vec<Pos2> = points.map(|(k, v)| pos2(at(k), height(*v))).collect();
        if n == 0 {
            let mut mesh = Mesh::default();
            for (k, q) in points.iter().enumerate() {
                let ends = [*q, pos2(q.x, row.bottom())];
                let colors = [color.gamma_multiply(0.3), color.gamma_multiply(0.06)];
                look::band(&mut mesh, k, ends, colors);
            }
            p.add(Shape::mesh(mesh));
        }
        let weight = if n == 0 { 1.0 } else { 0.5 };
        p.add(Shape::line(
            points,
            Stroke::new(1.7, color.gamma_multiply(weight)),
        ));
        // Waves have no keys of their own.
        if n > 0 || track.smooth {
            continue;
        }
        for (t, v) in track.times.iter().zip(&track.values) {
            let at = pos2(ruler.x(*t), height(v[*i]));
            if own {
                look::pin(p, at, 5.0, PIN);
            } else {
                p.circle(at, 4.5, DEEP, Stroke::new(1.8, color));
            }
        }
    }
}

/// The flag at the surface and the line through all layers.
fn now(p: &Painter, r: Rect, x: f32, second: f64) {
    let line = [pos2(x, r.top() - 8.0), pos2(x, r.bottom())];
    p.line_segment(line, Stroke::new(2.0, Color32::WHITE));
    let text = p.layout_no_wrap(format!("{second:.2}"), look::font(BLACK, 14.0), INK);
    let flag = Align2::CENTER_CENTER.anchor_size(pos2(x, r.top() - 1.0), text.size());
    let edge = Stroke::new(2.0, INK);
    let around = flag.expand2(vec2(8.0, 2.0));
    p.rect(around, 9.0, Color32::WHITE, edge, StrokeKind::Outside);
    p.galley(flag.min, text, INK);
}
