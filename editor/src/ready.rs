//! "Add a movement": the ready-made movements on a wall, each played by the character itself, and one press gives it one.
//! Where the arms of a drawing are nobody has to write down: they are pressed once.

use std::panic::catch_unwind;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, OnceLock, Weak};

use bonekit_core::{Scene, edit};
use bonekit_moves::{Body, Choice, Movement, Side, Size, Speed};
use bonekit_play::{Batch, Character, Frame, Layer, Pose, TICK};
use eframe::egui::{
    self, Align2, Color32, Key, Modifiers, Pos2, Rect, Response, ScrollArea, Sense, Shape, Stroke,
    StrokeKind, Ui, WidgetInfo, pos2, vec2,
};
use kurbo::Point;

use crate::app::Shown;
use crate::arms::{self, Arm};
use crate::clips;
use crate::document::Document;
use crate::draw;
use crate::faces::{self, Face, Mouth};
use crate::gallery::figure;
use crate::icons::icon;
use crate::look::{self, BOLD, BRIGHT, MEDIUM, MUTED, SIZE, SOFT, TEXT, TITLE, Weight};
use crate::paint::{Atlas, Canvas, Painter, View};
use crate::playback::Playback;

/// Px between two cards, across and down, below a card for its name, how wide one is at least, and how many are in a row.
const BETWEEN: [f32; 2] = [12.0, 12.0];
const NAME: f32 = 28.0;
const LEAST: f32 = 150.0;
const ROW: usize = 6;
/// This part of a card stays free at each of its edges, whatever moves on it.
const EDGE: f32 = 0.03;
/// The four groups, as the movements name them.
const GROUPS: [&str; 4] = ["All", "Say", "Feel", "Move"];
/// Seconds that it is said what has just come.
const SAYS: f64 = 7.0;
const BLUE: Color32 = Color32::from_rgb(0x2f, 0x6f, 0xe4);

/// What every character with legs can do from its first minute, by the clips that show it.
const LEGS: [(&str, &[&str]); 6] = [
    ("Walk", &["walk"]),
    ("Run", &["run"]),
    ("Jump", &["rise", "top", "fall", "land"]),
    ("Strike", &["attack"]),
    ("Get hurt", &["hurt"]),
    ("Fall and get up", &["defeated", "get_up"]),
];

/// These draw a mouth and eyes as well, so it has to be known where the face is.
const FACES: [&str; 4] = ["angry", "laugh", "sneeze", "dizzy"];

/// What a press on a card does.
enum Does {
    /// The two files with the movement in them, and the name of the new clip.
    Adds([String; 2], String),
    /// It is there already, under this name.
    Has(String),
    /// Nothing yet: it needs this, which may be drawn already.
    Needs(Need),
}

#[derive(Clone, Copy, PartialEq)]
enum Need {
    Arm,
    Face,
}

impl Need {
    fn name(self) -> &'static str {
        match self {
            Need::Arm => "needs an arm",
            Need::Face => "needs a face",
        }
    }
}

type Reach = OnceLock<[f32; 4]>;

struct Card {
    name: String,
    group: String,
    does: Does,
    plays: Plays,
    /// Where something of it is seen in some moment, in units of the drawing: left, top, right, bottom. It takes long to
    /// find out, and until then the card stands in its place without a picture.
    reach: Arc<Reach>,
    canvas: Option<(Canvas, View)>,
    /// The picture of the card that stood here before the character was changed.
    before: Option<(Canvas, View)>,
    fresh: bool,
}

/// What a card shows, moment by moment.
struct Plays {
    /// One after the other.
    clips: Vec<usize>,
    play: Playback,
    seconds: f64,
}

/// What is worked out beside the window: the character with every movement that it can make.
struct Found {
    c: Arc<Character>,
    cards: Vec<Card>,
    /// Why some do not fit, for those that no arm would help.
    not: Vec<(String, String)>,
    legs: bool,
    ui: bool,
}

struct Wall {
    found: Found,
    atlas: Atlas,
    ground: Color32,
}

/// The arms are being shown, or the face.
struct Shows {
    /// None for the arms.
    face: Option<Face>,
    /// The eyes are known, and now it is about the mouth.
    at_mouth: bool,
    /// The drawing whose shapes these are.
    drawing: String,
    /// The same with nothing folded away, which is what the shapes are numbered in.
    open: String,
    scene: Arc<Scene>,
    picture: Option<([u32; 2], Canvas)>,
    arms: Vec<Arm>,
    /// The joint that the hand holds.
    held: Option<usize>,
    says: Option<String>,
    /// Where its shapes lie, and what each could be for the face as it is shown so far, for the keyboard.
    places: faces::Places,
    pieces: Option<(Face, bool, Vec<Vec<usize>>)>,
}

impl Shows {
    fn of(document: &mut Document, what: Need) -> Result<Shows, String> {
        let open = edit::unfold(&document.drawing).unwrap_or_else(|_| document.drawing.clone());
        let scene = match open == document.drawing {
            true => document.scene()?,
            false => Arc::new(Scene::read(&open, None)?),
        };
        Ok(Shows {
            face: (what == Need::Face).then(Face::default),
            at_mouth: false,
            drawing: document.drawing.clone(),
            open,
            places: faces::Places::of(&scene),
            pieces: None,
            scene,
            picture: None,
            arms: vec![],
            held: None,
            says: None,
        })
    }
}

pub enum Pressed {
    /// The two files with the movement, and the name of its clip.
    Added([String; 2], String),
    /// This clip is to be seen.
    Plays(String),
    /// The two files with the arms, or the face.
    Armed([String; 2]),
    Leaves,
}

#[derive(Default)]
pub struct Ready {
    pub open: bool,
    group: usize,
    looks: Option<(u64, Receiver<Result<Found, String>>)>,
    wall: Option<(u64, Result<Wall, String>)>,
    /// Every card on it had its picture in the last frame.
    whole: bool,
    shows: Option<Shows>,
    /// The card that was pressed while the character had just changed. It counts as soon as that is worked out.
    waits: Option<String>,
    /// So many arms were shown just now.
    armed: usize,
    /// The face was shown just now.
    faced: bool,
    /// Somebody has said that there is no face, so what the stars alone can say is enough.
    faceless: bool,
    /// The clip that came last, and since when.
    pub came: Option<(String, f64)>,
    /// What was chosen for the clip in view, for this version of the character.
    chosen: Option<((u64, String), Option<Chosen>)>,
}

#[derive(Clone)]
struct Chosen {
    movement: &'static Movement,
    choice: Choice,
    /// The arm that does it if nobody has said which. None if there is no choice.
    usual: Option<Side>,
}

/// Tries every movement on what these two files say.
fn find(name: &str, [data, drawing]: [String; 2], faceless: bool) -> Result<Found, String> {
    let texts = match data.trim().is_empty() {
        true => arms::stand(&drawing, &[])?,
        false => [data, drawing],
    };
    let build = |[data, drawing]: &[String; 2]| {
        let built = bonekit_core::compile_text(name, data, drawing);
        let built = built.map_err(|p| p.first().map(ToString::to_string).unwrap_or_default())?;
        Character::read(&built.bytes)
    };
    let c = build(&texts)?;
    let both = [&texts[0][..], &texts[1]];
    let body = Body::of(&c, both);
    let bare = body.arms.is_empty() && body.paws.is_empty() && !body.ui;
    let mut all = texts.clone();
    let (mut cards, mut not) = (vec![], vec![]);
    let card = |name: &str, group: &str, does, clips: Vec<String>| {
        (name.to_string(), group.to_string(), does, clips)
    };
    // A face that nobody has shown may be there all the same, and would smile under the stars.
    let asks = !body.ui && !body.has_face();
    let said = faceless || c.bone("dizzy_star_a").is_some();
    for m in bonekit_moves::all() {
        if asks && FACES.contains(&&m.id[..]) && !(said && m.id == "dizzy") {
            let clips = vec!["idle".into()];
            cards.push(card(&m.name, &m.group, Does::Needs(Need::Face), clips));
            continue;
        }
        let done = bonekit_moves::add(both, &body, m, Choice::default());
        match (done, body.fits(m)) {
            (Ok((new, clip)), _) => {
                let on_all = bonekit_moves::add([&all[0], &all[1]], &body, m, Choice::default())?;
                all = on_all.0;
                cards.push(card(
                    &m.name,
                    &m.group,
                    Does::Adds(new, clip),
                    vec![on_all.1],
                ));
            }
            (_, Err(why)) if bare && why == "needs an arm" => {
                cards.push(card(
                    &m.name,
                    &m.group,
                    Does::Needs(Need::Arm),
                    vec!["idle".into()],
                ));
            }
            (Err(why), _) => not.push((m.name.clone(), why)),
        }
    }
    let legs = !c.is_mascot() && !c.legs.is_empty();
    for (name, clips) in LEGS.iter().filter(|_| legs) {
        let there: Vec<String> = clips.iter().map(|n| n.to_string()).collect();
        if there.iter().all(|n| c.clip(n).is_some()) {
            cards.push(card(name, "", Does::Has(clips[0].into()), there));
        }
    }
    let ui = body.ui;
    let c = build(&all)?;
    let cards = cards.into_iter().map(|(name, group, does, clips)| {
        let clips: Vec<usize> = clips.iter().filter_map(|n| c.clip(n)).collect();
        Card {
            name,
            group,
            does,
            reach: Arc::default(),
            plays: Plays::new(&clips),
            canvas: None,
            before: None,
            fresh: false,
        }
    });
    let cards: Vec<Card> = cards.collect();
    Ok(Found {
        c: Arc::new(c),
        cards,
        not,
        legs,
        ui,
    })
}

/// The cards of a wall that still have to be measured.
struct Measures {
    c: Arc<Character>,
    /// What each plays, and where to write it down.
    cards: Vec<(Vec<usize>, Weak<Reach>)>,
}

impl Measures {
    fn of(found: &Found) -> Measures {
        let c = found.c.clone();
        let card = |card: &Card| (card.plays.clips.clone(), Arc::downgrade(&card.reach));
        let mut cards: Vec<_> = found.cards.iter().map(card).collect();
        let long = |clips: &[usize]| clips.iter().map(|i| c.clips[*i].length).sum::<f64>();
        cards.sort_by(|a, b| long(&a.0).total_cmp(&long(&b.0)));
        Measures { c, cards }
    }

    /// On all cores, since a rich character with all its movements would take one of them seconds. The quick ones come
    /// first, and `tell` is called after each.
    fn run(&self, tell: impl Fn() + Sync) {
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..cores.min(self.cards.len()) {
                s.spawn(|| {
                    while let Some((clips, reach)) = self.cards.get(next.fetch_add(1, Relaxed)) {
                        // The wall may have gone meanwhile.
                        let Some(reach) = reach.upgrade() else {
                            continue;
                        };
                        let measured = catch_unwind(|| Plays::new(clips).reach(&self.c));
                        // It stands there as large as on all others if that has failed.
                        let _ = reach.set(measured.unwrap_or([0.0, -1.0, 1.0, 0.0]));
                        tell();
                    }
                });
            }
        });
    }
}

/// Why these are not offered, each reason once.
fn reasons(not: &[(String, String)]) -> String {
    let mut whys: Vec<(&str, Vec<&str>)> = vec![];
    for (name, why) in not {
        match whys.iter_mut().find(|w| w.0 == why) {
            Some((_, names)) => names.push(name),
            None => whys.push((why, vec![name])),
        }
    }
    let one = |(why, names): &(&str, Vec<&str>)| match &names[..] {
        [name] => format!("{name} {why}."),
        [first @ .., last] => {
            let why = why.replacen("needs ", "need ", 1);
            format!("{} and {last} {why}.", first.join(", "))
        }
        [] => String::new(),
    };
    whys.iter().map(one).collect::<Vec<_>>().join(" ")
}

impl Plays {
    fn new(clips: &[usize]) -> Plays {
        let mut play = Playback::default();
        play.choose(clips.first().copied().unwrap_or(0));
        Plays {
            clips: clips.to_vec(),
            play,
            seconds: 0.0,
        }
    }

    fn pass(&mut self, c: &Character, dt: f64) {
        if self.seconds == 0.0 && self.clips.len() == 1 {
            // It goes on from the moment in which it stood.
            let clip = self.play.clip;
            self.play.seek(c, clips::telling(c, &c.clips[clip]));
            self.play.playing = true;
        }
        self.play.pass(dt);
        self.seconds += dt;
    }

    fn frame(&mut self, c: &Character) -> Frame {
        if self.clips.len() > 1 {
            let (pose, playing, high) = self.chain(c);
            let mut frame = c.frame(&pose, playing);
            // The shadow comes first and stays on the ground.
            for v in frame.vertices.iter_mut().skip(c.shadow.points.len()) {
                v.at[1] -= high as f32;
            }
            return frame;
        }
        if self.seconds == 0.0 {
            // Until it plays it stands in the moment that tells most.
            let clip = self.play.clip;
            let second = clips::telling(c, &c.clips[clip]);
            return c.frame(&c.pose(clip, second), Some((clip, second)));
        }
        let now = self.play.now(c);
        c.frame(&now.pose, now.playing)
    }

    /// Plays all of it twice, since a tail swings on from the first time, and a short one oftener: every round starts in
    /// another moment of standing still, so it goes on for longer than that takes. What swings a little farther after
    /// that has the room at the edge of the card.
    fn reach(mut self, c: &Character) -> [f32; 4] {
        let long: f64 = self.clips.iter().map(|i| c.clips[*i].length).sum();
        let mut out = seen(&self.frame(c));
        while self.seconds < (2.0 * (long + 0.6)).max(7.0) {
            // Where a round starts it can jump, and on the way it can be lower than before and after.
            let jumps = self.play.at(c) < TICK;
            self.pass(c, if jumps { TICK / 6.0 } else { TICK });
            let now = seen(&self.frame(c));
            out = [
                out[0].min(now[0]),
                out[1].min(now[1]),
                out[2].max(now[2]),
                out[3].max(now[3]),
            ];
        }
        out
    }

    /// Several clips as one: each goes on where the one before ends, and a jump leaves the ground. Gives how high it is
    /// too.
    fn chain(&self, c: &Character) -> (Pose, Option<(usize, f64)>, f64) {
        let long = |i: &usize| match &c.clips[*i].name[..] {
            "rise" | "fall" => 0.24,
            "top" => 0.12,
            _ => c.clips[*i].length,
        };
        let whole: f64 = self.clips.iter().map(long).sum::<f64>() + 0.6;
        let mut at = self.seconds % whole;
        let in_the_air = 0.6;
        let high = match self.clips.len() {
            4 if at < in_the_air => {
                let tall = -f64::from(crate::stage::usual(c)[0][1]);
                1.36 * tall * (at / in_the_air) * (1.0 - at / in_the_air)
            }
            _ => 0.0,
        };
        let mut before: Option<Pose> = None;
        for clip in &self.clips {
            let own = long(clip);
            if at < own {
                let pose = c.pose(*clip, at);
                let pose = match before {
                    Some(last) if at < 0.08 => last.towards(&pose, at / 0.08),
                    _ => pose,
                };
                return (pose, Some((*clip, at)), high);
            }
            before = Some(c.pose(*clip, own));
            at -= own;
        }
        let idle = c.pose(c.clip("idle").unwrap_or(0), 0.0);
        let pose = match before {
            Some(last) if at < 0.2 => last.towards(&idle, at / 0.2),
            _ => idle,
        };
        (pose, None, high)
    }
}

/// Where something is seen: left, top, right, bottom. What only shows through an eye lies inside of it.
fn seen(frame: &Frame) -> [f32; 4] {
    let shown = |b: &&Batch| b.layer == Layer::Body && b.alpha > 0.0;
    let mut out = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    for b in frame.batches.iter().filter(shown) {
        for i in &frame.indices[b.first as usize..][..b.count as usize] {
            let v = &frame.vertices[*i as usize];
            if v.solid > 0.0 {
                let [x, y] = v.at;
                out = [out[0].min(x), out[1].min(y), out[2].max(x), out[3].max(y)];
            }
        }
    }
    out
}

/// How a character stands on a card of this size: as on all others, and only as much smaller or to the side as its
/// farthest moment needs.
fn fit(c: &Character, reach: [f32; 4], size: [u32; 2]) -> View {
    // A little smaller than it could, so that there is room for arms that go up.
    let inner = size.map(|n| (n as f32 * 0.9).max(1.0) as u32);
    let mut view = clips::scene(c, c.clip("idle").unwrap_or(0), inner).1;
    view.shift[0] += (size[0] - inner[0]) as f32 * 0.5;
    view.shift[1] += (size[1] - inner[1]) as f32 * 0.75;
    let [left, top, right, bottom] = reach;
    let room = size.map(|n| n as f32 * (1.0 - 2.0 * EDGE));
    let was = view.scale[0];
    let scale = was
        .min(room[0] / (right - left))
        .min(room[1] / (bottom - top));
    view.scale = [scale; 2];
    // The middle of the card stays the middle of the character.
    let half = size[0] as f32 / 2.0;
    view.shift[0] = half + (view.shift[0] - half) * scale / was;
    for (axis, (from, to)) in [(left, right), (top, bottom)].into_iter().enumerate() {
        let edge = size[axis] as f32 * EDGE;
        let least = edge - from * scale;
        let most = size[axis] as f32 - edge - to * scale;
        view.shift[axis] = view.shift[axis].min(most).max(least);
    }
    view
}

impl Card {
    fn paint(
        &mut self,
        p: &egui::Painter,
        r: Rect,
        painter: &Painter,
        wall: (&Character, &Atlas),
        dt: Option<f64>,
    ) {
        let (c, atlas) = wall;
        // Lines this small stay smooth only if they are painted larger than they are shown.
        let fine = if p.pixels_per_point() < 1.5 { 2.0 } else { 1.0 };
        let size = (r.size() * p.pixels_per_point() * fine).round();
        let size = [size.x, size.y].map(|n| n.max(1.0) as u32);
        let Some(reach) = self.reach.get() else {
            if let Some((canvas, _)) = &self.before {
                p.image(canvas.id, r, look::whole(), Color32::WHITE);
            }
            return;
        };
        self.before = None;
        if self.canvas.as_ref().is_none_or(|c| c.0.size() != size) {
            let view = fit(c, *reach, size);
            self.canvas = Some((painter.canvas(size), view));
            self.fresh = false;
        }
        if let Some(dt) = dt {
            self.plays.pass(c, dt);
            self.fresh = false;
        }
        let Some((canvas, view)) = &mut self.canvas else {
            return;
        };
        if !std::mem::replace(&mut self.fresh, true) {
            let frame = self.plays.frame(c);
            let clear = Some(eframe::wgpu::Color::TRANSPARENT);
            painter.draw(&frame, atlas, canvas, *view, clear);
        }
        p.image(canvas.id, r, look::whole(), Color32::WHITE);
    }
}

/// Words behind each other, the first ones brighter. Gives where the others lie: below each other where the room ends.
fn line(ui: &Ui, at: Pos2, first: &str, then: &str) -> Rect {
    let p = ui.painter();
    let end = look::text(p, at, Align2::LEFT_CENTER, first, MEDIUM, SIZE, BRIGHT);
    let at = pos2(end.right() + 12.0, end.top());
    let room = (ui.clip_rect().right() - at.x - 24.0).max(200.0);
    let words = p.layout(then.into(), look::font(TEXT, SIZE), SOFT, room);
    let r = Rect::from_min_size(at, words.size());
    p.galley(at, words, SOFT);
    let whole = end.union(r);
    let heard = ui.interact(whole, ui.scope_id().with(("line", first)), Sense::hover());
    heard.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, format!("{first} {then}")));
    r
}

/// The button that opens the wall. Its edge is lit while the wall is open.
pub fn button(ui: &Ui, r: Rect, open: bool) -> Response {
    let response = look::press(ui, r, "Add a movement", Some(open));
    let p = ui.painter();
    let light = open || response.hovered();
    p.rect_filled(r, 8.0, if light { look::CHOSEN } else { look::HOVER });
    let edge = if open { look::ACCENT_LIGHT } else { look::EDGE };
    p.rect_stroke(r, 8.0, Stroke::new(1.0, edge), StrokeKind::Inside);
    let y = r.center().y;
    icon(
        p,
        pos2(r.left() + 19.0, y),
        "plus",
        15.0,
        look::ACCENT_LIGHT,
    );
    let at = pos2(r.left() + 36.0, y);
    look::text(
        p,
        at,
        Align2::LEFT_CENTER,
        "Add a movement",
        MEDIUM,
        SIZE,
        BRIGHT,
    );
    look::focus(p, &response, r, 8.0);
    response
}

const BACK: &str = "Go back";
const ONE_EYE: &str = "There is only one";
const FACELESS: &str = "It has no face";
const MOUTHLESS: &str = "It has no mouth";

/// What cannot be built is said, and nothing has changed.
fn built(document: &Document, made: Result<[String; 2], String>) -> Result<[String; 2], String> {
    let texts = made?;
    match bonekit_core::compile_text(&document.name, &texts[0], &texts[1]) {
        Ok(_) => Ok(texts),
        Err(p) => Err(p.first().map(ToString::to_string).unwrap_or_default()),
    }
}

/// The drawing as large as it fits, on which something is shown.
struct Stage {
    p: egui::Painter,
    sheet: Rect,
    scale: f64,
    /// Of the drawing.
    middle: Pos2,
}

impl Stage {
    fn of(ui: &Ui, r: Rect, painter: &Painter, shows: &mut Shows) -> Option<Stage> {
        let scene = shows.scene.clone();
        let sheet = Rect::from_min_max(r.min + vec2(60.0, 72.0), r.max - vec2(60.0, 40.0));
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(sheet, 4.0, look::SHEET);
        let drawn = arms::whole(&scene)?;
        let room = sheet.shrink2(sheet.size() * 0.06);
        let scale = (f64::from(room.width()) / drawn.width())
            .min(f64::from(room.height()) / drawn.height());
        let seen = vec2(sheet.width() / scale as f32, sheet.height() / scale as f32);
        let middle = pos2(drawn.center().x as f32, drawn.center().y as f32);
        let size = (sheet.size() * ui.pixels_per_point()).round();
        let size = [size.x as u32, size.y as u32];
        if shows.picture.as_ref().is_none_or(|p| p.0 != size) {
            let frame = Rect::from_center_size(middle, seen);
            shows.picture = draw::part_of(painter, &scene, size, frame).map(|c| (size, c));
        }
        if let Some((_, canvas)) = &shows.picture {
            p.image(canvas.id, sheet, look::whole(), Color32::WHITE);
        }
        Some(Stage {
            p,
            sheet,
            scale,
            middle,
        })
    }

    fn on(&self, at: Point) -> Pos2 {
        let way = vec2(
            (at.x - f64::from(self.middle.x)) as f32,
            (at.y - f64::from(self.middle.y)) as f32,
        );
        self.sheet.center() + way * self.scale as f32
    }

    fn off(&self, at: Pos2) -> Point {
        let way = (at - self.sheet.center()) / self.scale as f32 + self.middle.to_vec2();
        Point::new(f64::from(way.x), f64::from(way.y))
    }

    fn light(&self, scene: &Scene, which: &[usize], color: Color32) {
        let mut mesh = egui::Mesh::default();
        for i in arms::inside(scene, which) {
            let own = &scene.elements[i].mesh;
            let first = mesh.vertices.len() as u32;
            for at in &own.points {
                mesh.colored_vertex(self.on(Point::new(at[0], at[1])), color);
            }
            let all = own.triangles.iter().flatten();
            mesh.indices.extend(all.map(|n| n + first));
        }
        self.p.add(Shape::mesh(mesh));
    }

    /// Words beside a place: at its left if `way` is below 0.
    fn tell(&self, says: &str, at: Pos2, way: f32) {
        let font = look::font(TEXT, SIZE);
        let words = self.p.layout_no_wrap(says.into(), font, Color32::WHITE);
        let size = words.size() + vec2(20.0, 10.0);
        let away = if way < 0.0 { -size.x - 24.0 } else { 24.0 };
        let corner = pos2(at.x + away, at.y - size.y / 2.0);
        let room = self.sheet.shrink(8.0);
        let corner = corner.clamp(room.min, (room.max - size).max(room.min));
        let place = Rect::from_min_size(corner, size);
        self.p.rect_filled(place, 6.0, BLUE);
        self.p
            .galley(corner + vec2(10.0, 5.0), words, Color32::WHITE);
    }

    /// What to do now, and the buttons for it. Gives the one that was pressed.
    fn bar(
        &self,
        ui: &mut Ui,
        r: Rect,
        [first, then]: [&str; 2],
        buttons: &[Option<&'static str>],
    ) -> Option<&'static str> {
        let p = &self.p;
        let wide = |s: &str, weight| {
            p.layout_no_wrap(s.into(), look::font(weight, SIZE), BRIGHT)
                .size()
                .x
        };
        let gap = if first.is_empty() { 0.0 } else { 10.0 };
        let words = wide(first, MEDIUM) + gap + wide(then, TEXT);
        let more: f32 = buttons
            .iter()
            .flatten()
            .map(|b| look::button_width(p, b, false) + 8.0)
            .sum();
        let bar = Rect::from_center_size(
            pos2(r.center().x, r.top() + 43.0),
            vec2(words + more + 30.0, 48.0),
        );
        look::float_round(p, bar, 10.0);
        p.rect_stroke(
            bar,
            10.0,
            Stroke::new(1.0, look::NEWS.gamma_multiply(0.5)),
            StrokeKind::Inside,
        );
        let mut x = bar.left() + 16.0;
        let y = bar.center().y;
        if !first.is_empty() {
            x = look::text(
                p,
                pos2(x, y),
                Align2::LEFT_CENTER,
                first,
                MEDIUM,
                SIZE,
                BRIGHT,
            )
            .right()
                + gap;
        }
        x = look::text(p, pos2(x, y), Align2::LEFT_CENTER, then, TEXT, SIZE, SOFT).right() + 10.0;
        let heard = ui.interact(bar, ui.scope_id().with("what to do"), Sense::hover());
        heard.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Label, true, format!("{first} {then}"))
        });
        let mut pressed = None;
        for name in buttons.iter().copied().flatten() {
            let size = vec2(look::button_width(p, name, false), look::BUTTON);
            let place = Rect::from_min_size(pos2(x, y - size.y / 2.0), size);
            let weight = if [BACK, FACELESS, MOUTHLESS].contains(&name) {
                Weight::Ghost
            } else {
                Weight::Solid
            };
            if look::button(ui, place, None, name, weight).clicked() {
                pressed = Some(name);
            }
            x += size.x + 8.0;
        }
        pressed
    }
}

impl Ready {
    pub fn close(&mut self) {
        (self.open, self.shows, self.armed) = (false, None, 0);
        self.faced = false;
        self.waits = None;
    }

    /// Whether everything that it shows by itself is there.
    pub fn is_ready(&self) -> bool {
        !self.open || (self.looks.is_none() && self.whole)
    }

    fn refresh(&mut self, ctx: &egui::Context, document: &Document, painter: &Painter) {
        let now = document.revision;
        if let Some((revision, looks)) = &self.looks
            && let Some(found) = match looks.try_recv() {
                Ok(found) => Some(found),
                Err(TryRecvError::Empty) => None,
                // Whoever was trying them has crashed, and nothing will come any more.
                Err(TryRecvError::Disconnected) => {
                    Some(Err("trying the movements has failed".into()))
                }
            }
        {
            let old = self.wall.take().and_then(|w| w.1.ok());
            let mut old = old.map(|w| w.found.cards).unwrap_or_default();
            let wall = found.map(|mut found| {
                // What was seen stays until the new one is measured.
                for card in &mut found.cards {
                    let was = old.iter_mut().find(|o| o.name == card.name);
                    card.before = was.and_then(|o| o.canvas.take().or(o.before.take()));
                }
                found
            });
            let wall = wall.map(|found| Wall {
                atlas: painter.atlas(&found.c),
                ground: figure::ground(&found.c),
                found,
            });
            self.wall = Some((*revision, wall));
            self.looks = None;
        }
        let there = self.wall.as_ref().map(|w| w.0);
        let coming = self.looks.as_ref().map(|l| l.0);
        if coming.or(there) != Some(now) {
            let (outbox, inbox) = channel();
            let (name, ctx) = (document.name.clone(), ctx.clone());
            let faceless = self.faceless;
            let texts = [document.text.clone(), document.drawing.clone()];
            std::thread::spawn(move || {
                let found = catch_unwind(|| find(&name, texts, faceless));
                let found = found.unwrap_or_else(|_| Err("It cannot be tried".into()));
                let measures = found.as_ref().ok().map(Measures::of);
                let _ = outbox.send(found);
                ctx.request_repaint();
                if let Some(measures) = measures {
                    measures.run(|| ctx.request_repaint());
                }
            });
            self.looks = Some((now, inbox));
        }
        let wall = self.wall.as_ref().and_then(|w| w.1.as_ref().ok());
        let mut cards = wall.iter().flat_map(|w| &w.found.cards);
        self.whole = cards.all(|c| c.reach.get().is_some());
    }

    /// The wall, or the drawing on which the arms are shown.
    pub fn ui(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        document: &mut Document,
        painter: &Painter,
        calm: bool,
    ) -> Option<Pressed> {
        self.refresh(ui.ctx(), document, painter);
        ui.painter().rect_filled(r, 0.0, look::WELL);
        let escape = ui.memory(|m| m.focused().is_none())
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if document.is_all_lent() {
            // It may cut the drawing anew, and what is added here would stand in its way.
            self.shows = None;
        }
        // Shapes are known by their number, and those are others in another drawing.
        if let Some(shows) = self.shows.take_if(|s| s.drawing != document.drawing) {
            let (what, begun) = match &shows.face {
                Some(face) => (Need::Face, !face.eyes.is_empty()),
                None => (Need::Arm, !shows.arms.is_empty()),
            };
            self.shows = Shows::of(document, what).ok();
            if let Some(new) = self.shows.as_mut().filter(|_| begun) {
                let what = if what == Need::Arm { "arm" } else { "eyes" };
                new.says = Some(format!(
                    "The drawing has changed. Press the {what} once more."
                ));
            }
        }
        if self.shows.as_ref().is_some_and(|s| s.face.is_some()) {
            return self.show_face(ui, r, document, painter, escape);
        }
        if self.shows.is_some() {
            return self.show_arms(ui, r, document, painter, escape);
        }
        if escape {
            return Some(Pressed::Leaves);
        }
        self.cards(ui, r, document, painter, calm)
    }

    fn cards(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        document: &mut Document,
        painter: &Painter,
        calm: bool,
    ) -> Option<Pressed> {
        let name = &document.name;
        let all_lent = document.is_all_lent();
        // What an older wall would write is older too, and would take away what was changed since.
        let current = self.wall.as_ref().map(|w| w.0) == Some(document.revision);
        let waited = self.waits.take_if(|_| current);
        let mut waits = self.waits.take();
        let rim = if r.width() > 900.0 { 32.0 } else { 20.0 };
        let wide = r.width() - 2.0 * rim;
        let columns = ((wide + BETWEEN[0]) / (LEAST + BETWEEN[0])) as usize;
        let columns = columns.clamp(3, ROW);
        let each = (wide + BETWEEN[0]) / columns as f32 - BETWEEN[0];
        let size = vec2(each, (0.96 * each).min(172.0)).round();
        let step = size + vec2(BETWEEN[0], NAME + BETWEEN[1]);
        let mut pressed = None;
        let mut wants = None;
        let mut inside = ui.new_child(egui::UiBuilder::new().max_rect(r).id_salt("movements"));
        inside.set_clip_rect(ui.clip_rect().intersect(r));
        let area = ScrollArea::vertical().auto_shrink(false).id_salt("wall");
        area.show(&mut inside, |ui| {
            let left = r.left() + rim;
            let top = ui.max_rect().top();
            let mut y = top + 39.0;
            let p = ui.painter().clone();
            let end = look::text(
                &p,
                pos2(left, y),
                Align2::LEFT_CENTER,
                "Add a movement",
                BOLD,
                TITLE,
                BRIGHT,
            );
            let wall = match &mut self.wall {
                Some((_, Ok(wall))) if !all_lent => wall,
                there => {
                    let says = match there {
                        _ if all_lent => {
                            format!(
                                "An agent makes {name} move just now. Add more when it is done."
                            )
                        }
                        Some((_, Err(why))) => format!("{name} cannot move yet: {why}"),
                        _ => format!("Trying them on {name}"),
                    };
                    let room = r.right() - rim - left;
                    let words = p.layout(says.clone(), look::font(TEXT, SIZE), SOFT, room);
                    let place = Rect::from_min_size(pos2(left, y + 24.0), words.size());
                    let heard = ui.interact(place, ui.scope_id().with("says"), Sense::hover());
                    heard.widget_info(|| {
                        WidgetInfo::labeled(egui::Role::Label, true, says.as_str())
                    });
                    p.galley(place.min, words, SOFT);
                    return;
                }
            };
            let found = &mut wall.found;
            let needs = |what| {
                let mut all = found.cards.iter();
                all.any(|c| matches!(c.does, Does::Needs(n) if n == what))
            };
            let needs = [Need::Arm, Need::Face].map(needs);
            let says = match (self.armed, needs[0]) {
                _ if self.faced => format!("{name} has a face now that can laugh and be angry."),
                (1, _) => format!("{name} has an arm now."),
                (2.., _) => format!("{name} has two arms now."),
                (_, true) => format!("{name} has no arms to move yet. These fit any drawing."),
                _ => format!("Press one and {name} has it. You can change it afterwards."),
            };
            look::text(
                &p,
                pos2(end.right() + 14.0, y + 1.0),
                Align2::LEFT_CENTER,
                &says,
                TEXT,
                SIZE,
                SOFT,
            );
            y += 33.0;
            let to_add = found
                .cards
                .iter()
                .filter(|c| matches!(c.does, Does::Adds(..)));
            if to_add.count() > ROW + 1 {
                let place = Rect::from_min_size(
                    pos2(left, y - 8.0),
                    vec2(look::choices_width(&p, &GROUPS, false), 28.0),
                );
                if let Some(i) = look::choices(ui, place, &GROUPS, &[], &[], self.group) {
                    self.group = i;
                }
                y += 38.0;
            } else {
                self.group = 0;
            }
            let group = GROUPS[self.group];
            let dt = f64::from(ui.input(|i| i.stable_dt).min(0.1));
            // Where the processor paints, a whole wall that moves would leave no time for the hand.
            let all_play = !calm && !painter.slow;
            let mut rows = |ui: &mut Ui, y: &mut f32, which: &dyn Fn(&Card) -> bool| {
                let mut n = 0;
                for card in found.cards.iter_mut().filter(|c| which(c)) {
                    let at = vec2((n % columns) as f32, (n / columns) as f32) * step;
                    let tile = Rect::from_min_size(pos2(left, *y) + at, size);
                    n += 1;
                    let whole = tile.with_max_y(tile.bottom() + NAME);
                    let off = matches!(card.does, Does::Needs(_));
                    let says = match &card.does {
                        Does::Adds(..) => format!("Add {}", card.name),
                        Does::Has(_) => format!("See {}", card.name),
                        Does::Needs(what) => format!("{}, {}", card.name, what.name()),
                    };
                    let response = match off {
                        true => {
                            let id = ui.scope_id().with(("needs", &card.name));
                            let response = ui.interact(whole, id, Sense::hover());
                            response.widget_info(|| {
                                WidgetInfo::labeled(egui::Role::Button, false, &says)
                            });
                            response
                        }
                        false => look::press_in(ui, whole, "movement", &says, None),
                    };
                    if response.gained_focus() {
                        ui.scroll_to_rect(whole.expand(BETWEEN[1]), None);
                    }
                    if ui.is_rect_visible(whole) {
                        let pointed = !off && (response.hovered() || response.has_focus());
                        let moves = !off && (all_play || pointed);
                        let p = ui
                            .painter()
                            .with_clip_rect(ui.clip_rect().intersect(tile.shrink(1.0)));
                        let faint = if off { 0.45 } else { 1.0 };
                        ui.painter().rect_filled(
                            tile,
                            look::TILE,
                            wall.ground.gamma_multiply(faint),
                        );
                        let mut q = p.clone();
                        q.set_opacity(p.opacity() * if off { 0.4 } else { 1.0 });
                        card.paint(
                            &q,
                            tile,
                            painter,
                            (&found.c, &wall.atlas),
                            moves.then_some(dt),
                        );
                        if moves {
                            ui.ctx().request_repaint();
                        }
                        let edge = look::white(if pointed { 0.3 } else { 0.08 * faint });
                        let p = ui.painter();
                        p.rect_stroke(tile, look::TILE, Stroke::new(1.0, edge), StrokeKind::Inside);
                        let color = if off { MUTED } else { BRIGHT };
                        let at = pos2(tile.left() + 2.0, tile.bottom() + 17.0);
                        look::text(p, at, Align2::LEFT_CENTER, &card.name, MEDIUM, SIZE, color);
                    }
                    let clicked = response.clicked() || waited.as_ref() == Some(&card.name);
                    if clicked && !off && !current {
                        waits = Some(card.name.clone());
                    } else if clicked && !off {
                        pressed = Some(match &card.does {
                            Does::Adds(texts, clip) => Pressed::Added(texts.clone(), clip.clone()),
                            Does::Has(clip) => Pressed::Plays(clip.clone()),
                            Does::Needs(_) => Pressed::Leaves,
                        });
                    }
                }
                *y += n.div_ceil(columns) as f32 * step.y;
            };
            let legs = found.legs;
            if legs && self.group == 0 {
                y += 12.0;
                line(
                    ui,
                    pos2(left, y),
                    &format!("{name} has these already"),
                    "Every character with legs does. They play by themselves in a game.",
                );
                y += 19.0;
                rows(ui, &mut y, &|c| matches!(c.does, Does::Has(_)));
                y += 14.0;
                line(ui, pos2(left, y), "To add", "");
                y += 19.0;
            }
            rows(ui, &mut y, &|c| {
                matches!(c.does, Does::Adds(..)) && (group == "All" || c.group == group)
            });
            let asks = [
                (
                    Need::Arm,
                    "Needs an arm",
                    "Is one drawn? Press it once, and these work too.",
                    "Show me the arm",
                ),
                (
                    Need::Face,
                    "Needs a face",
                    "Press the eyes and the mouth once, and these work too.",
                    "Show me the face",
                ),
            ];
            for (what, title, says, button) in asks {
                let one = |c: &Card| {
                    let here = group == "All" || c.group == group;
                    here && matches!(c.does, Does::Needs(n) if n == what)
                };
                // An arm is asked for under every word, as it always was.
                let here = match what {
                    Need::Arm => needs[0],
                    Need::Face => needs[1] && ["All", "Feel"].contains(&group),
                };
                if !here {
                    continue;
                }
                y += 14.0;
                let end = line(ui, pos2(left, y), title, says);
                let wide = look::button_width(ui.painter(), button, false);
                let place = Rect::from_min_size(
                    pos2(end.right() + 14.0, y - 14.0),
                    vec2(wide, look::BUTTON),
                );
                if look::button(ui, place, None, button, Weight::Solid).clicked() {
                    wants = Some(what);
                }
                y += 24.0;
                match what {
                    Need::Arm => rows(ui, &mut y, &|c| matches!(c.does, Does::Needs(Need::Arm))),
                    Need::Face => rows(ui, &mut y, &one),
                }
            }
            if !legs && !found.ui && self.group == 0 {
                y += 14.0;
                let says = format!("Walk and run. {name} is a mascot and stays in its place.");
                let r = line(ui, pos2(left, y), "For game characters", &says);
                y = r.bottom() + 6.0;
            }
            if !found.not.is_empty() && self.group == 0 {
                y += 14.0;
                let r = line(
                    ui,
                    pos2(left, y),
                    &format!("Not for {name}"),
                    &reasons(&found.not),
                );
                y = r.bottom() + 6.0;
            }
            ui.allocate_exact_size(vec2(1.0, y - top + rim), Sense::hover());
        });
        self.waits = waits;
        if let Some(what) = wants {
            match Shows::of(document, what) {
                Ok(shows) => self.shows = Some(shows),
                Err(why) => document.notice = Some(why),
            }
        }
        pressed
    }

    fn show_arms(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        document: &mut Document,
        painter: &Painter,
        escape: bool,
    ) -> Option<Pressed> {
        let shows = self.shows.as_mut()?;
        let scene = shows.scene.clone();
        let stage = Stage::of(ui, r, painter, shows)?;
        let (p, sheet) = (stage.p.clone(), stage.sheet);
        let on = |at: Point| stage.on(at);
        let off = |at: Pos2| stage.off(at);
        let response = ui.interact(sheet, ui.scope_id().with("arms"), Sense::click_and_drag());
        response.widget_info(|| {
            WidgetInfo::labeled(egui::Role::Canvas, true, "The drawing. Press the arm")
        });
        let pointer = response.hover_pos();
        let near =
            |arms: &[Arm], at: Pos2| arms.iter().position(|a| on(a.joint).distance(at) < 12.0);
        let mut over =
            pointer
                .filter(|_| shows.held.is_none())
                .and_then(|at| match near(&shows.arms, at) {
                    Some(_) => None,
                    None => arms::under(&scene, off(at)),
                });
        if response.drag_started()
            && let Some(at) = ui.input(|i| i.pointer.press_origin())
        {
            shows.held = near(&shows.arms, at);
        }
        if let (Some(n), Some(at)) = (shows.held, response.interact_pointer_pos()) {
            shows.arms[n].joint = off(sheet.clamp(at));
        }
        if response.drag_stopped() {
            shows.held = None;
        }
        // The same with the keyboard: each piece that could be one, from back to front.
        let mut takes = None;
        for one in arms::limbs(&scene) {
            let at = arms::bounds_of(&scene, one).map(|b| {
                Rect::from_two_pos(on(Point::new(b.x0, b.y0)), on(Point::new(b.x1, b.y1)))
            });
            let Some(at) = at else { continue };
            let id = ui.scope_id().with(("limb", one));
            let piece = ui.interact(at, id, Sense::focusable_noninteractive());
            let says = draw::name_of(&scene, one);
            piece.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &says));
            if piece.has_focus() {
                over = Some(Ok(one));
                let press = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
                if press(Key::Enter) || press(Key::Space) {
                    takes = Some(Ok(one));
                }
            }
        }
        if response.clicked() {
            takes = over;
        }
        if let Some(taken) = takes {
            shows.says = None;
            match taken {
                Err(why) => shows.says = Some(why.into()),
                Ok(one) => {
                    let own = shows.arms.iter().position(|a| a.shapes.contains(&one));
                    let more = shows
                        .arms
                        .iter()
                        .position(|a| arms::touch(&scene, &a.shapes, one));
                    match (own, more) {
                        (Some(n), _) => _ = shows.arms.remove(n),
                        (_, Some(n)) => {
                            let arm = &mut shows.arms[n];
                            arm.shapes.push(one);
                            arm.joint = arms::joint(&scene, &arm.shapes);
                        }
                        _ if shows.arms.len() < 2 => {
                            let shapes = vec![one];
                            let own = arms::turns(&document.text, &scene, one);
                            let joint = own.unwrap_or_else(|| arms::joint(&scene, &shapes));
                            shows.arms.push(Arm { shapes, joint });
                        }
                        _ => {
                            shows.says =
                                Some("Two are enough. Press one again to let it go.".into())
                        }
                    }
                }
            }
        }
        if let Some(Ok(one)) = over
            && !shows.arms.iter().any(|a| a.shapes.contains(&one))
        {
            stage.light(&scene, &[one], BLUE.gamma_multiply(0.35));
        }
        for arm in &shows.arms {
            stage.light(&scene, &arm.shapes, BLUE.gamma_multiply(0.5));
            let (from, to) = (on(arm.joint), on(arms::hand(&scene, arm)));
            p.line_segment([from, to], Stroke::new(2.5, BLUE));
            look::ring(&p, from, 7.0, Color32::WHITE, BLUE);
            let way = if to.x < sheet.center().x { -1.0 } else { 1.0 };
            let at = pos2(to.x, (from.y + to.y) / 2.0);
            stage.tell("This is an arm. It turns here.", at, way);
        }
        if shows.held.is_some() || pointer.is_some_and(|at| near(&shows.arms, at).is_some()) {
            ui.set_cursor_icon(egui::CursorIcon::Grab);
        } else if matches!(over, Some(Ok(_))) {
            ui.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        let done = !shows.arms.is_empty();
        let (first, then) = match (&shows.says, done) {
            (Some(why), _) => ("", &why[..]),
            (_, false) => (
                "Press the arm.",
                "Where it joins the body is found for you; pull the dot if it lies wrong.",
            ),
            (_, true) => (
                "Is there another one?",
                "Press it too. Pull the dot if it lies wrong.",
            ),
        };
        let buttons = [done.then_some("Done"), Some(BACK)];
        match stage.bar(ui, r, [first, then], &buttons) {
            Some(BACK) => {
                self.shows = None;
                return None;
            }
            None if escape => {
                self.shows = None;
                return None;
            }
            None => return None,
            Some(_) => {}
        }
        let made = arms::add([&document.text, &shows.open], &shows.arms);
        match built(document, made) {
            Ok(texts) => {
                (self.armed, self.faced) = (shows.arms.len(), false);
                self.shows = None;
                Some(Pressed::Armed(texts))
            }
            Err(why) => {
                shows.says = Some(why);
                None
            }
        }
    }

    /// Each eye is pressed once, and then the mouth, or the place for one.
    fn show_face(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        document: &mut Document,
        painter: &Painter,
        escape: bool,
    ) -> Option<Pressed> {
        let shows = self.shows.as_mut()?;
        let scene = shows.scene.clone();
        let stage = Stage::of(ui, r, painter, shows)?;
        let sheet = stage.sheet;
        let face = shows.face.as_mut()?;
        let response = ui.interact(sheet, ui.scope_id().with("face"), Sense::click());
        let (wanted, at_mouth) = match shows.at_mouth {
            true => ("The drawing. Press the mouth", true),
            false => ("The drawing. Press the eyes", false),
        };
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Canvas, true, wanted));
        let held = |face: &Face, at: Point| {
            let mut eyes = face.eyes.iter();
            eyes.position(|e| e.iter().any(|i| arms::covers(&scene, *i, at)))
        };
        enum Over {
            Eye(Vec<usize>),
            Mouth(Mouth),
            /// This eye is no eye after all.
            Again(usize),
            No(&'static str),
        }
        let pointer = response.hover_pos().map(|at| stage.off(at));
        let mut over = pointer.and_then(|at| match (held(face, at), at_mouth) {
            (Some(n), _) => Some(Over::Again(n)),
            (_, true) => {
                let none = Face {
                    mouth: None,
                    ..face.clone()
                };
                faces::mouth(&scene, &shows.places, at, &none).map(Over::Mouth)
            }
            _ => faces::eye(&scene, &shows.places, at, face).map(|found| match found {
                Ok(eye) => Over::Eye(eye),
                Err(why) => Over::No(why),
            }),
        });
        let mut takes = response.clicked();
        // The same with the keyboard: each small piece, from back to front.
        if !matches!(&shows.pieces, Some((f, m, _)) if f == face && *m == at_mouth) {
            let pieces = faces::pieces(&scene, &shows.places, face, at_mouth);
            shows.pieces = Some((face.clone(), at_mouth, pieces));
        }
        for piece in shows.pieces.iter().flat_map(|p| &p.2) {
            let Some(b) = arms::bounds(&scene, piece.iter().copied()) else {
                continue;
            };
            let at = Rect::from_two_pos(
                stage.on(Point::new(b.x0, b.y0)),
                stage.on(Point::new(b.x1, b.y1)),
            );
            let one = piece[0];
            let id = ui.scope_id().with(("piece", one));
            let there = ui.interact(at, id, Sense::focusable_noninteractive());
            let says = draw::name_of(&scene, one);
            there.widget_info(|| WidgetInfo::labeled(egui::Role::Button, true, &says));
            if there.has_focus() {
                over = Some(match at_mouth {
                    true => Over::Mouth(Mouth::Drawn(piece.clone())),
                    false => Over::Eye(piece.clone()),
                });
                let press = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
                takes |= press(Key::Enter) || press(Key::Space);
            }
        }
        let blue = |part: f32| BLUE.gamma_multiply(part);
        match &over {
            Some(Over::Eye(which) | Over::Mouth(Mouth::Drawn(which))) => {
                stage.light(&scene, which, blue(0.35));
            }
            Some(Over::Mouth(Mouth::Place(at))) => {
                look::ring(&stage.p, stage.on(*at), 7.0, Color32::WHITE, blue(0.6));
            }
            _ => {}
        }
        if matches!(&over, Some(o) if !matches!(o, Over::No(_))) {
            ui.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if takes && let Some(over) = over {
            shows.says = None;
            if !response.clicked() {
                // What had the keyboard is taken now, and the next one is not far from here.
                response.request_focus();
            }
            match over {
                Over::No(why) => shows.says = Some(why.into()),
                Over::Again(n) => {
                    face.eyes.remove(n);
                    shows.at_mouth = false;
                }
                Over::Mouth(mouth) => {
                    face.mouth = (face.mouth.as_ref() != Some(&mouth)).then_some(mouth);
                }
                Over::Eye(eye) => {
                    face.eyes.push(eye);
                    shows.at_mouth = face.has_both_eyes(&scene);
                }
            }
        }
        let brows = face.brows(&scene);
        stage.light(&scene, &brows, blue(0.3));
        for eye in &face.eyes {
            stage.light(&scene, eye, blue(0.5));
        }
        let middle = |which: &[usize]| {
            let r = arms::bounds(&scene, which.iter().copied());
            r.map(|r| stage.on(Point::new(r.x1, r.center().y)))
        };
        if let Some(r) = arms::bounds(&scene, face.eyes.iter().flatten().copied()) {
            let both = face.has_both_eyes(&scene);
            // The words about one eye lie at its outer side, where the other is not.
            let whole = arms::whole(&scene).unwrap_or_default();
            let left = !both && r.center().x < whole.center().x;
            let (x, way) = if left { (r.x0, -1.0) } else { (r.x1, 1.0) };
            let says = match both {
                true => "These are the eyes.",
                false => "This is an eye.",
            };
            stage.tell(says, stage.on(Point::new(x, r.center().y)), way);
        }
        match &face.mouth {
            Some(Mouth::Drawn(which)) => {
                stage.light(&scene, which, blue(0.5));
                if let Some(at) = middle(which) {
                    stage.tell("This is the mouth.", at, 1.0);
                }
            }
            Some(Mouth::Place(at)) => {
                let at = stage.on(*at);
                look::ring(&stage.p, at, 7.0, Color32::WHITE, BLUE);
                stage.tell("A mouth belongs here.", at, 1.0);
            }
            None => {}
        }
        let (at_mouth, eyes) = (shows.at_mouth, face.eyes.len());
        let (first, then) = match (&shows.says, at_mouth) {
            (Some(why), _) => ("", &why[..]),
            (_, true) if face.mouth.is_some() => ("Is this right?", "Press another place if not."),
            (_, true) => (
                "Press the mouth.",
                "Is none drawn? Press where one belongs, or say so.",
            ),
            (_, false) if eyes == 0 => ("Press an eye.", "What is drawn in it comes along."),
            _ => ("Is there another eye?", "Press it too."),
        };
        let buttons = match at_mouth {
            true if face.mouth.is_some() => [Some("Done"), Some(BACK)],
            true => [Some(MOUTHLESS), Some(BACK)],
            false if eyes == 0 => [Some(FACELESS), Some(BACK)],
            false => [Some(ONE_EYE), Some(BACK)],
        };
        let pressed = stage.bar(ui, r, [first, then], &buttons);
        match pressed {
            None if !escape => return None,
            Some(MOUTHLESS) => {
                face.mouth = face.below(&scene).map(Mouth::Place);
                return None;
            }
            Some(ONE_EYE) => {
                shows.at_mouth = true;
                return None;
            }
            Some(FACELESS) => {
                self.faceless = true;
                // They are tried once more, now that this is known.
                (self.shows, self.wall, self.looks) = (None, None, None);
                return None;
            }
            None | Some(BACK) => {
                self.shows = None;
                return None;
            }
            Some(_) => {}
        }
        let made = faces::add([&document.text, &shows.open], face);
        match built(document, made) {
            Ok(texts) => {
                (self.faced, self.armed) = (true, 0);
                self.shows = None;
                Some(Pressed::Armed(texts))
            }
            Err(why) => {
                shows.says = Some(why);
                None
            }
        }
    }

    /// Says on the stage what has just come, and how it goes away again.
    pub fn says(&mut self, ui: &Ui, sky: Rect, document: &Document, clip: &str) {
        let now = ui.input(|i| i.time);
        let Some((name, since)) = &self.came else {
            return;
        };
        if now - since > SAYS {
            self.came = None;
            return;
        }
        // Another clip is in view until the character with the new one is built.
        if clip != name {
            return;
        }
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
        let p = ui.painter();
        let first = p.layout_no_wrap(
            format!("{name} is in {} now.", document.name),
            look::font(MEDIUM, SIZE),
            BRIGHT,
        );
        let last = p.layout_no_wrap("takes it away".into(), look::font(TEXT, SIZE), SOFT);
        let keys = look::keys("Ctrl+Z");
        let caps: Vec<&str> = keys.split('+').collect();
        let caps_wide: f32 = caps.iter().map(|k| look::cap_width(p, k) + 4.0).sum();
        let size = vec2(first.size().x + last.size().x + caps_wide + 78.0, 38.0);
        let r = Rect::from_center_size(pos2(sky.center().x, sky.bottom() - 64.0), size);
        look::float_round(p, r, 10.0);
        p.rect_stroke(
            r,
            10.0,
            Stroke::new(1.0, look::NEWS.gamma_multiply(0.5)),
            StrokeKind::Inside,
        );
        let y = r.center().y;
        icon(
            p,
            pos2(r.left() + 22.0, y),
            "circle-check",
            15.0,
            look::NEWS,
        );
        let mut x = r.left() + 40.0;
        let wide = first.size().x;
        p.galley(pos2(x, y - first.size().y / 2.0), first, BRIGHT);
        x += wide + 11.0;
        for key in caps {
            x = look::keycap(p, pos2(x, y), key).right() + 4.0;
        }
        p.galley(pos2(x + 7.0, y - last.size().y / 2.0), last, SOFT);
        let heard = ui.interact(r, ui.scope_id().with("came"), Sense::hover());
        let says = format!("{name} is in {} now. {keys} takes it away", document.name);
        heard.widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, says.clone()));
    }

    /// Which arm, how large and how fast, for a clip that is still as it came. False for any other.
    pub fn choices(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        shown: &Shown,
        clip: &str,
    ) -> bool {
        let key = (shown.version, clip.to_string());
        if self.chosen.as_ref().is_none_or(|c| c.0 != key) {
            let [data, drawing] = &shown.finished.texts;
            let body = Body::of(&shown.finished.character, [data, drawing]);
            let found = bonekit_moves::chosen(data, &body, clip);
            let found = found.map(|(movement, choice)| {
                let lines = |arm| {
                    let made = body.clip(movement, Choice { arm, ..choice });
                    made.map(|c| c.lines()).unwrap_or_default()
                };
                let left = || lines(Side::Left) == lines(Side::Usual);
                let usual = body.has_sides(movement);
                let usual = usual.then(|| if left() { Side::Left } else { Side::Right });
                Chosen {
                    movement,
                    choice,
                    usual,
                }
            });
            self.chosen = Some((key, found));
        }
        let Some((_, Some(now))) = &self.chosen else {
            return false;
        };
        let now = now.clone();
        let mut new = now.choice;
        *y += 8.0;
        if let Some(usual) = now.usual {
            let arm = if now.choice.arm == Side::Usual {
                usual
            } else {
                now.choice.arm
            };
            let on = [arm == Side::Left, arm == Side::Right];
            if let Some(i) = look::two(ui, look::row(r, y), "Arm", ["Left", "Right"], on) {
                new.arm = [Side::Left, Side::Right][i];
            }
            *y += 8.0;
        }
        let three = |ui: &mut Ui, y: &mut f32, label: &str, names: [&str; 3], on: usize| {
            let row = look::row(r, y);
            *y += 8.0;
            look::text(
                ui.painter(),
                row.left_center(),
                Align2::LEFT_CENTER,
                label,
                TEXT,
                SIZE,
                SOFT,
            );
            let place = row.with_min_x(row.left() + look::LABEL);
            // "Normal" is there twice, so each row counts by itself.
            let own = ui.new_child(egui::UiBuilder::new().max_rect(place).id_salt(label));
            look::pick(&own, place, &names, Some(on), |p, n, cell, color| {
                look::text(
                    p,
                    cell.center(),
                    Align2::CENTER_CENTER,
                    names[n],
                    MEDIUM,
                    SIZE,
                    color,
                );
            })
        };
        let on = Size::ALL.iter().position(|s| *s == now.choice.size);
        if let Some(i) = three(ui, y, "Size", ["Small", "Normal", "Big"], on.unwrap_or(1)) {
            new.size = Size::ALL[i];
        }
        let on = Speed::ALL.iter().position(|s| *s == now.choice.speed);
        if let Some(i) = three(ui, y, "Speed", ["Calm", "Normal", "Quick"], on.unwrap_or(1)) {
            new.speed = Speed::ALL[i];
        }
        look::note(
            ui.painter(),
            r,
            y,
            "Or change it by hand: press Pose and turn a limb. These choices go then, your change stays.",
        );
        // Only when what is seen is what is written, or a press on an older picture would undo a newer change.
        if new != now.choice && document.text == shown.finished.texts[0] {
            let [data, drawing] = &shown.finished.texts;
            let body = Body::of(&shown.finished.character, [data, drawing]);
            if let Ok(text) = bonekit_moves::again(&document.text, &body, now.movement, clip, new) {
                document.edit(text);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn without(data: &str, words: &[&str]) -> String {
        let stays = |line: &&str| !words.iter().any(|w| line.contains(w));
        let lines = data.lines().filter(stays);
        lines.map(|l| format!("{l}\n")).collect()
    }

    /// Our examples, the mascot with other arms than it is drawn with, and a drawing that has no data yet.
    fn bodies() -> Vec<(String, [String; 2])> {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let read = |place: &str| {
            let file = |f| std::fs::read_to_string(root.join(place).join(f)).unwrap();
            [file("character.toml"), file("drawing.svg")]
        };
        let names = [
            "characters/_mascot",
            "characters/_template",
            "characters/kirana",
            "characters/gupala",
            "characters/oren",
            "characters/jalak",
            "characters/naga",
            "components/bell",
        ];
        let mut out: Vec<_> = names.map(|n| (n.to_string(), read(n))).into();
        let [data, drawing] = read(names[0]);
        let still = &data[..data.find("\n[clip.").unwrap()];
        let mut add = |name: &str, data| out.push((name.into(), [data, drawing.clone()]));
        add("one arm", without(still, &["arm_l", "arm_left"]));
        add("no arms", without(still, &["arm_"]));
        add("nothing written yet", String::new());
        // Others that are not in this repository, each in a folder of its own.
        if let Ok(more) = std::env::var("BONEKIT_MORE_BODIES") {
            for place in more.split(':') {
                out.push((place.into(), read(place)));
            }
        }
        out
    }

    /// Plays every card of every body for longer than it was measured, in other steps than those it was measured in.
    #[test]
    fn no_card_cuts_a_movement_off_and_none_is_smaller_than_it_has_to_be() {
        let one = |name: String, found: Found, took: std::time::Duration| {
            let mut says = format!("{name}, {took:.2?}:");
            let c = &found.c;
            let any = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for card in &found.cards {
                let mut plays = Plays::new(&card.plays.clips);
                let long: f64 = plays.clips.iter().map(|i| c.clips[*i].length).sum();
                let mut far = any;
                for _ in 0..((3.0 * (long + 0.6)).max(12.0) * 73.0) as usize {
                    let now = seen(&plays.frame(c));
                    far = [
                        far[0].min(now[0]),
                        far[1].min(now[1]),
                        far[2].max(now[2]),
                        far[3].max(now[3]),
                    ];
                    plays.pass(c, 1.0 / 73.0);
                }
                for size in [[179, 171], [300, 330], [420, 330]] {
                    let reach = *card.reach.get().unwrap();
                    let view = fit(c, reach, size);
                    let usual = fit(c, [0.0, -1.0, 1.0, 0.0], size).scale[0];
                    let at = |n: usize| far[n] * view.scale[0] + view.shift[n % 2];
                    let [wide, high] = size.map(|n| n as f32);
                    assert!(
                        at(0) >= 0.0 && at(1) >= 0.0 && at(2) <= wide && at(3) <= high,
                        "{name}, {}: {:?} of {size:?}",
                        card.name,
                        [at(0), at(1), at(2), at(3)]
                    );
                    let part = view.scale[0] / usual;
                    let fills = |a: f32, whole: f32| a > whole * (1.0 - 2.0 * EDGE) - 1.0;
                    let r = reach.map(|n| n * view.scale[0]);
                    assert!(
                        part > 0.999 || fills(r[2] - r[0], wide) || fills(r[3] - r[1], high),
                        "{name}, {} is smaller than it has to be",
                        card.name
                    );
                    if size[0] == 179 && part < 0.999 {
                        says += &format!(" {} {:.0} %,", card.name, part * 100.0);
                    }
                }
            }
            println!("{says}");
        };
        std::thread::scope(|s| {
            for (name, texts) in bodies() {
                let started = std::time::Instant::now();
                let found = find(&name, texts, false).unwrap();
                Measures::of(&found).run(|| ());
                let took = started.elapsed();
                s.spawn(move || one(name, found, took));
            }
        });
    }
}
