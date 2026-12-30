//! The fonts of this computer, for words in a drawing. They are only read here: nothing about them leaves the computer,
//! and none of them goes into a file.

use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use bonekit_words::{Allowed, Cut};
use fontique::{Collection, CollectionOptions, FontInfo, FontInfoOverride, FontStyle};

/// The names are read by the system when somebody asks for the first one.
static SYSTEM: Mutex<Option<Collection>> = Mutex::new(None);

/// A test has said which there are.
static SAID: AtomicBool = AtomicBool::new(false);

/// A font of this computer.
pub struct Found {
    pub name: String,
    /// Its maker does not say that it may not stand in other files.
    pub allowed: bool,
}

/// The list of them, once it is there.
pub type Finds = Arc<OnceLock<Vec<Found>>>;

fn with<T>(f: impl FnOnce(&mut Collection) -> T) -> T {
    let mut system = SYSTEM.lock().unwrap_or_else(PoisonError::into_inner);
    let new = || {
        Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        })
    };
    f(system.get_or_insert_with(new))
}

fn cut(font: &FontInfo) -> Option<Cut> {
    Some(Cut {
        weight: f64::from(font.weight().value()).round(),
        bytes: Arc::new(font.load(None)?),
        index: font.index(),
    })
}

/// The upright files of a font in its usual width, or what comes nearest to them.
fn find(name: &str) -> Vec<Cut> {
    let Some(family) = with(|c| c.family_by_name(name)) else {
        return vec![];
    };
    let far = |f: &FontInfo| {
        let leans = f.style() != FontStyle::Normal;
        (leans, (f.width().ratio() - 1.0).abs())
    };
    let nearer = |a: &(bool, f32), b: &(bool, f32)| a.partial_cmp(b).unwrap_or(Ordering::Equal);
    let Some(near) = family.fonts().iter().map(far).min_by(nearer) else {
        return vec![];
    };
    let near = family.fonts().iter().filter(|f| far(f) == near);
    near.filter_map(cut).collect()
}

/// Lets words have the fonts of this computer.
pub fn lend() {
    bonekit_words::lend(find);
}

/// Reads which fonts there are now. With hundreds of them this takes a moment, so nobody waits for it.
pub fn look() -> Finds {
    let finds = Finds::default();
    let to = finds.clone();
    std::thread::spawn(move || {
        if !SAID.load(Relaxed) {
            with(|c| c.load_system_fonts());
        }
        let mut names: Vec<String> = with(|c| c.family_names().map(String::from).collect());
        // What begins with a dot is only for the system itself.
        names.retain(|n| !n.starts_with(['.', '@']) && !ours(n));
        names.sort_by_key(|n| n.to_lowercase());
        names.dedup();
        let found = names.into_iter().filter_map(|name| {
            let family = with(|c| c.family_by_name(&name))?;
            let font = bonekit_words::read(&cut(family.default_font()?)?)?;
            match bonekit_words::allowed(&font) {
                Allowed::NoLetters => None,
                allowed => Some(Found {
                    name,
                    allowed: allowed == Allowed::Yes,
                }),
            }
        });
        let _ = to.set(found.collect());
        bonekit_words::look_again();
    });
    finds
}

fn ours(name: &str) -> bool {
    bonekit_words::FACES.iter().any(|f| f.name == name)
}

/// For tests: these files under these names are all fonts of the computer.
pub fn instead(files: Vec<(&str, Vec<u8>)>) {
    let mut collection = Collection::new(CollectionOptions {
        shared: false,
        system_fonts: false,
    });
    for (name, bytes) in files {
        let named = FontInfoOverride {
            family_name: Some(name),
            ..Default::default()
        };
        collection.register_fonts(bytes.into(), Some(named));
    }
    SAID.store(true, Relaxed);
    *SYSTEM.lock().unwrap_or_else(PoisonError::into_inner) = Some(collection);
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use bonekit_words::{Align, Words, face, form};

    /// Whatever fonts this computer has: each that is offered can be used.
    #[test]
    fn every_font_of_the_list_writes() {
        super::lend();
        let start = Instant::now();
        let finds = super::look();
        let found = finds.wait();
        println!("{} fonts in {:?}", found.len(), start.elapsed());
        for font in found.iter().filter(|f| f.allowed) {
            let start = Instant::now();
            let one = face(&font.name).unwrap_or_else(|| panic!("{} is not there", font.name));
            assert!(!one.ours() && !one.steps().is_empty(), "{}", font.name);
            let words = Words {
                text: "Buy now".into(),
                font: font.name.clone(),
                size: 20.0,
                weight: one.weight(600.0),
                spacing: 0.0,
                align: Align::Left,
            };
            let new = form(&words).unwrap();
            if one.lacks(&words.text).is_empty() {
                // Some fonts take two letters together.
                let written: String = new.letters.iter().map(|l| &l.text[..]).collect();
                assert_eq!(written, "Buynow", "{}", font.name);
            }
            let took = start.elapsed().as_millis();
            if took > 20 {
                println!("{}: {took} ms", font.name);
            }
        }
    }
}
