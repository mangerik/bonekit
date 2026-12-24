//! The page of Bonekit AI in the settings. It is there only when `bonekit-ai` knows a gateway.

use super::*;

/// The code of a sign-in is compared with another one, letter by letter.
const CODE: f32 = 22.0;

pub fn page(c: &mut Column, now: &Now) -> Option<Wish> {
    let page = now.chat.account_page(c.ui.ctx());
    let mut act = None;
    // Without an account there is one group, and it takes the whole width.
    c.split(if page.signed_in { 2 } else { 1 });
    c.group("Account");
    for row in &page.rows {
        let wide: Vec<f32> = row.buttons.iter().map(|(n, _)| c.wide_of(n)).collect();
        let all = wide.iter().sum::<f32>() + 6.0 * wide.len().saturating_sub(1) as f32;
        let mut r = c.row(&row.title, &row.says, MUTED, all);
        for ((name, what), wide) in row.buttons.iter().zip(wide) {
            let place = r.with_max_x(r.left() + wide);
            r.min.x = place.right() + 6.0;
            let weight = match what {
                Act::SignIn | Act::Read => Weight::Solid,
                Act::SignOut => Weight::Quiet,
                _ => Weight::Ghost,
            };
            if page.busy && *what == Act::SignOut {
                spinner(c.ui, place.center());
            } else if c.button(place, name, name, weight) {
                act = Some(what.clone());
            }
        }
    }
    if let Some([code, address]) = &page.code {
        let r = c.next(CODE + 28.0);
        let at = r.left_center() + vec2(PAD, 0.0);
        let p = c.ui.painter();
        look::text(p, at, Align2::LEFT_CENTER, code, BOLD, CODE, BRIGHT);
        c.heard(r, code);
        c.command(address);
    }
    c.ends();
    if page.signed_in {
        c.group("Credits");
        for [name, value] in &page.credits {
            c.line(name, value);
        }
        if let Some(address) = &page.buy {
            let name = "Buy credits";
            let about = "On the page of your account, in your browser";
            let r = c.row("More credits", about, MUTED, c.wide_of(name));
            if c.button(r, name, name, Weight::Ghost) {
                act = Some(Act::Buy);
            }
            c.command(address);
        }
        c.ends();
        c.group("Models");
        for [name, says] in &page.models {
            c.row(name, says, MUTED, 0.0);
        }
        c.ends();
        c.side(1);
        act = usage(c, &page).or(act);
    }
    act.map(Wish::Service)
}

fn usage(c: &mut Column, page: &Account) -> Option<Act> {
    let mut act = None;
    c.group("Usage");
    if let Some([title, says]) = &page.trouble {
        let r = c.row(title, says, MUTED, c.wide_of("Try again"));
        if c.button(r, "Try again", "Ask for the usage again", Weight::Ghost) {
            act = Some(Act::Again);
        }
    }
    for [model, about, cost] in page.runs.iter().flatten() {
        c.valued(model, about, cost);
    }
    match &page.runs {
        None if page.trouble.is_none() => {
            let r = c.row("Past runs", "Being asked for", MUTED, 28.0);
            spinner(c.ui, r.center());
        }
        Some(all) if all.is_empty() => {
            let about = "Each run stands here afterwards, with what it has cost";
            c.row("None yet", about, MUTED, 0.0);
        }
        _ => {}
    }
    if page.more {
        let name = "Show more";
        let r = c.row("Earlier runs", "The list goes on", MUTED, c.wide_of(name));
        if c.button(r, name, name, Weight::Ghost) {
            act = Some(Act::More);
        }
    }
    c.ends();
    act
}
