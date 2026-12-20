//! A film of the real window while the stand-in for an agent works, picture by picture, without a screen.

mod kit;

use std::io::Write;
use std::path::PathBuf;
#[allow(clippy::disallowed_types, reason = "ffmpeg has no window")]
use std::process::{Command, Stdio};

use eframe::egui::{Event, Key, pos2, vec2};
use egui_kittest::kittest::Queryable;
use kit::{Window, programs};

/// BONEKIT_FILM is the film to make, with ffmpeg and without losing anything. BONEKIT_FILM_STEPS is a folder with the
/// states of a character, `0/<name>` and so on, and `plan.txt`: a second and what the stand-in does then, line by line.
/// BONEKIT_FILM_TINTS gives every pointer a colour of its own, BONEKIT_FILM_RATE is 60 or another number of pictures.
#[test]
#[ignore = "only paints, and needs ffmpeg"]
#[allow(clippy::disallowed_types, reason = "ffmpeg has no window")]
fn films_the_agent_at_work() {
    let given = |name: &str| std::env::var(format!("BONEKIT_FILM{name}")).ok();
    let film = given("").expect("the film to make");
    let steps = PathBuf::from(given("_STEPS").expect("the steps"));
    let rate: u32 = given("_RATE").map_or(60, |r| r.parse().unwrap());
    let plan = std::fs::read_to_string(steps.join("plan.txt")).unwrap();
    let mut plan: Vec<(f64, &str)> = plan
        .lines()
        .filter_map(|l| l.split_once(' '))
        .map(|(t, what)| (t.parse().unwrap(), what))
        .collect();
    plan.reverse();
    let home = std::env::temp_dir().join(format!("bonekit-film-{}", std::process::id()));
    let first = std::fs::read_dir(steps.join("0")).unwrap().next().unwrap();
    let name = first.unwrap().file_name();
    let folder = home.join(&name);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::create_dir_all(home.join("go")).unwrap();
    for file in ["character.toml", "drawing.svg"] {
        std::fs::copy(steps.join("0").join(&name).join(file), folder.join(file)).unwrap();
    }

    let size = vec2(1600.0, 1000.0);
    let mut window = Window::sized(Some(folder.clone()), size, 2.0);
    let agents = programs(&folder, &["claude-agent-acp", "bonekit"]);
    window.harness.state_mut().look_for_agents_in(agents);
    if given("_TINTS").is_some() {
        window.harness.state_mut().tint_pointers();
    }
    window.run(3);
    let field = window.harness.get_by_label("Say what should change");
    field.click();
    window.run(2);
    let words = "Grow a stout mushroom knight with a wooden spoon";
    window.harness.event(Event::Text(words.into()));
    window.run(2);
    window.key(Key::Enter);
    window.harness.get_by_label("Go on").click();
    window.run(1);
    // The hand of the person rests in the chat.
    window.harness.hover_at(pos2(1450.0, 700.0));

    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            "3200x2000",
        ])
        .args([
            "-r",
            &rate.to_string(),
            "-i",
            "-",
            "-c:v",
            "libx264rgb",
            "-qp",
            "0",
        ])
        .args(["-preset", "ultrafast", "-threads", "4", &film])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut into = ffmpeg.stdin.take().unwrap();
    let (mut frame, mut done) = (0, 0);
    let mut times = vec![];
    loop {
        let now = f64::from(frame) / f64::from(rate);
        while plan.last().is_some_and(|p| p.0 <= now) {
            let (_, what) = plan.pop().unwrap();
            done += 1;
            let what = match what.split_once(' ') {
                Some(("write", n)) => format!("write {}", steps.join(n).join(&name).display()),
                _ => what.to_string(),
            };
            std::fs::write(home.join(format!("go/{done}")), what + "\n").unwrap();
        }
        // The last line says when the film ends.
        if plan.is_empty() {
            break;
        }
        let start = std::time::Instant::now();
        window.run(1);
        times.push((
            start.elapsed().as_secs_f64() * 1000.0,
            window.harness.state().agent_shows(),
        ));
        into.write_all(&window.harness.render().unwrap()).unwrap();
        frame += 1;
    }
    drop(into);
    for shows in [false, true] {
        let mut own: Vec<f64> = times.iter().filter(|t| t.1 == shows).map(|t| t.0).collect();
        own.sort_by(f64::total_cmp);
        let part = |k: f64| own[((own.len() - 1) as f64 * k) as usize];
        let (middle, most, worst) = (part(0.5), part(0.99), part(1.0));
        println!(
            "shows {shows}: {middle:.1} ms a picture, 99 of 100 below {most:.1}, at most {worst:.1}"
        );
    }
    assert!(ffmpeg.wait().unwrap().success());
    let _ = std::fs::remove_dir_all(home);
}
