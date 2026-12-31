//! Saves what moves as a film: every picture is painted by the painter of the stage, in the size of the film and in steps
//! of time that are always the same, and goes through the encoder of the system into a file.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use bonekit_play::{Character, Frame};
use eframe::egui::mutex::RwLock;
use eframe::egui::{self, Color32, Rect, pos2, vec2};
use eframe::egui_wgpu::{RenderState, Renderer};
use eframe::wgpu;

use crate::paint::{Atlas, Canvas, Painter, View};
use crate::pointer;
use crate::thing::{self, Thing};

pub mod card;
mod encoder;
mod mp4;
mod over;
mod reel;
mod soft;
#[cfg(test)]
mod tests;
mod touch;
mod yuv;

use over::Over;
use reel::{Moment, Part, Plan, Reel};
use soft::{Comes, Soft};

/// How much of the picture the drawing fills at most: a figure, and a part of a page, which needs air around it.
const FIGURE: f32 = 0.8;
const PAGE: f32 = 0.6;
/// How high the pointer is, as a part of the shorter side.
const POINTER: f32 = 0.075;

/// What a film can show.
#[derive(Clone)]
pub enum What {
    Moves {
        c: Arc<Character>,
        atlas: Atlas,
        /// On the button of the page, if it waits behind one.
        words: Option<String>,
    },
    /// A drawing that has no movements yet.
    Still { frame: Arc<Frame>, atlas: Atlas },
}

/// What has to be known before the first picture. It takes a moment, because all of it is played through once.
#[derive(Clone, Debug)]
struct Measured {
    /// The box around all that is seen, in units of the drawing.
    reach: Rect,
    /// Seconds of one round.
    round: f64,
    button: Option<Rect>,
}

fn measure(what: &What, plan: &Plan) -> Measured {
    match what {
        What::Still { frame, .. } => Measured {
            reach: reel::around(frame, None),
            round: reel::still_seconds(),
            button: None,
        },
        What::Moves { c, atlas, .. } => {
            let used = plan.parts.contains(&Part::Touched);
            let thing = used.then(|| Thing::of(Arc::clone(c), atlas.clone()));
            let button = thing.and_then(|t| t.button()).map(|[x, y, w, h]| {
                let [x, y, w, h] = [x, y, w, h].map(|n| n as f32);
                Rect::from_min_size(pos2(x, y), vec2(w, h))
            });
            Measured {
                reach: reel::reach(c, atlas, plan, button),
                round: reel::round(c, atlas, plan),
                button,
            }
        }
    }
}

/// Everything about one film.
#[derive(Clone)]
struct Order {
    what: What,
    plan: Plan,
    measured: Measured,
    size: [u32; 2],
    /// Pictures a second.
    rate: u32,
    ground: Color32,
    /// The pointer is seen.
    pointer: bool,
    comes: Comes,
}

impl Order {
    /// All pictures, also those in which the figure comes in and leaves.
    fn count(&self) -> usize {
        let long = self.measured.round * f64::from(self.plan.rounds);
        let between = ((long * f64::from(self.rate)).round() as usize).max(1);
        between + 2 * self.comes.pictures(self.rate)
    }
}

/// Paints the pictures of a film, one after the other.
struct Film {
    order: Order,
    reel: Option<Reel>,
    count: usize,
    next: usize,
    view: View,
    canvas: Canvas,
    over: Option<Over>,
    soft: Option<Soft>,
    state: RenderState,
    /// What the canvas shows, and whether it stands there whole.
    moment: Option<Moment>,
    whole: bool,
}

impl Film {
    fn new(order: Order, painter: &Painter, state: &RenderState) -> Film {
        let reel = match &order.what {
            What::Moves { c, atlas, .. } => {
                let way = order.comes.pictures(order.rate);
                Some(Reel::new(c, atlas, &order.plan, order.rate, way))
            }
            What::Still { .. } => None,
        };
        let page = matches!(&order.what, What::Moves { c, .. } if thing::is_ui(c));
        let part = if page { PAGE } else { FIGURE };
        let [w, h] = order.size.map(|n| n as f32);
        let r = order.measured.reach;
        // Something that is not seen at all has no size.
        let r = if r.is_positive() {
            r
        } else {
            Rect::from_min_size(r.min, vec2(1.0, 1.0))
        };
        let scale = (w / r.width()).min(h / r.height()) * part;
        let view = View {
            scale: [scale; 2],
            shift: (vec2(w, h) / 2.0 - r.center().to_vec2() * scale).into(),
        };
        let over = order.measured.button.is_some() || order.pointer;
        Film {
            count: reel.as_ref().map_or(order.count(), |r| {
                r.count + 2 * order.comes.pictures(order.rate)
            }),
            canvas: painter.canvas(order.size),
            over: over.then(|| Over::new(state)),
            order,
            reel,
            next: 0,
            view,
            soft: None,
            state: state.clone(),
            moment: None,
            whole: false,
        }
    }

    /// How much of the way in is done at the picture `n`, or how much of the way out is not. 1 in between.
    fn there(&self, n: usize) -> f64 {
        let way = self.order.comes.pictures(self.order.rate);
        let near = n.min(self.count - 1 - n);
        if near < way {
            near as f64 / way as f64
        } else {
            1.0
        }
    }

    /// The next picture on the canvas. Gives nothing after the last one.
    fn paint(&mut self, painter: &Painter) -> Option<()> {
        if self.next == self.count {
            return None;
        }
        let there = self.there(self.next);
        self.next += 1;
        if let Some(reel) = &mut self.reel {
            self.moment = Some(reel.next()?);
        } else if self.whole && there == 1.0 {
            // Nothing moves in it.
            return Some(());
        }
        self.show(painter, there);
        Some(())
    }

    /// Paints the moment that it has come to, `there` of the way in done.
    fn show(&mut self, painter: &Painter, there: f64) {
        self.whole = there == 1.0;
        let ground = self.order.ground;
        let [r, g, b, _] = ground.to_array().map(|n| f64::from(n) / 255.0);
        let clear = Some(wgpu::Color { r, g, b, a: 1.0 });
        let [w, h] = self.order.size.map(|n| n as f32);
        let (scale, shift) = (self.view.scale[0], egui::Vec2::from(self.view.shift));
        let place = |at: egui::Pos2| (at.to_vec2() * scale + shift).to_pos2();
        let mut hand = None;
        match (&self.order.what, &self.moment) {
            (What::Still { frame, atlas }, _) => {
                painter.draw(frame, atlas, &mut self.canvas, self.view, clear);
            }
            (What::Moves { c, atlas, .. }, Some(moment)) => {
                let frame = reel::frame(c, moment);
                painter.draw(&frame, atlas, &mut self.canvas, self.view, clear);
                hand = moment
                    .hand
                    .filter(|h| self.order.pointer && h.seen > 0.0 && self.whole);
            }
            (What::Moves { .. }, None) => return,
        }
        let button = self.order.measured.button;
        let button = button.map(|b| Rect::from_min_max(place(b.min), place(b.max)));
        if let Some(over) = &mut self.over
            && (button.is_some() || hand.is_some())
        {
            let words = match &self.order.what {
                What::Moves { words, .. } => words.as_deref(),
                What::Still { .. } => None,
            };
            over.paint(&self.canvas, |p| {
                if let Some(r) = button {
                    let below = Rect::from_min_max(pos2(0.0, r.top() + 1.0), pos2(w, h));
                    p.rect_filled(below, 0.0, ground);
                    thing::pill(p, r, words);
                }
                if let Some(hand) = hand {
                    let size = POINTER * w.min(h) * (1.0 - 0.1 * hand.down);
                    pointer::arrow(p, place(hand.at), size, hand.seen);
                }
            });
        }
        if !self.whole {
            let soft = self.soft.get_or_insert_with(|| Soft::new(&self.state));
            soft.paint(&self.canvas, ground, self.order.comes, there);
        }
    }
}

/// The first picture of a film in which somebody stands there whole, for the card.
fn first(mut order: Order, painter: &Painter, state: &RenderState) -> Film {
    let comes = std::mem::replace(&mut order.comes, Comes::Cut);
    let mut film = Film::new(order, painter, state);
    film.paint(painter);
    film.order.comes = comes;
    film
}

/// Whether this system has an encoder. If not, what a person can do about it.
fn can_save() -> Result<(), String> {
    // The smallest film that every encoder takes.
    let mut encoder = encoder::Encoder::new([320, 240], 30)?;
    let grey = [vec![128; 320 * 240], vec![128; 320 * 120]].concat();
    let mut pictures = encoder.put(&grey)?.len();
    pictures += encoder.finish()?.len();
    match pictures {
        1 => Ok(()),
        _ => Err("The encoder of this system does not work.".into()),
    }
}

/// How a film ended that is not there.
#[derive(Debug, PartialEq)]
enum Ended {
    Stopped,
    Failed(String),
}

impl From<String> for Ended {
    fn from(why: String) -> Ended {
        Ended::Failed(why)
    }
}

impl From<std::io::Error> for Ended {
    fn from(e: std::io::Error) -> Ended {
        use std::io::ErrorKind::*;
        Ended::Failed(match e.kind() {
            StorageFull | QuotaExceeded => "The disk is full.".into(),
            PermissionDenied => {
                "Nothing can be written there. Take another folder, or close the program that has the old film open.".into()
            }
            ReadOnlyFilesystem => "Nothing can be written there. Take another folder.".into(),
            NotFound => "The folder is not there any more.".into(),
            _ => format!("It could not be written: {e}."),
        })
    }
}

/// A film that is being made, beside the window.
pub struct Job {
    target: PathBuf,
    count: usize,
    done: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    end: Receiver<Result<(), Ended>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Job {
    fn start(order: Order, target: &Path, state: &RenderState, ctx: &egui::Context) -> Job {
        let (sender, end) = channel();
        let (done, stop) = (Arc::default(), Arc::default());
        let job = Job {
            target: target.into(),
            count: order.count(),
            done: Arc::clone(&done),
            stop: Arc::clone(&stop),
            end,
        };
        let (target, state, ctx) = (target.to_owned(), state.clone(), ctx.clone());
        std::thread::spawn(move || {
            let made = make(order, &target, &state, &|n| {
                done.store(n, Ordering::Relaxed);
                stop.load(Ordering::Relaxed)
            });
            // The window may be closed already.
            let _ = sender.send(made);
            ctx.request_repaint();
        });
        job
    }

    fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// From 0 to 1.
    fn part(&self) -> f32 {
        self.done.load(Ordering::Relaxed) as f32 / self.count.max(1) as f32
    }

    fn end(&self) -> Option<Result<(), Ended>> {
        match self.end.try_recv() {
            Ok(end) => Some(end),
            Err(TryRecvError::Empty) => None,
            // It has crashed.
            Err(TryRecvError::Disconnected) => {
                Some(Err(Ended::Failed("Something went wrong inside.".into())))
            }
        }
    }
}

/// The same graphics card, with a list of pictures of its own. Only the thread of the window may write into the list of the
/// window: egui reads it all the while it paints, and [`crate::quick`] once more meanwhile. A writer that comes in between
/// waits for the first, and the second waits for the writer.
fn beside(state: &RenderState) -> RenderState {
    let own = Renderer::new(&state.device, state.target_format, Default::default());
    RenderState {
        renderer: Arc::new(RwLock::new(own)),
        ..state.clone()
    }
}

/// `told` hears how many pictures are done and says whether to stop. Nothing is left of a film that was not finished.
fn make(
    order: Order,
    target: &Path,
    state: &RenderState,
    told: &dyn Fn(usize) -> bool,
) -> Result<(), Ended> {
    let (size, rate) = (order.size, order.rate);
    let state = &beside(state);
    let painter = Painter::new(state);
    let mut film = Film::new(order, &painter, state);
    let mut writer = mp4::Writer::new(target, size, rate, film.count)?;
    let mut encoder = encoder::Encoder::new(size, rate)?;
    let sides = size.map(|n| n as usize);
    let mut done = 0;
    while film.paint(&painter).is_some() {
        let pixels = painter.wait_for(&film.canvas);
        if pixels.len() != sides[0] * sides[1] * 4 {
            return Err(Ended::Failed("The graphics card stopped.".into()));
        }
        for picture in encoder.put(&yuv::nv12(&pixels, sides))? {
            writer.put(&picture)?;
        }
        done += 1;
        if told(done) {
            return Err(Ended::Stopped);
        }
    }
    for picture in encoder.finish()? {
        writer.put(&picture)?;
    }
    if told(done) {
        return Err(Ended::Stopped);
    }
    writer.finish()?;
    Ok(())
}

/// How long the window sleeps while a film is made.
const TOLD: Duration = Duration::from_millis(100);
