//! Words in the drawing. They are typed where they stand, in their own letters, or in the panel, which also says how they
//! are written. What they say stands in the file, see crates/words, so they can be written again at any time.

use std::sync::Arc;

use bonekit_core::{Scene, edit};
use bonekit_words::{Align, FACES, LINE, MOST, Made, SIZES, Words, Written, clean, face};
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob};
use eframe::egui::{
    self, Align2, Color32, CursorIcon, FontSelection, Galley, Id, Key, Pos2, Rect, Response, Role,
    ScrollArea, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, UiBuilder, WidgetInfo, pos2, vec2,
};
use kurbo::{Affine, Point};

use super::unite::How;
use super::{Draw, IN_NO_PART, Picture, RIM, Tool, Way, framed, free_name, moved, plain};
use crate::clicks;
use crate::document::Document;
use crate::icons::icon;
use crate::look::{
    self, ACCENT, ACCENT_LIGHT, BRIGHT, INK, MEDIUM, MUTED, Pressed, SIZE, SOFT, TEXT, Weight,
};
use crate::paint::{Canvas, Painter};

/// How high a line stands over the place of its letters, and how far below, in sizes of the font.
const ABOVE: f64 = 0.95;
const BELOW: f64 = 0.28;
/// Px around the words in which a press is still one at them.
const AROUND: f64 = 8.0;
/// The most lines that the field in the panel shows at once.
const ROWS: f32 = 4.0;
const WEIGHTS: [(&str, f64); 9] = [
    ("Thin", 100.0),
    ("Extra light", 200.0),
    ("Light", 300.0),
    ("Regular", 400.0),
    ("Medium", 500.0),
    ("Semibold", 600.0),
    ("Bold", 700.0),
    ("Extra bold", 800.0),
    ("Black", 900.0),
];
/// Of a row in the list of the fonts.
const ROW: f32 = 28.0;
const NAMES_WIDE: f32 = 200.0;
/// What is offered where a font is not here.
const USUAL: &str = "Fredoka";

fn on_stage() -> Id {
    Id::unique("the words on the stage")
}

fn in_panel() -> Id {
    Id::unique("the words in the panel")
}

/// What was typed in other words is no step back of these: the two fields remember it for whatever they show.
fn forget_steps(ctx: &egui::Context) {
    for id in [on_stage(), in_panel()] {
        if let Some(mut state) = TextEdit::load_state(ctx, id) {
            state.clear_undoer();
            state.store(ctx, id);
        }
    }
}

/// Words that are typed now.
pub struct Typing {
    /// The drawing before the first letter was typed. Each change begins there, so that a letter that comes back has its
    /// own colour again.
    base: String,
    /// Which words they are in it, and what they said. None for new ones.
    old: Option<(usize, Words)>,
    words: Words,
    /// For new ones: their colour, the group that they go into, their place in the drawing, their name, and what brings
    /// them into the coordinates of the group.
    fill: String,
    into: usize,
    at: Point,
    id: String,
    by: Affine,
    /// The drawing as it was written last. Another one is by somebody else.
    last: String,
    /// The letters that had a look of their own and are not there any more.
    lost: Vec<String>,
    /// Which signs are chosen, and with true they shall be in the next picture, along with the keyboard.
    range: [usize; 2],
    begins: bool,
    /// The hand chooses signs.
    pulls: bool,
}

/// What somebody has to agree to before something is lost.
enum Kind {
    ByHand,
    NoFont(String),
    Lost(String),
    Shapes(How),
}

enum Then {
    Type,
    Write(Vec<(usize, Words)>),
    /// It is written already, and this was before.
    Back(String),
    Unite,
}

pub struct Question {
    kind: Kind,
    then: Then,
    /// The drawing that it was asked about.
    of: String,
    /// It gets the keyboard in the next picture.
    begins: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum List {
    Fonts,
    Weights,
}

#[derive(Default)]
pub struct Letters {
    typing: Option<Typing>,
    question: Option<Question>,
    /// The list that is open in the panel, and the field that it belongs to.
    list: Option<(List, Rect)>,
    /// The names of the fonts, each in its own letters, and how fine they are.
    names: Option<(Canvas, u32)>,
    /// How new words are written: as the last ones.
    style: Option<Words>,
}

impl Letters {
    pub fn types(&self) -> bool {
        self.typing.is_some()
    }

    pub fn asks(&self) -> bool {
        self.question.is_some()
    }

    pub fn lists(&self) -> bool {
        self.list.is_some()
    }
}

/// How many signs there are before each line, and the lines.
fn line_of(text: &str, at: usize) -> (usize, usize) {
    let before: Vec<char> = text.chars().take(at).collect();
    let line = before.iter().filter(|c| **c == '\n').count();
    let column = before.iter().rev().take_while(|c| **c != '\n').count();
    (line, column)
}

/// Where the caret stands before this sign, on the line of its letters.
fn stop(form: &Written, words: &Words, at: usize) -> Point {
    let (line, column) = line_of(&words.text, at);
    let stops = form.stops.get(line);
    let x = stops.and_then(|s| s.get(column).or(s.last()));
    Point::new(
        x.copied().unwrap_or_default(),
        line as f64 * words.size * LINE,
    )
}

/// The sign that a press at this place goes before.
fn sign_at(form: &Written, words: &Words, at: Point) -> usize {
    let line = ((at.y / words.size + ABOVE) / LINE).floor().max(0.0) as usize;
    let line = line.min(form.stops.len().saturating_sub(1));
    let before: usize = form.stops[..line].iter().map(Vec::len).sum();
    let near = form.stops.get(line).into_iter().flatten().enumerate();
    let near = near.min_by(|a, b| (a.1 - at.x).abs().total_cmp(&(b.1 - at.x).abs()));
    before + near.map_or(0, |n| n.0)
}

/// The word around a sign.
fn word_at(text: &str, at: usize) -> [usize; 2] {
    let all: Vec<char> = text.chars().collect();
    let is = |i: &usize| all.get(*i).is_some_and(|c| c.is_alphanumeric());
    let from = (0..at.min(all.len())).rev().take_while(|i| is(i)).last();
    let to = (at..all.len()).take_while(|i| is(i)).last();
    [from.unwrap_or(at), to.map_or(at, |i| i + 1)]
}

/// The lines as egui needs them for the arrow keys, with every sign where it is seen.
fn galley(ui: &Ui, words: &Words, text: &str) -> Arc<Galley> {
    let font = look::font(TEXT, SIZE);
    let job = LayoutJob::simple(text.into(), font, Color32::WHITE, f32::INFINITY);
    let galley = ui.painter().layout_job(job);
    let form = bonekit_words::form(&Words {
        text: text.into(),
        ..words.clone()
    });
    let Some(form) = form.filter(|f| f.stops.len() == galley.rows.len()) else {
        return galley;
    };
    let mut galley = Arc::unwrap_or_clone(galley);
    for (row, stops) in galley.rows.iter_mut().zip(&form.stops) {
        let x = |n: usize| (stops[n] - form.sides[0]) as f32;
        if row.glyphs.len() + 1 != stops.len() {
            continue;
        }
        row.pos.x = 0.0;
        let own = Arc::make_mut(&mut row.row);
        for (n, glyph) in own.glyphs.iter_mut().enumerate() {
            glyph.pos.x = x(n);
            glyph.advance_width = x(n + 1) - x(n);
        }
        own.size.x = x(stops.len() - 1);
    }
    Arc::new(galley)
}

const CUT: &str = "Words can have 2000 letters. What came after those is left out";

/// Whether more comes into this field in this picture than fits. The field takes what fits and says nothing.
fn is_cut(ctx: &egui::Context, field: egui::Id, text: &str) -> bool {
    if !ctx.memory(|m| m.has_focus(field)) {
        return false;
    }
    let state = TextEdit::load_state(ctx, field);
    let range = state.and_then(|s| s.cursor.char_range());
    let chosen = range.map_or(0, |r| r.primary.index.0.abs_diff(r.secondary.index.0));
    let come = |e: &egui::Event| match e {
        egui::Event::Text(text)
        | egui::Event::Paste(text)
        | egui::Event::Ime(egui::ImeEvent::Commit(text)) => {
            text.replace("\r\n", "\n").chars().count()
        }
        _ => 0,
    };
    let more: usize = ctx.input(|i| i.events.iter().map(come).sum());
    more > 0 && text.chars().count() - chosen + more > MOST
}

fn weight_name(weight: f64) -> String {
    let near = WEIGHTS.iter().find(|w| w.1 == weight);
    near.map_or_else(|| look::figure(weight, 0), |w| w.0.into())
}

impl Draw {
    /// What the words in hand say, if nothing else is in hand.
    fn words_in_hand(&self, scene: &Scene) -> Option<Vec<(usize, Words, Made)>> {
        let all = self.chosen.iter().map(|i| {
            let (words, made) = scene.elements[*i].words.clone()?;
            Some((*i, words, made))
        });
        all.collect::<Option<Vec<_>>>().filter(|a| !a.is_empty())
    }

    /// New words at this place. Nothing is in the file before the first letter.
    fn begin_words(&mut self, scene: &Scene, document: &Document, at: Point) {
        let high = scene.frame.map_or(512.0, |f| f.width().min(f.height()));
        let mut words = self.letters.style.clone().unwrap_or(Words {
            text: String::new(),
            font: "Inter".into(),
            size: (high / 8.0).clamp(1.0, *SIZES.end()).round(),
            weight: 400.0,
            spacing: 0.0,
            align: Align::Left,
        });
        words.text.clear();
        let into = self.goes_into(document);
        let around = scene.elements[into].to();
        let by = match around.determinant().abs() < 1e-9 {
            true => Affine::IDENTITY,
            false => self.in_file(into, around.inverse()),
        };
        let fill = self.seen_on(scene, at);
        self.chosen.clear();
        self.letters.typing = Some(Typing {
            base: document.drawing.clone(),
            old: None,
            fill,
            // The middle of the letters is where the hand was.
            at: Point::new(at.x, (at.y + 0.36 * words.size).round()),
            words,
            into,
            id: free_name(scene, "words"),
            by,
            last: document.drawing.clone(),
            lost: vec![],
            range: [0, 0],
            begins: true,
            pulls: false,
        });
    }

    /// The colour of the next shape, or white or black where nobody could read that on the shape at this place.
    fn seen_on(&self, scene: &Scene, at: Point) -> String {
        let below = self
            .under(scene, at, 0.0)
            .map(|l| &scene.elements[l.0].fill);
        let ground = below.and_then(|ink| match &ink.gradient {
            Some(g) => {
                let all = g.stops.iter().map(|s| super::shades::rgb(s.1));
                let sum = all.fold([0; 3], |sum, c| [0, 1, 2].map(|i| sum[i] + u32::from(c[i])));
                Some(sum.map(|x| (x / g.stops.len().max(1) as u32) as i32))
            }
            None => ink.rgb.map(|c| c.map(i32::from)),
        });
        let own = crate::colours::read(&self.fill).map(|c| c.map(i32::from));
        let (Some(ground), Some(own)) = (ground, own) else {
            return self.fill.clone();
        };
        let light = |c: [i32; 3]| (299 * c[0] + 587 * c[1] + 114 * c[2]) / 1000;
        if (light(ground) - light(own)).abs() > 60 {
            return self.fill.clone();
        }
        let new = if light(ground) < 150 {
            "#FFFFFF"
        } else {
            "#17181B"
        };
        new.into()
    }

    /// Writes these words again, on the stage or in the panel. True if they are typed now.
    fn take_words(&mut self, document: &mut Document, one: usize, sure: bool, stage: bool) -> bool {
        let Some(scene) = self.scene.clone() else {
            return false;
        };
        let Some((words, made)) = scene.elements[one].words.clone() else {
            return false;
        };
        document.end_gesture();
        self.colour = None;
        self.chosen = vec![one];
        self.inside = scene.elements[one].up;
        let why = match made {
            _ if face(&words.font).is_none() => Some(Kind::NoFont(words.font.clone())),
            Made::ByHand if !sure => Some(Kind::ByHand),
            _ => None,
        };
        if let Some(kind) = why {
            self.ask_first(document, kind, Then::Type);
            return false;
        }
        self.letters.typing = Some(Typing {
            base: document.drawing.clone(),
            last: document.drawing.clone(),
            range: [0, words.text.chars().count()],
            old: Some((one, words.clone())),
            words,
            fill: String::new(),
            into: 0,
            at: Point::ZERO,
            id: String::new(),
            by: Affine::IDENTITY,
            lost: vec![],
            begins: stage,
            pulls: false,
        });
        true
    }

    fn ask_first(&mut self, document: &Document, kind: Kind, then: Then) {
        self.letters.question = Some(Question {
            kind,
            then,
            of: document.drawing.clone(),
            begins: true,
        });
    }

    /// Before words are joined with something: they cannot be typed any more after it.
    pub(super) fn ask_to_unite(&mut self, document: &Document, how: How) {
        self.ask_first(document, Kind::Shapes(how), Then::Unite);
    }

    /// The drawing gets what is typed, after every letter, so that no crash can lose it.
    fn write_words(&mut self, document: &mut Document, painter: &Painter, now: f64) {
        let Some(mut t) = self.letters.typing.take() else {
            return;
        };
        if document.drawing != t.last {
            // Somebody else has changed something meanwhile. That is what counts from now on.
            let scene = self.scene.clone();
            let there = match (&self.chosen[..], scene) {
                ([one], Some(scene)) => scene.elements[*one].words.clone().map(|w| (*one, w.0)),
                _ => None,
            };
            if t.old.is_some() && there.is_none() {
                return;
            }
            t.old = there;
            t.into = self.goes_into(document);
            t.base.clone_from(&document.drawing);
        }
        let first = t.old.is_none() && t.last == t.base;
        let new = match &t.old {
            Some((one, old)) => {
                let new = bonekit_words::again(&t.base, *one, old, &t.words);
                new.map(|a| {
                    t.lost = a.lost;
                    (a.drawing, vec![*one])
                })
            }
            None if t.words.text.is_empty() => Ok((t.base.clone(), vec![])),
            None => {
                let new = bonekit_words::add(&t.base, t.into, &t.id, &t.fill, t.at, &t.words);
                new.and_then(|new| match t.by == Affine::IDENTITY {
                    true => Ok(new),
                    false => moved(new, t.by),
                })
            }
        };
        let (new, which) = match new {
            Ok((new, which)) => (Ok(new), which),
            Err(why) => (Err(why), vec![]),
        };
        let wanted = new.clone().unwrap_or_default();
        let ordered = first.then_some(&[][..]);
        if self.put(document, new, ordered, now) {
            let none = which.is_empty();
            self.choose_new(document, which, painter);
            if none {
                self.chosen.clear();
            }
            let lost = !document.is_drawing() && t.into == Draw::ground_of(document);
            if first && lost {
                self.say(IN_NO_PART, now);
            }
        }
        // It was refused, and says why.
        if document.drawing == wanted {
            t.last = wanted;
            self.letters.typing = Some(t);
        }
    }

    /// The words are as they are now.
    pub(super) fn end_words(&mut self, document: &mut Document, painter: &Painter, now: f64) {
        let Some(t) = self.letters.typing.take() else {
            return;
        };
        self.choose_tool(Tool::Select);
        self.letters.style = Some(t.words.clone());
        if t.words.text.trim().is_empty() {
            // An agent or a step back may have changed the drawing since the last letter, and that stays.
            let own = document.drawing == t.last;
            let empty = match own {
                true => t.old.as_ref().map(|old| (t.base.clone(), old.0)),
                false => {
                    self.refresh(document, painter);
                    let all = self.scene.clone().and_then(|s| self.words_in_hand(&s));
                    match all.as_deref() {
                        Some([(one, words, _)]) if words.text.trim().is_empty() => {
                            Some((document.drawing.clone(), *one))
                        }
                        _ => None,
                    }
                }
            };
            let gone = empty.is_some_and(|(from, one)| {
                let new = edit::remove(&from, &[one]);
                self.put(document, new, Some(&[one]), now)
            });
            if own && !gone {
                document.draw(t.base);
            }
            self.refresh(document, painter);
            if gone || t.old.is_none() {
                self.chosen.clear();
            }
        } else if !t.lost.is_empty() && document.drawing == t.last {
            let lost = t.lost.join("\", \"");
            self.ask_first(document, Kind::Lost(lost), Then::Back(t.base));
        }
        document.end_gesture();
    }

    /// The mode is left, and with it the words. They stand in the file already.
    pub(super) fn rest_words(&mut self) {
        self.letters.list = None;
        let blank = |t: &Typing| t.old.is_some() && t.words.text.trim().is_empty();
        if self.letters.typing.as_ref().is_some_and(blank) {
            // What is left of them goes when somebody comes back.
            return;
        }
        if let Some(t) = self.letters.typing.take().filter(|t| !t.lost.is_empty()) {
            self.letters.question = Some(Question {
                kind: Kind::Lost(t.lost.join("\", \"")),
                then: Then::Back(t.base),
                of: t.last,
                begins: true,
            });
        }
    }

    /// From the words to the drawing.
    fn words_place(&self, t: &Typing) -> Affine {
        match (&self.chosen[..], &self.scene) {
            ([one], Some(scene)) if scene.elements[*one].words.is_some() => {
                scene.elements[*one].to()
            }
            _ => Affine::translate(t.at.to_vec2()),
        }
    }

    /// The keys and the hand, while words are typed. Before anything else on the stage gets them.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn type_words(
        &mut self,
        ui: &mut Ui,
        response: &Response,
        way: Way,
        document: &mut Document,
        painter: &Painter,
        now: f64,
    ) {
        let focused = ui.memory(|m| m.focused());
        let Some(t) = &mut self.letters.typing else {
            return;
        };
        let panel = focused == Some(in_panel());
        if !t.begins && !panel && focused != Some(on_stage()) {
            // A press beside the words takes the keyboard away from them as well, and so does Esc.
            let at = ui.input(|i| i.pointer.press_origin());
            let here = at.is_some_and(|at| self.hits_words(way, at)) && response.hovered();
            if !here {
                // Esc is used up by that.
                ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
                return self.end_words(document, painter, now);
            }
        }
        let Some(t) = &self.letters.typing else {
            return;
        };
        let to = self.words_place(t);
        let Some(form) = bonekit_words::form(&t.words) else {
            return self.end_words(document, painter, now);
        };
        let sign = |at: Pos2| sign_at(&form, &t.words, to.inverse() * way.back(at));
        let (at, pressed, down) = ui.input(|i| {
            let p = &i.pointer;
            (p.latest_pos(), p.primary_pressed(), p.primary_down())
        });
        let over = at.filter(|at| response.hovered() && self.hits_words(way, *at));
        if over.is_some() {
            ui.set_cursor_icon(CursorIcon::Text);
        }
        if pressed && over.is_none() && response.hovered() {
            return self.end_words(document, painter, now);
        }
        let mut range = None;
        match (over, at) {
            (Some(at), _) if clicks::twice(response) => {
                range = Some(word_at(&t.words.text, sign(at)));
            }
            (Some(at), _) if pressed => range = Some([sign(at); 2]),
            (_, Some(at)) if down && t.pulls => range = Some([t.range[0], sign(at)]),
            _ => {}
        }
        let caret = way.at(to * stop(&form, &t.words, t.range[1]));
        let (words, mut text) = (t.words.clone(), t.words.text.clone());
        let t = self.letters.typing.as_mut().expect("it is there");
        t.pulls = down && (t.pulls || (pressed && over.is_some()));
        if let Some(range) = range {
            (t.range, t.begins) = (range, true);
        }
        if panel && !t.begins {
            return;
        }
        let id = on_stage();
        if std::mem::take(&mut t.begins) {
            let mut state = TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
            let [a, b] = t.range.map(CCursor::new);
            state.cursor.set_char_range(Some(CCursorRange::two(a, b)));
            state.store(ui.ctx(), id);
            ui.memory_mut(|m| m.request_focus(id));
            ui.ctx().request_repaint();
        }
        // egui does the typing, with everything that a system has for it. The letters are painted by the stage.
        let place = Rect::from_min_size(caret, vec2(1.0, 1.0));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt("typing"));
        inside.set_opacity(0.0);
        let mut layouter =
            |ui: &Ui, text: &dyn egui::TextBuffer, _: f32| galley(ui, &words, text.as_str());
        let cut = is_cut(ui.ctx(), id, &text);
        let out = TextEdit::multiline(&mut text)
            .id(id)
            .frame(egui::Frame::NONE)
            .desired_rows(1)
            .desired_width(1.0)
            .char_limit(MOST)
            .layouter(&mut layouter)
            .show(&mut inside);
        let edit = &out.response.response;
        edit.widget_info(|| {
            let mut info = WidgetInfo::text_edit(true, "", &text, "");
            info.label = Some("Words on the stage".into());
            info
        });
        if range.is_some() || response.clicked() {
            // The hand is never on the small place of the field, which lets go of the keyboard then.
            ui.memory_mut(|m| m.request_focus(id));
        }
        if let Some(range) = out.cursor_range {
            t.range = [range.secondary, range.primary].map(|c| c.index.0);
        }
        let changed = edit.changed();
        if changed {
            t.words.text = clean(&text);
            self.write_words(document, painter, now);
        }
        if cut {
            self.say(CUT, now);
        }
        // Where a system shows what it offers for the signs that are typed.
        if let Some(t) = &self.letters.typing
            && let Some(form) = bonekit_words::form(&t.words)
        {
            let [low, high] = self.caret(t, &form, way);
            let caret = Rect::from_two_pos(low, high);
            ui.output_mut(|o| {
                if let Some(ime) = &mut o.ime {
                    (ime.rect, ime.cursor_rect) = (caret, caret);
                }
            });
        }
    }

    fn caret(&self, t: &Typing, form: &Written, way: Way) -> [Pos2; 2] {
        let to = self.words_place(t);
        let at = stop(form, &t.words, t.range[1]);
        let end = |by: f64| way.at(to * Point::new(at.x, at.y + by * t.words.size));
        [end(BELOW), end(-ABOVE)]
    }

    /// Whether this place of the window is at the words that are typed.
    fn hits_words(&self, way: Way, at: Pos2) -> bool {
        let Some(t) = &self.letters.typing else {
            return false;
        };
        let Some(form) = bonekit_words::form(&t.words) else {
            return false;
        };
        let to = self.words_place(t);
        let p = to.inverse() * way.back(at);
        let near = AROUND / (f64::from(way.scale) * to.determinant().abs().sqrt()).max(1e-9);
        let size = t.words.size;
        let last = (form.stops.len() - 1) as f64 * LINE * size;
        let r = kurbo::Rect::new(
            form.sides[0],
            -ABOVE * size,
            form.sides[1],
            last + BELOW * size,
        );
        r.inflate(near, near).contains(p)
    }

    /// The hand on the stage with the tool for words, and twice on words with the arrow. True if it was for them.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn press_words(
        &mut self,
        ui: &Ui,
        response: &Response,
        scene: &Scene,
        document: &mut Document,
        way: Way,
        near: f64,
        now: f64,
    ) -> bool {
        let tool = self.tool == Tool::Text;
        let done = match tool {
            true => response.clicked() || response.drag_started_by(egui::PointerButton::Primary),
            false => self.tool == Tool::Select && clicks::twice(response),
        };
        let at = ui.input(|i| i.pointer.press_origin().or(i.pointer.latest_pos()));
        let (true, Some(at)) = (done, at) else {
            return false;
        };
        let at = way.back(at);
        let leaf = self.under(scene, at, near).filter(|l| !l.1).map(|l| l.0);
        let there = leaf.map(|l| scene.elements[l].up);
        let there = there.filter(|up| scene.elements[*up].words.is_some());
        // Within a group that nobody has gone into, the first two presses go into that. One that holds nothing but these
        // words, such as a label that moves, counts as them.
        let as_good = |one: usize| {
            let mut all = std::iter::successors(Some(one), |i| {
                let up = scene.elements[*i].up;
                (up != 0 && scene.kids(up).count() == 1).then_some(up)
            });
            all.any(|i| self.chosen == [i])
        };
        let there = there.filter(|one| tool || as_good(*one));
        forget_steps(ui.ctx());
        match there {
            Some(one) if self.has_agent(scene, one).is_some() => self.ask.refuse(now),
            Some(one) => _ = self.take_words(document, one, false, true),
            None if !tool => return false,
            None => {
                document.end_gesture();
                self.colour = None;
                self.begin_words(scene, document, at);
            }
        }
        true
    }

    /// What is typed: the line below it, the signs that are chosen, and the caret.
    pub(super) fn paint_words(&self, ui: &Ui, p: &egui::Painter, way: Way) -> bool {
        let Some(t) = &self.letters.typing else {
            return false;
        };
        let Some(form) = bonekit_words::form(&t.words) else {
            return false;
        };
        let to = self.words_place(t);
        let size = t.words.size;
        let at = |x: f64, y: f64| way.at(to * Point::new(x, y));
        let last = (form.stops.len() - 1) as f64 * LINE * size + BELOW * size;
        let line = [at(form.sides[0], last), at(form.sides[1], last)];
        p.line_segment(line, Stroke::new(1.5, ACCENT));
        let [from, end] = [t.range[0].min(t.range[1]), t.range[0].max(t.range[1])];
        let mut before = 0;
        for (n, stops) in form.stops.iter().enumerate() {
            let [a, b] = [from, end].map(|i| i.clamp(before, before + stops.len() - 1) - before);
            before += stops.len();
            if a < b {
                let y = n as f64 * LINE * size;
                let [y0, y1] = [y - ABOVE * size, y + BELOW * size];
                let [a, b] = [stops[a], stops[b]];
                let all = vec![at(a, y0), at(b, y0), at(b, y1), at(a, y1)];
                let fill = ACCENT_LIGHT.gamma_multiply(0.35);
                p.add(Shape::convex_polygon(all, fill, Stroke::NONE));
            }
        }
        if from == end && ui.memory(|m| m.has_focus(on_stage())) {
            // It is seen on every ground.
            let caret = self.caret(t, &form, way);
            p.line_segment(caret, Stroke::new(3.5, INK.gamma_multiply(0.55)));
            p.line_segment(caret, Stroke::new(1.5, Color32::WHITE));
        }
        true
    }

    /// Writes the words in hand another way, all in one step. Nothing is lost without a question.
    fn rewrite(
        &mut self,
        document: &mut Document,
        all: Vec<(usize, Words)>,
        sure: bool,
        now: f64,
    ) -> bool {
        let Some(scene) = self.scene.clone() else {
            return false;
        };
        let mut text = document.drawing.clone();
        let mut lost = vec![];
        // From the last one on: other letters give those behind them other numbers.
        for (one, new) in all.iter().rev() {
            let Some((before, made)) = &scene.elements[*one].words else {
                return false;
            };
            if face(&new.font).is_none() {
                self.ask_first(document, Kind::NoFont(new.font.clone()), Then::Write(all));
                return false;
            }
            if *made == Made::ByHand && !sure {
                self.ask_first(document, Kind::ByHand, Then::Write(all));
                return false;
            }
            match bonekit_words::again(&text, *one, before, new) {
                Ok(again) => {
                    text = again.drawing;
                    lost.extend(again.lost);
                }
                Err(why) => {
                    self.say(&why, now);
                    return false;
                }
            }
        }
        if !lost.is_empty() && !sure {
            self.ask_first(document, Kind::Lost(lost.join("\", \"")), Then::Write(all));
            return false;
        }
        self.letters.style = all.last().map(|w| w.1.clone());
        self.put(document, Ok(text), None, now)
    }

    /// The section of the panel.
    pub(super) fn words_in_numbers(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        painter: &Painter,
        now: f64,
    ) {
        let Some(scene) = self.scene.clone() else {
            return;
        };
        let Some(all) = self.words_in_hand(&scene) else {
            return;
        };
        let p = ui.painter().clone();
        look::section(&p, r, y, "Words", "", "");
        if let [(one, words, _)] = &all[..] {
            self.field(ui, r, y, document, painter, *one, words, now);
        }
        let same = |of: fn(&Words) -> String| {
            let first = of(&all[0].1);
            let same = all.iter().all(|w| of(&w.1) == first);
            if same { first } else { look::MIXED.into() }
        };
        let row = look::row(r, y);
        let place = look::beside(&p, row, "Font");
        let font = same(|w| w.font.clone());
        self.opens(ui, place, "Font", &font, List::Fonts);
        let row = look::row(r, y);
        let place = look::beside(&p, row, "Size");
        let half = (place.width() - 5.0) / 2.0;
        let [left, right] = [
            place.with_max_x(place.left() + half),
            place.with_min_x(place.right() - half),
        ];
        // As it is seen: the hand may have made all of it larger.
        let seen = |i: usize| scene.elements[i].to().determinant().abs().sqrt().max(1e-9);
        let sizes: Vec<f64> = all.iter().map(|(i, w, _)| w.size * seen(*i)).collect();
        let mut new = all.clone();
        let mut changed = false;
        if let Some(size) = look::common(ui, left, "Size of the words", "", &sizes, 1) {
            for (one, words, _) in &mut new {
                let size = size.clamp(0.1, 1e5) / seen(*one);
                words.size = ((size * 1e3).round() / 1e3).clamp(*SIZES.start(), *SIZES.end());
            }
            changed = true;
        }
        let weight = same(|w| weight_name(w.weight));
        self.opens(ui, right, "Weight", &weight, List::Weights);
        let row = look::row(r, y);
        let place = look::beside(&p, row, "Spacing");
        let left = place.with_max_x(place.left() + half);
        let right = place.with_min_x(place.right() - half);
        let gaps: Vec<f64> = all.iter().map(|w| w.1.spacing).collect();
        if let Some(gap) = look::common(ui, left, "Room between the letters", "", &gaps, 1) {
            for (_, words, _) in &mut new {
                words.spacing = (gap.clamp(-1e4, 1e4) * 1e3).round() / 1e3;
            }
            changed = true;
        }
        let first = all[0].1.align;
        let on = all.iter().all(|w| w.1.align == first);
        let on = on.then(|| Align::ALL.iter().position(|a| a.1 == first));
        let names = ["Align left", "Align in the middle", "Align right"];
        let pictures = ["text-left", "text-centre", "text-right"];
        let paint = |p: &egui::Painter, n: usize, cell: Rect, color: Color32| {
            icon(p, cell.center(), pictures[n], 13.0, color);
        };
        if let Some(n) = look::pick(ui, right, &names, on.flatten(), paint) {
            document.end_gesture();
            for (_, words, _) in &mut new {
                words.align = Align::ALL[n].1;
            }
            changed = true;
        }
        for says in all
            .iter()
            .filter_map(|(_, words, made)| notes(words, *made))
        {
            look::note(&p, r, y, &says);
        }
        look::section_ends(&p, r, y);
        if changed {
            let new = new.into_iter().map(|w| (w.0, w.1)).collect();
            self.rewrite(document, new, false, now);
        }
    }

    /// What they say, to be typed here as well.
    #[allow(clippy::too_many_arguments)]
    fn field(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        y: &mut f32,
        document: &mut Document,
        painter: &Painter,
        one: usize,
        words: &Words,
        now: f64,
    ) {
        let typed = self.letters.typing.as_ref().map(|t| t.words.text.clone());
        let mut text = typed.unwrap_or_else(|| words.text.clone());
        let lines = (text.matches('\n').count() + 1) as f32;
        let high = 18.0 * lines.min(ROWS) + 16.0;
        let place = Rect::from_min_size(pos2(r.left(), *y), vec2(r.width(), high));
        let place = place.shrink2(vec2(look::RIM, 0.0));
        *y += high + 6.0;
        let p = ui.painter().clone();
        look::well(&p, place);
        let inner = place.shrink2(vec2(10.0, 8.0));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("words"));
        inside.shrink_clip_rect(place);
        let area = ScrollArea::vertical().auto_shrink(false);
        let cut = is_cut(ui.ctx(), in_panel(), &text);
        let edit = area.show(&mut inside, |ui| {
            let edit = TextEdit::multiline(&mut text)
                .id(in_panel())
                .font(FontSelection::FontId(look::font(TEXT, SIZE)))
                .text_color(BRIGHT)
                .frame(egui::Frame::NONE)
                .desired_rows(1)
                .desired_width(inner.width())
                .char_limit(MOST);
            ui.add(edit)
        });
        let edit = edit.inner;
        edit.widget_info(|| {
            let mut info = WidgetInfo::text_edit(true, "", &text, "");
            info.label = Some("What the words say".into());
            info
        });
        if edit.has_focus() || self.letters.typing.is_some() {
            p.rect_stroke(
                place,
                6.0,
                Stroke::new(1.0, ACCENT_LIGHT),
                StrokeKind::Inside,
            );
        }
        if edit.has_focus() && self.letters.typing.is_none() {
            if !self.take_words(document, one, false, false) {
                // Somebody has to answer first.
                return ui.memory_mut(|m| m.surrender_focus(edit.id));
            }
            forget_steps(ui.ctx());
        }
        if edit.changed()
            && let Some(t) = &mut self.letters.typing
        {
            t.words.text = clean(&text);
            self.write_words(document, painter, now);
        }
        if cut {
            self.say(CUT, now);
        }
    }

    /// A field that opens a list.
    fn opens(&mut self, ui: &Ui, r: Rect, name: &str, says: &str, list: List) {
        let p = ui.painter();
        look::well(p, r);
        let open = self.letters.list.is_some_and(|l| l.0 == list);
        let response = look::press(ui, r, &format!("{name}: {says}"), Some(open));
        let at = r.left_center() + vec2(8.0, 0.0);
        let inner = p.with_clip_rect(r.with_max_x(r.right() - 22.0).intersect(ui.clip_rect()));
        look::text(&inner, at, Align2::LEFT_CENTER, says, TEXT, SIZE, BRIGHT);
        let at = r.right_center() - vec2(13.0, 0.0);
        icon(p, at, "chevron-down", 12.0, MUTED);
        if open {
            p.rect_stroke(r, 6.0, Stroke::new(1.0, ACCENT_LIGHT), StrokeKind::Inside);
        }
        look::focus(p, &response, r, 6.0);
        if response.clicked() {
            self.letters.list = (!open).then_some((list, r));
        }
    }

    /// The list that is open, over the rows of the panel.
    pub(super) fn words_list(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        document: &mut Document,
        painter: &Painter,
        now: f64,
    ) {
        let Some((list, from)) = self.letters.list else {
            return;
        };
        let all = self.scene.clone().and_then(|s| self.words_in_hand(&s));
        let Some(all) = all else {
            self.letters.list = None;
            return;
        };
        let first = &all[0].1;
        let pressed = match list {
            List::Fonts => {
                let on = FACES
                    .iter()
                    .position(|f| all.iter().all(|w| w.1.font == f.name));
                let picture = self.names(ui, painter);
                fonts(ui, r, from, on, picture)
            }
            List::Weights => {
                let ends = face(&first.font).map_or([400.0, 400.0], |f| f.weights);
                let has = |w: &&(&str, f64)| ends[0] <= w.1 && w.1 <= ends[1];
                let fits: Vec<_> = WEIGHTS.iter().filter(has).collect();
                let rows: Vec<_> = fits
                    .iter()
                    .map(|w| {
                        let on = all.iter().all(|a| a.1.weight == w.1);
                        (w.0, "", if on { look::ON } else { "" })
                    })
                    .collect();
                let pressed = look::list(ui, r, from, &rows, usize::MAX);
                pressed.map(|p| match p {
                    Pressed::Row(n) => Pressed::Row(fits[n].1 as usize),
                    beside => beside,
                })
            }
        };
        let Some(pressed) = pressed else { return };
        self.letters.list = None;
        ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let Pressed::Row(n) = pressed else { return };
        let new = all.into_iter().map(|(one, mut words, _)| {
            match list {
                List::Fonts => words.font = FACES[n].name.into(),
                List::Weights => words.weight = n as f64,
            }
            if let Some(face) = face(&words.font) {
                words.weight = words.weight.clamp(face.weights[0], face.weights[1]);
            }
            (one, words)
        });
        let new = new.collect();
        document.end_gesture();
        self.rewrite(document, new, false, now);
        document.end_gesture();
    }

    /// The names of the fonts in one picture, below each other.
    fn names(&mut self, ui: &Ui, painter: &Painter) -> Option<egui::TextureId> {
        let zoom = ui.pixels_per_point();
        let made = self.letters.names.as_ref();
        if made.is_none_or(|n| n.1 != zoom.to_bits()) {
            let size = vec2(NAMES_WIDE, ROW * FACES.len() as f32);
            let mut text = format!(
                "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {} {}\"></svg>",
                size.x, size.y
            );
            let [red, green, blue, _] = SOFT.to_array();
            let color = crate::colours::hex([red, green, blue]);
            for (n, face) in FACES.iter().enumerate() {
                let words = Words {
                    text: face.name.into(),
                    font: face.name.into(),
                    size: if face.name == "Caveat" { 19.0 } else { 15.0 },
                    weight: if face.name == USUAL { 500.0 } else { 400.0 },
                    spacing: 0.0,
                    align: Align::Left,
                };
                let at = Point::new(2.0, f64::from(ROW) * (n as f64 + 0.5) + 5.0);
                text = bonekit_words::add(&text, 0, "name", &color, at, &words)
                    .ok()?
                    .0;
            }
            let scene = Scene::read(&text, None).ok()?;
            let picture = Picture::new(painter, &scene, plain(&scene));
            // Twice as fine as the screen: the soft edges would make letters this small look bold.
            let fine = [size.x, size.y].map(|n| (2.0 * n * zoom).round() as u32);
            let around = Rect::from_min_size(Pos2::ZERO, size);
            let canvas = framed(painter, &picture, |_| true, fine, around)?;
            self.letters.names = Some((canvas, zoom.to_bits()));
        }
        self.letters.names.as_ref().map(|n| n.0.id)
    }

    /// Makes ordinary shapes of the words in hand.
    pub(super) fn plain_shapes(&mut self, document: &mut Document, now: f64) {
        document.end_gesture();
        let new = edit::words::plain(&document.drawing, &self.chosen);
        self.put(document, new, None, now);
        document.end_gesture();
    }

    /// The card with what has to be agreed to, beside the words.
    pub fn words_question(
        &mut self,
        ui: &mut Ui,
        sky: Rect,
        document: &mut Document,
        painter: &Painter,
    ) {
        let now = ui.input(|i| i.time);
        // Whoever changes something else has answered.
        self.letters.question.take_if(|q| q.of != document.drawing);
        let Some(q) = &mut self.letters.question else {
            return;
        };
        let (title, says, yes, no) = match &q.kind {
            Kind::ByHand => (
                "You changed a letter by hand".to_string(),
                "Writing the words again draws every letter new. Yours goes.",
                "Write again".to_string(),
                "Keep mine",
            ),
            Kind::NoFont(font) => (
                match font.is_empty() {
                    true => "The font of these words is not known".into(),
                    false => format!("Bonekit has no font {font}"),
                },
                "The words still show. To write them again, choose another font.",
                format!("Use {USUAL}"),
                "Leave it",
            ),
            Kind::Lost(lost) => (
                format!("\"{lost}\" had a look of its own"),
                "Its own colour, place or turn goes along with the letter.",
                "Let it go".into(),
                "Keep mine",
            ),
            Kind::Shapes(how) => (
                "The words become a shape".into(),
                "They look the same then, but nobody can type them any more.",
                how.name().into(),
                "Leave them",
            ),
        };
        let p = ui.painter().clone();
        let wide = [&yes[..], no].map(|n| look::button_width(&p, n, false));
        let across = (wide[0] + wide[1] + 8.0 + 42.0 + 16.0).max(300.0);
        let job = |text: &str, weight, color| {
            let mut job =
                LayoutJob::simple(text.into(), look::font(weight, SIZE), color, across - 58.0);
            job.wrap.break_anywhere = false;
            p.layout_job(job)
        };
        let title_ = job(&title, MEDIUM, BRIGHT);
        let says_ = job(says, TEXT, look::SOFT);
        let high = 16.0 + title_.size().y + 5.0 + says_.size().y + 14.0 + look::BUTTON + 14.0;
        let begins = std::mem::take(&mut q.begins);
        let of = self.hold().map(|h| {
            let (r, way) = (h.upright(), self.way(sky));
            Rect::from_two_pos(way.at(r.origin()), way.at(Point::new(r.x1, r.y1)))
        });
        let size = vec2(across, high);
        let free = sky.shrink(RIM);
        let at = match of {
            Some(of) if of.bottom() + 18.0 + size.y < free.bottom() - 46.0 => {
                pos2(of.center().x - size.x / 2.0, of.bottom() + 18.0)
            }
            Some(of) if of.top() - 42.0 - size.y > free.top() => {
                pos2(of.center().x - size.x / 2.0, of.top() - 42.0 - size.y)
            }
            _ => free.center() - size / 2.0,
        };
        let r = Rect::from_min_size(at.clamp(free.min, (free.max - size).max(free.min)), size);
        let ground = ui.interact(r, ui.scope_id().with("question"), Sense::click_and_drag());
        ground.widget_info(|| WidgetInfo::labeled(Role::Dialog, true, format!("{title}. {says}")));
        look::float(&p, r);
        icon(
            &p,
            r.min + vec2(23.0, 16.0 + title_.size().y / 2.0),
            "info",
            15.0,
            ACCENT_LIGHT,
        );
        let left = r.min + vec2(42.0, 16.0);
        let below = left + vec2(0.0, title_.size().y + 5.0);
        p.galley(left, title_, BRIGHT);
        p.galley(below, says_, look::SOFT);
        let low = r.bottom() - 14.0 - look::BUTTON;
        let place = |x: f32, wide: f32| Rect::from_min_size(pos2(x, low), vec2(wide, look::BUTTON));
        let first = place(left.x, wide[0]);
        let second = place(first.right() + 8.0, wide[1]);
        let agreed = look::button(ui, first, None, &yes, Weight::Solid);
        let kept = look::button(ui, second, None, no, Weight::Ghost);
        if begins {
            agreed.request_focus();
        }
        let escape = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        if agreed.clicked() {
            let Some(q) = self.letters.question.take() else {
                return;
            };
            self.agree(ui, q, document, painter, now);
        } else if kept.clicked() || escape {
            let q = self.letters.question.take();
            if let Some(Then::Back(text)) = q.map(|q| q.then) {
                document.end_gesture();
                self.put(document, Ok(text), None, now);
                document.end_gesture();
            }
        }
    }

    fn agree(
        &mut self,
        ui: &Ui,
        q: Question,
        document: &mut Document,
        painter: &Painter,
        now: f64,
    ) {
        let sure = !matches!(q.kind, Kind::NoFont(_));
        document.end_gesture();
        match q.then {
            Then::Write(mut all) => {
                if !sure {
                    all.iter_mut().for_each(|w| w.1.font = USUAL.into());
                }
                self.rewrite(document, all, sure, now);
            }
            Then::Type => {
                let Some(scene) = self.scene.clone() else {
                    return;
                };
                let [one] = self.chosen[..] else { return };
                if !sure && let Some((words, _)) = scene.elements[one].words.clone() {
                    let words = Words {
                        font: USUAL.into(),
                        ..words
                    };
                    if !self.rewrite(document, vec![(one, words)], false, now) {
                        return;
                    }
                    self.refresh(document, painter);
                }
                if let [one] = self.chosen[..] {
                    forget_steps(ui.ctx());
                    self.take_words(document, one, true, true);
                }
            }
            Then::Back(_) => {}
            Then::Unite => {
                if let Kind::Shapes(how) = q.kind {
                    self.unite_words(document, how, painter, now);
                }
            }
        }
        document.end_gesture();
        ui.ctx().request_repaint();
    }
}

/// What somebody should know about these words, in the panel.
fn notes(words: &Words, made: Made) -> Option<String> {
    if face(&words.font).is_none() {
        return Some(format!(
            "{}. The words still show. To write them again, choose another font.",
            if words.font.is_empty() {
                "The font of these words is not known".into()
            } else {
                format!("Bonekit has no font {}", words.font)
            }
        ));
    }
    if let Some(why) = bonekit_words::cannot(words) {
        return Some(format!("{why}, so they are left out."));
    }
    match made {
        Made::ByHand => {
            Some("A letter was changed by hand. It stays until the words are written again.".into())
        }
        Made::Undrawn => {
            Some("The letters do not say this yet. They do with the next change here.".into())
        }
        Made::Whole => None,
    }
}

/// The list of the fonts, each in its own letters.
fn fonts(
    ui: &mut Ui,
    r: Rect,
    from: Rect,
    on: Option<usize>,
    picture: Option<egui::TextureId>,
) -> Option<Pressed> {
    let high = ROW * FACES.len() as f32;
    let y = match from.bottom() + 4.0 + high + 10.0 <= r.bottom() {
        true => from.bottom() + 4.0,
        false => (r.bottom() - high - 10.0).max(r.top()),
    };
    let whole = Rect::from_min_size(pos2(from.left(), y), vec2(from.width(), high + 8.0));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("fonts"));
    let ui = &mut inside;
    let behind = ui.interact(r, ui.scope_id().with("behind"), Sense::click_and_drag());
    ui.interact(whole, ui.scope_id().with("whole"), Sense::click_and_drag());
    let p = ui.painter().clone();
    look::float(&p, whole);
    let mut pressed = None;
    for (n, face) in FACES.iter().enumerate() {
        let top = whole.top() + 4.0 + ROW * n as f32;
        let row = Rect::from_min_size(
            pos2(whole.left() + 4.0, top),
            vec2(whole.width() - 8.0, ROW),
        );
        let response = look::press(ui, row, face.name, Some(on == Some(n)));
        if response.hovered() || on == Some(n) {
            p.rect_filled(row, 6.0, look::CHOSEN);
        }
        if let Some(id) = picture {
            let part = |n: usize| n as f32 / FACES.len() as f32;
            let wide = (row.width() - 36.0).min(NAMES_WIDE);
            let place = Rect::from_min_size(row.min + vec2(8.0, 0.0), vec2(wide, ROW));
            let uv = Rect::from_min_max(pos2(0.0, part(n)), pos2(wide / NAMES_WIDE, part(n + 1)));
            p.image(id, place, uv, Color32::WHITE);
        }
        if on == Some(n) {
            let at = row.right_center() - vec2(14.0, 0.0);
            icon(&p, at, "check", 13.0, ACCENT_LIGHT);
        }
        look::focus(&p, &response, row, 6.0);
        if response.on_hover_text(face.about).clicked() {
            pressed = Some(Pressed::Row(n));
        }
    }
    let closed = behind.clicked() || ui.input(|i| i.key_pressed(Key::Escape));
    pressed.or(closed.then_some(Pressed::Beside))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_caret_is_where_the_sign_is() {
        let words = Words {
            text: "Buy now\n\nend".into(),
            font: "Fredoka".into(),
            size: 20.0,
            weight: 600.0,
            spacing: 0.0,
            align: Align::Center,
        };
        let form = bonekit_words::form(&words).unwrap();
        for at in 0..=words.text.chars().count() {
            assert_eq!(sign_at(&form, &words, stop(&form, &words, at)), at);
        }
        assert_eq!(line_of(&words.text, 9), (2, 0));
        assert_eq!(word_at(&words.text, 5), [4, 7]);
        assert_eq!(word_at(&words.text, 7), [4, 7]);
        assert_eq!(word_at("", 0), [0, 0]);
    }
}
