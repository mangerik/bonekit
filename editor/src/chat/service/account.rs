//! The account of Bonekit AI, for its page in the settings: who is signed in, the credits, the models and the past runs.
//! It says what the gateway has sent and works nothing out from it.

use std::time::{Duration, SystemTime};

use super::*;
use crate::start::ago;

/// The past runs, and what a new run would be told. Only asked for while somebody looks at the page.
#[derive(Default)]
pub(super) struct Books {
    /// The numbers of the account have been asked for since.
    pub old: bool,
    asks: Option<Helper>,
    /// The run that the list goes on after, if it is not asked for from its beginning.
    after: Option<String>,
    runs: Option<Vec<Value>>,
    next: Option<String>,
    trouble: Option<Trouble>,
    /// The account answers also when it is paused or the service is off. Only an estimate says so, and it costs nothing.
    probe: Option<Helper>,
    closed: Option<Trouble>,
    signs_out: Option<Helper>,
    /// What there is to say after signing out, or why that did not go.
    parting: Option<[String; 2]>,
}

/// One row of the account.
pub struct Row {
    pub title: String,
    pub says: String,
    pub buttons: Vec<(String, Act)>,
}

/// Everything on the page, in words.
#[derive(Default)]
pub struct Page {
    pub signed_in: bool,
    pub busy: bool,
    pub rows: Vec<Row>,
    /// The code of a sign-in, and the address of its page.
    pub code: Option<[String; 2]>,
    pub credits: Vec<[String; 2]>,
    /// The page where more are bought.
    pub buy: Option<String>,
    /// The name, and what is to be known about it.
    pub models: Vec<[String; 2]>,
    /// The model, what it was for, and what it has cost. None while that is not known.
    pub runs: Option<Vec<[String; 3]>>,
    pub more: bool,
    pub trouble: Option<[String; 2]>,
}

impl Books {
    /// Takes what `bonekit-ai` has said, and what earlier runs have cost into `settled`. True once nobody is signed in any
    /// more.
    fn refresh(&mut self, settled: &mut Vec<Value>) -> bool {
        let mut out = false;
        while let Some(got) = self.asks.as_ref().and_then(Helper::next) {
            match got {
                Got::Message(mut said) if said["event"] == "usage" => {
                    self.trouble = None;
                    let next = said["next"].as_str().map(Into::into);
                    let new = said["runs"].as_array_mut().map(std::mem::take);
                    self.take(new.unwrap_or_default(), next);
                }
                Got::Message(said) => {
                    out |= signed_out(&said);
                    self.trouble = Some(Trouble::new(said));
                }
                Got::Over => self.asks = None,
            }
        }
        while let Some(got) = self.probe.as_ref().and_then(Helper::next) {
            match got {
                Got::Message(said) => {
                    out |= signed_out(&said);
                    let names = ["account_paused", "service_off"];
                    let closed = names.iter().any(|n| said["error"] == *n);
                    self.closed = closed.then(|| Trouble::new(said));
                }
                Got::Over => self.probe = None,
            }
        }
        while let Some(got) = self.signs_out.as_ref().and_then(Helper::next) {
            match got {
                Got::Message(said) if said["event"] == "signed_out" => {
                    let note = said["note"].as_str().map(acp::clean);
                    self.parting = note.map(|n| ["You are signed out".into(), n]);
                    out = true;
                }
                Got::Message(said) if said["event"] == "settled" => settled.push(said),
                Got::Message(mut said) => {
                    if said["error"] == "run_in_progress" {
                        said["error"] = "too_many_runs".into();
                    }
                    self.parting = Some(in_words(&said, ""));
                }
                Got::Over => self.signs_out = None,
            }
        }
        out
    }

    /// Puts the runs that were sent into the list. What the person has read further back stays there.
    fn take(&mut self, new: Vec<Value>, next: Option<String>) {
        let mut all = self.runs.take().unwrap_or_default();
        let at = |run: Option<&Value>| {
            let id = &run?["run_id"];
            all.iter().position(|r| r["run_id"] == *id)
        };
        let goes_on = self.after.take().is_some();
        let known = at(new.last());
        if goes_on {
            all.extend(new);
            self.next = next;
        } else if let Some(last) = known {
            all.splice(..=last, new);
        } else {
            all = new;
            self.next = next;
        }
        self.runs = Some(all);
    }

    fn ask(&mut self, program: &Path, after: Option<&str>, ctx: &egui::Context) {
        self.after = after.map(Into::into);
        // What it says to wait begins anew, should this one bring no answer.
        if let Some(trouble) = &mut self.trouble {
            trouble.at = Instant::now();
        }
        let words = match after {
            Some(next) => vec!["usage", "--after", next],
            None => vec!["usage"],
        };
        match Helper::start(program, &words, false, ctx) {
            Ok(helper) => self.asks = Some(helper),
            Err(why) => self.trouble = Some(Trouble::own(why)),
        }
    }

    pub fn sign_out(&mut self, program: &Path, ctx: &egui::Context) {
        self.parting = None;
        match Helper::start(program, &["sign-out"], false, ctx) {
            Ok(helper) => self.signs_out = Some(helper),
            Err(why) => self.parting = Some(in_words(&Trouble::own(why).said, "")),
        }
    }

    /// Somebody signs in again.
    pub fn parted(&mut self) {
        self.parting = None;
    }

    pub fn go_on(&mut self, program: &Path, ctx: &egui::Context) {
        if let Some(next) = self.next.clone().filter(|_| self.asks.is_none()) {
            self.ask(program, Some(&next), ctx);
        }
    }
}

impl Service {
    pub(super) fn refresh_books(&mut self) {
        if self.books.refresh(&mut self.settled) {
            // As `account` would answer now.
            self.leave(json!({ "error": "signed_out" }));
        }
    }

    /// Nobody is signed in any more, so nothing of the account stays.
    pub(super) fn leave(&mut self, said: Value) {
        self.trouble = Some(Trouble::new(said));
        self.account = None;
        self.asks = None;
        self.estimate = None;
        self.note = None;
        let parting = self.books.parting.take();
        self.books = Books {
            parting,
            ..Books::default()
        };
    }

    fn rows(&self) -> Vec<Row> {
        let mut rows = vec![];
        let row = |[title, says]: [String; 2], buttons| Row {
            title,
            says,
            buttons,
        };
        if let Some(who) = &self.account {
            let name = acp::clean(who["signed_in_as"].as_str().unwrap_or("Signed in"));
            let says = "Signed in on this computer".into();
            let buttons = vec![("Sign out".into(), Act::SignOut)];
            rows.push(row([name, says], buttons));
        }
        let trouble = self.trouble.as_ref().or(self.books.closed.as_ref());
        if let Some(trouble) = trouble {
            let [title, says] = trouble.words("");
            rows.push(row([title, says], trouble.way_on().into_iter().collect()));
        }
        rows
    }

    fn page(&self) -> Page {
        let mut page = Page {
            signed_in: self.account.is_some(),
            busy: self.books.signs_out.is_some(),
            ..Page::default()
        };
        if let Some(card) = self.signing_in().or(self.after_signing_in()) {
            page.code = card.code;
            page.rows = vec![Row {
                title: card.title,
                says: card.says,
                buttons: card.buttons,
            }];
        } else {
            page.rows = self.rows();
        }
        if page.rows.is_empty() {
            page.rows.push(Row {
                title: "Your account".into(),
                says: "Being asked for".into(),
                buttons: vec![],
            });
        }
        if let Some([title, says]) = self.books.parting.clone() {
            let buttons = vec![];
            page.rows.push(Row {
                title,
                says,
                buttons,
            });
        }
        let Some(account) = &self.account else {
            return page;
        };
        page.credits = lines(account);
        page.buy = self.credits_page();
        page.models = self.models().iter().map(about_model).collect();
        let name = |id: &Value| {
            let model = self.models().iter().find(|m| m["id"] == *id);
            model.map_or_else(|| acp::clean(id.as_str().unwrap_or_default()), name_of)
        };
        let runs = self.books.runs.as_ref();
        page.runs = runs.map(|all| {
            let one = |run: &Value| {
                let [about, cost] = about_run(run);
                [name(&run["model"]), about, cost]
            };
            all.iter().map(one).collect()
        });
        page.more = self.books.next.is_some();
        // What is wrong with the account is said there.
        let trouble = self.books.trouble.as_ref();
        let trouble = trouble.filter(|_| self.trouble.is_none());
        page.trouble = trouble.map(|t| t.words(""));
        page
    }
}

impl Chat {
    /// Everything for the page of the account. Whoever calls this looks at it, so it asks for what is not known yet.
    pub fn account_page(&self, ctx: &egui::Context) -> Page {
        self.look_at_service(ctx);
        let mut service = self.service.borrow_mut();
        let waits = |t: Option<&Trouble>| t.and_then(Trouble::wait);
        let again = match &service.books.trouble {
            None => service.books.runs.is_none(),
            trouble => waits(trouble.as_ref()) == Some(0),
        };
        if let Some(agent) = &self.found.service
            && service.account.is_some()
            && service.asks.is_none()
            && service.books.asks.is_none()
            && (service.books.old || again)
        {
            service.books.old = false;
            service.books.parting = None;
            service.books.ask(&agent.program, None, ctx);
            let model = service.models().first().and_then(|m| m["id"].as_str());
            let words = model.map(|id| ["estimate", id, "change"]);
            service.books.probe =
                words.and_then(|w| Helper::start(&agent.program, &w, false, ctx).ok());
        }
        let troubles = [&service.trouble, &service.books.trouble];
        if troubles.iter().any(|t| waits(t.as_ref()).is_some()) {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        service.page()
    }
}

/// The credits, where they come from, and the plan.
fn lines(account: &Value) -> Vec<[String; 2]> {
    let all = &account["credits"];
    let left = credits(all["available"].as_u64().unwrap_or(0));
    let mut out = vec![["Left".into(), left]];
    if let Some(held) = all["held"].as_u64().filter(|n| *n > 0) {
        out.push(["Set aside for a run".into(), credits(held)]);
    }
    let until = |lot: &Value, name: &str| {
        let day = lot[name].as_str().and_then(day);
        day.map(|d| format!(", until {d}")).unwrap_or_default()
    };
    for lot in all["lots"].as_array().into_iter().flatten() {
        let from = match lot["kind"].as_str() {
            Some("bought") => "Bought",
            Some("plan") => "From the plan",
            Some("given") => "Given",
            _ => "Others",
        };
        let count = credits(lot["credits"].as_u64().unwrap_or(0));
        out.push([from.into(), count + &until(lot, "expires_at")]);
    }
    let plan = &account["plan"];
    if let Some(name) = plan["name"].as_str() {
        let name = acp::clean(name);
        let end = until(plan, "ends_at");
        let end = match plan["renews"] == true {
            true => end.replace("until", "renews on"),
            false => end,
        };
        out.push(["Plan".into(), name + &end]);
    }
    out
}

fn about_model(model: &Value) -> [String; 2] {
    let about = |name: &str| model["about_credits"][name].as_u64();
    let cost = match (about("new"), about("change")) {
        (Some(new), Some(change)) => format!(
            "About {} for a new character, {} for a change. ",
            credits(new),
            number(change)
        ),
        _ => String::new(),
    };
    let says = format!("{cost}Goes to {} through Bonekit.", goes_to(model));
    [name_of(model), says]
}

/// What a past run was for, and what it has cost.
fn about_run(run: &Value) -> [String; 2] {
    let what = match run["purpose"] == "new" {
        true => "A new character",
        false => "A change",
    };
    let began = run["started_at"].as_str().and_then(moment);
    let when = began.map(|t| format!(", {}", ago(t))).unwrap_or_default();
    let end = match run["state"].as_str() {
        Some("stopped") => ", stopped",
        Some("failed") => ", failed",
        Some("unfinished") => ", broken off",
        _ => "",
    };
    let cost = match run["charged_credits"].as_u64() {
        Some(n) => credits(n),
        None => "Goes on".into(),
    };
    [format!("{what}{when}{end}"), cost]
}

/// Year, month and day of a time as the protocol writes it, such as `2030-01-31T14:02:00Z`.
fn date(text: &str) -> Option<[u64; 3]> {
    let mut parts = text.get(..10)?.split('-').map(|p| p.parse().ok());
    let all = [parts.next()??, parts.next()??, parts.next()??];
    let fits = (1970..10000).contains(&all[0]);
    (fits && (1..=12).contains(&all[1]) && (1..=31).contains(&all[2])).then_some(all)
}

fn day(text: &str) -> Option<String> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let [year, month, day] = date(text)?;
    Some(format!("{day} {} {year}", MONTHS[month as usize - 1]))
}

fn moment(text: &str) -> Option<SystemTime> {
    let [year, month, day] = date(text)?;
    let mut clock = text.get(11..19)?.split(':').map(|p| p.parse::<u64>().ok());
    let [h, m, s] = [clock.next()??, clock.next()??, clock.next()??];
    // Years begin in March here, so that the day of a leap year is the last one.
    let (y, m0) = match month > 2 {
        true => (year, month - 3),
        false => (year - 1, month + 9),
    };
    let days = 365 * y + y / 4 - y / 100 + y / 400 + (153 * m0 + 2) / 5 + day - 1;
    let seconds = days.checked_sub(719_468)? * 86400 + h * 3600 + m * 60 + s;
    SystemTime::UNIX_EPOCH.checked_add(Duration::from_secs(seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_times_of_the_protocol() {
        let seconds = |text: &str| {
            let since = moment(text)?.duration_since(SystemTime::UNIX_EPOCH);
            Some(since.ok()?.as_secs())
        };
        assert_eq!(seconds("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(seconds("2000-02-29T12:00:01Z"), Some(951_825_601));
        for wrong in [
            "",
            "soon",
            "2030-13-01T00:00:00Z",
            "2030-01-31",
            "äöüäöüäöü",
        ] {
            assert_eq!(seconds(wrong), None, "{wrong}");
        }
        // Some gateways write the milliseconds, and others do not.
        for end in ["Z", ".511Z"] {
            let at = |text: &str| format!("{text}{end}");
            assert_eq!(seconds(&at("2030-01-31T14:02:00")), Some(1_896_098_520));
            assert_eq!(day(&at("2030-01-31T14:02:00")).unwrap(), "31 January 2030");
            let run = json!({ "purpose": "new", "started_at": at("2020-01-31T14:02:00"), "charged_credits": 5 });
            let [about, cost] = about_run(&run);
            assert!(about.ends_with(" days ago"), "{about}");
            assert_eq!(cost, "5 credits");
        }
    }

    #[test]
    fn says_where_the_credits_come_from() {
        let account = json!({
            "credits": { "available": 1220, "held": 20, "lots": [
                { "kind": "plan", "credits": 240, "expires_at": "2030-01-31T00:00:00Z" },
                { "kind": "bought", "credits": 1000, "expires_at": null },
            ] },
            "plan": { "name": "Example", "ends_at": "2030-01-31T00:00:00Z", "renews": false },
        });
        let all: Vec<_> = lines(&account).iter().map(|l| l.join(": ")).collect();
        assert_eq!(
            all.join("|"),
            "Left: 1,220 credits|Set aside for a run: 20 credits|From the plan: 240 credits, until 31 January 2030|\
             Bought: 1,000 credits|Plan: Example, until 31 January 2030"
        );
    }

    #[test]
    fn keeps_what_was_read_further_back() {
        let runs = |ids: &str| {
            let one = |c: char| json!({ "run_id": c.to_string() });
            ids.chars().map(one).collect::<Vec<_>>()
        };
        let mut books = Books::default();
        let is = |books: &Books, ids: &str, next: Option<&str>| {
            assert_eq!(books.runs, Some(runs(ids)));
            assert_eq!(books.next.as_deref(), next);
        };
        books.take(runs("fe"), Some("e".into()));
        books.after = Some("e".into());
        books.take(runs("dc"), Some("c".into()));
        is(&books, "fedc", Some("c"));
        books.take(runs("gf"), Some("f".into()));
        is(&books, "gfedc", Some("c"));
        books.take(runs("zy"), Some("y".into()));
        is(&books, "zy", Some("y"));
    }
}
