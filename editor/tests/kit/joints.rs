//! Whether the points of Joints lie on the drawing. Two dots in a colour that nobody uses are drawn into it, and where
//! they are in the picture of the window says where every other place of the drawing is, whatever the editor thinks.

use std::path::Path;

use bonekit_play::Character;
use eframe::egui::{Modifiers, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable;

use super::Window;

/// The stage of a window of the usual size. Beside it stand small pictures of the same drawing.
pub const STAGE: Rect = Rect {
    min: pos2(250.0, 80.0),
    max: pos2(1085.0, 618.0),
};

/// Where the two dots are in the drawing.
#[derive(Clone, Copy, Debug)]
pub struct Dots([[f64; 2]; 2]);

/// Every joint by its name, in the units of the drawing, as the compiler has read them.
pub fn joints(files: &[String; 2]) -> Vec<(String, [f64; 2])> {
    let built = bonekit_core::compile_text("one", &files[0], &files[1]);
    let built = built.unwrap_or_else(|_| panic!("it does not build:\n{}", files[0]));
    let c = Character::read(&built.bytes).unwrap();
    let ui = files[0].contains("kind = \"ui\"");
    let bones = c.file.head.bones.iter().zip(&c.joints);
    // The root of a UI component is made by the compiler, in the middle of its box.
    let bones = bones.filter(|(b, _)| !(ui && b.name == "root"));
    let [x, y] = built.origin;
    bones
        .map(|(b, at)| (b.name.clone(), [at.x + x, at.y + y]))
        .collect()
}

/// `character.toml` and the drawing with the two dots, the upper one farther to the left. They are left of everything,
/// because what the window says of a joint stands at its right.
pub fn dotted(files: [String; 2]) -> ([String; 2], Dots) {
    let ui = files[0].contains("kind = \"ui\"");
    let (dots, r) = if ui {
        let line = files[0].lines().find(|l| l.starts_with("box = ")).unwrap();
        let numbers = line.split(['[', ']']).nth(1).unwrap().split(',');
        let numbers: Vec<f64> = numbers.map(|n| n.trim().parse().unwrap()).collect();
        let [x, y, w, h] = numbers[..] else { panic!() };
        ([[x - 0.2 * w, y], [x - 0.1 * w, y + h]], 0.05 * w.min(h))
    } else {
        let all = joints(&files);
        let least = |i: usize| all.iter().map(|j| j.1[i]).fold(f64::INFINITY, f64::min);
        let most = |i: usize| all.iter().map(|j| j.1[i]).fold(-f64::INFINITY, f64::max);
        let r = 0.03 * (most(1) - least(1));
        let left = least(0) - 4.0 * r;
        ([[left - 5.0 * r, least(1)], [left, most(1)]], r)
    };
    let [mut data, mut drawing] = files;
    let begins = data.find("\n[parts]").expect("parts") + 1;
    let ends = data[begins..]
        .find("\n[")
        .map_or(data.len(), |n| begins + n + 1);
    let bone = if ui { "" } else { "bone = \"root\"" };
    data.insert_str(ends, &format!("dot_a = {{{bone}}}\ndot_b = {{{bone}}}\n\n"));
    let end = drawing.rfind("</svg>").unwrap();
    let dot = |id, [x, y]: [f64; 2]| {
        format!(
            "<g id=\"dot_{id}\"><circle cx=\"{x}\" cy=\"{y}\" r=\"{r}\" fill=\"#FF00FF\"/></g>\n"
        )
    };
    drawing.insert_str(end, &(dot("a", dots[0]) + &dot("b", dots[1])));
    ([data, drawing], Dots(dots))
}

/// From the drawing to the window, as it is painted.
#[derive(Clone, Copy)]
pub struct Painted {
    dots: Dots,
    seen: [Pos2; 2],
}

impl Painted {
    pub fn of(window: &mut Window, dots: Dots) -> Painted {
        let picture = window.harness.render().unwrap();
        // The picture has more pixels than the window has points when it is painted sharper.
        let zoom = window.harness.ctx.pixels_per_point();
        let (across, down) = (STAGE.x_range() * zoom, STAGE.y_range() * zoom);
        let places = (down.min as u32..down.max as u32)
            .flat_map(|y| (across.min as u32..across.max as u32).map(move |x| (x, y)));
        let found: Vec<Pos2> = places
            .filter(|(x, y)| {
                let p = picture.get_pixel(*x, *y);
                p[0] > 230 && p[1] < 50 && p[2] > 230
            })
            .map(|(x, y)| pos2(x as f32 + 0.5, y as f32 + 0.5) / zoom)
            .collect();
        let heights = found.iter().map(|p| p.y);
        let (top, end) = heights.fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(y), b.max(y)));
        assert!(end - top > 60.0, "the dots are not in the picture");
        let seen = [true, false].map(|upper| {
            let own = found.iter().filter(|p| (p.y < (top + end) / 2.0) == upper);
            let own: Vec<Pos2> = own.copied().collect();
            assert!(own.len() > 12, "a dot is not in the picture");
            (own.iter().fold(Vec2::ZERO, |sum, p| sum + p.to_vec2()) / own.len() as f32).to_pos2()
        });
        Painted { dots, seen }
    }

    /// Across it is negative for one that was drawn facing left, which stands in a mirror here.
    pub fn scale(&self) -> Vec2 {
        let Dots([a, b]) = self.dots;
        let down = (self.seen[1].y - self.seen[0].y) / (b[1] - a[1]) as f32;
        vec2(down * (self.seen[1].x - self.seen[0].x).signum(), down)
    }

    pub fn at(&self, p: [f64; 2]) -> Pos2 {
        let Dots([a, _]) = self.dots;
        self.seen[0] + vec2((p[0] - a[0]) as f32, (p[1] - a[1]) as f32) * self.scale()
    }
}

/// The lines that differ, as they are now.
fn new_lines<'t>(old: &str, new: &'t str) -> Vec<&'t str> {
    assert_eq!(old.lines().count(), new.lines().count());
    let lines = old.lines().zip(new.lines());
    lines.filter(|(a, b)| a != b).map(|l| l.1).collect()
}

/// Every joint has a point, and it lies where the drawing has that place.
#[track_caller]
pub fn lie_on_the_drawing(window: &mut Window, name: &str, dots: Dots) {
    let all = joints(&files(window));
    assert!(!all.is_empty(), "{name}");
    let painted = whole_in_view(window, &all, dots);
    let whole = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0));
    let mut wrong = vec![];
    for (joint, at) in all {
        let wanted = painted.at(at);
        match window.harness.state().spot(&joint, whole) {
            None => wrong.push(format!("{joint} has no point")),
            Some(spot) if spot.distance(wanted) > 2.5 => {
                wrong.push(format!(
                    "{joint} is at {spot}, and in the drawing at {wanted}"
                ));
            }
            Some(spot) if !STAGE.contains(spot) => {
                wrong.push(format!("{joint} is out of view, at {spot}"));
            }
            _ => {}
        }
    }
    assert!(wrong.is_empty(), "{name}: {}", wrong.join("; "));
}

/// A joint may lie beside the drawing, as the one round which the button leans, far below it. One step out shows it.
fn whole_in_view(window: &mut Window, all: &[(String, [f64; 2])], dots: Dots) -> Painted {
    let mut painted = Painted::of(window, dots);
    if !all.iter().all(|j| STAGE.contains(painted.at(j.1))) {
        window.press("Smaller");
        painted = Painted::of(window, dots);
    }
    painted
}

pub fn files(window: &Window) -> [String; 2] {
    let document = window.harness.state().document().unwrap();
    [document.text.clone(), document.drawing.clone()]
}

/// Takes a joint in the list, where others may lie on it.
pub fn choose(window: &mut Window, joint: &str) {
    let below = |window: &Window| {
        let all = window.harness.query_all_by_label(joint);
        all.map(|n| n.rect()).find(|r| r.top() > STAGE.bottom())
    };
    assert!(below(window).is_some(), "{joint} is not in the list");
    let row = || window.harness.query_all_by_label(joint);
    let row = row().find(|n| n.rect().top() > STAGE.bottom()).unwrap();
    row.scroll_to_me();
    window.run(12);
    let at = below(window).unwrap().center();
    window.harness.hover_at(at);
    window.harness.drag_at(at);
    window.run(1);
    window.harness.drop_at(at);
    window.run(2);
}

/// Drags one joint by so many units of the drawing. Only its numbers change, and it lies where it was let go.
#[track_caller]
pub fn drag(window: &mut Window, name: &str, joint: &str, by: [f64; 2], painted: &Painted) {
    let find = |files: &[String; 2]| joints(files).into_iter().find(|j| j.0 == joint).unwrap().1;
    let old = files(window);
    let start = find(&old);
    let (from, way) = (
        painted.at(start),
        vec2(by[0] as f32, by[1] as f32) * painted.scale(),
    );
    window.pull(from, way);
    // The drawing stays under the hand.
    let held = Painted::of(window, painted.dots);
    assert!(held.at(start).distance(from) < 1.5, "{name} {joint}");
    window.release(from + way);
    let new = files(window);
    let lines = new_lines(&old[0], &new[0]);
    let together = ["root", "chest", "ribs"].contains(&joint);
    assert!(
        old[1] == new[1] && (lines.len() == 1 || together && lines.len() == 2),
        "{name} {joint}: {lines:?}"
    );
    let is = |line: &&str| {
        let first = line.split(" = ").next().unwrap();
        first == joint || together && ["origin", "chest", "ribs"].contains(&first)
    };
    assert!(lines.iter().all(is), "{name} {joint}: {lines:?}");
    // It goes in whole units, and the pointer in pixels.
    let now = find(&new);
    let near =
        |i: usize| (now[i] - start[i] - by[i]).abs() < 1.0 + 1.0 / f64::from(painted.scale().y);
    assert!(near(0) && near(1), "{name} {joint}: {start:?} to {now:?}");
}

/// Drags two joints and takes them back, then a third one, which is saved and opened again. That every point can be moved
/// in the text is tested in src/joints.rs, which takes no time.
pub fn go_by_hand(mut window: Window, folder: &Path, name: &str, dots: Dots) {
    let text = window.text();
    let all = joints(&files(&window));
    let painted = whole_in_view(&mut window, &all, dots);
    let far = 24.0 / f64::from(painted.scale().y);
    let by = [far.round(), -(far / 2.0).round()];
    for (joint, _) in [&all[0], &all[all.len() / 2]] {
        choose(&mut window, joint);
        drag(&mut window, name, joint, by, &painted);
        window.command(Modifiers::COMMAND, eframe::egui::Key::Z);
        assert_eq!(window.text(), text, "{name} {joint} goes back");
    }
    let joint = &all.last().unwrap().0;
    choose(&mut window, joint);
    drag(&mut window, name, joint, by, &painted);
    lie_on_the_drawing(&mut window, name, dots);
    let new = files(&window);
    window.command(Modifiers::COMMAND, eframe::egui::Key::S);
    drop(window);
    let disk =
        ["character.toml", "drawing.svg"].map(|f| std::fs::read_to_string(folder.join(f)).unwrap());
    assert_eq!(disk, new, "{name}");
    let mut window = Window::open(Some(folder.into()));
    window.press("Joints");
    assert_eq!(files(&window), new, "{name}");
    lie_on_the_drawing(&mut window, name, dots);
}
