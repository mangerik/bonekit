//! One piece as it is seen on a card: it stands there as in a page, answers the pointer, and moves only while it may.

use std::panic::{UnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Weak};

use bonekit_core::gate::{self, Piece, Refused};
use bonekit_play::Character;
use eframe::egui::{self, Color32, Rect, Response, Ui};

use super::apart::{self, No};
use crate::clips;
use crate::look;
use crate::paint::{Atlas, Canvas, Painter, View};
use crate::playback::Playback;
use crate::thing::{self, Thing};

pub const TOO_MUCH: &str = "This piece takes too much of a computer to be shown";

/// A piece that has come through the gate: its texts as they may go out or have come in, and what is built from them.
pub struct Looked {
    pub piece: Piece,
    pub c: Character,
    pub ground: Color32,
}

/// What is being looked at beside the window. Whoever lets go of it no longer waits.
pub struct Looks {
    inbox: Receiver<Result<Looked, Refused>>,
    _waits: Arc<()>,
}

impl Looks {
    pub fn try_recv(&self) -> Result<Result<Looked, Refused>, TryRecvError> {
        self.inbox.try_recv()
    }
}

/// Reads a file that is ours and only shown, so its texts are nowhere.
pub fn look_at_built(file: PathBuf, ctx: &egui::Context) -> Looks {
    beside(ctx, move |_| {
        let bytes = std::fs::read(file).map_err(|e| refused(e.to_string()))?;
        let piece = Piece {
            drawing: String::new(),
            data: None,
        };
        looked(piece, &bytes)
    })
}

/// Holds these texts against the gate and builds them, beside the window. They may be a stranger's: whatever goes wrong
/// in there is an answer.
pub fn look_at(drawing: String, data: Option<String>, ctx: &egui::Context) -> Looks {
    beside(ctx, move |_| {
        let piece = gate::clean(&drawing, data.as_deref())?;
        let bytes = piece.build("piece")?.bytes;
        looked(piece, &bytes)
    })
}

/// The same for a piece of a stranger, which `editor` builds in a process of its own.
pub fn look_at_a_strangers(
    drawing: String,
    data: Option<String>,
    editor: PathBuf,
    ctx: &egui::Context,
) -> Looks {
    beside(ctx, move |waits| {
        let waits = || waits.strong_count() > 0;
        match apart::build(&editor, &drawing, data.as_deref(), waits) {
            Ok((piece, bytes)) => looked(piece, &bytes),
            Err(No::TooMuch) => Err(refused(TOO_MUCH.into())),
            Err(No::NotTaken) => Err(refused("it cannot be built".into())),
        }
    })
}

fn refused(why: String) -> Refused {
    Refused {
        why,
        file: None,
        line: None,
    }
}

fn looked(piece: Piece, bytes: &[u8]) -> Result<Looked, Refused> {
    let c = Character::read(bytes).map_err(refused)?;
    let ground = ground(&c);
    Ok(Looked { piece, c, ground })
}

fn beside(
    ctx: &egui::Context,
    look: impl FnOnce(Weak<()>) -> Result<Looked, Refused> + Send + UnwindSafe + 'static,
) -> Looks {
    let (outbox, inbox) = channel();
    let ctx = ctx.clone();
    let _waits = Arc::new(());
    let still = Arc::downgrade(&_waits);
    std::thread::spawn(move || {
        let found = catch_unwind(move || look(still));
        let _ = outbox.send(found.unwrap_or_else(|_| Err(refused("it cannot be built".into()))));
        ctx.request_repaint();
    });
    Looks { inbox, _waits }
}

/// A quiet colour to stand on, in the hue of the piece: dark, or light under one that is dark itself. The list of the
/// gallery says it in the same way, see crates/cli/src/gate.rs.
pub fn ground(c: &Character) -> Color32 {
    let frame = c.frame(&c.pose(c.clip("idle").unwrap_or(0), 0.0), None);
    let [wide, high] = [c.file.head.atlas.width, c.file.head.atlas.height].map(|n| n as usize);
    let (mut light, mut all, mut way) = (0.0, 0.0, [0.0; 2]);
    let half = 3f32.sqrt() / 2.0;
    for corners in frame.indices.as_chunks::<3>().0 {
        let [a, b, d] = corners.map(|i| frame.vertices[i as usize]);
        let side = |v: bonekit_play::Vertex| [v.at[0] - a.at[0], v.at[1] - a.at[1]];
        let ([bx, by], [dx, dy]) = (side(b), side(d));
        let place = |axis: usize, all: usize| {
            let middle = (a.uv[axis] + b.uv[axis] + d.uv[axis]) / 3.0;
            ((middle * all as f32) as usize).min(all.saturating_sub(1))
        };
        let at = 4 * (place(1, high) * wide + place(0, wide));
        let Some(&[r, g, b, a]) = c.colors.get(at..).and_then(|c| c.first_chunk::<4>()) else {
            continue;
        };
        let [r, g, b, a] = [r, g, b, a].map(|n| f32::from(n) / 255.0);
        let part = (bx * dy - by * dx).abs() * a;
        light += part * (0.299 * r + 0.587 * g + 0.114 * b);
        way[0] += part * (r - (g + b) / 2.0);
        way[1] += part * (g - b) * half;
        all += part;
    }
    let all = f32::max(all, 1e-6);
    let long = (way[0] * way[0] + way[1] * way[1]).sqrt();
    let toward = way.map(|n| n / long.max(1e-6));
    let (middle, spread) = match light / all > 0.3 {
        true => (0.15, 0.055),
        false => (0.91, 0.045),
    };
    let spread = spread * (long / all / 0.08).min(1.0);
    let [r, g, b] = [[1.0, 0.0], [-0.5, half], [-0.5, -half]].map(|of| {
        let n: f32 = middle + spread * (toward[0] * of[0] + toward[1] * of[1]);
        (n * 255.0).round() as u8
    });
    Color32::from_rgb(r, g, b)
}

pub enum Figure {
    /// What is drawn for a page.
    Thing(Box<Thing>),
    /// A character for a game, or a mascot.
    Plays(Box<Plays>),
}

pub struct Plays {
    pub c: Character,
    atlas: Atlas,
    play: Playback,
    /// Seconds until it rests again, after a move.
    left: f64,
    /// What was painted last, where it stands in it, and whether it is still so.
    canvas: Option<(Canvas, View)>,
    fresh: bool,
}

impl Figure {
    pub fn new(painter: &Painter, c: Character) -> Figure {
        if thing::is_ui(&c) {
            return Figure::Thing(Box::new(Thing::new(painter, c)));
        }
        let mut play = Playback::default();
        play.choose(c.clip("idle").unwrap_or(0));
        Figure::Plays(Box::new(Plays {
            atlas: painter.atlas(&c),
            c,
            play,
            left: 0.0,
            canvas: None,
            fresh: false,
        }))
    }

    pub fn c(&self) -> &Character {
        match self {
            Figure::Thing(thing) => &thing.c,
            Figure::Plays(plays) => &plays.c,
        }
    }

    /// Lets it do this once.
    pub fn play(&mut self, clip: &str) {
        match self {
            Figure::Thing(thing) => {
                thing.play(clip);
                thing.feel();
            }
            Figure::Plays(plays) => {
                if let Some(clip) = plays.c.clip(clip) {
                    plays.play.choose(clip);
                    plays.left = plays.play.length(&plays.c).max(0.1);
                }
            }
        }
    }

    /// The words on the button that it looks over, for one that does.
    pub fn call(&mut self, words: &str) {
        if let Figure::Thing(thing) = self {
            thing.words = Some(words.into());
        }
    }

    /// Whether there is a clip or a state of this name.
    pub fn can(&self, name: &str) -> bool {
        self.c().clip(name).is_some() || self.c().state(name).is_some()
    }

    /// Turns this state over, for one that a page would switch.
    pub fn turn(&mut self, state: &str) {
        if let Figure::Thing(thing) = self
            && let Some(at) = thing.c.state(state)
        {
            thing.turned = !thing.is_on(at);
            thing.feel();
        }
    }

    /// What it does when it is touched, for one that does not say so itself.
    fn greeting(&self) -> Option<String> {
        let c = self.c();
        let named = ["wave", "attack", "walk"]
            .iter()
            .find(|n| c.clip(n).is_some());
        named.map(|n| n.to_string())
    }

    /// Paints it into `r`. Time passes for it only if it `moves`. `touched` is the place that takes the pointer.
    pub fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        painter: &Painter,
        touched: Option<&Response>,
        moves: bool,
        calm: bool,
    ) {
        let dt = f64::from(ui.input(|i| i.stable_dt).min(0.1));
        let p = ui.painter();
        if let (Figure::Plays(_), Some(touched)) = (&self, touched)
            && touched.clicked()
            && let Some(greeting) = self.greeting()
        {
            self.play(&greeting);
        }
        match self {
            Figure::Thing(thing) => {
                let place = thing.fit(r);
                if let Some(touched) = touched {
                    thing.touch(touched);
                }
                if moves || thing.awake() && touched.is_some() {
                    let pointer = ui.input(|i| i.pointer.hover_pos());
                    let pointer = pointer.filter(|_| touched.is_some());
                    thing.pass(dt, pointer, place, calm);
                    ui.ctx().request_repaint();
                }
                thing.paint(painter, p, place);
            }
            Figure::Plays(plays) => {
                let once = plays.left > 0.0;
                if (moves && !calm) || once {
                    plays.play.pass(dt);
                    plays.left -= dt;
                    if once && plays.left <= 0.0 {
                        plays.play.choose(plays.c.clip("idle").unwrap_or(0));
                    }
                    plays.fresh = false;
                    ui.ctx().request_repaint();
                }
                plays.paint(p, r, painter);
            }
        }
    }
}

impl Plays {
    fn paint(&mut self, p: &egui::Painter, r: Rect, painter: &Painter) {
        let size = [r.width(), r.height()];
        let size = size.map(|n| (n * p.pixels_per_point()).round().max(1.0) as u32);
        if self.canvas.as_ref().is_none_or(|c| c.0.size() != size) {
            let idle = self.c.clip("idle").unwrap_or(0);
            let view = clips::scene(&self.c, idle, size).1;
            self.canvas = Some((painter.canvas(size), view));
            self.fresh = false;
        }
        let Some((canvas, view)) = &mut self.canvas else {
            return;
        };
        if !std::mem::replace(&mut self.fresh, true) {
            let now = self.play.now(&self.c);
            let frame = self.c.frame(&now.pose, now.playing);
            let clear = Some(eframe::wgpu::Color::TRANSPARENT);
            painter.draw(&frame, &self.atlas, canvas, *view, clear);
        }
        p.image(canvas.id, r, look::whole(), Color32::WHITE);
    }
}
