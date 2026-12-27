//! Puts a drawing into a web page: a folder with everything that the page needs, and a small server of its own on this
//! computer, because a page that is opened from the disk may not load WebAssembly.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

// The rest of the editor stays away from the network, see clippy.toml. This speaks only with this computer.
#[allow(clippy::disallowed_types)]
use std::net::{Ipv4Addr, TcpListener, TcpStream};

use bonekit_play::Character;
use eframe::egui::text::{LayoutJob, TextFormat};
use eframe::egui::{self, Align2, Key, Modifiers, Rect, Ui, pos2, vec2};

use crate::acp;
use crate::app;
use crate::look::{self, BOLD, BRIGHT, SIZE, SOFT, TEXT, Weight};
use crate::start;
use crate::thing;

/// The folder beside the two files of the character.
const FOLDER: &str = "web";
const NOTICES: &str = include_str!("../../crates/web/NOTICES.txt");
/// bonekit.js and bonekit.wasm as tools/build-player.sh makes them. build.rs says where they are, and an editor that was
/// built without them says so when they are asked for.
#[cfg(bonekit_player)]
const PLAYER: Option<[&[u8]; 2]> = Some([
    include_bytes!(concat!(env!("BONEKIT_PLAYER"), "/bonekit.js")),
    include_bytes!(concat!(env!("BONEKIT_PLAYER"), "/bonekit.wasm")),
]);
#[cfg(not(bonekit_player))]
const PLAYER: Option<[&[u8]; 2]> = None;

/// The two lines that a page needs once, for its head.
const HEAD: &str = "<link rel=\"stylesheet\" href=\"drawn.css\">\n<script type=\"module\" src=\"bonekit.js\"></script>";

/// A name that fits into an address and into HTML as it is.
fn plain(name: &str) -> String {
    let fits = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
    let name = name.chars().map(|c| if fits(c) { c } else { '-' });
    let name: String = name.collect();
    match name.is_empty() {
        true => "drawing".into(),
        false => name,
    }
}

/// `line` with this file in the place of its own.
fn with_file(line: &str, name: &str) -> Option<String> {
    let from = line.find(".bonekit\"")?;
    let begin = line[..from].rfind("src=\"")? + 5;
    Some(format!("{}{name}{}", &line[..begin], &line[from..]))
}

/// The HTML of the real control that this drawing is for, by what its file has.
fn html(name: &str, c: &Character) -> String {
    let says = thing::said(name);
    let file = format!("src=\"{name}.bonekit\"");
    let own = c.clips.iter().filter(|clip| clip.name != "idle");
    let Some([_, _, w, h]) = c.file.head.fitted else {
        // A mascot stands by itself, and a button of the page plays each of its clips.
        let mut out =
            format!("<bonekit-view label=\"{says}\" {file} style=\"width: 240px\"></bonekit-view>");
        for clip in own {
            let clip = &clip.name;
            out += &format!(
                "\n<button type=\"button\" onclick=\"document.querySelector('bonekit-view').play('{clip}')\">{}</button>",
                thing::said(clip)
            );
        }
        return out;
    };
    let view = |more: &str| {
        format!("<bonekit-view {more}{file} onerror=\"this.remove()\"></bonekit-view>")
    };
    if c.state("on").is_some() {
        return format!(
            "<label class=\"drawn\"><input type=\"checkbox\" name=\"{name}\">{} {says}</label>",
            view("")
        );
    }
    if let Some((_, pulled)) = thing::slides(c) {
        let more = format!("for=\"{name}\" style=\"aspect-ratio: {w} / {h}\" ");
        return match pulled {
            true => format!(
                "<label class=\"drawn\"><input type=\"range\" id=\"{name}\" name=\"{name}\" value=\"40\" aria-label=\"{says}\">{}</label>",
                view(&more)
            ),
            false => format!(
                "<label class=\"drawn\"><progress id=\"{name}\" max=\"100\" value=\"40\"></progress>{} {says}</label>",
                view(&more)
            ),
        };
    }
    let turns = thing::turns(c);
    let button = ["hover", "press", "focus"]
        .iter()
        .any(|s| c.state(s).is_some());
    // Nobody presses a loader, even if it answers a click.
    if !button && (c.state("done").is_some() || c.clip("done").is_some()) {
        return format!(
            "<label class=\"drawn\"><progress></progress>{} {says}</label>",
            view("label=\"\" ")
        );
    }
    if button || turns.is_some() || thing::answers(c, "click") {
        let turns = turns.map_or(String::new(), |i| {
            let state = &c.states[i].clip.name;
            format!(" aria-pressed=\"false\" onclick=\"const on = this.ariaPressed !== 'true'; this.ariaPressed = on; this.firstChild.set('{state}', on)\"")
        });
        if thing::peeks(c) {
            return format!(
                "<button type=\"button\" class=\"drawn\"><bonekit-view {file}></bonekit-view>{says}</button>"
            );
        }
        return format!(
            "<button type=\"button\" class=\"drawn\" aria-label=\"{says}\"{turns}><bonekit-view {file}></bonekit-view></button>"
        );
    }
    format!("<bonekit-view label=\"{says}\" {file} style=\"width: 120px\"></bonekit-view>")
}

/// The line for a page: the own one of the folder, or what the drawing is for.
fn line(character: &Path, name: &str, c: &Character) -> String {
    let own = std::fs::read_to_string(character.join("use.html"));
    let own = own.ok().and_then(|line| with_file(line.trim(), name));
    own.unwrap_or_else(|| html(name, c))
}

/// Where the words stand in the line of a button that has some.
fn spot(line: &str) -> Option<std::ops::Range<usize>> {
    const END: &str = "</bonekit-view>";
    let tag = line.strip_prefix("<button")?.split('>').next()?;
    let from = line.find(END)? + END.len();
    let to = line.rfind("</button>").filter(|to| *to >= from)?;
    (!tag.contains("aria-label")).then_some(from..to)
}

const MEANT: [(&str, &str); 3] = [("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")];

/// What stands on the button of the page, if it is one with words.
pub fn words(character: &Path, name: &str, c: &Character) -> Option<String> {
    let line = line(character, &plain(name), c);
    let words = line[spot(&line)?].to_string();
    Some(
        MEANT
            .iter()
            .fold(words, |w, (html, own)| w.replace(html, own)),
    )
}

/// Puts other words on it, or its name for none: into use.html, and into the page that was written already if this line is still there.
pub fn say(character: &Path, name: &str, c: &Character, words: &str) -> std::io::Result<()> {
    let old = line(character, &plain(name), c);
    let Some(spot) = spot(&old) else {
        return Ok(());
    };
    // Without any the button would say nothing to somebody who hears the page.
    let words = if words.trim().is_empty() { name } else { words };
    let html = MEANT.iter().rev();
    let words = html.fold(words.to_string(), |w, (html, own)| w.replace(own, html));
    let new = format!("{}{words}{}", &old[..spot.start], &old[spot.end..]);
    bonekit_core::replace_file(&character.join("use.html"), format!("{new}\n").as_bytes())?;
    let page = character.join(FOLDER).join("index.html");
    match std::fs::read_to_string(&page) {
        Ok(text) if text.contains(&old) => {
            bonekit_core::replace_file(&page, text.replace(&old, &new).as_bytes())
        }
        _ => Ok(()),
    }
}

/// The page around it. Whoever changes it keeps it: it is written once.
fn page(name: &str, lines: &str) -> String {
    // Nobody uploads anything here, so the person moves the progress.
    let moves = match lines.contains("<progress") && lines.contains("max=") {
        true => {
            "\n\t<input type=\"range\" value=\"0\" aria-label=\"How far it is\" oninput=\"document.querySelector('progress').value = this.value\">"
        }
        false => "",
    };
    let lines = lines.trim().replace('\n', "\n\t");
    let head = HEAD.replace('\n', "\n\t");
    format!(
        "<!DOCTYPE html>
<html lang=\"en\">
<head>
	<meta charset=\"utf-8\">
	<meta name=\"viewport\" content=\"width=device-width\">
	<title>{name}</title>
	{head}
	<style>
		:root {{ color-scheme: light dark; }}
		body {{ display: grid; place-content: center; justify-items: center; gap: 32px; min-height: 90vh; margin: 0; font: 18px system-ui, sans-serif; }}
	</style>
</head>
<body>
	{lines}{moves}
	<p id=\"disk\" hidden>A page that was opened from the disk cannot load the player. Open it with the button in the Bonekit editor, or put this folder on any web server.</p>
	<script>document.querySelector('#disk').hidden = location.protocol !== 'file:';</script>
</body>
</html>
"
    )
}

/// What was made, and what stands in the card about it.
pub struct Page {
    pub folder: PathBuf,
    name: String,
    head: &'static str,
    line: String,
    address: String,
    /// It was there already and stays as the person has made it.
    kept: bool,
    copied: bool,
    /// A browser has asked for the page since it was sent there. Whether a program could be started says too little.
    seen: Arc<AtomicBool>,
    /// When the card first said that it opens.
    since: Option<f64>,
}

/// So many seconds a browser gets until the card says that none came.
const PATIENCE: f64 = 5.0;

/// Writes the folder beside the files of the character: all that a page needs, without a look at anything else. What a
/// person may have changed, the page and its style sheet, is written only when it is not there.
pub fn write(character: &Path, name: &str, c: &Character, bytes: &[u8]) -> Result<Page, String> {
    let Some([js, wasm]) = PLAYER else {
        return Err("It cannot be put into a page: this editor was built without the player. The one from bonekit.com has it".into());
    };
    let name = plain(name);
    let folder = character.join(FOLDER);
    let line = line(character, &name, c);
    let css = std::fs::read(character.join("drawn.css"));
    let css = css.unwrap_or_else(|_| bonekit_core::DRAWN.into());
    let put = |file: &str, bytes: &[u8]| {
        let file = folder.join(file);
        bonekit_core::replace_file(&file, bytes)
            .map_err(|e| format!("{} cannot be written: {e}", acp::shown(&file)))
    };
    put(&format!("{name}.bonekit"), bytes)?;
    put("bonekit.js", js)?;
    put("bonekit.wasm", wasm)?;
    put("NOTICES.txt", NOTICES.as_bytes())?;
    let kept = folder.join("index.html").exists();
    for (file, bytes) in [
        ("drawn.css", &css[..]),
        ("index.html", page(&name, &line).as_bytes()),
    ] {
        if !folder.join(file).exists() {
            put(file, bytes)?;
        }
    }
    Ok(Page {
        folder,
        name,
        head: HEAD,
        line,
        address: String::new(),
        kept,
        copied: false,
        seen: Arc::default(),
        since: None,
    })
}

/// Shows the files of one folder to the browsers of this computer, until it is dropped.
pub struct Server {
    folder: PathBuf,
    port: u16,
    ends: Arc<AtomicBool>,
    seen: Arc<AtomicBool>,
}

#[allow(clippy::disallowed_types)]
impl Server {
    pub fn open(folder: &Path) -> std::io::Result<Server> {
        // Nobody else in the network reaches this address.
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        let ends = Arc::new(AtomicBool::new(false));
        let (stop, place) = (ends.clone(), folder.to_path_buf());
        let seen = Arc::new(AtomicBool::new(false));
        let sees = seen.clone();
        std::thread::spawn(move || {
            for caller in listener.incoming() {
                if stop.load(Ordering::Relaxed) {
                    return;
                }
                let Ok(caller) = caller else { continue };
                let (place, sees) = (place.clone(), sees.clone());
                // A browser opens lines ahead of what it asks for, and one that says nothing must not hold up the others.
                std::thread::spawn(move || answer(caller, &place, port, &sees));
            }
        });
        Ok(Server {
            folder: folder.into(),
            port,
            ends,
            seen,
        })
    }

    pub fn address(&self) -> String {
        format!("http://127.0.0.1:{}/", self.port)
    }
}

#[allow(clippy::disallowed_types)]
impl Drop for Server {
    fn drop(&mut self) {
        self.ends.store(true, Ordering::Relaxed);
        // It waits for a caller, and this is the last one.
        let _ = TcpStream::connect((Ipv4Addr::LOCALHOST, self.port));
    }
}

/// The file that is asked for, or why there is none.
fn asked(request: &str, port: u16) -> Result<&str, &'static str> {
    let mut lines = request.split("\r\n");
    let mut words = lines.next().unwrap_or_default().split(' ');
    let (method, path) = (words.next(), words.next().unwrap_or_default());
    // Another page may have a name of its own that leads here. It gets nothing.
    let host = lines.find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.eq_ignore_ascii_case("host").then_some(value.trim())
    });
    let own = [format!("127.0.0.1:{port}"), format!("localhost:{port}")];
    if !host.is_some_and(|h| own.iter().any(|o| o == h)) {
        return Err("403 Forbidden");
    }
    if method != Some("GET") {
        return Err("405 Method Not Allowed");
    }
    let path = path.split('?').next().unwrap_or_default();
    let name = match path.strip_prefix('/') {
        Some("") => "index.html",
        Some(name) => name,
        None => return Err("400 Bad Request"),
    };
    // Only what lies in the folder itself: no way leads out of it, and nothing hidden is shown.
    let fits = |c: char| c.is_ascii_alphanumeric() || ['.', '_', '-'].contains(&c);
    match name.starts_with('.') || !name.chars().all(fits) {
        true => Err("404 Not Found"),
        false => Ok(name),
    }
}

#[allow(clippy::disallowed_types)]
fn answer(mut caller: TcpStream, folder: &Path, port: u16, seen: &AtomicBool) {
    const MOST: usize = 16 * 1024;
    let wait = Some(Duration::from_secs(10));
    if caller.set_read_timeout(wait).is_err() || caller.set_write_timeout(wait).is_err() {
        return;
    }
    let mut request = vec![];
    let mut part = [0; 2048];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") {
        match caller.read(&mut part) {
            Ok(n) if n > 0 && request.len() < MOST => request.extend_from_slice(&part[..n]),
            _ => return,
        }
    }
    let request = String::from_utf8_lossy(&request);
    let found = asked(&request, port).and_then(|name| {
        let file = folder.join(name);
        // A link could lead anywhere.
        let real = std::fs::symlink_metadata(&file).is_ok_and(|m| m.is_file());
        let bytes = std::fs::read(&file).ok().filter(|_| real);
        Ok((name, bytes.ok_or("404 Not Found")?))
    });
    let (status, kind, body) = match found {
        Ok((name, bytes)) => {
            if name == "index.html" {
                seen.store(true, Ordering::Relaxed);
            }
            ("200 OK", kind(name), bytes)
        }
        Err(why) => (why, "text/plain; charset=utf-8", why.as_bytes().to_vec()),
    };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nCross-Origin-Resource-Policy: same-origin\r\nConnection: close\r\n\r\n",
        body.len()
    );
    // Whoever has left needs no answer.
    let _ = caller
        .write_all(head.as_bytes())
        .and_then(|()| caller.write_all(&body));
}

fn kind(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "txt" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// What is asked for in the card.
pub enum Asked {
    /// An address for the browser, or a folder for the program that shows folders.
    Open(String),
    Close,
}

impl Page {
    /// Gives it an address: the server of its folder, or a new one.
    pub fn serve(&mut self, servers: &mut Vec<Server>) -> Result<&str, String> {
        let known = servers.iter().position(|s| s.folder == self.folder);
        let server = match known {
            Some(i) => &servers[i],
            None => {
                let server = Server::open(&self.folder)
                    .map_err(|e| format!("The page cannot be opened from here: {e}"))?;
                servers.push(server);
                &servers[servers.len() - 1]
            }
        };
        self.address = server.address();
        self.seen = server.seen.clone();
        self.send();
        Ok(&self.address)
    }

    /// A browser is asked to open it now.
    fn send(&mut self) {
        self.seen.store(false, Ordering::Relaxed);
        self.since = None;
    }

    /// What is known about the browser at this time.
    fn state(&mut self, now: f64) -> String {
        let since = *self.since.get_or_insert(now);
        match self.seen.load(Ordering::Relaxed) {
            true => "It is open in your browser.".into(),
            false if now - since < PATIENCE => "It opens in your browser.".into(),
            false => format!(
                "No browser has opened it yet. It is at {} as long as this editor is open: open it again, or type that into a browser.",
                self.address
            ),
        }
    }

    /// The card over the window: where the folder is, and the lines for a page of one's own.
    pub fn card(&mut self, ui: &mut Ui, window: Rect) -> Option<Asked> {
        const WIDE: f32 = 600.0;
        const RIM: f32 = 20.0;
        let title = format!("{} is in a web page", self.name);
        let mut inside = app::above_all(ui, window, &title);
        let ui = &mut inside;
        let p = ui.painter().clone();
        let words = |text: String, color, wide: f32| {
            let format = TextFormat {
                font_id: look::font(TEXT, SIZE),
                color,
                line_height: Some(18.0),
                ..Default::default()
            };
            let mut job = LayoutJob::single_section(text, format);
            job.wrap.max_width = wide;
            p.layout_job(job)
        };
        let kept = match self.kept {
            true => " Its index.html was there already and stayed as it was.",
            false => "",
        };
        let state = self.state(ui.input(|i| i.time));
        if !self.seen.load(Ordering::Relaxed) {
            // The one who answers the browser does not wake the window.
            ui.ctx().request_repaint_after(Duration::from_millis(250));
        }
        let about = format!(
            "{state} The folder {} holds everything it needs, also for a web server.{kept} After a change press the button again.",
            start::brief(&self.folder, 48)
        );
        let about = words(about, SOFT, WIDE - 2.0 * RIM);
        let said = about.text().to_string();
        let lines = format!("{}\n{}", self.head, self.line);
        let code = words(lines.clone(), BRIGHT, WIDE - 2.0 * RIM - 24.0);
        let field = code.size().y + 20.0;
        let high = 46.0 + about.size().y + 16.0 + 22.0 + field + 16.0 + look::BUTTON + RIM;
        let r = Rect::from_center_size(window.center(), vec2(WIDE, high));
        look::float(&p, r);
        let left = r.left() + RIM;
        let at = pos2(left, r.top() + 27.0);
        look::text(&p, at, Align2::LEFT_CENTER, &title, BOLD, SIZE, BRIGHT);
        let mut y = r.top() + 46.0;
        let place = Rect::from_min_size(pos2(left, y), about.size());
        let id = ui.scope_id().with("about");
        let read = ui.interact(place, id, egui::Sense::hover());
        read.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &said));
        p.galley(place.min, about.clone(), SOFT);
        y += about.size().y + 16.0;
        let says = "For a page of your own: the first two lines once, the rest where you want it";
        look::text(
            &p,
            pos2(left, y + 7.0),
            Align2::LEFT_CENTER,
            says,
            TEXT,
            SIZE,
            SOFT,
        );
        y += 22.0;
        let place = Rect::from_min_size(pos2(left, y), vec2(WIDE - 2.0 * RIM, field));
        p.rect_filled(place, 8.0, look::WELL);
        p.galley(place.min + vec2(12.0, 10.0), code, BRIGHT);
        let said = ui.interact(place, ui.scope_id().with("lines"), egui::Sense::hover());
        said.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &lines));
        y += field + 16.0;
        let copy = if self.copied {
            "Copied"
        } else {
            "Copy the lines"
        };
        let buttons = [
            (Some("copy"), copy, Weight::Solid),
            (None, "Open it again", Weight::Ghost),
            (Some("folder-open"), "Show the folder", Weight::Ghost),
            (None, "Close", Weight::Ghost),
        ];
        let mut x = left;
        let mut pressed = None;
        for (i, (picture, name, weight)) in buttons.into_iter().enumerate() {
            let wide = look::button_width(&p, name, picture.is_some());
            let place = Rect::from_min_size(pos2(x, y), vec2(wide, look::BUTTON));
            x += wide + 6.0;
            if look::button(ui, place, picture, name, weight).clicked() {
                pressed = Some(i);
            }
        }
        let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        match pressed {
            Some(0) => {
                ui.ctx().copy_text(lines);
                self.copied = true;
                None
            }
            Some(1) => {
                self.send();
                Some(Asked::Open(self.address.clone()))
            }
            Some(2) => Some(Asked::Open(acp::shown(&self.folder))),
            Some(_) => Some(Asked::Close),
            None => escape.then_some(Asked::Close),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(name: &str, data: &str, drawing: &str) -> Character {
        let made = bonekit_core::compile_text(name, data, drawing)
            .ok()
            .unwrap();
        Character::read(&made.bytes).unwrap()
    }

    #[test]
    fn every_component_gets_the_control_that_it_is_for() {
        for one in bonekit_core::FINISHED {
            let [(_, drawing), (_, data)] = one.files;
            let line = html(one.name, &made(one.name, data, drawing));
            // What its own line has, also when that is not there.
            let own = one.html(one.name);
            for control in [
                "type=\"checkbox\"",
                "type=\"range\"",
                "<button",
                "<progress",
            ] {
                let play =
                    one.name == "play" && ["type=\"checkbox\"", "<button"].contains(&control);
                assert!(
                    play || line.contains(control) == own.contains(control),
                    "{line}"
                );
            }
            let words = one.name == "button";
            assert_eq!(
                line.starts_with("<button") && !line.contains("aria-label"),
                words
            );
            assert!(
                line.contains(&format!("src=\"{}.bonekit\"", one.name)),
                "{line}"
            );
        }
    }

    #[test]
    fn other_words_go_onto_the_button_and_into_its_page() {
        let folder = std::env::temp_dir().join(format!("bonekit-words-{}", std::process::id()));
        std::fs::create_dir_all(folder.join(FOLDER)).unwrap();
        let of = |name| {
            let one = bonekit_core::Finished::named(name).unwrap();
            made(name, one.files[1].1, one.files[0].1)
        };
        let button = of("button");
        let said = |c| words(&folder, "buy-now", c);
        assert_eq!(said(&button).as_deref(), Some("Buy now"));
        let bell = of("bell");
        assert_eq!(said(&bell), None);
        let page = folder.join(FOLDER).join("index.html");
        let before = format!("<b>mine</b>{}<i>", line(&folder, "buy-now", &button));
        std::fs::write(&page, &before).unwrap();
        say(&folder, "buy-now", &button, "Salt & <Pepper>").unwrap();
        assert_eq!(said(&button).as_deref(), Some("Salt & <Pepper>"));
        let after = std::fs::read_to_string(&page).unwrap();
        let words = before.replace("Buy now", "Salt &amp; &lt;Pepper&gt;");
        assert_eq!(after, words);
        say(&folder, "buy-now", &button, " ").unwrap();
        assert_eq!(said(&button).as_deref(), Some("buy-now"));
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_line_names_the_file_that_is_written() {
        let line = "<button><bonekit-view src=\"switch.bonekit\"></bonekit-view></button>";
        let mine = with_file(line, "mine").unwrap();
        assert_eq!(mine, line.replace("switch", "mine"));
        assert_eq!(with_file("<p>nothing</p>", "mine"), None);
        assert_eq!(plain("my \"own\" <b>"), "my--own---b-");
    }

    #[test]
    fn shows_only_what_lies_in_the_folder_and_only_to_this_computer() {
        let ask = |path: &str, host: &str| {
            let request = format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n");
            asked(&request, 81).map(str::to_string)
        };
        let own = "127.0.0.1:81";
        assert_eq!(ask("/", own).unwrap(), "index.html");
        assert_eq!(
            ask("/bonekit.js?x=/../y", "localhost:81").unwrap(),
            "bonekit.js"
        );
        for path in [
            "/../drawing.svg",
            "/a/b",
            "/.git",
            "/a\\b",
            "/c:x",
            "/%2e%2e",
            "//x",
            "x",
        ] {
            assert!(ask(path, own).is_err(), "{path}");
        }
        assert!(ask("/", "example.com").is_err() && ask("/", "127.0.0.1").is_err());
        assert!(asked("GET / HTTP/1.1\r\n\r\n", 81).is_err());
        assert!(asked("POST / HTTP/1.1\r\nHost: 127.0.0.1:81\r\n\r\n", 81).is_err());
    }

    #[test]
    #[allow(clippy::disallowed_types)]
    fn serves_a_folder_until_it_is_dropped() {
        let folder = std::env::temp_dir().join(format!("bonekit-web-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("index.html"), "hello").unwrap();
        std::fs::write(folder.join("bonekit.wasm"), [0, 1, 2]).unwrap();
        let server = Server::open(&folder).unwrap();
        let port = server.port;
        let get = |path: &str| {
            let mut line = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            let request = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n\r\n");
            line.write_all(request.as_bytes()).unwrap();
            let mut said = vec![];
            line.read_to_end(&mut said).unwrap();
            String::from_utf8_lossy(&said).into_owned()
        };
        // One that says nothing holds up nobody.
        let _silent = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        let said = get("/");
        assert!(
            said.starts_with("HTTP/1.1 200") && said.ends_with("\r\n\r\nhello"),
            "{said}"
        );
        assert!(get("/bonekit.wasm").contains("Content-Type: application/wasm\r\n"));
        assert!(get("/nothing.html").starts_with("HTTP/1.1 404"));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc/hosts", folder.join("hosts.txt")).unwrap();
            assert!(get("/hosts.txt").starts_with("HTTP/1.1 404"));
        }
        drop(server);
        let gone = || TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err();
        let mut waits = (0..100).map(|_| std::thread::sleep(Duration::from_millis(20)));
        assert!(gone() || waits.any(|()| gone()));
        std::fs::remove_dir_all(folder).unwrap();
    }
}
