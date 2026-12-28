//! What a click hits when a computer is slow to paint.

use eframe::egui::{Context, Event, Plugin, Pos2, RawInput};

/// egui looks what a click hits once in each picture, at the place where the pointer was last. Whoever clicks and is
/// somewhere else before the next picture would miss, or hit what lies there. So what comes after waits for the picture
/// after. And it does not take a pull that begins or goes on in the picture in which it ends, so letting go waits as well.
#[derive(Default)]
pub struct Clicks {
    waits: Vec<Event>,
    /// Where the button went down that is still held since an earlier picture.
    held: Option<Pos2>,
}

impl Plugin for Clicks {
    fn debug_name(&self) -> &'static str {
        "clicks"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let mut events = std::mem::take(&mut self.waits);
        events.append(&mut input.events);
        let mut from = None;
        let mut pulled = false;
        // Those few points still count as the same place.
        let near = ctx.options(|o| o.input_options.max_click_dist);
        let away = events.iter().position(|event| match event {
            Event::PointerMoved(at) => {
                pulled |= self.held.is_some_and(|held| at.distance(held) > near);
                from.is_some_and(|f| at.distance(f) > near)
            }
            Event::PointerButton { pos, .. } => {
                pulled || pos.distance(*from.get_or_insert(*pos)) > near
            }
            _ => false,
        });
        if let Some(away) = away {
            self.waits = events.split_off(away);
            ctx.request_repaint();
        }
        for event in &events {
            if let Event::PointerButton { pos, pressed, .. } = event {
                self.held = pressed.then_some(*pos);
            }
        }
        input.events = events;
    }
}
