//! The values of the layers as curves. Those of one group that count the same stand together, the chosen one in the accent.

use bonekit_play::{Character, Clip};
use eframe::egui::{
    Align2, Color32, CursorIcon, Pos2, Rect, Role, Sense, Shape, Stroke, Ui, WidgetInfo, pos2, vec2,
};

use crate::clicks;
use crate::earth::{Grab, Group, Layer, Ruler, Soil, Touch, Unit};
use crate::icons::icon;
use crate::look::{self, ACCENT_LIGHT, EDGE, LINE, MUTED, PANEL, TEXT};
use crate::playback::Playback;

/// For layers that are not chosen: pale, so that only the one in hand stands out, and no blue, which is for what others
/// have changed.
const COLORS: [Color32; 6] = [
    Color32::from_rgb(0xa5, 0x9b, 0xc2),
    Color32::from_rgb(0x84, 0xad, 0xa6),
    Color32::from_rgb(0xa6, 0xa6, 0xab),
    Color32::from_rgb(0xb8, 0x93, 0xa4),
    Color32::from_rgb(0x98, 0xab, 0x86),
    Color32::from_rgb(0xb5, 0x9d, 0x80),
];
/// How near the pointer has to be to a key.
const REACH: f32 = 10.0;
const POINTS: usize = 240;

/// One number of a layer over the clip.
pub struct Line {
    pub layer: String,
    pub color: Color32,
    /// The bone of a chain, or across and down of a pair.
    part: usize,
    unit: Unit,
    chosen: bool,
    /// "across" and "down" of a pair.
    name: &'static str,
    /// Evenly from the beginning to the end.
    values: Vec<f64>,
    /// Second and value. None for a wave.
    keys: Vec<[f64; 2]>,
}

/// The curves that are shown for the chosen layer, or for the first one.
pub fn lines(c: &Character, clip: &Clip, groups: &[Group], chosen: Option<&str>) -> Vec<Line> {
    let has = |g: &&Group| g.layers.iter().any(|l| Some(&l.name[..]) == chosen);
    let Some(group) = groups.iter().find(has).or(groups.first()) else {
        return vec![];
    };
    let first = group
        .layers
        .iter()
        .find(|l| Some(&l.name[..]) == chosen)
        .or(group.layers.first());
    let Some(first) = first else { return vec![] };
    let mut out = vec![];
    let mut colors = COLORS.into_iter().cycle();
    // The chosen one last, so that it lies on top.
    let others = group.layers.iter().filter(|l| l.unit == first.unit);
    let others = others.filter(|l| l.name != first.name);
    for layer in others.chain([first]) {
        let on = layer.name == first.name && chosen.is_some();
        let color = if on {
            ACCENT_LIGHT
        } else {
            colors.next().expect("it goes round")
        };
        out.extend(of(c, clip, layer, color, on));
    }
    out
}

fn of(c: &Character, clip: &Clip, layer: &Layer, color: Color32, chosen: bool) -> Vec<Line> {
    let mut out = vec![];
    // The very end of a loop is its beginning again.
    let end = clip.length * (1.0 - 1e-6);
    for (n, track) in layer.tracks.iter().enumerate() {
        // Of a chain that is not chosen the first bone is enough.
        if n > 0 && !chosen {
            break;
        }
        let two = c.channels[track.channel].two;
        for i in 0..if two { 2 } else { 1 } {
            let at = |k: usize| (clip.length * k as f64 / POINTS as f64).min(end);
            let value = |k| track.at(at(k), clip.length, clip.looped)[i];
            let keys = track.times.iter().zip(&track.values);
            let keys = keys.filter(|_| !track.smooth).map(|(t, v)| [*t, v[i]]);
            out.push(Line {
                layer: layer.name.clone(),
                color,
                part: if two { i } else { n },
                unit: layer.unit,
                chosen,
                name: if two { ["across", "down"][i] } else { "" },
                values: (0..=POINTS).map(value).collect(),
                keys: keys.collect(),
            });
        }
    }
    out
}

/// Lowest and highest value, with room around them.
fn range(lines: &[Line]) -> [f64; 2] {
    let all = lines.iter().flat_map(|l| &l.values).copied();
    let (low, high) = all.fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(v), b.max(v)));
    if low > high {
        return [0.0, 1.0];
    }
    let least = match lines[0].unit {
        Unit::Degrees | Unit::Px => 10.0,
        _ => 0.2,
    };
    let room = (high - low).max(least) * 0.14;
    let middle = (low + high) / 2.0;
    let half = (high - low).max(least) / 2.0 + room;
    [middle - half, middle + half]
}

fn says(unit: Unit, value: f64) -> String {
    match unit {
        Unit::Degrees => format!("{}°", look::figure(value, 1)),
        Unit::Px => look::figure(value, 1),
        _ => look::figure(value, 2),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &Ui,
    r: Rect,
    ruler: Ruler,
    c: &Character,
    play: &mut Playback,
    soil: &mut Soil,
    lines: &[Line],
    chosen: Option<&str>,
    editing: bool,
) -> Option<Touch> {
    let p = ui.painter().with_clip_rect(r);
    let first = lines.first()?;
    let unit = first.unit;
    let [low, high] = soil.range.unwrap_or_else(|| range(lines));
    let k = r.height() / (high - low) as f32;
    let y = |v: f64| r.bottom() - (v - low) as f32 * k;
    let clip = &c.clips[play.clip];

    // The grid, at round numbers.
    let steps: &[f64] = match unit {
        Unit::Degrees => &[1.0, 5.0, 15.0, 30.0, 45.0, 90.0, 180.0],
        _ => &[
            0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0,
        ],
    };
    let step = steps
        .iter()
        .find(|s| **s as f32 * k >= 26.0)
        .unwrap_or(&360.0);
    for n in (low / step).ceil() as i32..=(high / step).floor() as i32 {
        let value = f64::from(n) * step;
        let color = if n == 0 { EDGE } else { LINE };
        look::hair_across(&p, r.x_range(), y(value), color);
        let text = match unit {
            Unit::Degrees => format!("{}°", look::figure(value, 0)),
            _ => look::figure(value, 2),
        };
        let at = pos2(r.left() + 6.0, y(value) - 2.0);
        // A number under a key cannot be read, and the others say the same.
        let place = Rect::from_min_max(at - vec2(6.0, 12.0), at + vec2(28.0, 0.0)).expand(5.0);
        let mut keys = lines.iter().flat_map(|l| &l.keys);
        if !keys.any(|[t, v]| place.contains(pos2(ruler.x(*t), y(*v)))) {
            look::text(&p, at, Align2::LEFT_BOTTOM, &text, TEXT, 10.0, MUTED);
        }
    }
    let mut t = 0.0;
    while t <= ruler_end(clip) {
        look::hair_down(&p, ruler.x(t), r.y_range(), LINE);
        t += ruler.step();
    }

    for line in lines {
        let x = |k: usize| ruler.x(clip.length * k as f64 / POINTS as f64);
        let points = line.values.iter().enumerate();
        let points: Vec<Pos2> = points.map(|(k, v)| pos2(x(k), y(*v))).collect();
        // The second number of a pair, and the further bones of a chain, are thinner.
        let (width, strength) = match (line.chosen, line.part) {
            (true, 0) => (2.0, 1.0),
            (true, _) => (1.5, 0.6),
            (false, _) => (1.5, 0.75),
        };
        let color = line.color.gamma_multiply(strength);
        p.add(Shape::line(points, Stroke::new(width, color)));
        if line.chosen && !line.name.is_empty() {
            let at = pos2(ruler.x(clip.length) - 6.0, y(line.values[POINTS]) - 4.0);
            look::text(&p, at, Align2::RIGHT_BOTTOM, line.name, TEXT, 10.0, color);
        }
        for [t, v] in &line.keys {
            let at = pos2(ruler.x(*t), y(*v));
            let here = line.chosen && (play.at(c) - t).abs() < 0.005;
            match here {
                true => look::diamond(&p, at, 12.0, ACCENT_LIGHT),
                false => {
                    look::diamond(&p, at, 11.5, PANEL);
                    icon(&p, at, "diamond", 11.0, color);
                }
            }
        }
    }

    let response = ui.interact(r, ui.scope_id().with("curves"), Sense::click_and_drag());
    let name = "Values over the clip";
    response.widget_info(|| WidgetInfo::labeled(Role::Slider, true, name));
    let under = |at: Pos2| {
        let keys = lines
            .iter()
            .flat_map(|l| l.keys.iter().map(move |key| (l, *key)));
        let far = |key: &(&Line, [f64; 2])| {
            let d = pos2(ruler.x(key.1[0]), y(key.1[1])).distance(at);
            // Of two on one spot the chosen one is meant.
            d - if key.0.chosen { 3.0 } else { 0.0 }
        };
        let near = keys.min_by(|a, b| far(a).total_cmp(&far(b)));
        near.filter(|key| far(key) < REACH)
    };
    let here = response.interact_pointer_pos().or(response.hover_pos());
    let held = match &soil.grab {
        Some(Grab::Point {
            layer, part, from, ..
        }) => lines
            .iter()
            .find(|l| l.layer == *layer && l.part == *part)
            .and_then(|l| {
                let near = |key: &&[f64; 2]| (key[0] - from).abs();
                let key = l.keys.iter().min_by(|a, b| near(a).total_cmp(&near(b)));
                Some((l, *key?))
            }),
        _ => response.hover_pos().and_then(under),
    };
    if let Some((line, [t, v])) = held {
        ui.set_cursor_icon(CursorIcon::Grab);
        let at = pos2(ruler.x(t), y(v)) + vec2(10.0, -12.0);
        let text = format!("{} at {t:.2} s", says(line.unit, v));
        look::tag(&p, at, Align2::LEFT_BOTTOM, &text);
    }
    let seek = |play: &mut Playback, at: Pos2| play.seek(c, ruler.second(at.x));
    if !editing {
        if let Some(at) = here.filter(|_| response.clicked() || response.dragged()) {
            seek(play, at);
        }
        return None;
    }
    if response.drag_started() {
        let press = ui.input(|i| i.pointer.press_origin())?;
        soil.grab = under(press).map(|(line, [from, value])| Grab::Point {
            layer: line.layer.clone(),
            part: line.part,
            from,
            value,
            press,
            up: None,
        });
        soil.range = soil.grab.is_some().then_some([low, high]);
    }
    if response.drag_stopped() {
        soil.range = None;
        return soil.grab.take().map(|_| Touch::Done);
    }
    if response.dragged() {
        let at = here?;
        let Some(Grab::Point {
            layer,
            part,
            from,
            value,
            press,
            up,
        }) = &mut soil.grab
        else {
            seek(play, at);
            return None;
        };
        let by = at - *press;
        if up.is_none() && by.length() > 4.0 {
            *up = Some(by.y.abs() > by.x.abs());
        }
        return match up {
            None => None,
            Some(true) => Some(Touch::Value {
                layer: layer.clone(),
                part: *part,
                second: *from,
                value: *value - f64::from(by.y / k),
            }),
            Some(false) => Some(Touch::Key {
                layer: layer.clone(),
                from: *from,
                to: ruler.second(at.x),
                all: ui.input(|i| i.modifiers.shift),
            }),
        };
    }
    let at = here?;
    if clicks::twice(&response) {
        let layer = chosen.map_or_else(|| first.layer.clone(), String::from);
        return Some(Touch::Add(layer, ruler.second(at.x)));
    }
    if response.clicked() {
        match under(at) {
            Some((line, [t, _])) => return Some(Touch::Choose(line.layer.clone(), Some(t))),
            None => seek(play, at),
        }
    }
    None
}

fn ruler_end(clip: &Clip) -> f64 {
    clip.length + 1e-9
}
