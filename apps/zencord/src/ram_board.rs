//! The RAM leaderboard (Settings → RAM Leaderboard): who runs ZenCord with
//! the least memory. Nothing here is measured or sent unless you join it.
//!
//! When you join, Discord confirms once that the account is yours, as for any
//! app you authorise there, and rustcord.app takes your name and picture from
//! Discord. After that ZenCord measures itself once a minute while its window
//! is open, and sends the average a few times a day, with a secret of this
//! install's in place of a login. The site's side is `website/lib/ram.js`.
//!
//! What comes back is the same for everybody and partly about strangers, so
//! none of it is trusted: it's read into numbers, an ID, a picture's hash and
//! a name, and each has to look exactly like one. The picture's address is put
//! together here, from Discord's own server. Nothing in it is a link, and
//! nothing in it is ever opened or run.

use crate::registry;
use discord::model::Id;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const SITE: &str = "https://rustcord.app/api/ram";
/// ZenCord's application on Discord, and the page Discord's answer is for.
/// (It never goes there: ZenCord reads the answer and posts it itself.)
pub const APPLICATION: &str = "1586801952526700547";
pub const CALLBACK: &str = "https://rustcord.app/api/discord/callback";

/// How long ZenCord measures before the first average goes out, in minutes.
pub const ENOUGH: u32 = 30;
/// The average goes over about this many minutes with the window open.
const SPAN: u32 = 8 * 60;
/// Seconds between two reports.
const EVERY: u64 = 6 * 3600;
/// The most people a list shows, and the longest answer that is read (a full
/// one is about 40 KB).
const TOP: usize = 100;
const MAX_ANSWER: usize = 128 * 1024;

/// A system people run ZenCord on. They count memory differently, so each
/// has its own list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum System {
    Windows,
    Mac,
    Linux,
}

impl System {
    pub const ALL: [System; 3] = [System::Windows, System::Mac, System::Linux];
    pub const HERE: System = if cfg!(windows) {
        System::Windows
    } else if cfg!(target_os = "macos") {
        System::Mac
    } else {
        System::Linux
    };

    fn key(self) -> &'static str {
        match self {
            System::Windows => "windows",
            System::Mac => "macos",
            System::Linux => "linux",
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            System::Windows => "Windows",
            System::Mac => "macOS",
            System::Linux => "Linux",
        }
    }
}

/// An account of yours that is on the leaderboard, as ZenCord's settings
/// keep it. (On this PC only: a backup of the settings leaves it out.)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Own {
    pub id: Id,
    /// The average in MB, and over how many minutes it goes.
    #[serde(default)]
    pub mb: f32,
    #[serde(default)]
    pub minutes: u32,
    /// When it last went out (Unix seconds).
    #[serde(default)]
    pub sent: u64,
}

impl Own {
    pub fn new(id: Id) -> Own {
        Own { id, mb: 0.0, minutes: 0, sent: 0 }
    }

    /// Another minute's figure. Old ones fade once there are enough.
    pub fn add(&mut self, mb: f32) {
        if mb.is_finite() && mb > 0.0 {
            self.minutes = self.minutes.saturating_add(1).min(SPAN);
            self.mb += (mb - self.mb) / self.minutes as f32;
        }
    }

    /// Whether the average goes out now. (A clock that was put back doesn't
    /// hold it up.)
    pub fn due(&self, now: u64) -> bool {
        self.minutes >= ENOUGH && (now < self.sent || now - self.sent >= EVERY)
    }
}

/// Somebody on a list.
#[derive(Clone, Debug, PartialEq)]
pub struct Person {
    pub id: Id,
    /// Plain text, and empty for a name that isn't shown.
    pub name: String,
    picture: Option<String>,
    pub mb: f32,
}

impl Person {
    /// Their picture on Discord's own server.
    pub fn picture(&self, size: u32) -> String {
        match &self.picture {
            Some(hash) => format!("https://cdn.discordapp.com/avatars/{}/{hash}.png?size={size}", self.id),
            None => format!("https://cdn.discordapp.com/embed/avatars/{}.png", (self.id.0 >> 22) % 6),
        }
    }

    /// Without a picture of their own.
    pub fn new(id: Id, name: &str, mb: f32) -> Person {
        Person { id, name: plain(name), picture: None, mb }
    }
}

/// One system's list, the least memory first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct List {
    /// Everybody on it, also those below the shown ones.
    pub people: u32,
    pub top: Vec<Person>,
    /// How many people use each whole number of MB.
    pub marks: Vec<(u32, u32)>,
}

/// Where somebody stands: exactly, or from how many use less.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    At(u32),
    About(u32),
}

impl List {
    pub fn place(&self, who: Id, mb: f32) -> Option<Place> {
        if let Some(i) = self.top.iter().position(|p| p.id == who) {
            return Some(Place::At(i as u32 + 1));
        }
        // Everybody is listed: they aren't on it yet.
        if self.people as usize <= self.top.len() {
            return None;
        }
        // (Those with the same whole number are taken to be spread over it.)
        let less: f32 = self.marks.iter().map(|(whole, n)| (mb - *whole as f32).clamp(0.0, 1.0) * *n as f32).sum();
        Some(Place::About((less as u32).max(self.top.len() as u32).saturating_add(1).min(self.people)))
    }
}

/// The three lists, in [`System::ALL`]'s order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Board {
    pub lists: [List; 3],
}

impl Board {
    pub fn of(&self, system: System) -> &List {
        &self.lists[system as usize]
    }

    /// Reads the site's answer; None if it isn't one.
    pub fn parse(answer: &[u8]) -> Option<Board> {
        #[derive(Deserialize)]
        struct Row {
            id: String,
            name: String,
            picture: Option<String>,
            mb: f32,
        }
        #[derive(Deserialize)]
        struct Rows {
            people: u32,
            top: Vec<Row>,
            marks: Vec<(u32, u32)>,
        }
        let mut all: std::collections::HashMap<String, Value> = serde_json::from_slice(answer).ok()?;
        let mut board = Board::default();
        for system in System::ALL {
            let rows: Rows = serde_json::from_value(all.remove(system.key())?).ok()?;
            let person = |row: Row| {
                let number = (15..=20).contains(&row.id.len()) && row.id.bytes().all(|b| b.is_ascii_digit());
                let id = Id(row.id.parse().ok().filter(|_| number)?);
                let picture = row.picture.filter(|hash| is_hash(hash));
                (row.mb.is_finite() && row.mb > 0.0).then(|| Person { id, name: plain(&row.name), picture, mb: row.mb })
            };
            let mut top: Vec<Person> = rows.top.into_iter().filter_map(person).take(TOP).collect();
            top.sort_by(|a, b| a.mb.total_cmp(&b.mb));
            board.lists[system as usize] = List { people: rows.people.max(top.len() as u32), top, marks: rows.marks };
        }
        Some(board)
    }
}

/// A picture's hash as Discord writes them.
fn is_hash(text: &str) -> bool {
    let hash = text.strip_prefix("a_").unwrap_or(text);
    hash.len() == 32 && hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// A name as plain text on one line: nothing invisible, nothing that turns
/// the text around it, and no longer than names on Discord are.
fn plain(name: &str) -> String {
    let hidden = |c: char| matches!(c, '\u{AD}' | '\u{61C}' | '\u{180E}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}' | '\u{FFF0}'..='\u{FFFB}' | '\u{E0000}'..='\u{E0FFF}');
    name.chars().filter(|c| !c.is_control() && !hidden(*c)).take(32).collect::<String>().trim().to_owned()
}

/// What the interface asks for.
#[derive(Clone, Debug)]
pub enum Ask {
    /// The lists.
    Board,
    /// On to the leaderboard, with Discord's answer to who you are.
    Join { me: Id, code: String },
    /// What ZenCord and its helpers use right now, for this account's average.
    Measure { me: Id },
    /// Your average goes out.
    Report { me: Id, mb: f32 },
    /// Off the leaderboard, everything about you deleted.
    Leave { me: Id },
}

/// The answers.
#[derive(Clone, Debug)]
pub enum Told {
    Board(Result<Board, String>),
    Joined(Id, Result<(), String>),
    Measured(Id, f32),
    /// Whether the site still knew you.
    Reported(Id, Result<bool, String>),
    Left(Id, Result<bool, String>),
}

pub async fn answer(ask: Ask) -> Told {
    match ask {
        Ask::Board => Told::Board(board().await),
        Ask::Measure { me } => Told::Measured(me, tokio::task::spawn_blocking(crate::ui::process_viewer::memory_now).await.unwrap_or(0.0)),
        Ask::Join { me, code } => {
            let known = tell("/join", me, json!({ "code": code, "system": System::HERE.key() })).await;
            Told::Joined(me, known.and_then(|known| known.then_some(()).ok_or_else(|| "rustcord.app didn't accept Discord's answer".into())))
        }
        Ask::Report { me, mb } => Told::Reported(me, tell("", me, json!({ "mb": mb })).await),
        Ask::Leave { me } => Told::Left(me, tell("/leave", me, json!({})).await),
    }
}

/// The site, or a copy of it on this PC (debug builds only).
fn site() -> String {
    crate::diagnostics::dev_var("ZENCORD_DEV_RAM_BOARD").ok().filter(|url| url.starts_with("http://127.0.0.1:")).unwrap_or_else(|| SITE.into())
}

/// Sends `body` with this account's secret: whether the site knew it.
async fn tell(path: &str, me: Id, mut body: Value) -> Result<bool, String> {
    let secret = registry::secret_for(&format!("zencord-ram-board:{}:", System::HERE.key()), me).ok_or("no folder for ZenCord's settings")?;
    body["secret"] = json!(secret);
    let answer = registry::client()?.post(site() + path).json(&body).send().await.map_err(|e| e.to_string())?;
    match answer.status().as_u16() {
        204 => Ok(true),
        404 => Ok(false),
        403 => Err(crate::i18n::tr("your Discord account is less than 30 days old").into()),
        other => Err(format!("rustcord.app answered {other}")),
    }
}

async fn board() -> Result<Board, String> {
    let mut answer = registry::client()?.get(site()).send().await.map_err(|e| e.to_string())?;
    if answer.status().as_u16() != 200 {
        return Err(format!("rustcord.app answered {}", answer.status()));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(|e| e.to_string())? {
        if bytes.len() + chunk.len() > MAX_ANSWER {
            return Err("rustcord.app's answer is too long".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Board::parse(&bytes).ok_or_else(|| "rustcord.app sent something unreadable".into())
}

/// The code in Discord's answer to "Join" (`{"location": "…?code=…"}`), if
/// that leads where it should.
pub fn code_in(answer: &Value) -> Option<String> {
    let to = url::Url::parse(answer["location"].as_str()?).ok()?;
    let own = url::Url::parse(CALLBACK).ok()?;
    if (to.scheme(), to.host_str(), to.port(), to.path()) != (own.scheme(), own.host_str(), own.port(), own.path()) {
        return None;
    }
    to.query_pairs().find(|(key, _)| key == "code").map(|(_, code)| code.into_owned()).filter(|code| !code.is_empty() && code.len() <= 200)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(windows: Value) -> Vec<u8> {
        let nobody = json!({ "people": 0, "top": [], "marks": [] });
        json!({ "made": 1, "windows": windows, "macos": nobody, "linux": nobody }).to_string().into_bytes()
    }

    #[test]
    fn the_average_needs_half_an_hour_and_follows_what_changes() {
        let mut saved = Own::new(Id(1));
        // "Free unused memory" and a screenshot: a moment doesn't count for much.
        saved.add(1.0);
        for _ in 0..28 {
            saved.add(59.0);
        }
        assert!(!saved.due(1_000_000));
        saved.add(59.0);
        assert!(saved.due(1_000_000) && saved.mb > 57.0, "{saved:?}");
        saved.sent = 1_000_000;
        assert!(!saved.due(1_000_000 + EVERY - 1) && saved.due(1_000_000 + EVERY));
        assert!(saved.due(999_000), "the clock was put back");
        // Nothing that isn't a figure.
        let before = saved.clone();
        for odd in [0.0, -5.0, f32::NAN, f32::INFINITY] {
            saved.add(odd);
        }
        assert_eq!(saved, before);
        for _ in 0..3 * SPAN {
            saved.add(120.0);
        }
        assert!((saved.mb - 120.0).abs() < 5.0 && saved.minutes == SPAN, "{saved:?}");
    }

    #[test]
    fn only_what_looks_exactly_right_is_read() {
        let hash = "0123456789abcdef0123456789abcdef";
        let row = |id: &str, name: &str, picture: Value, mb: f64| json!({ "id": id, "name": name, "picture": picture, "mb": mb });
        let good = row("100000000000000001", "Ferris 🦀", json!(hash), 41.3);
        let rows = json!([
            row("100000000000000002", "Later", json!(format!("a_{hash}")), 48.0),
            good,
            // An address in place of a picture: none is shown, the person is.
            row("100000000000000003", "evil\u{202E}gnp.exe\n\u{0}\u{200B}", json!("../../../../evil.example/x"), 50.0),
            row("100000000000000004", &"x".repeat(500), json!(hash.to_uppercase()), 51.0),
            // No ID, no memory: left out.
            row("https://evil.example/1", "a", json!(null), 10.0),
            row("1", "a", json!(null), 10.0),
            row("+10000000000000001", "a", json!(null), 10.0),
            row("99999999999999999999", "a", json!(null), 10.0),
            row("100000000000000005", "a", json!(null), -1.0),
        ]);
        let list = Board::parse(&answer(json!({ "people": 4, "top": rows, "marks": [[41, 1], [48, 1]] }))).unwrap().lists[0].clone();
        assert_eq!(list.top.iter().map(|p| (p.id.0 % 10, p.name.clone())).collect::<Vec<_>>(), [(1, "Ferris 🦀".into()), (2, "Later".into()), (3, "evilgnp.exe".into()), (4, "x".repeat(32))]);
        assert_eq!(list.top[0].picture(64), format!("https://cdn.discordapp.com/avatars/100000000000000001/{hash}.png?size=64"));
        assert_eq!(list.top[1].picture(64), format!("https://cdn.discordapp.com/avatars/100000000000000002/a_{hash}.png?size=64"));
        for person in &list.top[2..] {
            assert!(person.picture(64).starts_with("https://cdn.discordapp.com/embed/avatars/"));
        }
        // Not the site's answer at all.
        for odd in ["", "{}", "[]", "null", "<html>", r#"{"windows":[]}"#, r#"{"windows":{"people":-1,"top":[],"marks":[]}}"#] {
            assert_eq!(Board::parse(odd.as_bytes()), None, "{odd}");
        }
        let many: Vec<Value> = (0..5000).map(|n| row(&(100000000000000000u64 + n).to_string(), "a", json!(null), 50.0)).collect();
        assert_eq!(Board::parse(&answer(json!({ "people": 5000, "top": many, "marks": [] }))).unwrap().lists[0].top.len(), TOP);
    }

    #[test]
    fn everybody_has_a_place() {
        let top: Vec<Person> = (0..100).map(|n| Person::new(Id(100000000000000000 + n), "a", 40.0)).collect();
        let list = List { people: 340, top, marks: vec![(40, 120), (55, 100), (90, 120)] };
        assert_eq!(list.place(Id(100000000000000004), 40.0), Some(Place::At(5)));
        assert_eq!(list.place(Id(7), 60.0), Some(Place::About(221)));
        assert_eq!(list.place(Id(7), 41.0), Some(Place::About(121)));
        assert_eq!(list.place(Id(7), 55.75), Some(Place::About(196)));
        // (Below the shown ones, whatever the figure is by now.)
        assert_eq!(list.place(Id(7), 12.0), Some(Place::About(101)));
        assert_eq!(list.place(Id(7), 900.0), Some(Place::About(340)));
        // Not on it yet.
        assert_eq!(List { people: 2, top: vec![Person::new(Id(100000000000000001), "a", 40.0)], marks: vec![] }.place(Id(7), 50.0), Some(Place::About(2)));
        assert_eq!(List::default().place(Id(7), 50.0), None);
    }

    #[test]
    fn discords_answer_is_only_taken_for_the_sites_own_page() {
        let at = |location: &str| code_in(&json!({ "location": location }));
        assert_eq!(at("https://rustcord.app/api/discord/callback?code=AbC123_-&state=x"), Some("AbC123_-".into()));
        for odd in [
            "https://rustcord.app/api/discord/callback",
            "https://rustcord.app/api/discord/callback?code=",
            "https://rustcord.app/api/discord/callback?error=access_denied",
            "https://rustcord.app/other?code=abc",
            "https://rustcord.app.evil.example/api/discord/callback?code=abc",
            "http://rustcord.app/api/discord/callback?code=abc",
            "https://rustcord.app:444/api/discord/callback?code=abc",
            "https://evil.example/api/discord/callback?code=abc",
            "/api/discord/callback?code=abc",
            "",
        ] {
            assert_eq!(at(odd), None, "{odd}");
        }
        assert_eq!(code_in(&json!({})), None);
    }
}
