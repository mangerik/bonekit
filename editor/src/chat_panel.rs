//! How the chat looks: what was said and done above, and below it the field to write in.

use std::sync::Arc;

use eframe::egui::text::{LayoutJob, TextWrapping};
use eframe::egui::{
    self, Align2, Color32, CornerRadius, FontSelection, Key, KeyboardShortcut, Label, Modifiers,
    Rect, Role, ScrollArea, Sense, Stroke, StrokeKind, TextFormat, Ui, UiBuilder, WidgetInfo, pos2,
    vec2,
};

use crate::agents::MAKERS;
use crate::attach::{self, Attached, CHIP, Picture, Press, READS};
use crate::chat::{Changed, Chat, Item, Message, Phase, Question, Sheet, State, Step};
use crate::document::Document;
use crate::film::{self, STRIP};
use crate::icons::icon;
use crate::look::{
    self, BOLD, BRIGHT, EDGE, FAINT, FIELD, GOLD, GOOD, HEAD, HIT, LINE, MEDIUM, NEWS, RAISED,
    SOFT, TEXT,
};

const TITLE: f32 = 30.0;
const RIM: f32 = 10.0;
/// A line of text, and the most of them that the field shows at once.
const ROW: f32 = 18.0;
const MOST_ROWS: f32 = 6.0;
const FILM: f32 = 32.0;
const BUBBLE: Color32 = Color32::from_rgb(0x34, 0x36, 0x3d);
const ON_NEWS: Color32 = Color32::from_rgb(0x07, 0x1a, 0x3a);

/// What the app knows and the chat shows.
pub struct View<'a> {
    /// What is in view and in hand, as small signs and as the line that goes along.
    pub signs: Vec<(&'static str, String)>,
    pub line: Option<String>,
    /// The clip and the second in view.
    pub now: Option<(&'a str, f64)>,
    pub copied: bool,
}

/// A clip to show, at a second of it if one was pressed.
pub type Go = (String, Option<f64>);

enum Wish {
    Answer(usize, bool),
    TakeBack(usize, bool),
    BringBack(usize),
    Keep(usize),
    Before(usize),
    Show(Arc<Picture>),
    GoOn,
    Go(Go),
}

/// Where the words go. Shown before the first message to each agent.
pub fn notice(agent: &str) -> [String; 2] {
    [
        format!("This goes to the maker of {agent}"),
        "Your words, your pictures, the moments cut from your films, and the files of this character. What they do with it is in your agreement with them. \
         Bonekit sends nothing itself and gets nothing of it. A picture of somebody else's character is somebody \
         else's.\n\nThe agent works in the folder of this character, and the editor \
         refuses what leads out of it. But it runs with your rights, as in a terminal, and not every agent asks before \
         it does something."
            .into(),
    ]
}

impl Chat {
    pub fn ui(&mut self, ui: &mut Ui, r: Rect, view: &View, document: &mut Document) -> Option<Go> {
        self.look();
        let head = r.with_max_y(r.top() + TITLE);
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(head, 0.0, HEAD);
        icon(
            &p,
            head.left_center() + vec2(17.0, 0.0),
            "sparkles",
            14.0,
            NEWS,
        );
        let at = head.left_center() + vec2(30.0, 0.0);
        look::text(&p, at, Align2::LEFT_CENTER, "Agent", MEDIUM, 12.0, BRIGHT);
        self.who(ui, head);
        let low = self.field(ui, r, view, document);
        let thread = r.with_min_y(head.bottom()).with_max_y(low - 4.0);
        let go = self.thread(ui, thread, view, document);
        if self.menu {
            self.list(
                ui,
                r.with_min_y(head.bottom()),
                head.bottom(),
                Some(document),
            );
        }
        go
    }

    /// The button with the name of the agent at the right of a bar. It opens the list.
    pub fn who(&mut self, ui: &Ui, bar: Rect) {
        let name = self.agent().map(|a| a.name.clone());
        let connected = !matches!(self.phase(), Phase::Off | Phase::Starts);
        let says = name.unwrap_or_else(|| match self.found.agents.len() {
            0 => "No agent".into(),
            _ => "Choose an agent".into(),
        });
        let p = ui.painter();
        let text = p.layout_no_wrap(says.clone(), look::font(TEXT, 12.0), BRIGHT);
        let wide = text.size().x + 42.0;
        let r = Rect::from_min_size(
            bar.right_center() - vec2(wide + 6.0, 11.0),
            vec2(wide, 22.0),
        );
        let response = look::press(ui, r, &format!("Agent: {says}"), Some(self.menu));
        p.rect_filled(r, 5.0, RAISED);
        let edge = if response.hovered() { SOFT } else { EDGE };
        p.rect_stroke(r, 5.0, Stroke::new(1.0, edge), StrokeKind::Inside);
        let dot = if connected { GOOD } else { FAINT };
        p.circle_filled(r.left_center() + vec2(11.0, 0.0), 3.0, dot);
        p.galley(
            pos2(r.left() + 20.0, r.center().y - text.size().y / 2.0),
            text,
            BRIGHT,
        );
        icon(
            p,
            r.right_center() - vec2(12.0, 0.0),
            "chevron-down",
            12.0,
            FAINT,
        );
        look::focus(p, &response, r, 5.0);
        let about = if connected {
            "It runs, in the folder of this character"
        } else {
            "It starts with your first message"
        };
        if response.on_hover_text(about).clicked() {
            self.menu = !self.menu;
        }
    }

    /// The agents, and what else can be chosen, inside `r`: below `y`, or above it if there is no room.
    pub fn list(&mut self, ui: &mut Ui, r: Rect, y: f32, document: Option<&Document>) {
        enum Row {
            Agent(String),
            Lacking(usize),
            New,
            Model,
            Commands,
            Where,
            Own,
        }
        if self.choosing_model {
            return self.list_models(ui, r, y);
        }
        let mut rows = vec![];
        let chosen = self.agent().map(|a| a.id.clone());
        for agent in &self.found.agents {
            let on = Some(&agent.id) == chosen.as_ref();
            rows.push((
                Row::Agent(agent.id.clone()),
                agent.name.clone(),
                if on { "check" } else { "" },
            ));
        }
        for (i, maker) in self.found.lacking.iter().enumerate() {
            rows.push((
                Row::Lacking(i),
                format!("{}, needs one more program", maker.name),
                "",
            ));
        }
        let agents = rows.len();
        if !self.items.is_empty() {
            rows.push((Row::New, "New chat".into(), "plus"));
        }
        // Which models there are is known once the agent runs.
        if self.was_told() && document.is_some() {
            let name = self.models().map(|m| format!("Model: {}", m.name()));
            rows.push((Row::Model, name.unwrap_or("Choose a model".into()), ""));
        }
        let commands = if self.settings.commands {
            "Commands: asked about each time"
        } else {
            "Commands: refused"
        };
        rows.push((Row::Commands, commands.into(), ""));
        if chosen.is_some() {
            rows.push((Row::Where, "Where my words go".into(), ""));
        }
        rows.push((Row::Own, "Choose a program".into(), ""));
        let names = rows.iter().map(|(_, name, picture)| (&name[..], *picture));
        let pressed = match choose(ui, r, y, &names.collect::<Vec<_>>(), agents) {
            Some(Chosen::Row(i)) => Some(rows.swap_remove(i).0),
            Some(Chosen::Nothing) => None,
            None => return,
        };
        self.menu = false;
        match pressed {
            Some(Row::Agent(id)) => self.choose(&id),
            Some(Row::Lacking(i)) => {
                let maker = self.found.lacking[i];
                self.items.push(lacking(maker));
            }
            Some(Row::New) => self.start_anew(),
            Some(Row::Model) => {
                (self.menu, self.choosing_model) = (true, true);
                if let Some(document) = document {
                    self.ask_for_models(document, ui.ctx());
                }
            }
            Some(Row::Commands) => {
                let ask = !self.settings.commands;
                self.allow_commands(ask);
                self.note(match ask {
                    true => "From now on you are asked about every command that the agent asks for. The agent starts anew.",
                    false => "From now on every command that the agent asks for is refused. The agent starts anew.",
                });
            }
            Some(Row::Where) => {
                let name = self.agent().map(|a| a.name.clone()).unwrap_or_default();
                self.note(notice(&name).join(". "));
            }
            Some(Row::Own) => self.naming = Some(self.settings.own.clone()),
            None => {}
        }
    }

    /// The models that the agent offers, with the one in use.
    fn list_models(&mut self, ui: &mut Ui, r: Rect, y: f32) {
        let mut rows = vec![("Back to the agents", "chevron-left")];
        match self.models() {
            Some(models) => {
                rows.extend(models.all.iter().map(|[value, name]| {
                    (&name[..], if *value == models.now { "check" } else { "" })
                }))
            }
            None if self.phase() == Phase::Starts => rows.push(("The agent starts", "")),
            None => rows.push(("This agent offers no choice", "")),
        }
        let pressed = choose(ui, r, y, &rows, 1);
        let value = match (&pressed, self.models()) {
            (Some(Chosen::Row(i @ 1..)), Some(models)) => Some(models.all[i - 1][0].clone()),
            _ => None,
        };
        if let Some(value) = value {
            self.choose_model(&value);
            self.menu = false;
        } else if let Some(pressed) = pressed {
            self.choosing_model = false;
            self.menu = matches!(pressed, Chosen::Row(0));
        }
    }

    /// The field to write in, with what goes along. Gives where it begins.
    fn field(&mut self, ui: &mut Ui, r: Rect, view: &View, document: &mut Document) -> f32 {
        let wide = r.width() - 2.0 * RIM;
        let inner = wide - 2.0 * RIM;
        let font = look::font(TEXT, 12.0);
        let text = ui
            .painter()
            .layout(format!("{} ", self.draft), font.clone(), BRIGHT, inner);
        let high = text.size().y.clamp(ROW, MOST_ROWS * ROW);
        let signs = if view.signs.is_empty() { 0.0 } else { 28.0 };
        let chips = if self.attached.is_empty() {
            0.0
        } else {
            CHIP + 8.0
        };
        let strip = if self.film.is_none() {
            0.0
        } else {
            STRIP + 6.0
        };
        let trouble = self.trouble.clone().map(|text| {
            ui.painter()
                .layout(text, look::font(TEXT, 11.0), HIT, inner)
        });
        let told = trouble.as_ref().map_or(0.0, |t| t.size().y + 6.0);
        let size = vec2(
            wide,
            9.0 + signs + chips + strip + told + high + 9.0 + 26.0 + 8.0,
        );
        let card = Rect::from_min_size(pos2(r.left() + RIM, r.bottom() - RIM - size.y), size);
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(card, 10.0, FIELD);
        let mut y = card.top() + 9.0;
        if signs > 0.0 {
            let row = Rect::from_min_size(pos2(card.left() + RIM, y), vec2(inner, 20.0));
            self.signs(ui, row, view);
            y += signs;
        }
        if chips > 0.0 {
            let row = Rect::from_min_size(pos2(card.left() + RIM, y), vec2(inner, CHIP));
            self.chips(ui, row, false);
            y += chips;
        }
        if strip > 0.0 {
            let row = Rect::from_min_size(pos2(card.left() + RIM, y), vec2(inner, STRIP));
            self.strip(ui, row);
            y += strip;
        }
        if let Some(trouble) = trouble {
            p.galley(pos2(card.left() + RIM, y), trouble, HIT);
            y += told;
        }
        let place = Rect::from_min_size(pos2(card.left() + RIM, y), vec2(inner, high));
        let name = "Say what should change";
        let hint = "Say what should change, or add a picture or a film";
        let mut inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt("field"));
        inside.shrink_clip_rect(place);
        let style = inside.style_mut();
        style.visuals.text_cursor.stroke.color = GOLD;
        style.visuals.selection.bg_fill = GOLD.gamma_multiply(0.35);
        let area = ScrollArea::vertical().auto_shrink(false).max_height(high);
        let edit = area.show(&mut inside, |ui| {
            let edit = egui::TextEdit::multiline(&mut self.draft)
                .font(FontSelection::FontId(font))
                .text_color(BRIGHT)
                .frame(egui::Frame::NONE)
                .desired_width(inner)
                .desired_rows(1)
                .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter));
            ui.add(edit)
        });
        let edit = edit.inner;
        edit.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
        if self.draft.is_empty() {
            look::text(&p, place.min, Align2::LEFT_TOP, hint, TEXT, 12.0, FAINT);
        }
        let edge = if edit.has_focus() {
            Stroke::new(1.5, GOLD)
        } else {
            Stroke::new(1.0, EDGE)
        };
        p.rect_stroke(card, 10.0, edge, StrokeKind::Inside);
        let bar = Rect::from_min_max(
            pos2(card.left() + RIM, card.bottom() - 34.0),
            card.max - vec2(8.0, 8.0),
        );
        let enter =
            edit.has_focus() && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none());
        if self.busy() {
            let r = Rect::from_min_size(bar.right_top() - vec2(26.0, 0.0), vec2(26.0, 26.0));
            let stop = look::press(ui, r, "Stop", None);
            p.rect_filled(r, 7.0, if stop.hovered() { EDGE } else { RAISED });
            icon(&p, r.center(), "square", 12.0, BRIGHT);
            look::focus(&p, &stop, r, 7.0);
            if stop.on_hover_text("Stop").clicked() {
                self.stop();
            }
            return card.top();
        }
        let add = Rect::from_min_size(bar.min - vec2(4.0, 0.0), vec2(26.0, 26.0));
        if look::tool(ui, add, "image-plus", "Add a picture", "", None).clicked() {
            self.ask_for_pictures(ui.ctx());
        }
        let add = add.translate(vec2(28.0, 0.0));
        if look::tool(ui, add, "clapperboard", "Add a film", "", None).clicked() {
            self.ask_for_a_film(ui.ctx());
        }
        let pictures = self.pictures();
        let ready = !self.draft.trim().is_empty() && pictures.is_some();
        let sent = if document.unsaved() && ready {
            let name = "Save and send";
            let wide = look::button_width(&p, name, false) + 4.0;
            let r = Rect::from_min_size(bar.right_top() - vec2(wide, 0.0), vec2(wide, 26.0));
            look::button(ui, r, None, name, true).clicked()
        } else {
            let r = Rect::from_min_size(bar.right_top() - vec2(26.0, 0.0), vec2(26.0, 26.0));
            let send = look::press(ui, r, "Send", None);
            let (fill, color) = if ready {
                (GOLD, look::ON_GOLD)
            } else {
                (RAISED, FAINT)
            };
            let light = if ready && send.hovered() { 0.14 } else { 0.0 };
            p.rect_filled(r, 7.0, fill.lerp_to_gamma(Color32::WHITE, light));
            icon(&p, r.center(), "arrow-up", 14.0, color);
            look::focus(&p, &send, r, 7.0);
            send.on_hover_text("Send   Enter").clicked()
        };
        if ready && (sent || enter) {
            let line = view.line.clone().filter(|_| self.with_view);
            let message = Message {
                text: self.draft.trim().into(),
                view: line,
                pictures: pictures.unwrap_or_default(),
                film: self.about_film(),
            };
            self.send(message, document, ui.ctx());
        }
        card.top()
    }

    /// What is attached. Pressing it shows it as the agent gets it.
    pub fn chips(&mut self, ui: &mut Ui, row: Rect, names: bool) {
        match attach::chips(ui, row, &self.attached, names) {
            Some(Press::Show(i)) => self.large = self.attached[i].picture().cloned(),
            Some(Press::Remove(i)) => drop(self.attached.remove(i)),
            None => {}
        }
    }

    /// The film, with the part of it that goes along.
    pub fn strip(&mut self, ui: &mut Ui, row: Rect) {
        match self.film.as_mut().and_then(|f| f.ui(ui, row)) {
            Some(film::Press::Show) => {
                self.large = self.film.as_ref().and_then(|f| f.sheet().cloned());
            }
            Some(film::Press::Remove) => self.film = None,
            None => {}
        }
    }

    pub fn ask_for_a_film(&mut self, ctx: &egui::Context) {
        let dialog = rfd::FileDialog::new().add_filter("Films", &["mp4", "mov", "m4v"]);
        if let Some(file) = dialog.pick_file() {
            self.attach_film(&file, ctx);
        }
    }

    pub fn ask_for_pictures(&mut self, ctx: &egui::Context) {
        let dialog = rfd::FileDialog::new().add_filter("Pictures", &READS);
        for file in dialog.pick_files().unwrap_or_default() {
            self.attach(Attached::file(&file, ctx));
        }
    }

    /// What is in view and goes along. Pressing it leaves it out.
    fn signs(&mut self, ui: &Ui, row: Rect, view: &View) {
        let p = ui.painter().with_clip_rect(row.expand(1.0));
        let on = self.with_view;
        let color = match (view.copied, on) {
            (true, _) => GOOD,
            (_, true) => SOFT,
            _ => LINE,
        };
        let mut x = row.left();
        for (picture, text) in &view.signs {
            let text = p.layout_no_wrap(text.clone(), look::font(TEXT, 11.0), color);
            let left = if picture.is_empty() { 7.0 } else { 23.0 };
            let r = Rect::from_min_size(pos2(x, row.top()), vec2(text.size().x + left + 7.0, 20.0));
            if r.right() > row.right() {
                break;
            }
            match on {
                true => p.rect_filled(r, 5.0, RAISED),
                false => p.rect_stroke(r, 5.0, Stroke::new(1.0, LINE), StrokeKind::Inside),
            };
            if !picture.is_empty() {
                icon(&p, r.left_center() + vec2(13.0, 0.0), picture, 11.0, color);
            }
            p.galley(
                pos2(r.left() + left, r.center().y - text.size().y / 2.0),
                text,
                color,
            );
            x = r.right() + 4.0;
        }
        let whole = row.with_max_x((x - 4.0).max(row.left() + 1.0));
        let line = view.line.clone().unwrap_or_default();
        let name = match (view.copied, on) {
            (true, _) => "Copied",
            (_, true) => "Goes along",
            _ => "Stays here",
        };
        let response = look::press(ui, whole, &format!("{name}: {line}"), Some(on));
        look::focus(&p, &response, whole, 5.0);
        let about = if on {
            "This goes along with your message. Press to leave it out."
        } else {
            "Press to let it go along again."
        };
        if response
            .on_hover_text(format!("{line}\n\n{about}"))
            .clicked()
        {
            self.with_view = !on;
        }
    }

    /// What stands there before anything was said.
    pub fn nothing_said(&self, ui: &mut Ui) {
        let found = &self.found;
        let text = |ui: &mut Ui, text: &str| paragraph(ui, text, SOFT);
        if found.bonekit.is_none() {
            return text(
                ui,
                "The program bonekit is missing. It belongs beside this editor, and gives an agent its tools.",
            );
        }
        if let Some(name) = self.agent().map(|a| &a.name) {
            return text(
                ui,
                &format!(
                    "Say what should change, and {name} does it. You see every change at once, and can take it back."
                ),
            );
        }
        if !found.agents.is_empty() {
            return text(
                ui,
                "There is more than one agent on this computer. Choose one above: your words go to its maker.",
            );
        }
        text(
            ui,
            "An agent is a program with an AI that works for you, on your own account. None was found that the editor can talk to; everything else here works without one.",
        );
        ui.add_space(8.0);
        if !found.lacking.is_empty() {
            for maker in &found.lacking {
                if let Item::Note {
                    text: says, line, ..
                } = lacking(maker)
                {
                    note(ui, &says, line.as_deref(), false);
                    ui.add_space(8.0);
                }
            }
            return;
        }
        let names: Vec<&str> = MAKERS.iter().map(|m| m.name).collect();
        text(
            ui,
            &format!(
                "These can be used: {}. As soon as one is installed, it stands here.",
                names.join(", ")
            ),
        );
        ui.add_space(8.0);
        text(
            ui,
            "For another one that speaks the Agent Client Protocol, press \"No agent\" and choose its program.",
        );
    }

    fn thread(&mut self, ui: &mut Ui, r: Rect, view: &View, document: &mut Document) -> Option<Go> {
        let mut wish = None;
        let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("thread"));
        inside.shrink_clip_rect(r);
        let wide = r.width() - 2.0 * RIM;
        let area = ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(true);
        area.show(&mut inside, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let mut page = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(
                ui.cursor().min + vec2(RIM, RIM),
                vec2(wide, f32::INFINITY),
            )));
            let ui_ = &mut page;
            ui_.spacing_mut().item_spacing = vec2(0.0, 0.0);
            if self.items.is_empty() {
                self.nothing_said(ui_);
                if self.has_earlier(document) {
                    ui_.add_space(10.0);
                    let name = "Go on with the earlier conversation";
                    let wide = look::button_width(ui_.painter(), name, false) + 6.0;
                    let (r, _) = ui_.allocate_exact_size(vec2(wide, 26.0), Sense::hover());
                    if look::button(ui_, r, None, name, false).clicked() {
                        wish = Some(Wish::GoOn);
                    }
                }
            }
            let mut before_step = false;
            for (i, item) in self.items.iter().enumerate() {
                let is_step = matches!(item, Item::Step(_));
                if let Item::Step(Step { words: None, .. }) = item {
                    continue;
                }
                if i > 0 && !(is_step && before_step) {
                    ui_.add_space(8.0);
                }
                before_step = is_step;
                // The buttons of two cards have the same names.
                ui_.push_id(i, |ui| {
                    wish = wish.take().or(show(ui, i, item, view, document))
                });
            }
            if let Some((name, seconds)) = self.at_work() {
                let says = match self.stopping() {
                    true => format!("{name} is asked to stop"),
                    false => format!("{name} is at work, {seconds} s"),
                };
                ui_.add_space(8.0);
                at_work(ui_, &says);
            }
            let news = document.news_in_words();
            if !news.is_empty() && !self.tells() {
                ui_.add_space(8.0);
                told(ui_, &news);
            }
            ui_.add_space(RIM);
            let high = page.min_rect().height() + RIM;
            ui.allocate_space(vec2(r.width(), high));
        });
        match wish? {
            Wish::Answer(i, allow) => self.answer(i, allow),
            Wish::TakeBack(i, sure) => self.take_back(i, document, sure),
            Wish::BringBack(i) => self.bring_back(i, document),
            Wish::Keep(i) => self.keep(i, document),
            Wish::Before(i) => self.show_before(i, document),
            Wish::GoOn => self.go_on(document, ui.ctx()),
            Wish::Show(picture) => self.large = Some(picture),
            Wish::Go(go) => return Some(go),
        }
        None
    }
}

enum Chosen {
    Row(usize),
    /// Somewhere else was pressed, which closes the list.
    Nothing,
}

/// A list that floats inside `r`, below `y` or above it if there is no room. A line stands above row `line`.
fn choose(ui: &mut Ui, r: Rect, y: f32, rows: &[(&str, &str)], line: usize) -> Option<Chosen> {
    const HIGH: f32 = 28.0;
    let all = rows.len() as f32 * HIGH + 7.0;
    let [below, above] = [r.bottom() - y, y - r.top()];
    let down = all + 12.0 <= below || below >= above;
    let size = vec2(
        (r.width() - 12.0).min(280.0),
        (all + 8.0).min(below.max(above) - 4.0),
    );
    let top = if down { y + 2.0 } else { y - 2.0 - size.y };
    let whole = Rect::from_min_size(pos2(r.right() - 6.0 - size.x, top), size);
    // Nothing behind it is pressed, and a press beside it closes it.
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt("agents"));
    let ui = &mut inside;
    let behind = ui.interact(r, ui.scope_id().with("behind"), Sense::click_and_drag());
    ui.interact(whole, ui.scope_id().with("list"), Sense::click_and_drag());
    look::float(ui.painter(), whole);
    let inner = whole.shrink(4.0);
    let mut page = ui.new_child(UiBuilder::new().max_rect(inner).id_salt("rows"));
    page.shrink_clip_rect(inner);
    let mut pressed = None;
    ScrollArea::vertical()
        .auto_shrink(false)
        .show(&mut page, |ui| {
            let (page, _) = ui.allocate_exact_size(vec2(inner.width(), all), Sense::hover());
            let p = ui.painter().clone();
            for (i, (name, picture)) in rows.iter().enumerate() {
                let y = page.top() + i as f32 * HIGH + if i >= line { 7.0 } else { 0.0 };
                if i == line {
                    p.hline(page.x_range(), y - 4.0, Stroke::new(1.0, EDGE));
                }
                let place = Rect::from_min_size(pos2(page.left(), y), vec2(page.width(), HIGH));
                let response = look::press(ui, place, name, None);
                if response.hovered() {
                    p.rect_filled(place, 5.0, RAISED);
                }
                if !picture.is_empty() {
                    icon(
                        &p,
                        place.left_center() + vec2(14.0, 0.0),
                        picture,
                        13.0,
                        GOLD,
                    );
                }
                let at = place.left_center() + vec2(28.0, 0.0);
                look::text(&p, at, Align2::LEFT_CENTER, name, TEXT, 12.0, BRIGHT);
                look::focus(&p, &response, place, 5.0);
                if response.clicked() {
                    pressed = Some(Chosen::Row(i));
                }
            }
        });
    let closed = behind.clicked() || ui.input(|i| i.key_pressed(Key::Escape));
    pressed.or(closed.then_some(Chosen::Nothing))
}

fn lacking(maker: &crate::agents::Maker) -> Item {
    Item::Note {
        text: format!(
            "{} is here. To talk to it from Bonekit it needs one more program. Run this in a terminal:",
            maker.name
        ),
        line: Some(maker.install.into()),
        bad: false,
    }
}

fn paragraph(ui: &mut Ui, text: &str, color: Color32) {
    ui.add(Label::new(job(text, color)).selectable(true));
}

fn at_work(ui: &mut Ui, says: &str) {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 20.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
    let time = ui.input(|i| i.time);
    for i in 0..3 {
        let on = (time * 2.0) as usize % 3 == i;
        let at = r.left_center() + vec2(3.0 + 5.0 * i as f32, 0.0);
        ui.painter()
            .circle_filled(at, 1.8, if on { NEWS } else { LINE });
    }
    let at = r.left_center() + vec2(21.0, 0.0);
    look::text(
        ui.painter(),
        at,
        Align2::LEFT_CENTER,
        says,
        TEXT,
        12.0,
        SOFT,
    );
    ui.ctx()
        .request_repaint_after(std::time::Duration::from_millis(250));
}

/// What another program has changed while nobody talks here.
fn told(ui: &mut Ui, news: &str) {
    let head = "Changed by another program";
    let wide = ui.available_width();
    let words = ui
        .painter()
        .layout(news.into(), look::font(TEXT, 12.0), BRIGHT, wide - 20.0);
    let (card, response) =
        ui.allocate_exact_size(vec2(wide, words.size().y + 40.0), Sense::hover());
    blue(ui, card, head);
    ui.painter()
        .galley(card.min + vec2(10.0, 30.0), words, BRIGHT);
    let text = format!("{head}: {news}");
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &text));
}

/// The ground and the title of a card about changes.
fn blue(ui: &Ui, card: Rect, title: &str) {
    let p = ui.painter();
    let edge = Stroke::new(1.0, NEWS.gamma_multiply(0.45));
    p.rect(
        card,
        8.0,
        NEWS.gamma_multiply(0.1),
        edge,
        StrokeKind::Inside,
    );
    look::key(p, card.min + vec2(15.0, 16.0), 5.0, NEWS, Stroke::NONE);
    let at = card.min + vec2(26.0, 16.0);
    look::text(p, at, Align2::LEFT_CENTER, title, MEDIUM, 12.0, BRIGHT);
}

fn show(ui: &mut Ui, i: usize, item: &Item, view: &View, document: &Document) -> Option<Wish> {
    match item {
        Item::Person(message) => {
            bubble(ui, &message.text);
            sent(ui, &message.pictures)
        }
        Item::Agent { text, .. } => {
            ui.add(Label::new(written(text)).selectable(true));
            None
        }
        Item::Step(step) => self::step(ui, step, view),
        Item::Question(q) => question(ui, i, q),
        Item::Changed(c) => changed(ui, i, c, document),
        Item::Note { text, line, bad } => {
            note(ui, text, line.as_deref(), *bad);
            None
        }
    }
}

fn bubble(ui: &mut Ui, text: &str) {
    let whole = ui.available_width();
    let most = (whole - 34.0).min(420.0);
    let words = ui
        .painter()
        .layout(text.into(), look::font(TEXT, 12.0), BRIGHT, most - 20.0);
    let size = words.size() + vec2(20.0, 16.0);
    let (row, _) = ui.allocate_exact_size(vec2(whole, size.y), Sense::hover());
    let r = Rect::from_min_size(pos2(row.right() - size.x, row.top()), size);
    let round = CornerRadius {
        nw: 10,
        ne: 10,
        sw: 10,
        se: 3,
    };
    ui.painter().rect_filled(r, round, BUBBLE);
    let mut inside = ui.new_child(
        UiBuilder::new()
            .max_rect(r.shrink2(vec2(10.0, 8.0)))
            .id_salt("bubble"),
    );
    inside.add(Label::new(job(text, BRIGHT)).selectable(true));
}

/// The pictures that went along with a message.
fn sent(ui: &mut Ui, pictures: &[Arc<Picture>]) -> Option<Wish> {
    if pictures.is_empty() {
        return None;
    }
    let size = vec2(ui.available_width(), 62.0);
    let (row, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut wish = None;
    for (i, picture) in pictures.iter().rev().enumerate() {
        let at = row.right_top() + vec2(-58.0 * (i + 1) as f32 + 2.0, 6.0);
        let name = format!("Sent {}: {}", pictures.len() - i, picture.name);
        if attach::thumb(
            ui,
            Rect::from_min_size(at, vec2(56.0, 56.0)),
            picture,
            &name,
        ) {
            wish = Some(Wish::Show(picture.clone()));
        }
    }
    wish
}

fn step(ui: &mut Ui, step: &Step, view: &View) -> Option<Wish> {
    let [what, about] = step.words.as_ref()?;
    // Such as when it was stopped in the middle.
    let failed = step.tool.status == "failed" && !step.refused;
    let about = if failed { "not done" } else { about };
    let wide = ui.available_width();
    let (r, response) = ui.allocate_exact_size(vec2(wide, 20.0), Sense::hover());
    let says = format!("{what} {about}").trim().to_string();
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &says));
    let p = ui.painter().with_clip_rect(ui.clip_rect().intersect(r));
    let (picture, color) = match &step.tool.status[..] {
        _ if step.refused => ("circle-x", GOLD),
        "completed" => ("circle-check", GOOD),
        "failed" => ("circle-x", FAINT),
        _ => ("circle", FAINT),
    };
    icon(&p, r.left_center() + vec2(6.5, 0.0), picture, 13.0, color);
    let at = r.left_center() + vec2(21.0, 0.0);
    let end = look::text(&p, at, Align2::LEFT_CENTER, what, TEXT, 12.0, BRIGHT);
    let x = end.right() + 8.0;
    let one_line = about.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut job = LayoutJob::simple_singleline(one_line, look::font(TEXT, 12.0), SOFT);
    job.wrap = TextWrapping::truncate_at_width((r.right() - x).max(0.0));
    let text = p.layout_job(job);
    let cut = text.elided;
    p.galley(pos2(x, r.center().y - text.size().y / 2.0), text, SOFT);
    if cut {
        response.on_hover_text(about);
    }
    sheet(ui, step.sheet.as_ref()?, view)
}

/// The moments that the agent has looked at, each as a small picture. Pressing one goes there.
fn sheet(ui: &mut Ui, sheet: &Sheet, view: &View) -> Option<Wish> {
    let wide = ui.available_width() - 21.0;
    if sheet.moments.is_empty() {
        let [w, h] = sheet.texture.resolution().map(|n| n as f32);
        let k = (wide / w).min(180.0 / h);
        let (row, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), h * k + 4.0), Sense::hover());
        let r = Rect::from_min_size(row.min + vec2(21.0, 0.0), vec2(w * k, h * k));
        ui.painter()
            .image(sheet.texture.id(), r, look::whole(), Color32::WHITE);
        return None;
    }
    let across = ((wide + 2.0) / (FILM + 2.0)).floor().max(1.0) as usize;
    let rows = sheet.moments.len().div_ceil(across);
    let size = vec2(ui.available_width(), rows as f32 * (FILM + 2.0) + 2.0);
    let (whole, _) = ui.allocate_exact_size(size, Sense::hover());
    // The moment nearest to the one in view.
    let far = |at: f64| view.now.map_or(f64::MAX, |(_, now)| (now - at).abs());
    let here = sheet
        .moments
        .iter()
        .enumerate()
        .filter(|(_, m)| view.now.is_some_and(|n| n.0 == m.0));
    let here = here
        .min_by(|a, b| far(a.1.1).total_cmp(&far(b.1.1)))
        .map(|m| m.0);
    let mut wish = None;
    for (i, (clip, second)) in sheet.moments.iter().enumerate() {
        let at = vec2((i % across) as f32, (i / across) as f32) * (FILM + 2.0);
        let r = Rect::from_min_size(whole.min + vec2(21.0, 0.0) + at, vec2(FILM, FILM));
        let one = vec2(1.0 / sheet.columns as f32, 1.0 / sheet.rows as f32);
        let corner = pos2(
            (i % sheet.columns) as f32 * one.x,
            (i / sheet.columns) as f32 * one.y,
        );
        let name = match clip.is_empty() {
            true => "as drawn".to_string(),
            false => format!("{clip} {second:.2} s"),
        };
        let response = look::press(
            ui,
            r,
            &format!("Moment {}: {name}", i + 1),
            Some(here == Some(i)),
        );
        ui.painter().image(
            sheet.texture.id(),
            r,
            Rect::from_min_size(corner, one),
            Color32::WHITE,
        );
        if here == Some(i) || response.hovered() {
            let edge = Stroke::new(1.5, if here == Some(i) { GOLD } else { SOFT });
            ui.painter().rect_stroke(r, 3.0, edge, StrokeKind::Outside);
        }
        if response.on_hover_text(name).clicked() && !clip.is_empty() {
            wish = Some(Wish::Go((clip.clone(), Some(*second))));
        }
    }
    wish
}

fn question(ui: &mut Ui, i: usize, q: &Question) -> Option<Wish> {
    let wide = ui.available_width();
    let title = ui.painter().layout(
        q.title.clone(),
        look::font(MEDIUM, 12.0),
        BRIGHT,
        wide - 20.0,
    );
    let detail = ui
        .painter()
        .layout(q.detail.clone(), look::font(TEXT, 12.0), SOFT, wide - 36.0);
    let field = if q.detail.is_empty() {
        0.0
    } else {
        detail.size().y.min(160.0) + 18.0
    };
    let size = vec2(wide, 10.0 + title.size().y + 8.0 + field + 24.0 + 10.0);
    let (card, _) = ui.allocate_exact_size(size, Sense::hover());
    let p = ui.painter().clone();
    p.rect(card, 8.0, HEAD, Stroke::new(1.0, EDGE), StrokeKind::Inside);
    let mut y = card.top() + 10.0;
    let head = Rect::from_min_size(pos2(card.left() + 10.0, y), title.size());
    let response = ui.interact(head, ui.scope_id().with("title"), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &q.title));
    p.galley(head.min, title.clone(), BRIGHT);
    y += title.size().y + 8.0;
    if field > 0.0 {
        // All of it can be read before somebody answers.
        let well = Rect::from_min_size(pos2(card.left() + 10.0, y), vec2(wide - 20.0, field - 8.0));
        look::well(&p, well);
        let place = well.shrink2(vec2(8.0, 5.0));
        let mut inside = ui.new_child(UiBuilder::new().max_rect(place).id_salt("detail"));
        inside.shrink_clip_rect(place);
        ScrollArea::vertical()
            .auto_shrink(false)
            .show(&mut inside, |ui| {
                ui.add(Label::new(job(&q.detail, SOFT)).selectable(true));
            });
        y += field;
    }
    let answer = match q.answer {
        Some(allow) => {
            let says = if allow { "Allowed once" } else { "Refused" };
            let at = pos2(card.left() + 10.0, y + 12.0);
            look::text(&p, at, Align2::LEFT_CENTER, says, TEXT, 12.0, FAINT);
            return None;
        }
        None => ["Allow once", "Refuse"],
    };
    let mut x = card.left() + 10.0;
    let mut wish = None;
    for (n, name) in answer.into_iter().enumerate() {
        let wide = look::button_width(&p, name, false);
        let r = Rect::from_min_size(pos2(x, y), vec2(wide, 24.0));
        if look::button(ui, r, None, name, false).clicked() {
            wish = Some(Wish::Answer(i, n == 0));
        }
        x += wide + 6.0;
    }
    wish
}

fn changed(ui: &mut Ui, i: usize, c: &Changed, document: &Document) -> Option<Wish> {
    let wide = ui.available_width();
    let font = look::font(TEXT, 12.0);
    let p = ui.painter().clone();
    let rows: Vec<_> = match c.rows.is_empty() {
        true => vec![[
            String::new(),
            "Something in the files that does not show".into(),
        ]],
        false => c.rows.clone(),
    };
    let long = rows.iter().map(|r| {
        p.layout_no_wrap(r[0].clone(), font.clone(), BRIGHT)
            .size()
            .x
    });
    let column = long.fold(0.0, f32::max).min(110.0) + if c.rows.is_empty() { 0.0 } else { 12.0 };
    let lines: Vec<_> = rows
        .iter()
        .map(|[_, about]| p.layout(about.clone(), font.clone(), SOFT, wide - 20.0 - column))
        .collect();
    let high: f32 = lines.iter().map(|l| l.size().y + 4.0).sum();
    let asks = "The files have changed since. Taking this back takes that back too.";
    let asks =
        (c.state == State::Asks).then(|| p.layout(asks.into(), font.clone(), BRIGHT, wide - 20.0));
    let more = asks.as_ref().map_or(0.0, |t| t.size().y + 8.0);
    let buttons = if c.state == State::Kept { 0.0 } else { 30.0 };
    let size = vec2(wide, 30.0 + high + 6.0 + more + buttons + 4.0);
    let (card, response) = ui.allocate_exact_size(size, Sense::hover());
    let title = match c.state {
        State::Open | State::Asks => "Changed by the agent",
        State::Kept => "Changed by the agent, and kept",
        State::Back => "Taken back",
    };
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, title));
    blue(ui, card, title);
    let mut y = card.top() + 30.0;
    let mut wish = None;
    for ([name, about], line) in rows.iter().zip(lines) {
        let row = Rect::from_min_size(
            pos2(card.left() + 10.0, y),
            vec2(wide - 20.0, line.size().y),
        );
        let left = p.with_clip_rect(p.clip_rect().intersect(row.with_max_x(row.left() + column)));
        let end = look::text(&left, row.min, Align2::LEFT_TOP, name, TEXT, 12.0, BRIGHT);
        p.galley(row.min + vec2(column, 0.0), line, SOFT);
        let says = format!("{name} {about}").trim().to_string();
        // A clip can be gone to. The other rows are only read.
        match ["", "joints", "parts", "face", "moves", "settings"].contains(&&name[..]) {
            true => {
                let response = ui.interact(row, ui.scope_id().with(name), Sense::hover());
                response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &says));
            }
            false => {
                let response = look::press(ui, row, &says, None);
                if response.hovered() {
                    p.hline(end.x_range(), end.bottom() - 1.0, Stroke::new(1.0, SOFT));
                }
                if response.clicked() {
                    wish = Some(Wish::Go((name.clone(), None)));
                }
            }
        }
        y += row.height() + 4.0;
    }
    y += 6.0;
    if let Some(asks) = asks {
        let high = asks.size().y;
        p.galley(pos2(card.left() + 10.0, y), asks, BRIGHT);
        y += high + 8.0;
    }
    let mut x = card.left() + 10.0;
    let mut place = |name: &str| {
        let r = Rect::from_min_size(pos2(x, y), vec2(look::button_width(&p, name, false), 24.0));
        x = r.right() + 6.0;
        r
    };
    match c.state {
        State::Open => {
            if strong(ui, place("Keep"), "Keep") {
                wish = Some(Wish::Keep(i));
            }
            if look::button(ui, place("Take back"), None, "Take back", false).clicked() {
                wish = Some(Wish::TakeBack(i, false));
            }
            let name = if document.looks_back() {
                "Now"
            } else {
                "Before"
            };
            let wide = look::button_width(&p, name, true) - 6.0;
            let r = Rect::from_min_size(pos2(card.right() - 10.0 - wide, y), vec2(wide, 24.0));
            if look::button(ui, r, Some("eye"), name, false).clicked() {
                wish = Some(Wish::Before(i));
            }
        }
        State::Asks => {
            if look::button(
                ui,
                place("Take all of it back"),
                None,
                "Take all of it back",
                false,
            )
            .clicked()
            {
                wish = Some(Wish::TakeBack(i, true));
            }
            if look::button(ui, place("Keep"), None, "Keep", false).clicked() {
                wish = Some(Wish::Keep(i));
            }
        }
        State::Back => {
            if look::button(ui, place("Bring it back"), None, "Bring it back", false).clicked() {
                wish = Some(Wish::BringBack(i));
            }
        }
        State::Kept => {}
    }
    wish
}

/// The one button that is blue: it is about what the agent has changed.
fn strong(ui: &Ui, r: Rect, name: &str) -> bool {
    let response = look::press(ui, r, name, None);
    let p = ui.painter();
    let light = if response.hovered() { 0.14 } else { 0.0 };
    p.rect_filled(r, 6.0, NEWS.lerp_to_gamma(Color32::WHITE, light));
    look::text(
        p,
        r.center(),
        Align2::CENTER_CENTER,
        name,
        BOLD,
        12.0,
        ON_NEWS,
    );
    look::focus(p, &response, r, 6.0);
    response.clicked()
}

fn note(ui: &mut Ui, text: &str, line: Option<&str>, bad: bool) {
    match bad {
        true => {
            let at = ui.cursor().min + vec2(6.5, 9.0);
            icon(ui.painter(), at, "triangle-alert", 13.0, HIT);
            ui.horizontal_top(|ui| {
                ui.add_space(21.0);
                ui.add(Label::new(job(text, BRIGHT)).wrap().selectable(true));
            });
        }
        false => paragraph(ui, text, FAINT),
    }
    let Some(line) = line else { return };
    ui.add_space(6.0);
    let wide = ui.available_width();
    let words = ui
        .painter()
        .layout(line.into(), look::font(TEXT, 12.0), BRIGHT, wide - 50.0);
    let (r, _) = ui.allocate_exact_size(vec2(wide, words.size().y + 12.0), Sense::hover());
    look::well(ui.painter(), r);
    ui.painter().galley(r.min + vec2(8.0, 6.0), words, BRIGHT);
    let copy = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(24.0, 22.0));
    if look::tool(
        ui,
        copy,
        "clipboard-copy",
        &format!("Copy {line}"),
        "",
        None,
    )
    .clicked()
    {
        ui.ctx().copy_text(line.into());
    }
}

fn form(weight: &'static str, color: Color32) -> TextFormat {
    TextFormat {
        font_id: look::font(weight, 12.0),
        color,
        line_height: Some(ROW),
        ..Default::default()
    }
}

fn job(text: &str, color: Color32) -> LayoutJob {
    LayoutJob::single_section(text.into(), form(TEXT, color))
}

/// What the agent says: bold, code, lists and headings, and nothing more. A link shows where it leads.
fn written(text: &str) -> LayoutJob {
    let mut out = LayoutJob::default();
    let mut fenced = false;
    let code = TextFormat {
        background: RAISED,
        ..form(TEXT, BRIGHT)
    };
    for (i, line) in text.trim().lines().enumerate() {
        if i > 0 {
            out.append("\n", 0.0, form(TEXT, BRIGHT));
        }
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced {
            out.append(line, 0.0, code.clone());
            continue;
        }
        let bare = line.trim_start_matches('#');
        let heading = bare.len() < line.len() && bare.starts_with(' ');
        let rest = line.trim_start();
        let point = rest.strip_prefix("- ").or(rest.strip_prefix("* "));
        let line = match point {
            Some(point) => {
                out.append(
                    "•  ",
                    (line.len() - rest.len()) as f32 * 3.0,
                    form(TEXT, SOFT),
                );
                point
            }
            None if heading => bare.trim_start(),
            None => line,
        };
        let usual = form(if heading { BOLD } else { TEXT }, BRIGHT);
        for (n, part) in line.split('`').enumerate() {
            if n % 2 == 1 {
                out.append(part, 0.0, code.clone());
                continue;
            }
            for (n, part) in links(part).split("**").enumerate() {
                let form = if n % 2 == 1 {
                    form(BOLD, BRIGHT)
                } else {
                    usual.clone()
                };
                out.append(part, 0.0, form);
            }
        }
    }
    out
}

/// `[words](place)` as `words (place)`.
fn links(text: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once('[') {
        let link = after
            .split_once("](")
            .and_then(|(words, more)| Some((words, more.split_once(')')?)));
        out.push_str(before);
        match link {
            Some((words, (place, more))) => {
                out.push_str(&format!("{words} ({place})"));
                rest = more;
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_what_the_agent_says_without_its_signs() {
        let job = written(
            "## Done\nThe *arm* is **longer**:\n- at `0.16 s`\n```\nan_u = 1\n```\nSee [this](https://a.b/c), [x] too.",
        );
        assert_eq!(
            job.text,
            "Done\nThe *arm* is longer:\n•  at 0.16 s\n\nan_u = 1\n\nSee this (https://a.b/c), [x] too."
        );
        let bold = job
            .sections
            .iter()
            .find(|s| &job.text[s.byte_range.start.0..s.byte_range.end.0] == "longer");
        assert!(bold.is_some());
    }
}
