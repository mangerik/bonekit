//! The card on which a film is chosen, and the small one that says how far it is and where it lies.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use eframe::egui::{
    self, Align2, Color32, Id, Key, LayerId, Modifiers, Order as Layer, Pos2, Rect, Role,
    ScrollArea, Sense, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};
use eframe::egui_wgpu::RenderState;

use super::reel::{self, Part, Plan};
use super::soft::{Comes, WAY};
use super::{Ended, Film, Job, Measured, Order, TOLD, What, can_save, first, measure, touch};
use crate::acp;
use crate::app;
use crate::look::{self, BOLD, BRIGHT, HIT, MEDIUM, MUTED, SIZE, SOFT, TEXT, Weight};
use crate::paint::Painter;
use crate::palette::{self, Chooser};
use crate::start;
use crate::thing;

pub const NAME: &str = "Save as a film";
/// As people post them: upright, square and lying.
const SHAPES: [(&str, [u32; 2]); 3] = [
    ("9:16", [1080, 1920]),
    ("1:1", [1080, 1080]),
    ("16:9", [1920, 1080]),
];
const RATES: [u32; 2] = [30, 60];
const WAYS: [(&str, Comes); 3] = [
    ("None", Comes::Cut),
    ("Fade", Comes::Fade),
    ("Blur", Comes::Focus),
];
/// For how many seconds the preview stands there whole, and is empty, before somebody comes in once more.
const STANDS: f64 = 1.2;
const EMPTY: f64 = 0.3;
const WIDE: f32 = 680.0;
const RIM: f32 = 20.0;
const PREVIEW: Vec2 = vec2(240.0, 386.0);
const LIST: f32 = 150.0;
const ROW: f32 = 26.0;
const LABEL: f32 = 126.0;
/// How wide the small card is, and how long the word stands that a film was stopped.
const NOTE: f32 = 300.0;
const GONE: f64 = 5.0;

/// What stays from one film to the next while the editor runs.
#[derive(Clone, Copy)]
struct Taste {
    shape: usize,
    rate: usize,
    pointer: bool,
    way: usize,
}

/// What the card is opened for.
pub struct Wish {
    pub name: String,
    pub what: What,
    /// The clip that is open, or none while it is tried.
    pub clip: Option<usize>,
    pub left: bool,
    pub moving: bool,
    /// The ground of the stage.
    pub ground: Color32,
}

type Found = (Plan, Measured, Result<(), String>);

struct Card {
    wish: Wish,
    /// The movements in their order.
    parts: Vec<Part>,
    /// Chosen by hand, or as many as make a usual film.
    rounds: Option<u32>,
    ground: Color32,
    chooser: Option<Chooser>,
    /// Is looked for beside the window. What was found belongs to its plan.
    looks: Option<Receiver<Found>>,
    found: Option<Found>,
    /// The first picture, and what it was painted for.
    preview: Option<(Preview, Film)>,
    /// Since when the preview shows how somebody comes in and leaves.
    since: f64,
}

/// Everything that the first picture depends on.
type Preview = (Vec<Part>, usize, Color32, [u32; 2], usize);

enum State {
    None,
    Saves(Job),
    Done(PathBuf),
    /// Why there is no film, and since when that stands there if it goes away by itself.
    Not(String, Option<f64>),
}

pub struct Films {
    state: RenderState,
    taste: Taste,
    card: Option<Card>,
    job: State,
}

#[derive(Debug, PartialEq)]
pub enum Asked {
    /// To open in the program of the system.
    Browse(String),
}

/// What asks for a place: with a name for the file. It asks itself before an older film is replaced.
pub type Dialog = Box<dyn Fn(&str) -> Option<PathBuf>>;

pub fn dialog() -> Dialog {
    Box::new(|name| {
        let dialog = rfd::FileDialog::new().set_title(NAME).set_file_name(name);
        dialog.add_filter("Film", &["mp4"]).save_file()
    })
}

/// Where the film goes. A name without its ending gets it, and then somebody has to agree again if that one is there.
fn place(dialog: &Dialog, name: &str) -> Option<PathBuf> {
    let mut name = name.to_string();
    loop {
        let path = dialog(&name)?;
        let ends = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("mp4"));
        if ends {
            return Some(path);
        }
        let mut whole = path.into_os_string();
        whole.push(".mp4");
        let whole = PathBuf::from(whole);
        if !whole.exists() {
            return Some(whole);
        }
        name = whole.file_name()?.to_string_lossy().into_owned();
    }
}

impl Card {
    fn new(wish: Wish) -> Card {
        let parts = match (&wish.what, wish.clip) {
            (What::Still { .. }, _) => vec![],
            (What::Moves { c, .. }, None) if touch::answers_a_hand(c) => vec![Part::Touched],
            (_, clip) => vec![Part::Clip(clip.unwrap_or(0))],
        };
        Card {
            ground: wish.ground,
            wish,
            parts,
            rounds: None,
            chooser: None,
            looks: None,
            found: None,
            preview: None,
            since: 0.0,
        }
    }

    fn plan(&self, rounds: u32) -> Plan {
        Plan {
            parts: self.parts.clone(),
            rounds,
            // As in Try, where nothing is turned round.
            left: self.wish.left && !self.parts.contains(&Part::Touched),
            moving: self.wish.moving,
        }
    }

    /// What is known about the film as it is chosen now. Until then somebody looks for it.
    fn measured(&mut self, ctx: &egui::Context) -> Option<(Measured, Result<(), String>)> {
        if let Some(found) = self.looks.as_ref().and_then(|l| l.try_recv().ok()) {
            (self.found, self.looks) = (Some(found), None);
        }
        let plan = self.plan(1);
        if let Some((for_it, measured, can)) = &self.found
            && *for_it == plan
        {
            return Some((measured.clone(), can.clone()));
        }
        if self.looks.is_none() {
            let (sender, looks) = channel();
            let (what, ctx) = (self.wish.what.clone(), ctx.clone());
            let known = self.found.as_ref().map(|f| f.2.clone());
            std::thread::spawn(move || {
                let measured = measure(&what, &plan);
                let _ = sender.send((plan, measured, known.unwrap_or_else(can_save)));
                ctx.request_repaint();
            });
            self.looks = Some(looks);
        }
        None
    }

    /// `more` seconds are for coming in and leaving.
    fn rounds(&self, round: f64, more: f64) -> u32 {
        let usual = match &self.wish.what {
            What::Still { .. } => 1,
            _ => reel::usual_rounds(round, self.parts.len()),
        };
        let rounds = self.rounds.unwrap_or(usual);
        rounds.clamp(1, reel::most_rounds(round, more))
    }

    /// The name that the save window begins with.
    fn file(&self) -> String {
        let name = &self.wish.name;
        match (&self.parts[..], &self.wish.what) {
            ([Part::Clip(i)], What::Moves { c, .. }) => {
                format!("{name}-{}.mp4", c.clips[*i].name)
            }
            _ => format!("{name}.mp4"),
        }
    }

    /// All that can be chosen: what a hand does with it first, then its clips.
    fn list(&self) -> Vec<(Part, String)> {
        let What::Moves { c, .. } = &self.wish.what else {
            return vec![];
        };
        let used = touch::answers_a_hand(c).then(|| (Part::Touched, touch::name(c).to_string()));
        let clips = c.clips.iter().enumerate();
        let clips = clips.map(|(i, clip)| (Part::Clip(i), thing::said(&clip.name)));
        used.into_iter().chain(clips).collect()
    }

    /// The movements, to take one or several. Their number says when their turn is.
    fn movements(&mut self, ui: &mut Ui, r: Rect) {
        let list = self.list();
        ui.painter().rect_filled(r, 8.0, look::WELL);
        let inner = r.shrink(4.0);
        let mut inside = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("movements"));
        let shown = ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                for (i, (part, name)) in list.iter().enumerate() {
                    let size = vec2(ui.available_width(), ROW);
                    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
                    // "wave" and "Wave" are two movements with one name here.
                    let ui = &mut ui.new_child(UiBuilder::new().max_rect(row).id_salt(i));
                    let turn = self.parts.iter().position(|p| p == part);
                    let several = self.parts.len() > 1;
                    let add = Rect::from_center_size(
                        row.right_center() - vec2(17.0, 0.0),
                        vec2(24.0, 22.0),
                    );
                    let wide = row.with_max_x(add.left() - 2.0);
                    let response = look::press_in(ui, wide, "movement", name, Some(turn.is_some()));
                    let p = ui.painter();
                    if turn.is_some() || response.hovered() {
                        p.rect_filled(
                            row,
                            6.0,
                            if turn.is_some() {
                                look::CHOSEN
                            } else {
                                look::HOVER
                            },
                        );
                    }
                    let color = if turn.is_some() { BRIGHT } else { SOFT };
                    let at = row.left_center() + vec2(10.0, 0.0);
                    let end = look::text(p, at, Align2::LEFT_CENTER, name, MEDIUM, SIZE, color);
                    if let Some(turn) = turn.filter(|_| several) {
                        let at = pos2(end.right() + 8.0, row.center().y);
                        let turn = (turn + 1).to_string();
                        look::text(
                            p,
                            at,
                            Align2::LEFT_CENTER,
                            &turn,
                            TEXT,
                            SIZE,
                            look::ACCENT_LIGHT,
                        );
                    }
                    look::focus(p, &response, wide, 6.0);
                    if response.clicked() {
                        self.parts = vec![*part];
                        self.rounds = None;
                    }
                    let (picture, says) = match turn {
                        Some(_) if several => ("minus", format!("Leave out {name}")),
                        Some(_) => continue,
                        None => ("plus", format!("And then {name}")),
                    };
                    if look::tool(ui, add, picture, &says, "", None).clicked() {
                        match turn {
                            Some(turn) => drop(self.parts.remove(turn)),
                            None => self.parts.push(*part),
                        }
                        self.rounds = None;
                    }
                }
            });
        look::fade(ui.painter(), &shown, look::WELL);
    }
}

/// How far somebody has come in after so many seconds of the preview, and how long that can stay on the screen.
/// `slow` where the processor paints, which gets half as many pictures to do.
fn shown(second: f64, slow: bool) -> (f64, Option<f64>) {
    let second = second.max(0.0) % (WAY + STANDS + WAY + EMPTY);
    let leaves = WAY + STANDS;
    if (WAY..leaves).contains(&second) {
        return (1.0, Some(leaves - second));
    }
    let there = match second < WAY {
        true => second / WAY,
        false => (1.0 - (second - leaves) / WAY).max(0.0),
    };
    (there, Some(if slow { 1.0 / 15.0 } else { 1.0 / 30.0 }))
}

fn known(ui: &Ui, r: Rect, name: &str) {
    let response = ui.interact(r, ui.scope_id().with(("word", name)), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, name));
}

impl Films {
    pub fn new(state: &RenderState) -> Films {
        Films {
            state: state.clone(),
            taste: Taste {
                shape: 0,
                rate: 1,
                pointer: true,
                way: 0,
            },
            card: None,
            job: State::None,
        }
    }

    pub fn open(&mut self, wish: Wish) {
        self.card = Some(Card::new(wish));
    }

    /// The card stands over everything.
    pub fn asks(&self) -> bool {
        self.card.is_some()
    }

    pub fn saves(&self) -> bool {
        matches!(self.job, State::Saves(_))
    }

    /// Stops a film and waits until nothing is left of it, before the program ends.
    pub fn leave(&mut self) {
        if let State::Saves(job) = std::mem::replace(&mut self.job, State::None) {
            job.stop();
            let _ = job.end.recv_timeout(std::time::Duration::from_secs(10));
        }
    }

    /// The card for a film. `dialog` asks where it goes.
    /// `calm` if nothing should move by itself.
    pub fn card(
        &mut self,
        ui: &mut Ui,
        window: Rect,
        painter: &Painter,
        dialog: &Dialog,
        calm: bool,
    ) {
        let busy = self.saves();
        let Some(card) = &mut self.card else { return };
        let mut inside = app::above_all(ui, window, NAME);
        let ui = &mut inside;
        let ctx = ui.ctx().clone();
        let found = card.measured(&ctx);
        let high = 46.0 + PREVIEW.y + 18.0 + look::BUTTON + RIM;
        let r = Rect::from_center_size(window.center(), vec2(WIDE, high));
        let r = Rect::from_min_size(r.min.round(), r.size());
        let p = ui.painter().clone();
        look::float(&p, r);
        let left = r.left() + RIM;
        let at = pos2(left, r.top() + 25.0);
        look::text(&p, at, Align2::LEFT_CENTER, NAME, BOLD, SIZE, BRIGHT);

        let taste = &mut self.taste;
        let size = SHAPES[taste.shape].1;
        let touched = card.parts.contains(&Part::Touched);
        let more = WAYS[taste.way].1.seconds();
        let order = found.as_ref().map(|(measured, _)| Order {
            what: card.wish.what.clone(),
            plan: card.plan(card.rounds(measured.round, more)),
            measured: measured.clone(),
            size,
            rate: RATES[taste.rate],
            ground: card.ground,
            pointer: touched && taste.pointer,
            comes: WAYS[taste.way].1,
        });

        // The first picture, as large as there is room for.
        let room = Rect::from_min_size(pos2(left, r.top() + 46.0), PREVIEW);
        p.rect_filled(room, 8.0, look::WELL);
        let [w, h] = size.map(|n| n as f32);
        let scale = ((room.width() - 16.0) / w).min((room.height() - 16.0) / h);
        let picture = Rect::from_center_size(room.center(), vec2(w, h) * scale);
        known(ui, picture, "The first picture of the film");
        let zoom = ctx.pixels_per_point();
        let px = [picture.width(), picture.height()].map(|n| (n * zoom).round().max(1.0) as u32);
        let wanted: Preview = (card.parts.clone(), taste.shape, card.ground, px, taste.way);
        if let Some(order) = &order
            && card.preview.as_ref().is_none_or(|(old, _)| *old != wanted)
        {
            let order = Order {
                size: px,
                ..order.clone()
            };
            card.preview = Some((wanted, first(order, painter, &self.state)));
            card.since = ctx.input(|i| i.time);
        }
        if let Some((_, film)) = &mut card.preview
            && film.order.comes != Comes::Cut
        {
            let (there, wait) = match calm {
                true => (0.5, None),
                false => shown(ctx.input(|i| i.time) - card.since, painter.slow),
            };
            // While it stands there it is painted once.
            if !(film.whole && there == 1.0) {
                film.show(painter, there);
            }
            if let Some(wait) = wait {
                ctx.request_repaint_after(Duration::from_secs_f64(wait));
            }
        }
        p.rect_filled(picture, 0.0, card.ground);
        if let Some((_, film)) = card
            .preview
            .as_ref()
            .filter(|(old, _)| old.1 == taste.shape)
        {
            p.image(film.canvas.id, picture, look::whole(), Color32::WHITE);
        }

        let x = room.right() + 24.0;
        let right = r.right() - RIM;
        let mut y = room.top();
        let list = Rect::from_min_max(pos2(x, y + 22.0), pos2(right, y + 22.0 + LIST));
        if matches!(card.wish.what, What::Still { .. }) {
            let says = "This is just a drawing, so nothing moves in the film. Press \"Make it move\" or ask your agent for it, and it gets movements that can be saved here.";
            let words = p.layout(says.into(), look::font(TEXT, SIZE), SOFT, right - x);
            known(ui, Rect::from_min_size(pos2(x, y), words.size()), says);
            p.galley(pos2(x, y), words, SOFT);
        } else {
            let at = pos2(x, y + 8.0);
            look::text(&p, at, Align2::LEFT_CENTER, "Movement", TEXT, SIZE, SOFT);
            let at = pos2(right, y + 8.0);
            let hint = "+ adds one after it";
            look::text(&p, at, Align2::RIGHT_CENTER, hint, TEXT, look::SMALL, MUTED);
            card.movements(ui, list);
        }
        y = list.bottom() + 12.0;
        let mut row = |name: &str| {
            let line = Rect::from_min_max(pos2(x + LABEL, y), pos2(right, y + 28.0));
            let at = pos2(x, line.center().y);
            look::text(&p, at, Align2::LEFT_CENTER, name, TEXT, SIZE, SOFT);
            y += 34.0;
            line
        };

        let line = row("Shape");
        let names = SHAPES.map(|s| s.0);
        let wide = look::choices_width(&p, &names, false);
        let place = Rect::from_min_size(line.min, vec2(wide, 28.0));
        if let Some(i) = look::choices(ui, place, &names, &[], &[], taste.shape) {
            taste.shape = i;
        }

        let line = row("In and out");
        let names = WAYS.map(|w| w.0);
        let wide = look::choices_width(&p, &names, false);
        let place = Rect::from_min_size(line.min, vec2(wide, 28.0));
        if let Some(i) = look::choices(ui, place, &names, &[], &[], taste.way) {
            taste.way = i;
        }

        let line = row("Background");
        let dots = [
            ("Light", look::SHEET),
            ("White", Color32::WHITE),
            ("Dark", look::PAGE),
        ];
        let mut at = line.left_center() + vec2(12.0, 0.0);
        for (name, color) in dots {
            let on = card.chooser.is_none() && card.ground == color;
            let [r, g, b, _] = color.to_array();
            if palette::dot(ui, at, name, [r, g, b], on).clicked() {
                (card.ground, card.chooser) = (color, None);
            }
            at.x += 30.0;
        }
        let [red, green, blue, _] = card.ground.to_array();
        let now = [red, green, blue];
        let place = Rect::from_center_size(at + vec2(2.0, 0.0), vec2(28.0, 28.0));
        let opens = look::tool(
            ui,
            place,
            "palette",
            "Another colour",
            "",
            Some(card.chooser.is_some()),
        );
        let opened = opens.clicked();
        if opened {
            card.chooser = match card.chooser {
                Some(_) => None,
                None => Some(Chooser::new("Background".into(), "of the film".into(), now)),
            };
        }

        let line = row("Length");
        let round = found.as_ref().map(|(m, _)| m.round);
        let mut length = String::new();
        if let Some(round) = round {
            let rounds = card.rounds(round, more);
            let seconds = round * f64::from(rounds) + more;
            length = format!("{seconds:.1} s, ");
            let step = |x: f32| Rect::from_min_size(line.min + vec2(x, 0.0), vec2(28.0, 28.0));
            let still = matches!(card.wish.what, What::Still { .. });
            let says = match (still, rounds) {
                (true, _) => format!("{seconds:.0} seconds"),
                (_, 1) => format!("once, {seconds:.1} seconds"),
                (_, n) => format!("{n} times, {seconds:.1} seconds"),
            };
            let (less, again) = match still {
                true => ("Shorter", "Longer"),
                false => ("One time less", "One time more"),
            };
            if rounds > 1 {
                if look::tool(ui, step(0.0), "minus", less, "", None).clicked() {
                    card.rounds = Some(rounds - 1);
                }
            } else {
                look::idle_tool(ui, step(0.0), "minus", less, "It is seen once at least");
            }
            let words = Rect::from_min_size(line.min + vec2(34.0, 0.0), vec2(138.0, 28.0));
            look::text(
                &p,
                words.center(),
                Align2::CENTER_CENTER,
                &says,
                MEDIUM,
                SIZE,
                BRIGHT,
            );
            known(ui, words, &says);
            if rounds < reel::most_rounds(round, more) {
                if look::tool(ui, step(178.0), "plus", again, "", None).clicked() {
                    card.rounds = Some(rounds + 1);
                }
            } else {
                look::idle_tool(
                    ui,
                    step(178.0),
                    "plus",
                    again,
                    "A film is ten minutes long at most",
                );
            }
        }

        let line = row("Pictures a second");
        let names = ["30", "60"];
        let wide = look::choices_width(&p, &names, false);
        let place = Rect::from_min_size(line.min, vec2(wide, 28.0));
        if let Some(i) = look::choices(ui, place, &names, &[], &[], taste.rate) {
            taste.rate = i;
        }

        if touched {
            let line = row("Pointer");
            let place = Rect::from_min_size(line.min + vec2(2.0, 5.0), look::SWITCH);
            if look::switch(ui, place, "Show the pointer", taste.pointer) {
                taste.pointer = !taste.pointer;
            }
        }

        let y = r.bottom() - RIM - look::BUTTON;
        let save = "Save the film";
        let place = Rect::from_min_size(
            pos2(left, y),
            vec2(look::button_width(&p, save, false), look::BUTTON),
        );
        let not = Rect::from_min_size(
            place.right_top() + vec2(6.0, 0.0),
            vec2(look::button_width(&p, "Not now", false), look::BUTTON),
        );
        let closes = look::button(ui, not, None, "Not now", Weight::Ghost).clicked();
        let trouble = match &found {
            Some((_, Err(why))) => Some(&why[..]),
            _ if busy => Some("One film at a time. The other one is still being saved."),
            _ => None,
        };
        let mut saves = false;
        if trouble.is_some() || found.is_none() {
            p.rect_filled(place, 8.0, look::RAISED);
            look::text(
                &p,
                place.center(),
                Align2::CENTER_CENTER,
                save,
                MEDIUM,
                SIZE,
                look::FAINT,
            );
            look::idle(
                ui,
                place,
                save,
                trouble.unwrap_or("It is looked through first"),
            );
        } else {
            saves = look::button(ui, place, None, save, Weight::Solid).clicked();
        }
        let says = match trouble {
            Some(why) => why.to_string(),
            None => format!("MP4, {} x {}, {length}no sound", size[0], size[1]),
        };
        let color = if trouble.is_some() { BRIGHT } else { MUTED };
        let words = p.layout(
            says.clone(),
            look::font(TEXT, SIZE),
            color,
            right - not.right() - 16.0,
        );
        let at = pos2(
            not.right() + 14.0,
            y + (look::BUTTON - words.size().y) / 2.0,
        );
        known(ui, Rect::from_min_size(at, words.size()), &says);
        p.galley(at, words, color);

        let mut escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if let Some(chooser) = &mut card.chooser {
            // To the left, so that the button that opened it stays free.
            let corner = pos2(
                opens.rect.left() - 12.0 - palette::CARD.x,
                opens.rect.center().y - 170.0,
            );
            let place = Rect::from_min_size(corner, palette::CARD);
            if let Some([r, g, b]) = chooser.card(ui, place) {
                card.ground = Color32::from_rgb(r, g, b);
            }
            let away = ui.input(|i| {
                let at = i.pointer.interact_pos();
                i.pointer.any_pressed() && at.is_some_and(|at| !place.contains(at))
            });
            if (away && !opened) || std::mem::take(&mut escape) {
                card.chooser = None;
            }
        }
        if saves
            && let Some(order) = order
            && let Some(target) = self::place(dialog, &card.file())
        {
            self.job = State::Saves(Job::start(order, &target, &self.state, &ctx));
            self.card = None;
        } else if closes || escape {
            self.card = None;
        }
    }

    /// The small card at the lower left: how far it is, and afterwards the way to the film.
    pub fn note(&mut self, ui: &Ui, window: Rect) -> Option<Asked> {
        let ctx = ui.ctx().clone();
        let time = ctx.input(|i| i.time);
        if let State::Saves(job) = &self.job {
            match job.end() {
                None => ctx.request_repaint_after(TOLD),
                Some(Ok(())) => self.job = State::Done(job.target.clone()),
                Some(Err(Ended::Stopped)) => {
                    self.job = State::Not("Stopped. No film was saved.".into(), Some(time));
                }
                Some(Err(Ended::Failed(why))) => {
                    self.job = State::Not(format!("No film was saved. {why}"), None);
                }
            }
        }
        if let State::Not(_, Some(since)) = &self.job {
            if time - since > GONE {
                self.job = State::None;
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs_f64(GONE + 0.1));
            }
        }
        let name = |path: &Path| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            start::brief(Path::new(&*name), 30)
        };
        let (says, color) = match &self.job {
            State::None => return None,
            State::Saves(job) => {
                let part = (100.0 * job.part()).floor();
                (format!("Saving {}, {part:.0}%", name(&job.target)), BRIGHT)
            }
            State::Done(path) => (format!("Saved {}", name(path)), BRIGHT),
            State::Not(why, since) => (why.clone(), if since.is_some() { BRIGHT } else { HIT }),
        };
        let layer = LayerId::new(Layer::Foreground, Id::unique("film"));
        let p = ctx.layer_painter(layer);
        let words = p.layout(
            says.clone(),
            look::font(TEXT, SIZE),
            color,
            NOTE - 28.0 - 28.0,
        );
        let more = match &self.job {
            State::Saves(_) => 14.0,
            State::Done(_) => 10.0 + look::BUTTON,
            _ => 0.0,
        };
        let size = vec2(NOTE, 14.0 + words.size().y + more + 14.0);
        let r = Rect::from_min_size(window.left_bottom() + vec2(14.0, -14.0 - size.y), size);
        let area = egui::Area::new(Id::unique("film"))
            .order(Layer::Foreground)
            .fixed_pos(r.min)
            .constrain(false);
        let mut asked = None;
        area.show(&ctx, |ui| {
            // What is pressed here is not pressed below.
            ui.allocate_rect(r, Sense::click_and_drag());
            let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("film note"));
            let ui = &mut inside;
            let p = ui.painter().clone();
            look::float(&p, r);
            let at: Pos2 = r.min + vec2(14.0, 14.0);
            known(ui, Rect::from_min_size(at, words.size()), &says);
            let below = at.y + words.size().y + 10.0;
            p.galley(at, words, color);
            let cross =
                Rect::from_center_size(pos2(r.right() - 20.0, at.y + 8.0), vec2(24.0, 24.0));
            let does = if self.saves() {
                "Stop saving the film"
            } else {
                "Close"
            };
            let pressed = look::tool(ui, cross, "x", does, "", None).clicked();
            match &self.job {
                State::Saves(job) => {
                    if pressed {
                        job.stop();
                    }
                    let line = Rect::from_min_size(pos2(at.x, below), vec2(NOTE - 28.0, 4.0));
                    p.rect_filled(line, 2.0, look::CHOSEN);
                    let part = line.with_max_x(line.left() + line.width() * job.part().max(0.02));
                    p.rect_filled(part, 2.0, look::ACCENT_LIGHT);
                }
                State::Done(path) => {
                    let mut x = at.x;
                    let folder = path.parent().unwrap_or(path);
                    let ways = [
                        (Some("play"), "Play it", &**path),
                        (Some("folder-open"), "Show the folder", folder),
                    ];
                    for (picture, name, path) in ways {
                        let wide = look::button_width(&p, name, picture.is_some());
                        let place = Rect::from_min_size(pos2(x, below), vec2(wide, look::BUTTON));
                        x += wide + 6.0;
                        if look::button(ui, place, picture, name, Weight::Ghost).clicked() {
                            asked = Some(Asked::Browse(acp::shown(path)));
                        }
                    }
                }
                _ => {}
            }
            if pressed && !self.saves() {
                self.job = State::None;
            }
        });
        asked
    }
}
