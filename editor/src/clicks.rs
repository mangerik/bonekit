//! What a click hits when a computer is slow to paint.

use eframe::egui::{Context, Event, Plugin, RawInput};

/// egui looks what a click hits once in each picture, at the place where the pointer was last. Whoever clicks and is
/// somewhere else before the next picture would miss, or hit what lies there. So what comes after waits for the picture
/// after.
#[derive(Default)]
pub struct Clicks {
    waits: Vec<Event>,
}

impl Plugin for Clicks {
    fn debug_name(&self) -> &'static str {
        "clicks"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let mut events = std::mem::take(&mut self.waits);
        events.append(&mut input.events);
        let mut from = None;
        // Those few points still count as the same place.
        let near = ctx.options(|o| o.input_options.max_click_dist);
        let away = events.iter().position(|event| match event {
            Event::PointerMoved(at) => from.is_some_and(|f| at.distance(f) > near),
            Event::PointerButton { pos, .. } => pos.distance(*from.get_or_insert(*pos)) > near,
            _ => false,
        });
        if let Some(away) = away {
            self.waits = events.split_off(away);
            ctx.request_repaint();
        }
        input.events = events;
    }
}
