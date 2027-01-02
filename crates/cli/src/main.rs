mod beside;
mod bytes;
mod drawing;
mod film;
mod gate;
mod guide;
mod letters;
mod look;
mod mcp;
mod mp4;
#[cfg(test)]
mod pictures;
mod ready;
mod recolor;
mod text;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

use bonekit_core::{Begin, Character, Count, Problem};
use look::Order;

const HELP: &str = "\
Turns a character folder (drawing.svg and character.toml) into one character file.

  bonekit build <folder>... [-o <place>]   writes <folder name>.bonekit into the folder itself, or into <place>:
                                           another folder, or a file name that ends in .bonekit
  bonekit check <folder>...                only looks for mistakes, and for what looks like an oversight. Writes nothing
      --json                               for build and check: one object with ok, problems and hints, for programs
  bonekit look <folder> [-o <picture.png>]
                                           paints the character as drawn and every clip once, and says in words what it
                                           shows, with the hints of check. Without -o only the words. --help says more
      --clip <name>[,<name>...]            this clip instead, moment by moment from beginning to end, or up to 4
      --moments <number>                   of the clip, 8 without it; 1 shows the moment that tells most
      --size <px>                          of each moment, 320 without it, at most 1000
      --picture                            the picture that it is made after, and the drawing beside it, large
      --joints                             names every joint, and adds a ruler in the units of the drawing
      --left                               facing left
      --part <id>                          one part of drawing.svg large, as the file has it
  bonekit look <film> [-o <picture.png>]   paints moments of an .mp4 or .mov film with their seconds, so that an agent
                                           can imitate its movement. --moments and --size as above
      --from <second>  --to <second>       this part of the film, at most 10 s
  bonekit new <folder>                     makes a folder with a small character to start from
      --mascot                             a mascot, which stands and plays clips such as a wave, and not one for a game
      --switch                             a drawn switch for a web page, still until something happens
      --loader                             a loader for a web page
      --from <name>                        a finished one for a web page, with the HTML that puts it there:
                                           switch, night, checkbox, heart, star, slider, progress, loader, dots,
                                           menu, search, send, bell, bin, copy, download, refresh, play, button.
                                           bonekit guide take says what each one is
      --picture <file.png>                 with --mascot: begins as this picture, traced, with no clips yet
  bonekit text <folder> \"<words>\" --at <x,y> --size <n> [--id <name>]
                                           puts words into the drawing as shapes that can be written again, with
                                           --into <part> into a part that moves. --help names the
                                           fonts and the rest
  bonekit text <folder> \"<words>\" --id <name>
                                           says something else with the words that are there
  bonekit move <folder>                    lists the ready-made movements that fit the character: wave, nod, cheer, laugh
                                           and more, and why the others do not
  bonekit move <folder> <movement>         writes one into character.toml as a clip, fitted to its joints, to be changed
                                           like any other. --arm, --size and --speed: --help says more
  bonekit recolor <folder> <colour> --clip <name>
                                           lets the character pass over to another colour in this one clip, and back.
                                           --part, --from, --to and --stay: --help says more
  bonekit guide [<topic>]                  how to make a character that is worth looking at, for agents and for people.
                                           Recipes for a wish: wish, face, gesture, walk, strike, leap, character,
                                           cut, peek. To look up: drawing, data, movement, example, game, mascot,
                                           button, take, ui, follow, picture, alive
  bonekit look examples -o <picture.png>   five finished characters and the finished things for a page, to see the finish
                                           that is expected
  bonekit mcp [<project folder>]           connects an agent by the Model Context Protocol. bonekit mcp --help says how
  bonekit watch <folder>... [-o <place>]   builds, and builds again whenever a drawing or its data changes
  bonekit --version";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|a| &a[..]).collect();
    match words[..] {
        ["build" | "check", ref rest @ ..] if rest.contains(&"--json") => {
            let rest: Vec<&str> = rest.iter().copied().filter(|w| *w != "--json").collect();
            match (words[0], build_arguments(&rest)) {
                ("build", Some((folders, out))) => in_json(&folders, |f| Some(target(f, out))),
                ("check", Some((folders, None))) => in_json(&folders, |_| None),
                _ => usage(),
            }
        }
        ["build", ref rest @ ..] => match build_arguments(rest) {
            Some((folders, out)) => each(&folders, |folder| build(folder, out)),
            None => usage(),
        },
        ["watch", ref rest @ ..] => match build_arguments(rest) {
            Some((folders, out)) => watch(&folders, out),
            None => usage(),
        },
        ["new", folder] if are_folders(&[folder]) => new(Path::new(folder), Begin::Game),
        ["new", folder, what @ ("--mascot" | "--switch" | "--loader")]
        | ["new", what @ ("--mascot" | "--switch" | "--loader"), folder]
            if are_folders(&[folder]) =>
        {
            let begin = match what {
                "--mascot" => Begin::Mascot,
                "--switch" => Begin::Switch,
                _ => Begin::Loader,
            };
            new(Path::new(folder), begin)
        }
        ["new", folder, "--from", name] | ["new", "--from", name, folder]
            if are_folders(&[folder, name]) =>
        {
            match bonekit_core::Finished::named(name) {
                Ok(one) => new(Path::new(folder), Begin::Finished(one)),
                Err(text) => {
                    eprintln!("error: {text}");
                    ExitCode::FAILURE
                }
            }
        }
        ["new", folder, "--mascot", "--picture", picture]
        | ["new", "--mascot", "--picture", picture, folder]
        | ["new", folder, "--picture", picture, "--mascot"]
            if are_folders(&[folder, picture]) =>
        {
            match from_picture(Path::new(folder), Path::new(picture)) {
                Ok(text) => {
                    println!("{text}");
                    ExitCode::SUCCESS
                }
                Err(text) => {
                    eprintln!("error: {text}");
                    ExitCode::FAILURE
                }
            }
        }
        ["check", ref folders @ ..] if are_folders(folders) => each(folders, check),
        ["look", ref rest @ ..] if rest.iter().any(|w| ["--help", "-h"].contains(w)) => {
            println!("{}", look::HELP);
            ExitCode::SUCCESS
        }
        ["look", ref rest @ ..] => match Order::read(rest) {
            Ok(order) => look(&order),
            Err(text) => wrong(&text),
        },
        ["move", ref rest @ ..]
            if rest.is_empty() || rest.iter().any(|w| ["--help", "-h"].contains(w)) =>
        {
            println!("{}", ready::HELP);
            ExitCode::SUCCESS
        }
        ["move", ref rest @ ..] => match ready::Ask::read(rest) {
            Ok(ask) => match ready::write(Path::new(&ask.folder), &ask) {
                Ok(text) => {
                    println!("{text}");
                    ExitCode::SUCCESS
                }
                Err(text) => {
                    eprintln!("error: {text}");
                    ExitCode::FAILURE
                }
            },
            Err(text) => wrong(&text),
        },
        ["recolor", ref rest @ ..]
            if rest.is_empty() || rest.iter().any(|w| ["--help", "-h"].contains(w)) =>
        {
            println!("{}", recolor::HELP);
            ExitCode::SUCCESS
        }
        ["recolor", ref rest @ ..] => match recolor::Ask::read(rest) {
            Ok(ask) => match recolor::write(Path::new(&ask.folder), &ask) {
                Ok(text) => {
                    println!("{text}");
                    ExitCode::SUCCESS
                }
                Err(text) => {
                    eprintln!("error: {text}");
                    ExitCode::FAILURE
                }
            },
            Err(text) => wrong(&text),
        },
        ["text", ref rest @ ..]
            if rest.is_empty() || rest.iter().any(|w| ["--help", "-h"].contains(w)) =>
        {
            println!("{}", text::help());
            ExitCode::SUCCESS
        }
        ["text", ref rest @ ..] => match text::Ask::read(rest) {
            Ok(ask) => match text::write(Path::new(&ask.folder), &ask) {
                Ok(said) => {
                    println!("{said}");
                    ExitCode::SUCCESS
                }
                Err(text) => {
                    eprintln!("error: {text}");
                    ExitCode::FAILURE
                }
            },
            Err(text) => wrong(&text),
        },
        ["guide"] => guide(None),
        ["guide", topic] => guide(Some(topic)),
        ["mcp", "--help" | "-h"] => {
            println!("{}", mcp::HELP);
            ExitCode::SUCCESS
        }
        ["mcp"] => mcp::serve(None, None).unwrap_or_else(|text| wrong(&text)),
        ["mcp", folder] if are_folders(&[folder]) => {
            mcp::serve(Some(folder), None).unwrap_or_else(|text| wrong(&text))
        }
        ["mcp", folder, "--films", films] if are_folders(&[folder, films]) => {
            mcp::serve(Some(folder), Some(films)).unwrap_or_else(|text| wrong(&text))
        }
        ["gate", ref rest @ ..] if rest.iter().any(|w| ["--help", "-h"].contains(w)) => {
            println!("{}", gate::HELP);
            ExitCode::SUCCESS
        }
        ["gate", ref rest @ ..] => {
            let rest: Vec<&str> = rest.iter().copied().filter(|w| *w != "--json").collect();
            let (from, to, credit) = match rest[..] {
                [from, to] => (from, to, None),
                [from, to, "--credit", file] => (from, to, Some(Path::new(file))),
                _ => return wrong("gate needs two folders"),
            };
            if !are_folders(&[from, to]) {
                return wrong("gate needs two folders");
            }
            match gate::run(Path::new(from), Path::new(to), credit) {
                Ok((said, passed)) => {
                    println!("{said}");
                    ExitCode::from(u8::from(!passed))
                }
                Err(text) => wrong(&text),
            }
        }
        ["--version" | "-V"] => {
            println!("bonekit {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["--help" | "-h" | "help"] => {
            println!("{HELP}");
            ExitCode::SUCCESS
        }
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("{HELP}");
    ExitCode::from(2)
}

fn wrong(text: &str) -> ExitCode {
    eprintln!("error: {text}. See bonekit --help");
    ExitCode::from(2)
}

fn are_folders(words: &[&str]) -> bool {
    !words.is_empty() && words.iter().all(|w| !w.starts_with('-'))
}

/// The folders, and what follows `-o`.
fn build_arguments<'a>(words: &[&'a str]) -> Option<(Vec<&'a str>, Option<&'a Path>)> {
    let mut folders = words.to_vec();
    let mut out = None;
    if let Some(i) = words.iter().position(|w| ["-o", "--output"].contains(w)) {
        out = Some(Path::new(*words.get(i + 1)?));
        folders.drain(i..i + 2);
    }
    let one_file = out.is_some_and(is_character_file);
    (are_folders(&folders) && (folders.len() == 1 || !one_file)).then_some((folders, out))
}

fn is_character_file(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "bonekit")
}

/// Goes on after a folder that fails, so one run shows every mistake.
fn each(folders: &[&str], step: impl Fn(&Path) -> bool) -> ExitCode {
    let failed = folders.iter().filter(|f| !step(Path::new(f))).count();
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

fn compile(folder: &Path) -> Result<Character, Vec<Problem>> {
    bonekit_core::compile_folder(folder)
}

/// Prints every mistake.
fn compile_or_tell(folder: &Path) -> Option<Character> {
    compile(folder)
        .map_err(|problems| {
            for p in &problems {
                eprintln!("error: {p}");
            }
            eprintln!("{} problem(s), nothing was written", problems.len());
        })
        .ok()
}

/// What `--json` prints, and what the server answers.
#[derive(serde::Serialize, Default)]
struct Report {
    ok: bool,
    /// The files that were written.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    built: Vec<String>,
    /// Each of them stops a build.
    problems: Vec<Problem>,
    /// Worth a look, and no reason to stop.
    hints: Vec<Problem>,
    /// How much is drawn in each character that can be built.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    drawn: Vec<Drawn>,
    /// Said by the server about a new character that is still thin. No hint, because the editor counts those for a person.
    /// That a folder holds only a drawing.
    #[serde(skip_serializing_if = "Option::is_none")]
    note: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    unfinished: Option<String>,
}

/// Shapes and colours of a finished character, see skills/bonekit/recipes/character.md.
const FINISHED: Count = Count {
    shapes: 150,
    colours: 50,
};
/// For a small model. One that is asked for more adds small things in place of a face, or ends with nothing that builds.
const FINISHED_SMALL: Count = Count {
    shapes: 60,
    colours: 25,
};

/// For a mascot that is drawn flat, where more would only be dots.
const FINISHED_FLAT: Count = Count {
    shapes: 35,
    colours: 13,
};

/// `bonekit-ai` knows its model, and sets this for the small ones.
fn is_small() -> bool {
    std::env::var_os("BONEKIT_SMALL_MODEL").is_some()
}

#[derive(serde::Serialize)]
struct Drawn {
    folder: String,
    /// Of the whole drawing, with the face, the effects and the dust.
    #[serde(flatten)]
    count: Count,
    parts: Vec<DrawnPart>,
}

#[derive(serde::Serialize)]
struct DrawnPart {
    name: String,
    #[serde(flatten)]
    count: Count,
}

/// Counts the shapes and colours, as an agent would otherwise do with `grep`.
fn drawn(folder: &Path, built: &Character) -> Option<Drawn> {
    let drawing = std::fs::read_to_string(folder.join("drawing.svg")).ok()?;
    let arts: Vec<&str> = built.parts.iter().map(|p| &p.art[..]).collect();
    let (count, parts) = bonekit_core::count(&drawing, &arts)?;
    let names = built.parts.iter().map(|p| p.name.clone());
    Some(Drawn {
        folder: folder.display().to_string(),
        count,
        parts: names
            .zip(parts)
            .map(|(name, count)| DrawnPart { name, count })
            .collect(),
    })
}

impl Report {
    /// Writes the character file if there is a place for it.
    fn add(&mut self, folder: &Path, out: Option<&Path>) {
        if out.is_none() && drawing::is_alone(folder) {
            match drawing::read(folder) {
                Ok(read) => self.hints.extend(read.hints),
                Err(problem) => self.problems.push(*problem),
            }
            self.note = Some(drawing::ALONE);
            let text = std::fs::read_to_string(folder.join("drawing.svg")).unwrap_or_default();
            let count = bonekit_core::count(&text, &[]);
            self.drawn.extend(count.map(|(count, _)| Drawn {
                folder: folder.display().to_string(),
                count,
                parts: vec![],
            }));
            self.ok = self.problems.is_empty();
            return;
        }
        let built = match compile(folder) {
            Ok(built) => built,
            Err(problems) => return self.problems.extend(problems),
        };
        if let Some(out) = out {
            match bonekit_core::replace_file(out, &built.bytes) {
                Ok(()) => self.built.push(out.display().to_string()),
                Err(e) => self.problems.push(Problem {
                    file: out.display().to_string(),
                    line: None,
                    text: format!("cannot be written: {e}"),
                    about: None,
                }),
            }
        }
        self.hints.extend(hints(folder, &built));
        self.drawn.extend(drawn(folder, &built));
        self.ok = self.problems.is_empty();
    }

    fn json(&self) -> String {
        serde_json::to_string_pretty(self).expect("it holds only text and numbers")
    }
}

fn in_json(folders: &[&str], out: impl Fn(&Path) -> Option<PathBuf>) -> ExitCode {
    let mut report = Report::default();
    for folder in folders.iter().map(Path::new) {
        report.add(folder, out(folder).as_deref());
    }
    println!("{}", report.json());
    ExitCode::from(u8::from(!report.ok))
}

fn player(built: &Character) -> bonekit_play::Character {
    let c = bonekit_play::Character::read(&built.bytes);
    c.expect("the player reads what the compiler writes")
}

/// The picture and its words, and below them what `bonekit check` would say.
fn looked(order: &Order, built: &Character) -> Result<look::Seen, String> {
    let mut seen = look::look(&std::sync::Arc::new(player(built)), built.origin, order)?;
    let hints = hints(order.folder, built);
    for hint in &hints {
        seen.words += &format!("hint: {hint}\n");
    }
    if hints.is_empty() {
        seen.words += "check finds no mistakes and no hints\n";
    }
    if let Some(asked) = &seen.asked {
        seen.words += &format!("{asked}\n");
    }
    Ok(seen)
}

fn hints(folder: &Path, built: &Character) -> Vec<Problem> {
    let drawing = std::fs::read_to_string(folder.join("drawing.svg")).unwrap_or_default();
    bonekit_hints::find(folder, &drawing, built, &player(built))
}

fn check(folder: &Path) -> bool {
    if drawing::is_alone(folder) {
        return match drawing::read(folder) {
            Ok(read) => {
                println!("{} is fine, and {}", folder.display(), drawing::ALONE);
                read.hints.iter().for_each(|h| println!("hint: {h}"));
                true
            }
            Err(problem) => {
                eprintln!("error: {problem}");
                false
            }
        };
    }
    let Some(c) = compile_or_tell(folder) else {
        return false;
    };
    println!(
        "{} is fine: {} bones, {} triangles",
        folder.display(),
        c.bones,
        c.triangles
    );
    for hint in hints(folder, &c) {
        println!("hint: {hint}");
    }
    true
}

fn build(folder: &Path, out: Option<&Path>) -> bool {
    let start = Instant::now();
    let Some(c) = compile_or_tell(folder) else {
        return false;
    };
    let out = target(folder, out);
    if let Err(e) = bonekit_core::replace_file(&out, &c.bytes) {
        eprintln!("error: {}: cannot be written: {e}", out.display());
        return false;
    }
    println!(
        "built {}: {} bones, {} meshes, {} triangles, {} KB, {} ms",
        out.display(),
        c.bones,
        c.meshes,
        c.triangles,
        c.bytes.len() / 1024,
        start.elapsed().as_millis()
    );
    // The other hints are about looks. This one is about something written that the file does not hold.
    let lost = |h: &&Problem| h.about.as_ref().is_some_and(|a| a.code == "never-hits");
    for hint in c.hints.iter().filter(lost) {
        println!("hint: {hint}");
    }
    true
}

fn guide(topic: Option<&str>) -> ExitCode {
    let Some(text) = guide::guide(topic) else {
        return wrong(guide::NO_SUCH_TOPIC);
    };
    // Whoever reads only the first lines, as `head` does, closes the door early. That is no mistake.
    let _ = std::io::stdout().write_all(text.as_bytes());
    ExitCode::SUCCESS
}

fn look(order: &Order) -> ExitCode {
    if guide::are_examples(order.folder) {
        print!("{}", guide::ABOUT_EXAMPLES);
        return match order.out {
            Some(out) => save(out, guide::EXAMPLES),
            None => ExitCode::SUCCESS,
        };
    }
    if film::is_film(order.folder) {
        return match film::look(order) {
            Ok(seen) => show(order, &seen),
            Err(text) => {
                eprintln!("error: {text}");
                ExitCode::FAILURE
            }
        };
    }
    if order.part.is_some() || drawing::is_alone(order.folder) {
        return match drawn_alone(order) {
            Ok(seen) => show(order, &seen),
            Err(text) => {
                eprintln!("error: {text}");
                ExitCode::FAILURE
            }
        };
    }
    let Some(built) = compile_or_tell(order.folder) else {
        return ExitCode::FAILURE;
    };
    let seen = match looked(order, &built) {
        Ok(seen) => seen,
        Err(text) => return wrong(&text),
    };
    show(order, &seen)
}

/// What only reads the drawing: all of one that is alone, or a part of any.
fn drawn_alone(order: &Order) -> Result<look::Seen, String> {
    drawing::look(
        order,
        &drawing::read(order.folder).map_err(|p| p.to_string())?,
    )
}

fn show(order: &Order, seen: &look::Seen) -> ExitCode {
    print!("{}", seen.words);
    match order.out.zip(seen.png.as_ref()) {
        Some((out, png)) => save(out, png),
        None => ExitCode::SUCCESS,
    }
}

fn save(out: &Path, png: &[u8]) -> ExitCode {
    if let Err(e) = bonekit_core::replace_file(out, png) {
        eprintln!("error: {}: cannot be written: {e}", out.display());
        return ExitCode::FAILURE;
    }
    println!("painted {}, {} KB", out.display(), png.len() / 1024);
    ExitCode::SUCCESS
}

fn new(folder: &Path, begin: Begin) -> ExitCode {
    if let Err(text) = bonekit_core::make_folder(folder, begin) {
        eprintln!("error: {text}");
        return ExitCode::FAILURE;
    }
    let place = folder.display();
    if let Begin::Finished(one) = begin {
        println!("{}", taken(folder, one));
        return ExitCode::SUCCESS;
    }
    println!("made {place}: drawing.svg is the character, character.toml its joints and movements");
    let (into, guide) = match begin {
        Begin::Game => ("folder of characters in your Godot project", "guide"),
        Begin::Mascot => ("folder of your web page or Godot project", "guide"),
        _ => ("folder of your web page", "guide ui"),
    };
    println!("next: bonekit build {place} -o <{into}>");
    println!("how a good one is made, for agents and for people: bonekit {guide}");
    ExitCode::SUCCESS
}

/// What there is to do with a finished component.
fn taken(folder: &Path, one: &bonekit_core::Finished) -> String {
    let place = folder.display();
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    format!(
        "made {place}: {}. Its colours are in <style> at the top of drawing.svg.
next: bonekit build {place} -o <folder of your web page>, and copy {place}/drawn.css, bonekit.js and bonekit.wasm there.
In the page, once:
<link rel=\"stylesheet\" href=\"drawn.css\">
<script type=\"module\" src=\"bonekit.js\"></script>
And where it goes, also in {place}/use.html:
{}
bonekit.js and bonekit.wasm are in bonekit-web-player.zip on https://github.com/mangerik/bonekit/releases, from v0.1.0-alpha.8 on.
more about all of this, and how its colours are changed: bonekit guide take",
        one.what,
        one.html(&name).trim_end()
    )
}

/// A mascot that begins as the picture. Says what was made.
fn from_picture(folder: &Path, picture: &Path) -> Result<String, String> {
    let named = |e: String| format!("{}: {e}", picture.display());
    let bytes = std::fs::read(picture).map_err(|e| named(e.to_string()))?;
    let read = beside::read(&bytes).map_err(named)?;
    let shapes = bonekit_core::make_from_picture(folder, &read.pixels(), &bytes)?;
    let place = folder.display();
    Ok(format!(
        "made {place}: drawing.svg is the picture in {shapes} shapes, still in one part, and character.toml has no clips yet.\nnext: bonekit guide picture, which says how it is cut into parts that move"
    ))
}

/// Never ends by itself. A mistake is reported and the last good file stays.
fn watch(folders: &[&str], out: Option<&Path>) -> ExitCode {
    let mut seen = vec![None; folders.len()];
    let mut built = vec![None; folders.len()];
    println!("watching {}, Ctrl+C stops", folders.join(", "));
    loop {
        for (i, folder) in folders.iter().map(Path::new).enumerate() {
            let now = Some(stamps(folder));
            // Waits until two looks agree, because a drawing program may still be writing.
            if now == seen[i] && now != built[i] {
                build(folder, out);
                built[i] = now;
            }
            seen[i] = now;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// When the two files of a character were last written, and how long they are.
fn stamps(folder: &Path) -> [Option<(SystemTime, u64)>; 2] {
    bonekit_core::TEMPLATE.map(|(file, _)| {
        let about = std::fs::metadata(folder.join(file)).ok()?;
        Some((about.modified().ok()?, about.len()))
    })
}

/// Where the character file of a folder goes.
fn target(folder: &Path, out: Option<&Path>) -> PathBuf {
    if let Some(file) = out.filter(|o| is_character_file(o)) {
        return file.into();
    }
    let whole = folder.canonicalize().unwrap_or_default();
    let name = whole.file_name().unwrap_or_default().to_string_lossy();
    out.unwrap_or(folder).join(format!("{name}.bonekit"))
}
