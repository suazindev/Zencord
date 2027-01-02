//! What the "What's New" window (`ui::whats_new`) says about this version.
//!
//! Rewritten for every release, betas too, in the commit that raises the
//! version (a test fails until it is). Everything people can notice is in it,
//! the most important first, one plain sentence each: the window scrolls. More
//! about a change, and who made it, belongs in the release notes on GitHub,
//! which the window links to.
//!
//! The texts go through `i18n::tr`: with an entry in `i18n/<locale>.json` they
//! are shown in that language, and in English without one.

/// The headings of Discord's change logs, each in its colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // (Not every release has all of them.)
pub enum Kind {
    New,
    Improved,
    Fixed,
}

pub struct Section {
    pub kind: Kind,
    /// Each change: what it is, and a sentence about it.
    pub changes: &'static [(&'static str, &'static str)],
}

pub struct ReleaseNotes {
    /// The version they are for: with any other one running, nothing shows.
    pub version: &'static str,
    /// The release day: year, month, day.
    pub date: (i32, u32, u32),
    pub sections: &'static [Section],
}

pub const NOTES: ReleaseNotes = ReleaseNotes {
    version: "1.1.0",
    date: (2027, 1, 2),
    sections: &[
        Section {
            kind: Kind::New,
            changes: &[
                ("A new page for plugins.", "Cards with pictures and categories, and a window for each plugin's settings."),
                ("From Vencord to ZenCord.", "ZenCord turns on the plugins you use there, with the same settings."),
                ("A library for your profile.", "Color themes, texts for your bio, and saved profiles to switch between. Some of it works without Nitro."),
                ("Your own ringtone.", "For all calls, or for one person, channel or server."),
            ],
        },
        Section {
            kind: Kind::Improved,
            changes: &[("The connection to Discord.", "It is closer to a browser's of today, at login too.")],
        },
        Section {
            kind: Kind::Fixed,
            changes: &[("Messages that didn't go out.", "They get through when the connection had died.")],
        },
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    /// A new version comes with its own notes.
    #[test]
    fn they_are_this_versions() {
        assert_eq!(NOTES.version, env!("CARGO_PKG_VERSION"), "write what's new in this version in release_notes.rs");
        let (year, month, day) = NOTES.date;
        assert!(chrono::NaiveDate::from_ymd_opt(year, month, day).is_some());
    }

    #[test]
    fn each_change_stays_short() {
        let changes = || NOTES.sections.iter().flat_map(|s| s.changes);
        assert!(changes().count() > 0);
        for (what, about) in changes() {
            assert!(!what.is_empty() && what.len() <= 50, "{what}");
            assert!(about.len() <= 120, "{about}");
        }
    }
}
