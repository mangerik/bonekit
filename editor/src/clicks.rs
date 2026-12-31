//! What a click hits, what is pulled and what is a double click when a computer is slow to paint. The mouse's own events
//! decide that, not the pictures that were painted between them. And what is typed before a command counts for it.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use eframe::egui::{
    Context, Event, Key, Modifiers, Plugin, PointerButton, Pos2, RawInput, Rect, Response, pos2,
};

/// The second of two clicks comes within so many seconds after the first, as egui has it.
const TWICE: f64 = 0.3;

/// What the system itself says about a button of the mouse.
struct Told {
    button: PointerButton,
    pressed: bool,
    /// In pixels of the window.
    at: [f32; 2],
    when: Instant,
}

thread_local! {
    /// What was told since the last picture. The window library hears the mouse and paints on one thread.
    static TOLD: RefCell<Vec<Told>> = const { RefCell::new(vec![]) };
    /// When the last picture was done, so that the mouse was heard again.
    static PAINTED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Where and when a button of the mouse went down or up. Who knows it says so before the window library does.
pub fn tell(button: PointerButton, pressed: bool, at: [f32; 2], when: Instant) {
    let told = Told {
        button,
        pressed,
        at,
        when,
    };
    TOLD.with_borrow_mut(|all| all.push(told));
}

/// Windows says of every button where the mouse was and when. The window library passes on neither: it takes the place
/// where the mouse was seen last, which is the one before the pull if all of the pull fell into one picture.
#[cfg(windows)]
pub fn listen(options: &mut eframe::NativeOptions) {
    use std::time::Duration;
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        MSG, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MBUTTONUP, WM_RBUTTONDOWN,
        WM_RBUTTONUP,
    };
    use winit::platform::windows::EventLoopBuilderExtWindows;

    options.event_loop_builder = Some(Box::new(|builder| {
        builder.with_msg_hook(|message| {
            // SAFETY: the window library hands over the message that it has just taken from Windows.
            let message = unsafe { &*message.cast::<MSG>() };
            let (button, pressed) = match message.message {
                WM_LBUTTONDOWN => (PointerButton::Primary, true),
                WM_LBUTTONUP => (PointerButton::Primary, false),
                WM_RBUTTONDOWN => (PointerButton::Secondary, true),
                WM_RBUTTONUP => (PointerButton::Secondary, false),
                WM_MBUTTONDOWN => (PointerButton::Middle, true),
                WM_MBUTTONUP => (PointerButton::Middle, false),
                _ => return false,
            };
            // Two whole numbers with a sign, because a pull may end left of the window or above it.
            let at = [message.lParam, message.lParam >> 16].map(|n| f32::from(n as i16));
            // SAFETY: it only asks for the time. Both count milliseconds and begin again together.
            let ago = unsafe { GetTickCount() }.wrapping_sub(message.time);
            let ago = Duration::from_millis(ago.into());
            let now = Instant::now();
            tell(button, pressed, at, now.checked_sub(ago).unwrap_or(now));
            false
        });
    }));
}

/// The window has painted, and hears the mouse again.
pub fn painted() {
    PAINTED.set(Some(Instant::now()));
}

/// Whether it was clicked twice. egui itself takes a third click a second after the first for part of the same, where a
/// picture takes that long.
pub fn twice(response: &Response) -> bool {
    let count = response.ctx.with_plugin(|clicks: &mut Clicks| clicks.count);
    response.clicked() && count == Some(2)
}

/// This field has something typed that it only takes when somebody leaves it. It says so in every picture.
pub fn unfinished(ctx: &Context, field: Rect) {
    ctx.with_plugin(|clicks: &mut Clicks| clicks.unfinished = Some(field));
}

/// Whether the window has to stay for another picture before it closes, because something that was typed is not where it
/// belongs yet.
pub fn stays(ctx: &Context) -> bool {
    let stays = ctx.with_plugin(|clicks: &mut Clicks| clicks.typed || !clicks.waits.is_empty());
    stays.unwrap_or_default()
}

/// Whether these keys do something with the whole window. What works on the text of a field does not.
fn commands(key: Key, modifiers: Modifiers) -> bool {
    use Key::{A, ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Backspace, Delete, End, Home, Y, Z};
    let edits = matches!(
        key,
        A | Y | Z | ArrowDown | ArrowLeft | ArrowRight | ArrowUp | Backspace | Delete | End | Home
    );
    modifiers.command && !edits || modifiers.ctrl && key == Key::Tab
}

/// An event, and the seconds between which it happened.
type Dated = (Event, [f64; 2]);

/// egui looks what a click hits once in each picture, at the place where the pointer was last. Whoever clicks and is
/// somewhere else before the next picture would miss, or hit what lies there. So what comes after waits for the picture
/// after. And it does not take a pull that begins or goes on in the picture in which it ends, so letting go waits as well.
/// Of two clicks in one picture it sees one, so the second one waits too.
///
/// A field takes letters when its turn comes in the picture, and that is after the commands for the whole window. So a
/// command and a click that come after letters wait until those are written. And what is typed after a click waits until
/// the click has opened the field for it, or letters would choose tools.
///
/// Esc, Enter and Tab end or leave something, and who has the keyboard then is known only in the picture after. So
/// what is typed or clicked after them waits for that one.
#[derive(Default)]
pub struct Clicks {
    waits: Vec<Dated>,
    /// Where the button went down that is still held since an earlier picture.
    held: Option<Pos2>,
    /// When the picture before began.
    before: f64,
    /// Where the button went down, until it is let go or has left this place.
    down: Option<Pos2>,
    /// Where the last click was, and when at the latest. And the picture that got it.
    last: Option<(Pos2, f64)>,
    got: f64,
    /// How often it was clicked there, one after the other.
    many: u32,
    /// The same in a picture that gets a click, else 0.
    count: u32,
    /// Something is typed in this picture.
    typed: bool,
    /// The field that takes what is typed only when it is left.
    unfinished: Option<Rect>,
}

fn enter(pressed: bool) -> Event {
    Event::Key {
        key: Key::Enter,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

impl Clicks {
    /// What has come since the picture before, with the places and times that the system knows.
    fn dated(&mut self, ctx: &Context, events: Vec<Event>, now: f64) -> Vec<Dated> {
        let mut told = TOLD.take();
        // Without a time from the system: while the window painted it heard nothing, so what came at once after that may
        // have happened at any time of it.
        let heard = PAINTED.get().map(|at| now - at.elapsed().as_secs_f64());
        let waited = heard.is_some_and(|heard| now - heard < heard - self.before);
        let usual = [if waited { self.before } else { now }, now];
        self.before = now;
        let scale = ctx.pixels_per_point();
        let mut out = vec![];
        for mut event in events {
            let mut time = usual;
            if let Event::PointerButton {
                pos,
                button,
                pressed,
                ..
            } = &mut event
                && let Some(i) = told
                    .iter()
                    .position(|t| t.button == *button && t.pressed == *pressed)
                && let Some(told) = told.drain(..=i).next_back()
            {
                time = [now - told.when.elapsed().as_secs_f64(); 2];
                let at = pos2(told.at[0] / scale, told.at[1] / scale);
                if at.distance(*pos) > 0.5 / scale {
                    *pos = at;
                    out.push((Event::PointerMoved(at), time));
                }
            }
            out.push((event, time));
        }
        out
    }

    /// Counts the clicks of one picture by their times, and lets egui find the same in its fields for text.
    fn count(&mut self, ctx: &Context, events: &[Dated], near: f32, now: f64) {
        self.count = 0;
        let mut follows = None;
        for (event, time) in events {
            match event {
                Event::PointerMoved(at) => {
                    self.down = self.down.filter(|d| at.distance(*d) <= near)
                }
                Event::PointerButton {
                    pos,
                    button,
                    pressed,
                    ..
                } => {
                    let last = self.last.as_ref();
                    let again = last.is_some_and(|(at, when)| {
                        at.distance(*pos) < near && time[0] - when < TWICE
                    });
                    follows = Some(again);
                    let click = self.down.take().is_some() && !pressed;
                    if *pressed {
                        self.down = (*button == PointerButton::Primary).then_some(*pos);
                    } else if click {
                        self.many = if again { (self.many + 1).min(3) } else { 1 };
                        self.count = self.many;
                        self.last = Some((*pos, time[1]));
                    }
                }
                _ => {}
            }
        }
        if let Some(again) = follows {
            // egui counts from picture to picture.
            let long = if again {
                (now - self.got).max(TWICE) + 0.001
            } else {
                0.0
            };
            ctx.options_mut(|o| o.input_options.max_double_click_delay = long);
        }
        if self.count > 0 {
            self.got = now;
        }
    }
}

impl Plugin for Clicks {
    fn debug_name(&self) -> &'static str {
        "clicks"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        // As egui itself goes on when nobody says what time it is.
        let next = ctx.input(|i| i.time) + f64::from(input.predicted_dt);
        let now = input.time.unwrap_or(next);
        let mut events = std::mem::take(&mut self.waits);
        let new = std::mem::take(&mut input.events);
        events.append(&mut self.dated(ctx, new, now));
        let mut from = None;
        let mut pulled = false;
        let mut let_go = false;
        // Letters, and with `self.typed` also what changes them, such as a step back.
        let mut typed = false;
        self.typed = false;
        // Esc, Enter or Tab, and whether it is still down.
        let mut left: Option<(Key, bool)> = None;
        // Those few points still count as the same place.
        let near = ctx.options(|o| o.input_options.max_click_dist);
        let away = events.iter().position(|(event, _)| match event {
            Event::PointerMoved(at) => {
                pulled |= self.held.is_some_and(|held| at.distance(held) > near);
                from.is_some_and(|f| at.distance(f) > near)
            }
            Event::PointerButton { pos, pressed, .. } => {
                let again = let_go && *pressed;
                let_go |= !pressed;
                let after = left.is_some() && *pressed;
                self.typed
                    || after
                    || pulled
                    || again
                    || pos.distance(*from.get_or_insert(*pos)) > near
            }
            Event::AccessKitActionRequest(_) => self.typed || left.is_some(),
            Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => {
                // egui takes the keyboard from a field for these two before the field has its turn.
                let whole = commands(*key, *modifiers) || matches!(key, Key::Escape | Key::Tab);
                let command = whole || modifiers.command || modifiers.ctrl;
                // A key that is held down says so again and again. That would pile up.
                let after = left.is_some_and(|left| left != (*key, true));
                let waits = after || let_go || typed && command || self.typed && whole;
                if matches!(key, Key::Escape | Key::Enter | Key::Tab) {
                    left = Some((*key, true));
                }
                typed |= !command;
                self.typed |= !whole;
                waits
            }
            Event::Key { key, .. } => {
                left = left.map(|(k, down)| (k, down && k != *key));
                false
            }
            Event::Text(_) | Event::Ime(_) | Event::Paste(_) | Event::Cut => {
                (typed, self.typed) = (true, true);
                let_go || left.is_some()
            }
            // Whether Enter sends or begins a line is asked of the whole picture.
            Event::ModifiersChanged(_) => left.is_some(),
            _ => false,
        });
        if let Some(away) = away {
            self.waits = events.split_off(away);
            ctx.request_repaint();
        }
        // Enter leaves the field, and what leaves it comes after that.
        if let Some(field) = self.unfinished.take() {
            let away = events.iter().position(|(event, _)| match event {
                Event::PointerButton { pos, pressed, .. } => *pressed && !field.contains(*pos),
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => commands(*key, *modifiers),
                _ => false,
            });
            if away.is_some() || input.viewport().close_requested() {
                self.waits
                    .splice(0..0, events.split_off(away.unwrap_or(events.len())));
                events.extend([true, false].map(|pressed| (enter(pressed), [now; 2])));
                self.typed = true;
                ctx.request_repaint();
            }
        }
        for (event, _) in &events {
            if let Event::PointerButton { pos, pressed, .. } = event {
                self.held = pressed.then_some(*pos);
            }
        }
        self.count(ctx, &events, near, now);
        input.events = events.into_iter().map(|(event, _)| event).collect();
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use eframe::egui::{Modifiers, Rect, Sense, Vec2, vec2};

    use super::*;

    const HERE: Pos2 = pos2(50.0, 40.0);

    /// A window with one thing in it that is pulled and clicked, on a computer that needs `each` seconds for a picture.
    struct Slow {
        ctx: Context,
        now: f64,
        each: f64,
        /// Whether the system says where and when, as Windows does.
        tells: bool,
        pulled: Vec2,
        clicks: usize,
        doubles: usize,
    }

    impl Slow {
        fn new(each: f64, tells: bool) -> Slow {
            let ctx = Context::default();
            ctx.options_mut(|o| o.input_options.max_click_duration = f64::INFINITY);
            ctx.add_plugin(Clicks::default());
            let mut new = Slow {
                ctx,
                now: 10.0,
                each,
                tells,
                pulled: Vec2::ZERO,
                clicks: 0,
                doubles: 0,
            };
            new.picture(vec![Event::PointerMoved(HERE)]);
            new.picture(vec![]);
            new
        }

        fn picture(&mut self, events: Vec<Event>) {
            self.now += self.each;
            let input = RawInput {
                time: Some(self.now),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                events,
                ..RawInput::default()
            };
            let (mut pulled, mut clicked, mut double) = (Vec2::ZERO, false, false);
            let mut out = self.ctx.clone().run_ui(input, |ui| {
                let all = ui.max_rect();
                let response = ui.interact(all, ui.scope_id().with("it"), Sense::click_and_drag());
                pulled = response.drag_delta();
                (clicked, double) = (response.clicked(), twice(&response));
            });
            out.textures_delta.clear();
            self.pulled += pulled;
            self.clicks += usize::from(clicked);
            self.doubles += usize::from(double);
        }

        /// The buttons go down and up at these seconds and places, and pictures go on being painted. The window library
        /// has seen the mouse only where it was at first.
        fn hand(&mut self, does: &[(f64, bool, Pos2)]) {
            let begin = self.now;
            let mut left = does.iter().peekable();
            while left.peek().is_some() {
                let mut events = vec![];
                // What happens while this picture is painted is heard after it.
                let next = self.now + self.each;
                while let Some((at, pressed, pos)) =
                    left.next_if(|(at, ..)| begin + at <= next).copied()
                {
                    if self.tells {
                        let ago = Duration::from_secs_f64((next - begin - at).max(0.0));
                        let place = [pos.x, pos.y];
                        let when = Instant::now().checked_sub(ago).unwrap();
                        tell(PointerButton::Primary, pressed, place, when);
                    }
                    events.push(Event::PointerButton {
                        pos: if self.tells { HERE } else { pos },
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                }
                painted();
                self.picture(events);
            }
            for _ in 0..6 {
                painted();
                self.picture(vec![]);
            }
        }

        fn click(&mut self, at: &[f64]) {
            let does = at
                .iter()
                .flat_map(|at| [(*at, true, HERE), (at + 0.06, false, HERE)]);
            self.hand(&does.collect::<Vec<_>>());
        }
    }

    const PICTURES: [f64; 5] = [0.016, 0.09, 0.4, 0.9, 1.9];

    #[test]
    fn a_pull_within_one_picture_counts() {
        for each in PICTURES {
            let mut window = Slow::new(each, true);
            window.hand(&[(0.05, true, HERE), (0.3, false, HERE + vec2(40.0, -24.0))]);
            assert_eq!(window.pulled, vec2(40.0, -24.0), "{each} s");
            assert_eq!(window.clicks, 0, "{each} s");
        }
    }

    #[test]
    fn two_quick_clicks_are_a_double_click_however_long_a_picture_takes() {
        for each in PICTURES {
            for tells in [true, false] {
                for begin in [0.01, 0.3, 0.7, 1.2, 1.8] {
                    let mut window = Slow::new(each, tells);
                    window.click(&[begin, begin + 0.15]);
                    let counted = (window.clicks, window.doubles);
                    assert_eq!(counted, (2, 1), "{each} s, from {begin}, told: {tells}");
                }
            }
        }
    }

    #[test]
    fn two_slow_clicks_are_none() {
        for each in PICTURES {
            let mut window = Slow::new(each, true);
            window.click(&[0.05, 0.95]);
            assert_eq!((window.clicks, window.doubles), (2, 0), "{each} s");
        }
        // Where nobody says when, that is known as far as the pictures are quick.
        let mut window = Slow::new(0.016, false);
        window.click(&[0.05, 0.5]);
        assert_eq!((window.clicks, window.doubles), (2, 0));
    }

    /// egui would take all three for one.
    #[test]
    fn a_click_a_second_before_takes_nothing_from_a_double_click() {
        for each in PICTURES {
            let mut window = Slow::new(each, true);
            window.click(&[0.05, 1.05, 1.2]);
            assert_eq!((window.clicks, window.doubles), (3, 1), "{each} s");
        }
    }
}
