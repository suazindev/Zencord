//! ProfileStudio: a profile banner and two profile colours of your own, seen by
//! everyone whose client reads them, without a server in between.
//!
//! They travel in your bio, written in Unicode's tag characters, which no client
//! draws. The colours are written the way Vencord's FakeProfileThemes writes them,
//! so people with that plugin see them too. The banner is an address on one of a
//! few public picture hosts ([`HOSTS`]): opening a profile never makes a client ask
//! a server that whoever wrote the bio picked freely.
//!
//! This file holds the settings and the text format, so they can be tested on their
//! own; the client draws the result and saves the bio.

use crate::{Category, Plugin, PluginMeta, PluginSettings, SettingDef};
use url::Url;

pub const ID: &str = "ProfileStudio";
pub const PUBLISH: &str = "publish";
pub const REMOVE: &str = "remove";

const BANNER: &str = "banner";
const PRIMARY: &str = "primary";
const ACCENT: &str = "accent";
const VOICE_BACKGROUND: &str = "voiceBackground";

/// Where a banner may be, each with the letter it's written as.
const HOSTS: [(char, &str); 3] = [('i', "i.imgur.com"), ('c', "files.catbox.moe"), ('g', "raw.githubusercontent.com")];
const EXTENSIONS: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".gif"];
/// The longest banner path read or written.
const MAX_PATH: usize = 120;
/// Tag characters are ASCII moved up by this much.
const TAGS: u32 = 0xE0000;

pub struct ProfileStudio;

impl Plugin for ProfileStudio {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ID,
            name: "ProfileStudio",
            description: "A profile banner and colours of your own, without Nitro. Everyone using this app sees them; people with Vencord's FakeProfileThemes see the colours. Discord's own app shows neither.",
            authors: &["suazindev"],
            vencord_equivalent: None,
            default_enabled: true,
            category: Category::Appearance,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::text(
                BANNER,
                "Your banner",
                "A direct link to a PNG, JPEG, WebP or GIF on i.imgur.com, files.catbox.moe or raw.githubusercontent.com. 600 × 240 fits best.",
                "https://i.imgur.com/….gif",
                false,
            ),
            SettingDef::text(PRIMARY, "Primary colour", "The profile's first colour, as #RRGGBB.", "#e11d3c", false),
            SettingDef::text(ACCENT, "Second colour", "The colour the first one fades into, as #RRGGBB.", "#1a0a10", false),
            SettingDef::bool(VOICE_BACKGROUND, "Voice backgrounds", "Use these banners as voice chat backgrounds", true),
            SettingDef::button(PUBLISH, "Publish on My Profile", "Saves the banner and colours at the end of your Discord bio, as text nobody sees. They take a few of its 190 characters."),
            SettingDef::button(REMOVE, "Remove from My Profile", "Takes them out of your bio again."),
        ]
    }
}

pub fn voice_background(s: &PluginSettings) -> bool {
    s.bool(VOICE_BACKGROUND)
}

/// Why the settings can't be published.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Empty,
    Banner,
    Colour,
}

/// What somebody's bio says of their profile.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    /// Primary and accent, 0xRRGGBB.
    pub colors: Option<(u32, u32)>,
    /// An https:// address on one of [`HOSTS`].
    pub banner: Option<String>,
}

impl Look {
    /// The look in the plugin's settings.
    pub fn from_settings(s: &PluginSettings) -> Result<Self, Problem> {
        let given = |key: &str| Some(s.text(key).trim().to_string()).filter(|v| !v.is_empty());
        let color = |key: &str| given(key).map(|v| hex(v.trim_start_matches('#')).filter(|_| v.trim_start_matches('#').len() == 6).ok_or(Problem::Colour)).transpose();
        // (One colour alone is a plain card.)
        let colors = match (color(PRIMARY)?, color(ACCENT)?) {
            (Some(a), Some(b)) => Some((a, b)),
            (one, other) => one.or(other).map(|c| (c, c)),
        };
        let banner = given(BANNER).map(|v| short(&v).and_then(|v| long(&v)).ok_or(Problem::Banner)).transpose()?;
        if colors.is_none() && banner.is_none() {
            return Err(Problem::Empty);
        }
        Ok(Self { colors, banner })
    }

    /// The invisible text that says this look.
    pub fn code(&self) -> String {
        let mut plain = String::new();
        if let Some((a, b)) = self.colors {
            plain.push_str(&format!("[#{a:06x},#{b:06x}]"));
        }
        if let Some(banner) = self.banner.as_deref().and_then(short) {
            plain.push_str(&format!("{{{banner}}}"));
        }
        plain.chars().filter_map(|c| char::from_u32(c as u32 + TAGS)).collect()
    }
}

/// The look in `bio`, if it has one.
pub fn read(bio: &str) -> Option<Look> {
    let code = split(bio).1;
    if code.is_empty() {
        return None;
    }
    let plain: String = code.chars().filter_map(|c| char::from_u32((c as u32).wrapping_sub(TAGS))).collect();
    let within = |open: &str, close: char| plain.split_once(open).and_then(|(_, rest)| rest.split_once(close)).map(|(inner, _)| inner);
    let colors = within("[#", ']').and_then(|inner| {
        let (a, b) = inner.split_once(",#")?;
        Some((hex(a)?, hex(b)?))
    });
    let banner = within("{", '}').and_then(long);
    (colors.is_some() || banner.is_some()).then_some(Look { colors, banner })
}

/// `bio` as people read it, and the invisible code it ends with ("" without one).
pub fn split(bio: &str) -> (&str, &str) {
    let tag = |c: char| (TAGS + 0x20..TAGS + 0x7F).contains(&(c as u32));
    let end = bio.trim_end();
    let code = end.trim_end_matches(tag).len();
    // (A flag such as Scotland's is written in tags as well, but ends in U+E007F.)
    match end[code..].chars().next().map(|c| c as u32 - TAGS) {
        Some(0x5B | 0x7B) => (bio[..code].trim_end(), &end[code..]),
        _ => (bio, ""),
    }
}

/// `bio` without its hidden banner, and that banner's code ("" without one). Colours
/// stay: they are FakeProfileThemes' as well.
pub fn take_banner(bio: &str) -> (String, String) {
    let (text, code) = split(bio);
    let (Some(open), Some(Look { banner: Some(_), .. })) = (code.find('\u{E007B}'), read(bio)) else { return (bio.to_string(), String::new()) };
    let end = code[open..].find('\u{E007D}').map_or(code.len(), |at| open + at + '\u{E007D}'.len_utf8());
    let rest = format!("{}{}", &code[..open], &code[end..]);
    (join(text, &rest), code[open..end].to_string())
}

/// `bio`, which may end in hidden colours, with the banner [`take_banner`] took.
pub fn with_banner(bio: &str, banner: &str) -> String {
    let (text, code) = split(bio);
    if banner.is_empty() { bio.to_string() } else { join(text, &format!("{code}{banner}")) }
}

/// The bio that shows `text` and says `code`.
pub fn join(text: &str, code: &str) -> String {
    let text = text.trim();
    if code.is_empty() || text.is_empty() {
        return format!("{text}{code}");
    }
    format!("{text} {code}")
}

/// How many of a bio's characters `code` takes, with the space before it.
pub fn room(code: &str) -> usize {
    if code.is_empty() { 0 } else { code.chars().count() + 1 }
}

fn hex(s: &str) -> Option<u32> {
    ((1..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit())).then(|| u32::from_str_radix(s, 16).ok())?
}

/// A banner's address as it's written: its host's letter, then the path.
fn short(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if url.scheme() != "https" || url.port().is_some() || !url.username().is_empty() || url.password().is_some() {
        return None;
    }
    let (letter, _) = HOSTS.iter().find(|(_, host)| url.host_str() == Some(host))?;
    safe_path(url.path()).then(|| format!("{letter}{}", url.path()))
}

/// The address [`short`] wrote, checked as if anyone had written it: anyone may have.
fn long(short: &str) -> Option<String> {
    let mut chars = short.chars();
    let letter = chars.next()?;
    let (_, host) = HOSTS.iter().find(|(l, _)| *l == letter)?;
    safe_path(chars.as_str()).then(|| format!("https://{host}{}", chars.as_str()))
}

fn safe_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    path.len() <= MAX_PATH
        && EXTENSIONS.iter().any(|e| lower.ends_with(e))
        && path.strip_prefix('/').is_some_and(|p| {
            p.split('/').all(|part| !part.is_empty() && !part.starts_with('.') && part.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SettingValue;
    use std::collections::BTreeMap;

    fn settings(values: &[(&str, &str)]) -> PluginSettings {
        let values: BTreeMap<_, _> = values.iter().map(|(k, v)| (k.to_string(), SettingValue::Text(v.to_string()))).collect();
        PluginSettings::new(ProfileStudio.settings(), values)
    }

    fn tags(plain: &str) -> String {
        plain.chars().map(|c| char::from_u32(c as u32 + TAGS).unwrap()).collect()
    }

    #[test]
    fn a_published_look_is_read_back() {
        let look = Look::from_settings(&settings(&[(BANNER, " https://i.imgur.com/AbC123.gif?1 "), (PRIMARY, "#E11D3C"), (ACCENT, "1a0a10")])).unwrap();
        assert_eq!(look, Look { colors: Some((0xe11d3c, 0x1a0a10)), banner: Some("https://i.imgur.com/AbC123.gif".into()) });
        let bio = join("Hola 🦀 ", &look.code());
        assert_eq!(read(&bio), Some(look.clone()));
        assert_eq!(split(&bio), ("Hola 🦀", look.code().as_str()));
        assert_eq!(bio.chars().count(), "Hola 🦀".chars().count() + room(&look.code()));
        assert!(look.code().chars().all(|c| !c.is_ascii()));
        // Published again: the old code gives way, it doesn't pile up.
        assert_eq!(join(split(&bio).0, &look.code()), bio);
        assert_eq!(join("", &look.code()), look.code());
        assert_eq!(join(split(&bio).0, ""), "Hola 🦀");
    }

    #[test]
    fn a_banner_and_colours_are_told_apart() {
        let banner = tags("{i/a.png}");
        for before in ["hi".to_string(), format!("hi {}", tags("[#000001,#000002]")), String::new()] {
            let bio = with_banner(&before, &banner);
            assert_eq!(read(&bio).unwrap().banner.as_deref(), Some("https://i.imgur.com/a.png"));
            assert_eq!(take_banner(&bio), (before.clone(), banner.clone()));
            assert_eq!(take_banner(&before), (before.clone(), String::new()));
            assert_eq!(with_banner(&before, ""), before);
        }
    }

    #[test]
    fn vencords_fake_profile_themes_are_read() {
        let bio = format!("hi {}", tags("[#ff0000,#aa]"));
        assert_eq!(read(&bio), Some(Look { colors: Some((0xff0000, 0xaa)), banner: None }));
        assert_eq!(split(&bio).0, "hi");
    }

    #[test]
    fn other_bios_stay_as_they_are() {
        let scotland = "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}";
        for bio in ["", "plain", "[#ff0000,#00ff00] {i/a.png}", scotland, "trailing space "] {
            assert_eq!(read(bio), None);
            assert_eq!(split(bio), (bio, ""));
        }
        let both = format!("{scotland} {}", tags("[#1,#2]"));
        assert_eq!(split(&both).0, scotland);
    }

    #[test]
    fn a_bio_cant_name_another_host_or_path() {
        for bad in ["{x/a.png}", "{i/../a.png}", "{i//evil.example/a.png}", "{i@evil.example/a.png}", "{i/a.png?x=1}", "{i/a.svg}", "{ia.png}", "{}", "{i/a b.png}", "[#gg,#00]", "[#ff0000]"] {
            assert_eq!(read(&tags(bad)), None, "{bad}");
        }
        let long_path = format!("{{i/{}.png}}", "a".repeat(MAX_PATH));
        assert_eq!(read(&tags(&long_path)), None);
    }

    #[test]
    fn settings_that_cant_be_published_say_why() {
        let problem = |v: &[(&str, &str)]| Look::from_settings(&settings(v)).unwrap_err();
        assert_eq!(problem(&[]), Problem::Empty);
        for bad in ["https://imgur.com/a/AbC", "http://i.imgur.com/a.png", "https://example.com/a.png", "https://i.imgur.com.evil.example/a.png", "a.png"] {
            assert_eq!(problem(&[(BANNER, bad)]), Problem::Banner, "{bad}");
        }
        for bad in ["red", "#fff", "#12345g"] {
            assert_eq!(problem(&[(PRIMARY, bad)]), Problem::Colour, "{bad}");
        }
        assert_eq!(Look::from_settings(&settings(&[(ACCENT, "#010203")])).unwrap().colors, Some((0x010203, 0x010203)));
    }
}
