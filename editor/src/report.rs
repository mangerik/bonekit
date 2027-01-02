//! Telling the makers about a problem: what goes along, the ways to send it, and what is written down when the editor
//! crashes. Nothing in here sends anything. It opens the browser or the mail program, where the person presses send.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{
    self, Align2, Key, Modifiers, Rect, Role, ScrollArea, Ui, UiBuilder, WidgetInfo, pos2,
    text::LayoutJob, vec2,
};
use eframe::wgpu::AdapterInfo;

use crate::app::above_all;
use crate::look::{self, BOLD, BRIGHT, MEDIUM, MUTED, SIZE, SMALL, SOFT, TEXT, Weight};
use crate::settings;

pub const NAME: &str = "Report a problem";
const PAGE: &str = "https://github.com/mangerik/bonekit/issues";
const MAIL: &str = "erik@bonekit.com";

/// How long an address may be, in bytes. Windows and some mail programs take 2,083 at most.
const MOST: usize = 2000;
const SHORTENED: &str = "\n[shortened, because it was too long for this way]";

/// What is written down of an error, in letters.
const LONGEST: usize = 1500;

/// The file of a crash that nobody has seen yet, and the last one that was offered.
const CRASH: &str = "crash.txt";
const SEEN: &str = "last-crash.txt";

/// The last panic outside the window, which goes on after it.
static LAST: Mutex<String> = Mutex::new(String::new());

/// What the card wants from the window.
pub enum Asked {
    Close,
    /// This address, in the browser or the mail program.
    Open(String),
}

/// What goes along. The person sees all of it and can change it.
#[derive(Clone, Default)]
pub struct Report {
    what: String,
    version: String,
    system: String,
    graphics: String,
    error: String,
    /// What the last button did.
    done: &'static str,
    /// The first field has had the keyboard.
    begun: bool,
}

impl Report {
    /// `what` was written before. `error` is what the editor said last, without what is private.
    pub fn new(what: String, graphics: &str, error: &str) -> Report {
        let last = LAST.lock().map(|l| l.clone()).unwrap_or_default();
        let error = if error.is_empty() { &last } else { error };
        Report {
            what,
            version: env!("CARGO_PKG_VERSION").into(),
            system: system(),
            graphics: graphics.into(),
            error: error.trim().into(),
            ..Report::default()
        }
    }

    /// The words of the person, for the next time.
    pub fn words(self) -> String {
        self.what
    }

    /// With no field longer than `most` letters.
    fn cut(&self, most: usize) -> Report {
        let cut = |s: &String| match s.char_indices().nth(most) {
            Some((end, _)) => format!("{}{SHORTENED}", &s[..end]),
            None => s.clone(),
        };
        Report {
            what: cut(&self.what),
            version: cut(&self.version),
            system: cut(&self.system),
            graphics: cut(&self.graphics),
            error: cut(&self.error),
            ..Report::default()
        }
    }

    /// The address, and whether something had to be left out of it.
    fn fitting(&self, address: impl Fn(&Report) -> String) -> (String, bool) {
        let mut most = MOST;
        let mut out = address(self);
        let long = out.len() > MOST;
        while out.len() > MOST && most > 0 {
            most = most * 3 / 4;
            out = address(&self.cut(most));
        }
        (out, long)
    }

    /// The form for bugs, filled in. The names are the ids of its fields in .github/ISSUE_TEMPLATE/bug.yml.
    fn form(&self) -> String {
        let system = [&self.system[..], &self.graphics].map(str::trim);
        let system = system.into_iter().filter(|s| !s.is_empty());
        let fields = [
            ("what", self.what.trim()),
            ("where", "The editor"),
            ("version", self.version.trim()),
            ("system", &system.collect::<Vec<_>>().join("; ")),
            ("output", self.error.trim()),
        ];
        let fields = fields.iter().filter(|f| !f.1.is_empty());
        let fields = fields.map(|(id, value)| format!("&{id}={}", encoded(value)));
        format!("{PAGE}/new?template=bug.yml{}", fields.collect::<String>())
    }

    fn letter(&self) -> String {
        // Lines of a mail end this way.
        let text = self.text().replace('\n', "\r\n");
        let subject = encoded("Bonekit Editor: a problem");
        format!("mailto:{MAIL}?subject={subject}&body={}", encoded(&text))
    }

    /// All of it, as it is copied.
    fn text(&self) -> String {
        let rows = [
            ("What happened?\n", &self.what),
            ("Version: ", &self.version),
            ("System: ", &self.system),
            ("Graphics: ", &self.graphics),
            ("Last error:\n", &self.error),
        ];
        let rows = rows.iter().map(|(name, value)| (name, value.trim()));
        let rows = rows.filter(|r| !r.1.is_empty());
        let mut out = String::new();
        for (name, value) in rows {
            out += &format!("{name}{value}\n");
            if name.starts_with("What") {
                out.push('\n');
            }
        }
        out
    }

    /// The card, over everything else.
    pub fn ui(&mut self, ui: &mut Ui, whole: Rect) -> Option<Asked> {
        const ROW: f32 = 34.0;
        let mut inside = above_all(ui, whole, NAME);
        let ui = &mut inside;
        let size = vec2(560.0, 514.0);
        let r = Rect::from_center_size(whole.center(), size.min(whole.size() - vec2(24.0, 24.0)));
        look::float(ui.painter(), r);
        let inner = r.shrink2(vec2(20.0, 0.0));
        let line = |ui: &Ui, y: f32, weight, size, color, says: &str| {
            let at = pos2(inner.left(), r.top() + y);
            let place = look::text(
                ui.painter(),
                at,
                Align2::LEFT_CENTER,
                says,
                weight,
                size,
                color,
            );
            let id = ui.scope_id().with(("words", y as i32));
            let words = ui.interact(place, id, egui::Sense::hover());
            words.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
        };
        line(ui, 27.0, BOLD, SIZE, BRIGHT, NAME);
        line(ui, 56.0, MEDIUM, SIZE, SOFT, "What happened?");
        let field = |y: f32, high: f32| {
            Rect::from_min_size(pos2(inner.left(), r.top() + y), vec2(inner.width(), high))
        };
        let what = typed(ui, field(70.0, 108.0), &mut self.what, "What happened?", 5);
        if !self.begun {
            // The press that opened the card may take the keyboard away once more.
            self.begun = what.has_focus();
            what.request_focus();
        }
        let says = "This goes along. Change or remove what you like.";
        line(ui, 200.0, MEDIUM, SIZE, SOFT, says);
        let rows = [
            ("Version", &mut self.version),
            ("System", &mut self.system),
            ("Graphics", &mut self.graphics),
        ];
        for (i, (name, value)) in rows.into_iter().enumerate() {
            let y = 214.0 + i as f32 * ROW;
            line(ui, y + 14.0, TEXT, SIZE, MUTED, name);
            typed(
                ui,
                field(y, 28.0).with_min_x(inner.left() + 80.0),
                value,
                name,
                1,
            );
        }
        let y = 214.0 + 3.0 * ROW;
        line(ui, y + 14.0, TEXT, SIZE, MUTED, "Last error");
        let place = field(y, 88.0).with_min_x(inner.left() + 80.0);
        typed(ui, place, &mut self.error, "Last error", 4);
        let says =
            "The editor sends nothing itself. You press send in your browser or mail program.";
        line(ui, 424.0, TEXT, SMALL, MUTED, says);
        let mut x = inner.left();
        let (mut pressed, mut asked) = (None, None);
        let ways = ["Open on GitHub", "Write an e-mail", "Copy"];
        for (i, name) in ways.into_iter().enumerate() {
            let weight = if i == 0 { Weight::Solid } else { Weight::Ghost };
            let wide = look::button_width(ui.painter(), name, false);
            let place = Rect::from_min_size(pos2(x, r.top() + 440.0), vec2(wide, look::BUTTON));
            if look::button(ui, place, None, name, weight).clicked() {
                pressed = Some(i);
            }
            x = place.right() + 6.0;
        }
        let wide = look::button_width(ui.painter(), "Close", false);
        let place = pos2(inner.right() - wide, r.top() + 440.0);
        let place = Rect::from_min_size(place, vec2(wide, look::BUTTON));
        let closed = look::button(ui, place, None, "Close", Weight::Quiet).clicked();
        match pressed {
            Some(0) => {
                let (address, short) = self.fitting(Report::form);
                asked = Some(Asked::Open(address));
                self.done = match short {
                    true => "Your browser opens with a shortened text. Copy has all of it.",
                    false => {
                        "Your browser opens. If it does not: github.com/mangerik/bonekit/issues"
                    }
                };
            }
            Some(1) => {
                let (address, short) = self.fitting(Report::letter);
                asked = Some(Asked::Open(address));
                self.done = match short {
                    true => "Your mail program opens with a shortened text. Copy has all of it.",
                    false => {
                        "Your mail program opens. If it does not, copy the text to erik@bonekit.com"
                    }
                };
            }
            Some(_) => {
                ui.ctx().copy_text(self.text());
                self.done = "Copied. Send it to erik@bonekit.com or paste it on GitHub.";
            }
            None => {}
        }
        line(ui, 488.0, TEXT, SMALL, SOFT, self.done);
        let escape = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        asked.or((closed || escape).then_some(Asked::Close))
    }
}

/// A field with one line or several, which scrolls when more is in it.
fn typed(ui: &mut Ui, r: Rect, text: &mut String, name: &str, rows: usize) -> egui::Response {
    // Darker than the card that it stands on.
    ui.painter().rect_filled(r, 6.0, look::DOCK);
    let inner = r.shrink2(vec2(10.0, 6.0));
    let mut inside = ui.new_child(UiBuilder::new().max_rect(inner).id_salt(name));
    inside.shrink_clip_rect(inner);
    let edit = match rows {
        1 => egui::TextEdit::singleline(text),
        _ => egui::TextEdit::multiline(text),
    };
    let edit = edit
        .font(look::font(TEXT, SIZE))
        .text_color(BRIGHT)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .desired_width(inner.width())
        .desired_rows(rows);
    let response = match rows {
        1 => inside.add(edit),
        _ => {
            let area = ScrollArea::vertical().auto_shrink(false);
            area.show(&mut inside, |ui| ui.add(edit)).inner
        }
    };
    response.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, name));
    look::focus(ui.painter(), &response, r, 6.0);
    if response.changed() {
        // Also in what is pasted, and seen before it goes anywhere.
        *text = replaced(text, homes());
    }
    response
}

/// The quiet line after a crash. True for a report, false when it was only dismissed.
pub fn after_a_crash(ui: &mut Ui, r: Rect) -> Option<bool> {
    let says = "The editor closed unexpectedly last time";
    line(ui, r, says, &["Report", "Dismiss"]).map(|answer| answer == "Report")
}

/// The same where the window stays slow, with what helps. True when it was dismissed.
pub fn painted_slowly(ui: &mut Ui, r: Rect) -> bool {
    let says = "This window is slow because the processor paints it. What helps: a graphics driver, or working without remote desktop";
    line(ui, r, says, &["Dismiss"]).is_some()
}

/// Why something is not saved, in up to two rows. True to try it again, false when it was only dismissed.
pub fn not_saved(ui: &mut Ui, r: Rect, why: &str) -> Option<bool> {
    let says = format!("{why}. Your changes are still in this window");
    line(ui, r, &says, &["Try again", "Dismiss"]).map(|answer| answer == "Try again")
}

/// Why a save waits, and what ends that.
pub fn waits(ui: &mut Ui, r: Rect, why: &str) {
    line(ui, r, why, &[]);
}

/// A quiet line below the tabs, and the answer to it. The last one is the quiet one.
fn line(ui: &mut Ui, r: Rect, says: &str, answers: &[&'static str]) -> Option<&'static str> {
    let mut inside = ui.new_child(UiBuilder::new().max_rect(r).id_salt(says));
    let ui = &mut inside;
    ui.painter().rect_filled(r, 0.0, look::RAISED);
    look::hair_across(ui.painter(), r.x_range(), r.bottom() - 0.5, look::LINE);
    let at = r.left_center() + vec2(18.0, 0.0);
    let p = ui.painter();
    let buttons = answers
        .iter()
        .map(|a| look::button_width(p, a, false) + 6.0);
    let room = r.right() - 12.0 - buttons.sum::<f32>() - 14.0 - at.x;
    let mut job = LayoutJob::simple(says.into(), look::font(TEXT, SIZE), SOFT, room);
    job.wrap.max_rows = 2;
    let galley = p.layout_job(job);
    let cut = galley.elided;
    let words = Align2::LEFT_CENTER.anchor_size(at, galley.size());
    p.galley(words.min, galley, SOFT);
    let heard = ui.interact(words, ui.scope_id().with("words"), egui::Sense::hover());
    heard.widget_info(|| WidgetInfo::labeled(Role::Label, true, says));
    if cut {
        heard.on_hover_text(says);
    }
    let mut x = words.right() + 14.0;
    let mut answer = None;
    for (i, name) in answers.iter().enumerate() {
        let last = i + 1 == answers.len();
        let weight = if last { Weight::Quiet } else { Weight::Ghost };
        let size = vec2(look::button_width(ui.painter(), name, false), 24.0);
        let place = Rect::from_min_size(pos2(x, r.center().y - 12.0), size);
        if look::button(ui, place, None, name, weight).clicked() {
            answer = Some(*name);
        }
        x = place.right() + 6.0;
    }
    answer
}

/// Opens an address in the program that the system has for it. When that fails, the card still says where to write.
// The rest of the editor starts no programs, see clippy.toml.
#[allow(clippy::disallowed_types)]
pub fn browse(address: &str) {
    let (program, before): (_, &[&str]) = if cfg!(windows) {
        // No shell reads the address.
        ("rundll32.exe", &["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("/usr/bin/open", &[])
    } else {
        ("xdg-open", &[])
    };
    let nothing = std::process::Stdio::null;
    let child = std::process::Command::new(program)
        .args(before)
        .arg(address)
        .stdin(nothing())
        .stdout(nothing())
        .stderr(nothing())
        .spawn();
    if let Ok(mut child) = child {
        std::thread::spawn(move || child.wait());
    }
}

/// Only what no address may hold as it is becomes %.
fn encoded(text: &str) -> String {
    let one = |b: u8| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
            char::from(b).to_string()
        }
        _ => format!("%{b:02X}"),
    };
    text.bytes().map(one).collect()
}

/// The graphics card, and the way of drawing that is in use.
pub fn graphics(card: &AdapterInfo) -> String {
    let driver = format!("{} {}", card.driver, card.driver_info);
    let all = [card.name.clone(), format!("{:?}", card.backend), driver];
    let all = all.iter().map(|s| s.trim()).filter(|s| !s.is_empty());
    nameless(&all.collect::<Vec<_>>().join(", "))
}

/// The system with its version, and the processor.
fn system() -> String {
    let arch = std::env::consts::ARCH;
    #[cfg(target_os = "macos")]
    let name = {
        let file = "/System/Library/CoreServices/SystemVersion.plist";
        let text = std::fs::read_to_string(file).unwrap_or_default();
        let version = text.split_once("<key>ProductVersion</key>");
        let version = version.and_then(|(_, rest)| rest.split_once("<string>")?.1.split_once('<'));
        format!("macOS {}", version.map_or("", |v| v.0))
    };
    #[cfg(windows)]
    let name = {
        use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
        use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
        let mut said = OSVERSIONINFOW {
            dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        // SAFETY: it writes into this one struct, which says how large it is.
        unsafe { RtlGetVersion(&mut said) };
        let (major, minor) = (said.dwMajorVersion, said.dwMinorVersion);
        format!("Windows {major}.{minor}.{}", said.dwBuildNumber)
    };
    #[cfg(not(any(target_os = "macos", windows)))]
    let name = {
        let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
        let name = text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME="));
        let name = name.unwrap_or(std::env::consts::OS).trim_matches('"');
        match std::env::var("XDG_SESSION_TYPE") {
            Ok(kind) if !kind.is_empty() => format!("{name}, {kind}"),
            _ => name.to_string(),
        }
    };
    nameless(&format!("{name}, {arch}"))
}

/// The home folder in the ways in which a message may write it.
fn homes() -> &'static [String] {
    static HOMES: OnceLock<Vec<String>> = OnceLock::new();
    HOMES.get_or_init(|| ways_to_write(&home().to_string_lossy()))
}

fn home() -> PathBuf {
    match cfg!(test) {
        true => "/Users/zebulon".into(),
        false => std::env::home_dir().unwrap_or_default(),
    }
}

fn ways_to_write(home: &str) -> Vec<String> {
    let home = home.trim_end_matches(['/', '\\']);
    let ways = [
        home.replace('\\', "\\\\"),
        home.into(),
        home.replace('\\', "/"),
    ];
    // The root of the disk is nobody's name.
    ways.into_iter().filter(|w| w.len() > 2).collect()
}

/// The name of the person on this computer.
fn users() -> &'static [String] {
    static USERS: OnceLock<Vec<String>> = OnceLock::new();
    USERS.get_or_init(|| {
        let home = home();
        let home = home.file_name().map(|n| n.to_string_lossy().into_owned());
        let named = ["USER", "USERNAME"].map(|n| std::env::var(n).ok());
        let all = named.into_iter().chain([home]).flatten();
        // Shorter ones are also words, such as "an".
        all.filter(|n| n.chars().count() > 2).collect()
    })
}

/// Puts `~` for each of these where it stands as a whole word, in small or capital letters.
fn replaced(text: &str, words: &[String]) -> String {
    let part = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut out = text.to_string();
    for word in words {
        let (all, word) = (out.to_ascii_lowercase(), word.to_ascii_lowercase());
        // Both have the same places, because only ASCII letters became small.
        let (mut new, mut from) = (String::new(), 0);
        for (at, _) in all.match_indices(&word) {
            let end = at + word.len();
            let inside =
                all[end..].starts_with(part) || word.starts_with(part) && all[..at].ends_with(part);
            if !inside {
                new += &out[from..at];
                new.push('~');
                from = end;
            }
        }
        new += &out[from..];
        out = new;
    }
    out
}

/// Without the home folder and the name of the person.
fn nameless(text: &str) -> String {
    replaced(&replaced(text, homes()), users())
}

/// A message of the program without what may be somebody's: what it quotes, which can be the text of a character, and
/// the paths and names of files. It takes away too much rather than too little.
pub fn private(message: &str) -> String {
    let mut text: String = message
        .chars()
        .filter(|c| *c == '\n' || !c.is_control())
        .collect();
    // Words of Rust itself.
    for word in [
        "Result::unwrap()",
        "Option::unwrap()",
        "Err",
        "None",
        "Ok",
        "Some",
        "left == right",
        "left != right",
    ] {
        text = text.replace(&format!("`{word}`"), word);
    }
    let quote = ['"', '`'];
    if let (Some(first), Some(last)) = (text.find(quote), text.rfind(quote)) {
        // What is quoted may hold such a sign itself, so everything between the first and the last one goes.
        let rest = if first == last { "" } else { &text[last + 1..] };
        text = format!("{}[text]{rest}", &text[..first]);
    }
    let lines: Vec<String> = text.lines().map(without_paths).collect();
    let text = nameless(&lines.join("\n"));
    text.chars().take(LONGEST).collect()
}

/// A path may have spaces and ends nobody knows where. Only the reason behind the last colon stays.
fn without_paths(line: &str) -> String {
    let own = ["character.toml", "drawing.svg"];
    let ends = [".toml", ".svg", ".bonekit", ".png", ".mp4", ".mov"];
    let is_path = |word: &str| {
        let name = word
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        let file = ends.iter().any(|e| name.ends_with(e)) && !own.contains(&&name[..]);
        word.starts_with('~') || word.contains(['/', '\\']) || file
    };
    let mut at = 0;
    for word in line.split_inclusive(char::is_whitespace) {
        if is_path(word.trim_end()) {
            let rest = &line[at + word.trim_end().trim_end_matches(':').len()..];
            let reason = rest.rfind(": ").map(|i| &rest[i..]);
            let reason = reason.filter(|r| !r.split_whitespace().any(is_path));
            return format!("{}[path]{}", &line[..at], reason.unwrap_or_default());
        }
        at += word.len();
    }
    line.into()
}

/// The place in the code, without the folders of whoever built the program.
fn place(file: &str, line: u32) -> String {
    let parts: Vec<&str> = file.split(['/', '\\']).collect();
    let last = parts[parts.len().saturating_sub(4)..].join("/");
    format!("{last}:{line}")
}

/// A second since 1970 as a day and a time, in UTC.
fn moment(second: u64) -> String {
    // Years that begin in March end with the day that not every year has.
    let day = second / 86400 + 719_468;
    let (era, day) = (day / 146_097, day % 146_097);
    let year = (day - day / 1460 + day / 36524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let day = day - (153 * month + 2) / 5 + 1;
    let month = if month < 10 { month + 3 } else { month - 9 };
    let year = era * 400 + year + u64::from(month < 3);
    let (hour, minute) = (second / 3600 % 24, second / 60 % 60);
    format!("{year}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

/// Writes a crash of the window down for the next start. It is still seen as before. A panic beside the window does not
/// end the editor, so it is only kept for a report. Nothing in the editor catches one on purpose: `bonekit` does, which
/// is a program of its own.
pub fn notice_crashes() {
    static WRITTEN: AtomicBool = AtomicBool::new(false);
    // All that can be asked before, so that little is left to do in a panic.
    let window = std::thread::current().id();
    let folder = settings::folder();
    let system = system();
    let _ = (homes(), users());
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let time = moment(now.map_or(0, |n| n.as_secs()));
        let place = info.location().map(|l| place(l.file(), l.line()));
        let text = format!(
            "message: {}\nplace: {}\ntime: {time}\nversion: {}\nsystem: {system}\n",
            private(info.payload_as_str().unwrap_or_default()),
            place.unwrap_or_default(),
            env!("CARGO_PKG_VERSION"),
        );
        if std::thread::current().id() != window {
            // Nobody waits in a panic.
            if let Ok(mut last) = LAST.try_lock() {
                *last = text;
            }
        } else if !WRITTEN.swap(true, Ordering::Relaxed)
            && let Some(folder) = &folder
        {
            // Only the first one says what went wrong. Another one can follow from it.
            let _ = std::fs::create_dir_all(folder);
            let _ = std::fs::write(folder.join(CRASH), text);
        }
        before(info);
    }));
}

/// What was written down of a crash that nobody has seen yet. From then on it has been seen, also by another window. The
/// file may be cut off or hold anything.
pub fn new_crash() -> Option<String> {
    let folder = settings::folder()?;
    let seen = folder.join(SEEN);
    std::fs::rename(folder.join(CRASH), &seen).ok()?;
    let bytes = std::fs::read(seen).unwrap_or_default();
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(4 * LONGEST)]);
    let text = text
        .chars()
        .filter(|c| *c == '\n' || !c.is_control() && *c != char::REPLACEMENT_CHARACTER);
    Some(nameless(&text.collect::<String>()))
}

/// What a person reads when there is no window that could say it: the title, and the words.
fn no_window(reason: &str, details: &str) -> [String; 2] {
    let details = private(details);
    let text = format!(
        "{reason}\n\nWhat often helps: install the newest driver of your graphics card, restart the computer, and open the editor again.\n\nIf it stays like this, please tell us, with the lines below:\ngithub.com/mangerik/bonekit/issues or {MAIL}\n\nBonekit Editor {}, {}\n{details}",
        env!("CARGO_PKG_VERSION"),
        system(),
    );
    ["Bonekit Editor cannot open its window".into(), text]
}

/// Says why the window cannot be opened, in the terminal and in a box of the system. On Linux the box needs `zenity`,
/// which most desktops have.
pub fn cannot_open(why: &eframe::Error) {
    let reason = match why {
        eframe::Error::Wgpu(_) | eframe::Error::AppCreation(_) => {
            "No graphics driver was found that the editor can draw with."
        }
        _ => "The system did not give the editor a window.",
    };
    tell(&no_window(reason, &why.to_string()));
}

/// The same when it crashed before the window was there.
pub fn crashed_before_it_opened(message: &str) {
    let reason = "The editor crashed before its window was there.";
    tell(&no_window(reason, message));
}

fn tell([title, text]: &[String; 2]) {
    eprintln!("error: {title}\n\n{text}");
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title(title)
        .set_description(text)
        .show();
}

#[cfg(test)]
mod tests {
    use super::*;

    const FORM: &str = include_str!("../../.github/ISSUE_TEMPLATE/bug.yml");

    fn full() -> Report {
        Report {
            what: "Café #1 & more: 100% a+b=c?\nand then".into(),
            graphics: "A card, Metal".into(),
            ..Report::new(String::new(), "", "time: now\nmessage: it broke")
        }
    }

    /// What a browser reads out of an address.
    fn field(address: &str, name: &str) -> Option<String> {
        let (_, all) = address.split_once('?')?;
        let mut all = all.split('&').filter_map(|f| f.split_once('='));
        let value = all.find(|f| f.0 == name)?.1;
        let mut bytes = vec![];
        let mut rest = value.bytes();
        while let Some(b) = rest.next() {
            bytes.push(match b {
                b'%' => {
                    let two = [rest.next()?, rest.next()?];
                    u8::from_str_radix(std::str::from_utf8(&two).ok()?, 16).ok()?
                }
                b => b,
            });
        }
        String::from_utf8(bytes).ok()
    }

    #[test]
    fn letters_and_signs_arrive_as_they_were_written() {
        let report = full();
        let form = report.form();
        assert!(
            form.starts_with("https://github.com/mangerik/bonekit/issues/new?template=bug.yml&")
        );
        assert!(form.contains("Caf%C3%A9%20%231%20%26%20more"), "{form}");
        assert_eq!(field(&form, "what").as_ref(), Some(&report.what));
        assert_eq!(field(&form, "version").unwrap(), env!("CARGO_PKG_VERSION"));
        assert_eq!(field(&form, "output").unwrap(), report.error);
        let system = field(&form, "system").unwrap();
        assert!(system.ends_with(&format!("{}; A card, Metal", std::env::consts::ARCH)));
        let letter = report.letter();
        assert!(letter.starts_with("mailto:erik@bonekit.com?subject=Bonekit%20Editor"));
        let body = field(&letter, "body").unwrap();
        assert_eq!(body.replace("\r\n", "\n"), report.text());
        // Nothing that would end the address, or be read by a shell.
        let fine = |c: char| c.is_ascii_alphanumeric() || "-._~%:/?&=@".contains(c);
        assert!(form.chars().chain(letter.chars()).all(fine));
    }

    #[test]
    fn the_form_on_github_has_every_field() {
        let form = full().form();
        let part = |id: &str| {
            let begin = FORM.split_once(&format!("id: {id}\n"));
            let begin = begin.unwrap_or_else(|| panic!("no field {id}")).1;
            begin.split("\n  - type:").next().unwrap()
        };
        let (_, fields) = form.split_once("bug.yml&").unwrap();
        let ids: Vec<&str> = fields
            .split('&')
            .map(|f| f.split_once('=').unwrap().0)
            .collect();
        assert_eq!(ids, ["what", "where", "version", "system", "output"]);
        assert!(ids.iter().all(|id| !part(id).is_empty()));
        assert!(part("where").contains(&format!("- {}\n", field(&form, "where").unwrap())));
        // The person is not stopped by one that the editor does not fill in.
        let all = FORM
            .split("id: ")
            .skip(1)
            .map(|f| f.split('\n').next().unwrap());
        for id in all.filter(|id| part(id).contains("required: true")) {
            assert!(ids.contains(&id), "{id} has to be filled in by hand");
        }
    }

    #[test]
    fn an_address_that_is_too_long_is_shortened_and_the_copy_is_not() {
        let short = full();
        assert!(!short.fitting(Report::form).1 && !short.fitting(Report::letter).1);
        let long = Report {
            what: "é\n".repeat(4000),
            error: "x".repeat(5000),
            ..full()
        };
        for way in [Report::form, Report::letter] {
            let (address, cut) = long.fitting(way);
            assert!(cut && address.len() <= MOST, "{}", address.len());
            assert!(address.len() > MOST / 2, "much more would fit");
            assert!(address.contains(&encoded("[shortened")));
        }
        let kept = field(&long.fitting(Report::form).0, "version").unwrap();
        assert_eq!(kept, long.version);
        assert!(long.text().contains(long.what.trim()) && long.text().contains(&long.error));
    }

    #[test]
    fn nothing_private_goes_along() {
        // Zebulon Quux has a character named grumbold in a folder named "Secret Game".
        for message in [
            "/Users/zebulon/Secret Game/grumbold/character.toml cannot be saved: No space left",
            "cannot open C:\\Users\\Zebulon\\Secret Game\\grumbold.png",
            "Zebulon was here, and so was ZEBULON",
            "it needs grumbold.bonekit",
            "called `Result::unwrap()` on an `Err` value: Os { code: 2, message: \"grumbold\" }",
            "byte index 3 is out of bounds of `[clip.grumbold]\nsay = \"Secret` and `Game\"`",
            "assertion `left == right` failed\n  left: \"grumbold\"\n right: \"a \\\"Secret\\\" Game\"",
            "a quote that never ends: `grumbold",
            "error in ../Secret Game/grumbold/x: at line 3",
        ] {
            let error = private(message);
            let card = AdapterInfo {
                driver: "zebulon".into(),
                driver_info: "of /Users/zebulon/x".into(),
                ..AdapterInfo::new(eframe::wgpu::DeviceType::Cpu, eframe::wgpu::Backend::Gl)
            };
            let report = Report::new(String::new(), &graphics(&card), &error);
            for text in [report.text(), report.form(), report.letter()] {
                let text = text.to_lowercase();
                for word in ["zebulon", "grumbold", "secret"] {
                    assert!(!text.contains(word), "{message} became {text}");
                }
            }
        }
        // What helps stays.
        let says = private("/Users/zebulon/a b/character.toml cannot be saved: No space left");
        assert_eq!(says, "[path]: No space left");
        let says = private("character.toml cannot be saved: No space left (os error 28)");
        assert_eq!(
            says,
            "character.toml cannot be saved: No space left (os error 28)"
        );
        let says = private("called `Option::unwrap()` on a `None` value");
        assert_eq!(says, "called Option::unwrap() on a None value");
    }

    #[test]
    fn the_home_folder_is_known_in_every_way_to_write_it() {
        let ways = ways_to_write("C:\\Users\\Zeb\\");
        for text in [
            "in C:\\Users\\Zeb\\x",
            "in C:/users/zeb/x",
            "in C:\\\\Users\\\\Zeb\\\\x",
        ] {
            let says = replaced(text, &ways);
            assert!(says.starts_with("in ~") && says.ends_with('x'), "{says}");
        }
        assert_eq!(replaced("C:/Users/Zebra é", &ways), "C:/Users/Zebra é");
        assert!(ways_to_write("/").is_empty() && ways_to_write("").is_empty());
    }

    #[test]
    fn no_text_stops_it() {
        // In a panic a second one would end the program without a word.
        let parts = [
            "é", "`", "\"", "/", "~", ": ", " ", "\n", "\\", "zebulon", "İ", "\u{1}", "a.svg",
        ];
        let mut seed = 7_u64;
        for _ in 0..20_000 {
            let mut text = String::new();
            for _ in 0..8 {
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                text += parts[(seed >> 33) as usize % parts.len()];
            }
            assert!(!private(&text).contains("zebulon/"));
        }
        assert_eq!(private(&"x".repeat(99_999)).len(), LONGEST);
    }

    #[test]
    fn a_second_has_a_day() {
        assert_eq!(moment(0), "1970-01-01 00:00 UTC");
        assert_eq!(moment(951_782_399), "2000-02-28 23:59 UTC");
        assert_eq!(moment(951_782_400), "2000-02-29 00:00 UTC");
        assert_eq!(moment(1_830_297_599), "2027-12-31 23:59 UTC");
        assert_eq!(moment(4_107_542_400), "2100-03-01 00:00 UTC");
    }

    #[test]
    fn the_place_of_a_crash_names_no_folder_of_a_builder() {
        let long = "/Users/zebulon/.cargo/registry/src/index-1/egui-0.38.1/src/a.rs";
        assert_eq!(place(long, 7), "index-1/egui-0.38.1/src/a.rs:7");
        assert_eq!(place("src\\app.rs", 7), "src/app.rs:7");
    }

    #[test]
    fn says_why_there_is_no_window_and_what_to_do() {
        let [title, text] = no_window("No driver.", "no /Users/zebulon/x");
        assert_eq!(title, "Bonekit Editor cannot open its window");
        for part in [
            "No driver.",
            "newest driver",
            "erik@bonekit.com",
            "/issues",
            "no [path]",
        ] {
            assert!(text.contains(part), "{text}");
        }
    }
}
