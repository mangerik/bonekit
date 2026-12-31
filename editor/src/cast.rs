//! The example characters, alive: they walk, jump and strike as they do in a game, look at the pointer, and answer when
//! they are pressed. `crates/play` moves them from their own two files, which are part of this program.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use bonekit_core::Finished;
use bonekit_play::{Actor, Character, Look, Place, TICK};
use eframe::egui::{self, Color32, Pos2, Rect, Vec2, pos2, vec2};
use eframe::wgpu;
use kurbo::Vec2 as Point;

use crate::acp;
use crate::look;
use crate::paint::{Atlas, Canvas, Painter, View};
use crate::start;
use crate::thing::Thing;

/// A character that comes with the program.
pub struct Example {
    pub id: &'static str,
    pub name: &'static str,
    /// Who it is, in two or three words.
    pub about: &'static str,
    pub drawing: &'static str,
    pub data: &'static str,
    /// What it does when it is pressed, one after the other, and how far that reaches.
    acts: &'static [(Act, Reach)],
}

/// How far something goes behind it, before it and above its feet, in heights of the character. Fire and dust count.
type Reach = [f32; 3];

/// Something a character does where it stands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Jump,
    /// Again while it strikes asks for the next strike.
    Strike,
    Play(&'static str),
}

macro_rules! example {
    ($id:literal, $name:literal, $about:literal, $acts:expr) => {
        Example {
            id: $id,
            name: $name,
            about: $about,
            drawing: include_str!(concat!("../../characters/", $id, "/drawing.svg")),
            data: include_str!(concat!("../../characters/", $id, "/character.toml")),
            acts: $acts,
        }
    };
}

pub const OREN: usize = 0;
pub const KIRANA: usize = 1;
pub const GUPALA: usize = 2;
pub const JALAK: usize = 3;
pub const NAGA: usize = 4;

/// Those that everybody may use, see characters/LICENSE.md. The rights in Raka stay with his owner, so he is not here.
pub const EXAMPLES: [Example; 5] = [
    example!(
        "oren",
        "Oren",
        "The orange cat",
        &[
            (Act::Jump, [1.02, 1.02, 1.6]),
            (Act::Strike, [0.86, 0.96, 1.3])
        ]
    ),
    example!(
        "kirana",
        "Kirana",
        "A young explorer",
        &[
            (Act::Play("wave"), [0.55, 0.4, 1.05]),
            (Act::Strike, [0.62, 0.92, 1.1]),
            (Act::Jump, [0.5, 0.6, 1.42])
        ]
    ),
    example!(
        "gupala",
        "Gupala",
        "A stone guardian",
        &[
            (Act::Play("raung"), [0.84, 1.0, 1.15]),
            (Act::Strike, [1.1, 1.2, 1.42]),
            (Act::Jump, [1.1, 0.9, 1.25])
        ]
    ),
    example!(
        "jalak",
        "Jalak",
        "A Bali starling",
        &[
            (Act::Play("sing"), [0.63, 0.55, 1.15]),
            (Act::Jump, [0.7, 0.7, 1.85])
        ]
    ),
    example!(
        "naga",
        "Naga",
        "A fire serpent",
        &[
            (Act::Strike, [0.9, 1.2, 1.15]),
            (Act::Play("hiss"), [0.6, 0.5, 1.05])
        ]
    ),
];

/// The two files that `bonekit new` begins a character and a mascot with. They stand for those that are not made yet.
pub const OWN: [Example; 2] = [
    example!(
        "_template",
        "A new character",
        "",
        &[(Act::Jump, [0.36, 0.5, 1.45])]
    ),
    example!(
        "_mascot",
        "A new mascot",
        "",
        &[
            (Act::Play("cheer"), [0.36, 0.36, 1.2]),
            (Act::Play("wave"), [0.26, 0.35, 1.06])
        ]
    ),
];

/// Finished UI components that show what else can be made: two that a click switches, and one that slides.
const CONTROLS: [&str; 3] = ["switch", "heart", "slider"];

impl Example {
    /// Puts its two files into a folder of its own in `home`. What is there already stays as it is, and a file of another
    /// character is not completed with one of this.
    pub fn put(&self, home: &Path) -> Result<PathBuf, String> {
        let folder = home.join(self.id);
        let trouble = |e| format!("{} cannot be written: {e}", acp::shown(&folder));
        std::fs::create_dir_all(&folder).map_err(trouble)?;
        let files = [("drawing.svg", self.drawing), ("character.toml", self.data)];
        let own = files.iter().all(|(name, text)| {
            let file = folder.join(name);
            !file.exists() || std::fs::read(file).is_ok_and(|had| had == text.as_bytes())
        });
        for (name, text) in files {
            let file = folder.join(name);
            if own && !file.exists() {
                bonekit_core::replace_file(&file, text.as_bytes()).map_err(trouble)?;
            }
        }
        Ok(folder)
    }
}

/// A pointer that rests this long is no longer looked at.
const BORED: f64 = 2.5;
/// Nearer to its mark than this many px, a character has arrived.
const THERE: f64 = 4.0;

/// One character on a flat ground. Places are px from a point of its own on that ground, right and down.
pub struct Player {
    pub who: usize,
    acts: &'static [(Act, Reach)],
    c: Arc<Character>,
    atlas: Option<Atlas>,
    /// Behind it on the start screen, and behind it here.
    pub wall: Color32,
    actor: Actor,
    /// At the last tick and at the one before it.
    looks: [Look; 2],
    /// Its size at the last tick.
    ticked: f64,
    /// Seconds since the last tick.
    rest: f64,
    /// Where it wants to stand, and which way it faces there.
    pub mark: f64,
    pub faces: f64,
    /// Seconds until it comes.
    pub waits: f64,
    /// What it does next, each so many seconds after the one before, once it stands on its mark.
    pub plan: Vec<(f64, Act)>,
    /// Which of its acts is next.
    turn: usize,
    /// How many px are free to its left, to its right and above its ground. It does nothing that needs more.
    pub room: [f32; 3],
    turned_for: f64,
    canvas: Option<Canvas>,
    /// The box around all that was painted last, also around what was cut off.
    pub seen: Rect,
}

impl Player {
    /// As it is without anything that can paint it.
    fn bare(who: usize, acts: &'static [(Act, Reach)], c: &Arc<Character>) -> Player {
        let mut actor = Actor::new(c, Point::ZERO, 7 + who as u32);
        let look = actor.look();
        let ticked = actor.size;
        Player {
            who,
            acts,
            c: Arc::clone(c),
            atlas: None,
            wall: Color32::BLACK,
            actor,
            looks: [look.clone(), look],
            ticked,
            rest: 0.0,
            mark: 0.0,
            faces: 1.0,
            waits: 0.0,
            plan: vec![],
            turn: 0,
            turned_for: 0.0,
            room: [f32::INFINITY; 3],
            canvas: None,
            seen: Rect::NOTHING,
        }
    }

    /// The same character once more.
    pub fn twin(&self) -> Player {
        Player {
            atlas: self.atlas.clone(),
            wall: self.wall,
            ..Player::bare(self.who, self.acts, &self.c)
        }
    }

    /// How high it stands when it is as large as in a game.
    pub fn natural(&self) -> f64 {
        self.c.file.head.size * f64::from(-self.c.bounds[0][1])
    }

    /// `part` is its size against the one in a game, so that all of them keep their sizes against each other.
    pub fn grow(&mut self, part: f64) {
        self.actor.size = self.c.file.head.size * part;
    }

    pub fn tall(&self) -> f32 {
        (self.actor.size / self.c.file.head.size * self.natural()) as f32
    }

    /// As large as it can be on a small stage of this size.
    pub fn fit(&mut self, stage: Vec2) {
        // A stage that was never painted has no size yet, and what follows a body of no size is lost for good.
        if stage.min_elem() <= 0.0 {
            return;
        }
        let [low, high] = self.c.bounds;
        let most = (0.76 * stage.y / -low[1]).min(0.94 * stage.x / (high[0] - low[0]));
        self.actor.size = f64::from(most);
    }

    /// 1 when it faces right, -1 when it faces left.
    pub fn way(&self) -> f32 {
        self.actor.facing() as f32
    }

    pub fn at(&self) -> Vec2 {
        let at = self.looks[1].at;
        vec2(at.x as f32, at.y as f32)
    }

    /// Puts it somewhere without a way in between.
    pub fn put(&mut self, at: Vec2) {
        let at = Point::new(f64::from(at.x), f64::from(at.y));
        self.actor.put(at);
        self.actor.set_speed(Point::ZERO);
        for look in &mut self.looks {
            look.at = at;
        }
    }

    /// Leaps so high that it comes down on the ground from where it is below it.
    pub fn leap(&mut self) {
        let up = self.at().y.max(0.0) + 0.25 * self.tall();
        // As the runtime lets it rise.
        let pull = 2150.0 * self.actor.gravity;
        self.actor
            .set_speed(Point::new(0.0, -(2.0 * pull * f64::from(up)).sqrt()));
    }

    pub fn arrived(&self) -> bool {
        let place = self.actor.place();
        (self.mark - place.at.x).abs() < THERE && place.floor && self.waits <= 0.0
    }

    /// Its next act.
    pub fn act(&mut self) {
        // Pressed again while it strikes, it goes on with its chain.
        if self.actor.state() == "attack" && self.actor.attack(false) {
            return;
        }
        if self.perform(self.acts[self.turn % self.acts.len()].0) {
            self.turn += 1;
        }
    }

    /// How far its acts go behind it and before it, in its heights.
    pub fn reaches(&self) -> [f32; 2] {
        let most = |side: usize| self.acts.iter().map(|a| a.1[side]).fold(0.0, f32::max);
        [most(0), most(1)]
    }

    /// Whether nothing of it would be cut off if it did this here.
    fn fits(&self, act: Act) -> bool {
        let Some((_, [back, front, up])) = self.acts.iter().find(|a| a.0 == act) else {
            return true;
        };
        // It may still be on its way to its mark, or have struck its way off it.
        let off = self.at().x - self.mark as f32;
        let [left, right, above] = self.room;
        let [left, right, above] = [left + off, right - off, above].map(|n| n / self.tall());
        let sides = if self.way() > 0.0 {
            [left, right]
        } else {
            [right, left]
        };
        *back <= sides[0] && *front <= sides[1] && *up <= above
    }

    /// Does this, or the first of its acts for which there is room. False while it is busy.
    pub fn perform(&mut self, act: Act) -> bool {
        let mut all = std::iter::once(act).chain(self.acts.iter().map(|a| a.0));
        match all.find(|act| self.fits(*act)) {
            Some(Act::Jump) => {
                let can = self.actor.can_act() && self.actor.place().floor;
                self.actor.jump();
                can
            }
            Some(Act::Strike) => self.actor.attack(false),
            Some(Act::Play(clip)) => self.actor.play(clip),
            None => true,
        }
    }

    /// What it does now, as the runtime calls it.
    pub fn state(&self) -> &str {
        self.actor.state()
    }

    /// Stands still on its mark, for who wants less motion.
    pub fn stand(&mut self) {
        let mark = vec2(self.mark as f32, 0.0);
        self.waits = 0.0;
        self.plan.clear();
        if self.actor.reduced_motion && self.at() == mark && self.actor.facing() == self.faces {
            return;
        }
        let (size, turn) = (self.actor.size, self.turn);
        self.actor = Actor::new(&self.c, Point::ZERO, 7);
        self.actor.reduced_motion = true;
        self.actor.size = size;
        self.actor.face_towards(self.faces);
        self.turn = turn;
        self.put(mark);
        // Long enough for it to come to rest.
        (0..30).for_each(|_| self.tick());
        self.looks[0] = self.looks[1].clone();
    }

    /// Lets time pass. `to` is where the pointer is, as this character counts places.
    pub fn pass(&mut self, dt: f64, to: Option<Vec2>) {
        self.actor.reduced_motion = false;
        self.waits -= dt;
        if self.waits > 0.0 {
            return;
        }
        self.actor
            .look_at(to.map(|to| Point::new(to.x.into(), to.y.into())));
        if self.arrived()
            && let Some((wait, act)) = self.plan.first_mut()
        {
            *wait -= dt;
            let act = *act;
            if *wait <= 0.0 && self.perform(act) {
                self.plan.remove(0);
            }
        }
        self.rest += dt;
        while self.rest >= TICK {
            self.rest -= TICK;
            self.steer(to);
            self.tick();
        }
    }

    fn steer(&mut self, to: Option<Vec2>) {
        let place = self.actor.place();
        let away = self.mark - place.at.x;
        if away.abs() >= THERE {
            let k = self.actor.size / self.c.file.head.size;
            let runs = away.abs() > 0.3 * self.actor.run_speed * k;
            let slow = (away.abs() / (0.2 * self.actor.walk_speed * k)).clamp(0.15, 1.0);
            self.actor.go(away.signum() * slow, runs);
            return;
        }
        self.actor.go(0.0, false);
        // Whoever stands turns to the pointer, but not for one that only passes.
        let beside = to.map(|to| f64::from(to.x) - place.at.x);
        let beside = beside.filter(|x| x.abs() > 0.3 * f64::from(self.tall()));
        let faces = beside.map_or(self.faces, f64::signum);
        let free = ["idle", "walk"].contains(&self.actor.state());
        self.turned_for = match free && faces != self.actor.facing() {
            true => self.turned_for + TICK,
            false => 0.0,
        };
        if self.turned_for > 0.18 {
            self.actor.face_towards(faces);
        }
    }

    fn tick(&mut self) {
        if let Some(speed) = self.actor.tick(TICK) {
            let mut at = self.actor.place().at + speed * TICK;
            let mut speed = speed;
            // From below it comes up through the ground, and stands on it when it falls.
            let floor = at.y >= 0.0 && speed.y >= 0.0;
            if floor {
                (at.y, speed.y) = (0.0, 0.0);
            }
            self.actor.arrive(Place { at, speed, floor });
        }
        while self.actor.signal().is_some() {}
        self.looks.swap(0, 1);
        self.looks[1] = self.actor.look();
        self.ticked = self.actor.size;
    }

    /// As it is between two ticks.
    fn now(&self) -> Look {
        let mut look = self.looks[0].towards(&self.looks[1], (self.rest / TICK).min(1.0));
        // Also while nothing ticks it can get another size.
        look.stretch *= self.actor.size / self.ticked;
        look
    }

    /// Where it stands when its ground is at `ground`.
    pub fn body(&self, ground: Pos2) -> Rect {
        let foot = ground + self.at();
        let [low, high] = self.c.bounds;
        let k = self.actor.size as f32;
        let wide = 0.5 * k * (high[0] - low[0]).min(-1.2 * low[1]);
        Rect::from_x_y_ranges(
            (foot.x - wide)..=(foot.x + wide),
            (foot.y + k * low[1])..=(foot.y + k * high[1].max(0.0)),
        )
    }

    /// Its bones, each from one joint to the other, when its ground is at `ground`.
    pub fn bones(&self, ground: Pos2) -> Vec<[Pos2; 2]> {
        let look = self.now();
        let placed = self.c.placed(&look.pose);
        let joint = |i: usize| {
            let at = placed[i].translation();
            let [x, y] = [at.x * look.stretch.x, at.y * look.stretch.y];
            ground + vec2((look.at.x + x) as f32, (look.at.y + y) as f32)
        };
        let parents = &self.c.parents;
        let limbs = parents.iter().enumerate().filter_map(|(i, p)| {
            // The first bone only says where the character stands.
            let parent = (*p).filter(|p| parents[*p].is_some())?;
            Some([joint(parent), joint(i)])
        });
        limbs.collect()
    }

    /// Paints it with its own ground at `ground`, as far as `p` reaches.
    pub fn paint(&mut self, painter: &Painter, p: &egui::Painter, ground: Pos2) {
        let Some(atlas) = self.atlas.as_ref().filter(|_| self.waits <= 0.0) else {
            return;
        };
        let look = self.now();
        let zoom = p.pixels_per_point();
        let foot = ground + vec2(look.at.x as f32, look.at.y as f32);
        let frame = self
            .c
            .draw(&look.pose, &look.pieces(&self.c, self.actor.effects()));
        let scale = [look.stretch.x, look.stretch.y].map(|n| n as f32 * zoom);
        let shift = [foot.x * zoom, foot.y * zoom];
        // Only what is drawn gets a canvas, on whole px of the screen, so that nothing is blurred.
        let mut box_ = Rect::NOTHING;
        for v in &frame.vertices {
            let [x, y] = [0, 1].map(|i| v.at[i] * scale[i] + shift[i]);
            box_.extend_with(pos2(x, y));
        }
        self.seen = box_ / zoom;
        let seen = p.clip_rect() * zoom;
        let box_ = box_.expand(2.0).intersect(seen);
        if !box_.is_positive() {
            return;
        }
        let corner = box_.min.floor();
        let size = (box_.max.ceil() - corner).to_pos2();
        let size = [size.x as u32, size.y as u32];
        let has = self.canvas.as_ref().map_or([0; 2], Canvas::size);
        if has[0] < size[0] || has[1] < size[1] {
            // In steps, or a fire that grows would need another one in every frame.
            let size = [0, 1].map(|i| size[i].max(has[i]).next_multiple_of(128));
            self.canvas = Some(painter.canvas(size));
        }
        let Some(canvas) = &mut self.canvas else {
            return;
        };
        let view = View {
            scale,
            shift: [shift[0] - corner.x, shift[1] - corner.y],
        };
        let clear = Some(wgpu::Color::TRANSPARENT);
        painter.draw(&frame, atlas, canvas, view, clear);
        let [wide, high] = canvas.size().map(|n| n as f32 / zoom);
        let r = Rect::from_min_size(corner / zoom, vec2(wide, high));
        p.image(canvas.id, r, look::whole(), Color32::WHITE);
        for puff in self.actor.puffs() {
            let at = ground + vec2(puff.at.x as f32, puff.at.y as f32);
            p.circle_filled(at, 26.0 * puff.scale as f32, look::white(0.10));
        }
    }
}

/// All of them. A second thread compiles them, and the window shows its words meanwhile.
pub struct Cast {
    pub players: Vec<Player>,
    /// Those of [`OWN`].
    pub own: Vec<Player>,
    /// Those of [`CONTROLS`].
    pub controls: Vec<Thing>,
    found: Receiver<(usize, Character)>,
    waiting: Vec<(usize, Character)>,
    /// Since the pointer moved last.
    still: f64,
    pointer: Option<Pos2>,
}

impl Cast {
    pub fn new(ctx: &egui::Context) -> Cast {
        let (outbox, found) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let all = EXAMPLES.iter().chain(&OWN);
            let all = all.map(|e| [e.id, e.data, e.drawing]);
            let controls = CONTROLS.map(|name| {
                let one = Finished::named(name).expect("it is one of the finished ones");
                let [(_, drawing), (_, data)] = one.files;
                [name, data, drawing]
            });
            for (i, [id, data, drawing]) in all.chain(controls).enumerate() {
                let made = bonekit_core::compile_text(id, data, drawing);
                let bytes = made.expect("the tests compile every example").bytes;
                let c = Character::read(&bytes).expect("what the compiler writes can be read");
                if outbox.send((i, c)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Cast {
            players: vec![],
            own: vec![],
            controls: vec![],
            found,
            waiting: vec![],
            still: BORED,
            pointer: None,
        }
    }

    pub fn ready(&self) -> bool {
        !self.players.is_empty()
    }

    /// Takes what is compiled. True in the frame in which all of them are there.
    pub fn refresh(&mut self, painter: &Painter) -> bool {
        self.waiting.extend(self.found.try_iter());
        let own = EXAMPLES.len() + OWN.len();
        if self.ready() || self.waiting.len() < own + CONTROLS.len() {
            return false;
        }
        for (i, c) in self.waiting.drain(..) {
            if i >= own {
                self.controls.push(Thing::new(painter, c));
                continue;
            }
            let (atlas, wall) = (painter.atlas(&c), start::wall(&c));
            let (acts, to) = match i.checked_sub(EXAMPLES.len()) {
                None => (EXAMPLES[i].acts, &mut self.players),
                Some(i) => (OWN[i].acts, &mut self.own),
            };
            to.push(Player {
                atlas: Some(atlas),
                wall,
                ..Player::bare(i, acts, &Arc::new(c))
            });
        }
        true
    }

    /// Where the pointer is, while there is somebody who moves it.
    pub fn watch(&mut self, ui: &egui::Ui, dt: f64) -> Option<Pos2> {
        let now = ui.input(|i| i.pointer.latest_pos());
        self.still = if now == self.pointer {
            self.still + dt
        } else {
            0.0
        };
        self.pointer = now;
        now.filter(|_| self.still < BORED)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn player(who: usize) -> (Arc<Character>, Actor) {
        let e = &EXAMPLES[who];
        let made = bonekit_core::compile_text(e.id, e.data, e.drawing);
        let made = made.unwrap_or_else(|p| panic!("{}: {} mistakes", e.id, p.len()));
        let c = Arc::new(Character::read(&made.bytes).unwrap());
        let actor = Actor::new(&c, Point::ZERO, 1);
        (c, actor)
    }

    /// How far it really reaches while it does this, standing on the ground and facing right.
    pub fn reach(e: &Example, act: Act) -> Reach {
        let made = bonekit_core::compile_text(e.id, e.data, e.drawing);
        let c = Arc::new(Character::read(&made.ok().unwrap().bytes).unwrap());
        let mut player = Player::bare(0, e.acts, &c);
        let tall = f64::from(player.tall());
        (0..30).for_each(|_| player.tick());
        assert!(player.perform(act), "{} cannot {act:?}", e.id);
        let mut out = [0.0_f64; 3];
        for i in 0..240 {
            player.tick();
            // Pressed again and again, it goes through its whole chain.
            if i % 6 == 0 && act == Act::Strike && player.state() == "attack" {
                player.actor.attack(false);
            }
            let look = player.now();
            let pieces = look.pieces(&c, player.actor.effects());
            for v in &c.draw(&look.pose, &pieces).vertices {
                let [x, y] = v.at.map(f64::from);
                let x = x * look.stretch.x + look.at.x;
                let up = -y * look.stretch.y - look.at.y;
                for (most, now) in out.iter_mut().zip([-x, x, up]) {
                    *most = most.max(now / tall);
                }
            }
        }
        out.map(|n| n as f32)
    }

    #[test]
    fn every_example_can_do_what_is_asked_of_it() {
        for (who, e) in EXAMPLES.iter().enumerate() {
            assert_ne!(e.id, "raka");
            let (c, _) = player(who);
            assert!(!c.is_mascot(), "{} walks", e.id);
            for (act, _) in e.acts {
                let clip = match act {
                    Act::Jump => "crouch",
                    Act::Strike => "attack",
                    Act::Play(clip) => clip,
                };
                assert!(c.clip(clip).is_some(), "{} has no {clip}", e.id);
            }
        }
    }

    #[test]
    fn nothing_reaches_further_than_it_says() {
        for e in EXAMPLES.iter().chain(&OWN) {
            for (act, says) in e.acts {
                let real = reach(e, *act);
                let near = real.iter().zip(says).all(|(real, says)| real <= says);
                assert!(near, "{} {act:?}: {real:.2?}, not {says:?}", e.id);
            }
        }
    }

    #[test]
    fn looks_at_the_pointer_and_ahead_again() {
        let e = &EXAMPLES[KIRANA];
        let made = bonekit_core::compile_text(e.id, e.data, e.drawing);
        let c = Arc::new(Character::read(&made.ok().unwrap().bytes).unwrap());
        let mut player = Player::bare(0, e.acts, &c);
        let mut look = |to: Option<Vec2>| {
            (0..120).for_each(|_| player.pass(TICK, to));
            player.now().pose.look
        };
        let up = look(Some(vec2(900.0, -2000.0)));
        assert!(up.x > 0.2 && up.y < -0.5, "{up:?}");
        assert!(look(None).y > -0.2);
    }

    #[test]
    fn does_only_what_there_is_room_for() {
        let e = &EXAMPLES[GUPALA];
        let made = bonekit_core::compile_text(e.id, e.data, e.drawing);
        let c = Character::read(&made.ok().unwrap().bytes).unwrap();
        let mut player = Player::bare(GUPALA, e.acts, &Arc::new(c));
        let tall = player.tall();
        let roar = Act::Play("raung");
        player.room = [0.9 * tall, 1.1 * tall, 2.0 * tall];
        assert!(player.fits(roar));
        // The same place, but he looks the other way.
        player.actor.face_towards(-1.0);
        assert!(!player.fits(roar));
        player.room = [0.1 * tall; 3];
        assert!(player.perform(roar), "it is done with");
        assert_eq!(player.state(), "idle");
    }

    #[test]
    fn a_copy_never_takes_the_place_of_what_is_there() {
        let home = std::env::temp_dir().join(format!("bonekit-example-{}", std::process::id()));
        let folder = EXAMPLES[OREN].put(&home).unwrap();
        let data = folder.join("character.toml");
        assert_eq!(std::fs::read_to_string(&data).unwrap(), EXAMPLES[OREN].data);
        std::fs::write(&data, "mine").unwrap();
        EXAMPLES[OREN].put(&home).unwrap();
        assert_eq!(std::fs::read_to_string(&data).unwrap(), "mine");
        // One of its own files that is lost comes back, but half of another character is not mixed with it.
        let drawing = folder.join("drawing.svg");
        std::fs::write(&data, EXAMPLES[OREN].data).unwrap();
        std::fs::remove_file(&drawing).unwrap();
        EXAMPLES[OREN].put(&home).unwrap();
        assert!(drawing.exists());
        std::fs::remove_file(&drawing).unwrap();
        std::fs::write(&data, "mine").unwrap();
        EXAMPLES[OREN].put(&home).unwrap();
        assert!(!drawing.exists());
        crate::own::remove(home).unwrap();
    }
}
