//! ProfileStudio's part in the client: what somebody's bio says of their profile,
//! and the two buttons in the plugin's settings that write yours (see
//! `rencord::plugins::profile_studio` for the text itself).

use super::profile_editor::BIO_LIMIT;
use crate::app::ZenCord;
use crate::i18n::{tr, trf};
use discord::http::ProfilePlace;
use discord::model::Id;
use rencord::plugins::profile_studio::{self as studio, Look, Problem};
use serde_json::json;

const TAG: &str = "studio:profile";

impl ZenCord {
    /// The banner and colours `user` gave themselves, where their profile is known.
    pub(crate) fn studio_look(&self, user: Id) -> Option<Look> {
        self.rencord.enabled(studio::ID)?;
        let profile = self.profile_for(user, None)?;
        // (The main bio, whichever server the profile was opened in.)
        studio::read(profile.user_profile.as_ref().and_then(|p| p.bio.as_deref()).or(profile.user.bio.as_deref())?)
    }

    /// A press of one of the plugin's buttons; false for its other settings.
    pub(super) fn studio_button(&mut self, key: &str) -> bool {
        let look = match key {
            studio::REMOVE => Ok(None),
            studio::PUBLISH => match self.rencord.enabled(studio::ID) {
                Some(plugin) => Look::from_settings(&plugin.settings).map(Some),
                None => return true,
            },
            _ => return false,
        };
        match look {
            Ok(look) => self.publish_studio(look),
            Err(Problem::Empty) => self.toast(tr("Pick a banner or a colour first."), true),
            Err(Problem::Banner) => self.toast(tr("That banner can't be used. It needs a direct link to a picture on i.imgur.com, files.catbox.moe or raw.githubusercontent.com."), true),
            Err(Problem::Colour) => self.toast(tr("Write colours as #RRGGBB, such as #e11d3c."), true),
        }
        true
    }

    /// Has `look` written into your bio in place of the one there; None takes it
    /// out. The profile is fetched first: the one held may be older than an edit
    /// made in Discord's own app, and writing that back would undo it.
    fn publish_studio(&mut self, look: Option<Look>) {
        if self.api_pending.contains(TAG) {
            return;
        }
        let Some(me) = self.store.me_id() else { return };
        self.fetch_own_profile(me);
        self.studio_waiting = Some((me, look));
    }

    fn fetch_own_profile(&mut self, me: Id) {
        self.profiles.remove(&(me, None));
        self.profile_asked.remove(&(me, None));
        self.want_profile(me, None, ProfilePlace::Plain);
    }

    /// Goes on with [`Self::publish_studio`] once your profile is here.
    fn write_studio(&mut self) {
        let Some((me, _)) = self.studio_waiting.as_ref() else { return };
        if self.store.me_id() != Some(*me) {
            self.studio_waiting = None;
            return;
        }
        let Some(profile) = self.profiles.get(&(*me, None)) else { return };
        let old = match profile {
            Ok(p) => Ok(p.user_profile.as_ref().and_then(|p| p.bio.clone()).unwrap_or_default()),
            Err(e) => Err(e.to_string()),
        };
        let Some((_, look)) = self.studio_waiting.take() else { return };
        let old = match old {
            Ok(old) => old,
            Err(e) => return self.toast(trf("Couldn't update your profile: {error}", &[("error", &e)]), true),
        };
        // (A banner alone leaves the colours there, which may be FakeProfileThemes'.)
        let look = look.map(|l| Look { colors: l.colors.or_else(|| studio::read(&old).and_then(|o| o.colors)), ..l });
        let bio = studio::join(studio::split(&old).0, &look.map(|l| l.code()).unwrap_or_default());
        if bio == old {
            return self.toast_success(tr("Your profile is already like that."));
        }
        let over = bio.chars().count().saturating_sub(BIO_LIMIT);
        if over > 0 {
            return self.toast(trf("Your bio is {n} characters too long for this. Shorten it, or use a shorter link.", &[("n", &over)]), true);
        }
        self.api(TAG, reqwest::Method::PATCH, "/users/@me/profile", Some(json!({ "bio": bio })));
    }

    /// Discord's answer to [`Self::publish_studio`] (looked for every frame).
    pub(super) fn studio_answer(&mut self) {
        self.write_studio();
        match self.api_take(TAG) {
            None => {}
            Some(Ok(_)) => {
                if let Some(me) = self.store.me_id() {
                    self.fetch_own_profile(me);
                }
                self.toast_success(tr("Your profile was updated."));
            }
            Some(Err(e)) => self.toast(trf("Couldn't update your profile: {error}", &[("error", &e)]), true),
        }
    }
}
