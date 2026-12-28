//! The finished UI components on the start screen, all of them at once, each alive under the pointer. Pressing one makes a
//! folder of the person's own from it, as `bonekit new <name> --from <component>` does.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

use bonekit_core::{Begin, FINISHED, Finished};
use bonekit_play::Character;
use eframe::egui::{self, Align2, Rect, Stroke, StrokeKind, Ui, pos2, vec2};

use crate::acp;
use crate::icons::icon;
use crate::look::{self, BOLD, BRIGHT, MUTED, RAISED, SMALL, SOFT, TEXT, TITLE};
use crate::paint::Painter;
use crate::start;
use crate::thing::{self, Thing};

/// Px of a tile: its height at least and at most, how wide it is at most, what is below it for its name, and between two.
const HIGH: [f32; 2] = [60.0, 130.0];
const WIDE: f32 = 220.0;
const NAME: f32 = 26.0;
const BETWEEN: f32 = 9.0;
/// What a title takes above its tiles.
pub const HEAD: f32 = 36.0;
/// So many stand in a row. The others come with "All".
const ROW: usize = 8;
/// The pointer rests so many seconds on one until it shows what a click does, and again after so many.
const SOON: f64 = 0.45;
const AGAIN: f64 = 1.7;

/// Makes the folder of a person's own component in `home`. One that is there and still as it was made is that one.
pub fn take(one: &'static Finished, home: &Path) -> Result<PathBuf, String> {
    // The words about what went wrong hold it.
    let home = &acp::plain(home);
    let mut names = std::iter::once(one.name.to_string());
    let mut more = (2..).map(|n| format!("{}{n}", one.name));
    loop {
        let name = names.next().or_else(|| more.next());
        let folder = home.join(name.expect("there is always another number"));
        let same = one.files.iter().all(|(file, text)| {
            std::fs::read(folder.join(file)).is_ok_and(|had| had == text.as_bytes())
        });
        if same {
            return Ok(folder);
        }
        if !folder.exists() {
            bonekit_core::make_folder(&folder, Begin::Finished(one))?;
            return Ok(folder);
        }
    }
}

/// The one under the pointer: which, since when, and how often it has shown what a click does.
struct Live {
    at: usize,
    time: f64,
    shown: u32,
}

pub struct Shelf {
    found: Receiver<(usize, Character)>,
    things: Vec<Option<Thing>>,
    live: Option<Live>,
    /// All of them are shown, and not only the first row.
    all: bool,
    /// Why no folder could be made of the one that was pressed.
    pub trouble: Option<String>,
}

/// What was pressed on it.
pub enum Taken {
    /// None of them: somebody wants to make one.
    Own,
    One(&'static Finished),
}

/// The last tile, for one that is not there yet. Its picture is `high`, and its name stands below.
fn own_tile(ui: &Ui, place: Rect, high: f32) -> egui::Response {
    let p = ui.painter();
    let name = "Make your own";
    let response = look::press(ui, place, name, None);
    let tile = place.with_max_y(place.top() + high);
    let hovered = response.hovered() || response.has_focus();
    p.rect_filled(tile, look::TILE, RAISED);
    let edge = Stroke::new(1.0, look::white(if hovered { 0.3 } else { 0.14 }));
    p.rect_stroke(tile, look::TILE, edge, StrokeKind::Inside);
    let color = if hovered { BRIGHT } else { SOFT };
    icon(p, tile.center(), "plus", 22.0, color);
    let at = pos2(tile.center().x, place.bottom() - 9.0);
    look::text(p, at, Align2::CENTER_CENTER, name, TEXT, SMALL, color);
    look::focus(p, &response, place.expand(3.0), look::TILE);
    response
}

impl Shelf {
    /// A second thread compiles them, and the window can be used meanwhile.
    pub fn new(ctx: &egui::Context) -> Shelf {
        let (outbox, found) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            for (i, one) in FINISHED.iter().enumerate() {
                let [(_, drawing), (_, data)] = one.files;
                let made = bonekit_core::compile_text(one.name, data, drawing);
                let bytes = made.expect("the tests compile every component").bytes;
                let c = Character::read(&bytes).expect("what the compiler writes can be read");
                if outbox.send((i, c)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Shelf {
            found,
            things: FINISHED.iter().map(|_| None).collect(),
            live: None,
            all: false,
            trouble: None,
        }
    }

    pub fn ready(&self) -> bool {
        self.things.iter().all(Option::is_some)
    }

    /// How large a tile is where they have this width.
    fn tile(wide: f32) -> egui::Vec2 {
        let each = ((wide + BETWEEN) / ROW as f32 - BETWEEN).min(WIDE);
        vec2(each, (0.636 * each).clamp(HIGH[0], HIGH[1]))
    }

    pub fn high(&self, wide: f32) -> f32 {
        let rows = match self.all {
            true => (FINISHED.len() + 1).div_ceil(ROW) as f32,
            false => 1.0,
        };
        HEAD + rows * (Shelf::tile(wide).y + NAME + BETWEEN) - BETWEEN
    }

    /// Gives what was pressed. The folder of a finished one is made in `home`. `calm` if nothing should move, not even under the pointer.
    pub fn ui(
        &mut self,
        ui: &Ui,
        r: Rect,
        painter: &Painter,
        home: &Path,
        calm: bool,
    ) -> Option<Taken> {
        while let Ok((i, c)) = self.found.try_recv() {
            self.things[i] = Some(Thing::new(painter, c));
        }
        let p = ui.painter();
        let at = r.min + vec2(0.0, 12.0);
        let title = "UI components";
        let end = look::text(p, at, Align2::LEFT_CENTER, title, BOLD, TITLE, BRIGHT);
        let size = Shelf::tile(r.width());
        let step = size + vec2(BETWEEN, NAME + BETWEEN);
        let dt = f64::from(ui.input(|i| i.stable_dt).min(0.1));
        let (mut pressed, mut under) = (None, None);
        let spot = |at: usize| {
            let place = vec2((at % ROW) as f32, (at / ROW) as f32) * step;
            let place = r.min + vec2(0.0, HEAD) + place;
            Rect::from_min_size(place, size + vec2(0.0, NAME - 2.0))
        };
        let shown = if self.all { FINISHED.len() } else { ROW };
        let own = self.all.then(|| own_tile(ui, spot(FINISHED.len()), size.y));
        if own.as_ref().is_some_and(egui::Response::clicked) {
            pressed = Some(Taken::Own);
        }
        let all = self.more(ui, r);
        for (i, one) in FINISHED.iter().enumerate().take(shown) {
            let place = spot(i);
            let response = look::press(ui, place, &format!("Take {}", one.name), None);
            if response.clicked() {
                pressed = Some(Taken::One(one));
            }
            let hovered = response.hovered() || response.has_focus();
            if hovered {
                under = Some(i);
            }
            let tile = place.with_max_y(place.top() + size.y);
            p.rect_filled(tile, look::TILE, RAISED);
            let edge = if hovered { 0.3 } else { 0.05 };
            let edge = Stroke::new(1.0, look::white(edge));
            p.rect_stroke(tile, look::TILE, edge, StrokeKind::Inside);
            let at = pos2(tile.center().x, place.bottom() - 9.0);
            let color = if hovered { BRIGHT } else { SOFT };
            look::text(p, at, Align2::CENTER_CENTER, one.name, TEXT, SMALL, color);
            look::focus(p, &response, place.expand(3.0), look::TILE);
            let Some(thing) = &mut self.things[i] else {
                continue;
            };
            if ui.is_rect_visible(tile) {
                let stands = thing.fit(tile.shrink2(vec2(12.0, 0.26 * size.y)));
                thing.touch(&response);
                let live = self.live.as_mut().filter(|l| l.at == i && hovered && !calm);
                if let Some(live) = live {
                    live.time += dt;
                    live.show(thing);
                } else if !hovered {
                    // As it was, and a loader stands still again.
                    thing.turned = false;
                    if let Some((value, _)) = thing::slides(&thing.c) {
                        thing.give(value, 0.4);
                    }
                    thing.feel();
                }
                let ends = thing.c.state("hover").is_some() || !thing.c.values.is_empty();
                if (hovered && !calm) || (ends && thing.awake()) {
                    let pointer = ui.input(|i| i.pointer.hover_pos()).filter(|_| hovered);
                    thing.pass(dt, pointer, stands, calm);
                    ui.ctx().request_repaint();
                }
                let inside = p.with_clip_rect(p.clip_rect().intersect(tile.shrink(1.0)));
                thing.paint(painter, &inside, stands);
            }
        }
        if self.live.as_ref().map(|l| l.at) != under {
            self.live = under.map(|at| Live {
                at,
                time: 0.0,
                shown: 0,
            });
        }
        if pressed.is_some() {
            self.trouble = None;
        }
        let (says, color) = match (&self.trouble, under) {
            (Some(trouble), _) => (trouble.clone(), look::HIT),
            (None, Some(i)) => {
                let what = thing::said(FINISHED[i].what);
                let place = start::brief(home, 32);
                (format!("{what}. Press it: yours goes into {place}"), MUTED)
            }
            _ if own.is_some_and(|own| own.hovered() || own.has_focus()) => {
                let says = "Say what it should be, and your agent makes it";
                (says.into(), MUTED)
            }
            _ => (String::new(), MUTED),
        };
        let at = pos2(end.right() + 14.0, r.top() + 13.0);
        let font = look::font(TEXT, look::SIZE);
        let mut job = egui::text::LayoutJob::simple_singleline(says.clone(), font, color);
        job.wrap = egui::text::TextWrapping::truncate_at_width(all.left() - 12.0 - at.x);
        if says.is_empty() {
            return pressed;
        }
        let line = p.layout_job(job);
        let place = at - vec2(0.0, line.size().y / 2.0);
        let words = Rect::from_min_size(place, line.size());
        let id = ui.scope_id().with("components say");
        let read = ui.interact(words, id, egui::Sense::hover());
        read.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &says));
        if line.elided {
            read.on_hover_text(&says);
        }
        p.galley(place, line, color);
        pressed
    }

    /// At the right end of the title: shows all of them, or the first row again. Gives its place.
    fn more(&mut self, ui: &Ui, r: Rect) -> Rect {
        let says = match self.all {
            true => "Fewer".to_string(),
            false => format!("All {}", FINISHED.len()),
        };
        let p = ui.painter();
        let words = p.layout_no_wrap(says.clone(), look::font(TEXT, look::SIZE), SOFT);
        let size = vec2(words.size().x + 22.0, 28.0);
        let place = Rect::from_min_size(pos2(r.right() - size.x, r.top() - 2.0), size);
        let response = look::press(ui, place, &says, Some(self.all));
        let color = if response.hovered() { BRIGHT } else { SOFT };
        let at = pos2(place.left() + 4.0, place.center().y - words.size().y / 2.0);
        p.galley_with_override_text_color(at, words, color);
        let to = if self.all {
            "chevron-up"
        } else {
            "chevron-right"
        };
        icon(
            p,
            pos2(place.right() - 8.0, place.center().y),
            to,
            13.0,
            color,
        );
        look::focus(p, &response, place, 6.0);
        if response.clicked() {
            self.all = !self.all;
        }
        place
    }
}

impl Live {
    /// Shows after a moment what a click does, and again now and then. A value goes to and fro.
    fn show(&mut self, thing: &mut Thing) {
        if let Some((value, _)) = thing::slides(&thing.c) {
            let way = 0.4 + 0.4 * libm::sin(1.6 * self.time);
            thing.give(value, way);
        } else if self.time > SOON + AGAIN * f64::from(self.shown) {
            self.shown += 1;
            thing.click();
            thing.feel();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_folder_and_writes_over_nothing() {
        let home = std::env::temp_dir().join(format!("bonekit-shelf-{}", std::process::id()));
        let one = Finished::named("switch").unwrap();
        let first = take(one, &home).unwrap();
        assert_eq!(first, home.join("switch"));
        assert!(first.join("use.html").is_file() && first.join("drawn.css").is_file());
        // Nothing was changed in it, so it is the same one.
        assert_eq!(take(one, &home).unwrap(), first);
        std::fs::write(first.join("drawing.svg"), "mine").unwrap();
        assert_eq!(take(one, &home).unwrap(), home.join("switch2"));
        let mine = std::fs::read_to_string(first.join("drawing.svg"));
        assert_eq!(mine.unwrap(), "mine");
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn they_grow_with_the_window_and_fit_into_the_smallest() {
        assert_eq!(Shelf::tile(712.0).y, HIGH[0]);
        assert!(8.0 * (Shelf::tile(712.0).x + BETWEEN) <= 712.0 + BETWEEN + 0.1);
        assert!(Shelf::tile(1600.0).y > 110.0);
        assert!(Shelf::tile(4000.0).x <= WIDE);
    }
}
