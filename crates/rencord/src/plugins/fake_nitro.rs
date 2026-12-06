//! Port of Vencord's FakeNitro, sending side: a custom emoji this account
//! can't use in the channel (another server's without Nitro, an animated one
//! without Nitro, or a channel without Use External Emojis) goes out as its
//! CDN link, which Discord embeds, instead of as a `<:name:id>` token Discord
//! would show as plain text.
//!
//! Vencord's other halves are left out because RustCord has nothing for them
//! to hook:
//! - `transformEmojis` / `transformStickers` (showing other people's fake
//!   emoji and stickers as emoji) is message rendering, and Rencord has no
//!   render hook.
//! - `enableStickerBypass`: RustCord sends stickers as their own
//!   `sticker_ids` request (`ui/expression.rs`), not through `before_send`,
//!   so there is no message for the plugin to rewrite.
//! - `enableStreamQualityBypass`, client themes, app icons and the
//!   soundboard are client features Vencord patches, not message hooks.
//! - `disableEmbedPermissionCheck`: a hook can't open Discord's "you can't
//!   embed links here" dialog, so the link is sent as asked.

use crate::{Cx, Plugin, PluginMeta, SettingDef};
use discord::model::{Id, OutgoingMessage};
use regex::Regex;
use std::sync::OnceLock;

pub const ID: &str = "FakeNitro";

/// Sizes Discord's emoji CDN serves, as Vencord offers them.
const MEDIA_SIZES: &[(&str, &str)] = &[
    ("16", "16px"),
    ("32", "32px"),
    ("48", "48px"),
    ("56", "56px"),
    ("64", "64px"),
    ("96", "96px"),
    ("128", "128px"),
    ("160", "160px"),
    ("256", "256px"),
    ("512", "512px"),
    ("1024", "1024px"),
];

const EMOJI_CDN: &str = "https://cdn.discordapp.com/emojis";

/// A `<:name:id>` or `<a:name:id>` token in a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Token<'a> {
    id: u64,
    name: &'a str,
    animated: bool,
    start: usize,
    end: usize,
}

fn token_matcher() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"<a?:([^:<>]+):([0-9]+)>").unwrap())
}

/// The emoji tokens in `content`, skipping ones escaped with a backslash (as
/// Vencord's edit matcher does).
fn tokens(content: &str) -> Vec<Token<'_>> {
    token_matcher()
        .captures_iter(content)
        .filter_map(|caps| {
            let whole = caps.get(0)?;
            if content[..whole.start()].ends_with('\\') {
                return None;
            }
            Some(Token {
                id: caps.get(2)?.as_str().parse().ok()?,
                name: caps.get(1)?.as_str(),
                animated: whole.as_str().starts_with("<a:"),
                start: whole.start(),
                end: whole.end(),
            })
        })
        .collect()
}

/// `name` as a query value: the emoji names Discord allows pass through and
/// anything else is percent-encoded.
fn encode_name(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for b in name.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The link Discord embeds for `token`, sized like Vencord's.
fn emoji_url(token: &Token, size: u32) -> String {
    let ext = if token.animated { "gif" } else { "png" };
    let name = encode_name(token.name);
    format!("{EMOJI_CDN}/{}.{ext}?size={size}&name={name}&lossless=true", token.id)
}

#[derive(Clone, Debug)]
struct Options {
    size: u32,
    hyperlinks: bool,
    /// The text of a hyperlink; `{{NAME}}` becomes the emoji's name.
    text: String,
}

impl Options {
    fn new(cx: &Cx) -> Self {
        let text = cx.settings.text("hyperLinkText");
        Self {
            size: cx.settings.number("emojiSize").clamp(1.0, 4096.0) as u32,
            hyperlinks: cx.settings.bool("useHyperLinks"),
            text: if text.is_empty() { "{{NAME}}".into() } else { text },
        }
    }

    /// The link for one token: a markdown link, or the bare URL.
    fn link(&self, token: &Token) -> String {
        let url = emoji_url(token, self.size);
        if self.hyperlinks {
            format!("[{}]({url})", self.text.replace("{{NAME}}", token.name))
        } else {
            url
        }
    }
}

/// Whether a link needs a space before it: Discord only embeds it when it
/// stands on its own.
fn needs_space_before(content: &str, at: usize) -> bool {
    content[..at].chars().next_back().is_some_and(|c| !c.is_whitespace())
}

fn needs_space_after(content: &str, at: usize) -> bool {
    content[at..].chars().next().is_some_and(|c| !c.is_whitespace())
}

/// `content` with every locked emoji token turned into its link.
fn replace_locked(content: &str, locked: &[Id], options: &Options) -> String {
    let mut out = String::with_capacity(content.len());
    let mut at = 0;
    for token in tokens(content) {
        if !locked.iter().any(|l| l.0 == token.id) {
            continue;
        }
        out.push_str(&content[at..token.start]);
        if needs_space_before(content, token.start) {
            out.push(' ');
        }
        out.push_str(&options.link(&token));
        if needs_space_after(content, token.end) {
            out.push(' ');
        }
        at = token.end;
    }
    out.push_str(&content[at..]);
    out
}

pub struct FakeNitro;

impl Plugin for FakeNitro {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ID,
            name: "FakeNitro",
            description: "Sends custom emoji you may not use as links, which show up as the emoji.",
            authors: &["RustCord"],
            vencord_equivalent: Some("FakeNitro"),
            default_enabled: false,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::bool(
                "enableEmojiBypass",
                "Send emoji you can't use",
                "Offers every server's emoji in the picker and turns the ones this channel won't take into links.",
                true,
            ),
            SettingDef::select("emojiSize", "Emoji size", "Size asked of Discord's emoji CDN.", "48", MEDIA_SIZES),
            SettingDef::bool(
                "useHyperLinks",
                "Link the emoji's name",
                "On, the message shows the emoji's name as a link. Off, it shows the bare image URL.",
                true,
            ),
            SettingDef::text(
                "hyperLinkText",
                "Link text",
                "What the link says; {{NAME}} becomes the emoji's name. Empty shows the name.",
                "{{NAME}}",
                false,
            ),
        ]
    }

    fn before_send(&mut self, cx: &Cx, msg: &mut OutgoingMessage) -> bool {
        if cx.settings.bool("enableEmojiBypass") && !cx.locked_emoji.is_empty() {
            msg.content = replace_locked(&msg.content, cx.locked_emoji, &Options::new(cx));
        }
        true
    }

    fn before_edit(&mut self, cx: &Cx, _channel: Id, content: &mut String) -> bool {
        if cx.settings.bool("enableEmojiBypass") && !cx.locked_emoji.is_empty() {
            *content = replace_locked(content, cx.locked_emoji, &Options::new(cx));
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PluginSettings, Rencord, SettingValue};

    fn settings(hyperlinks: bool, text: &str, size: &str) -> PluginSettings {
        let mut s = PluginSettings::new(FakeNitro.settings(), Default::default());
        s.set("useHyperLinks", SettingValue::Bool(hyperlinks));
        s.set("hyperLinkText", SettingValue::Text(text.into()));
        s.set("emojiSize", SettingValue::Text(size.into()));
        s
    }

    fn options(hyperlinks: bool, text: &str, size: u32) -> Options {
        Options { size, hyperlinks, text: text.into() }
    }

    fn token(content: &str) -> Token<'_> {
        tokens(content).pop().expect("a token")
    }

    #[test]
    fn metadata_matches_spec() {
        let meta = FakeNitro.meta();
        assert_eq!(meta.id, ID);
        assert_eq!(meta.name, "FakeNitro");
        assert_eq!(meta.vencord_equivalent, Some("FakeNitro"));
        assert!(!meta.default_enabled);
    }

    #[test]
    fn finds_plain_and_animated_tokens() {
        assert_eq!(
            token("<:cat:123>"),
            Token { id: 123, name: "cat", animated: false, start: 0, end: 10 }
        );
        assert!(token("<a:cat:123>").animated);
        assert!(token("<a:party:9>").animated, "an a: token is animated");
        assert_eq!(tokens("no emoji here").len(), 0);
    }

    #[test]
    fn leaves_escaped_tokens_alone() {
        assert_eq!(tokens(r"\<:cat:1>").len(), 0);
        assert_eq!(tokens(r"\\<:cat:1>").len(), 0, "any backslash before it escapes the token");
    }

    #[test]
    fn builds_the_cdn_url_like_vencord() {
        assert_eq!(
            emoji_url(&token("<:cat:123>"), 48),
            "https://cdn.discordapp.com/emojis/123.png?size=48&name=cat&lossless=true"
        );
        assert_eq!(
            emoji_url(&token("<a:party:9>"), 160),
            "https://cdn.discordapp.com/emojis/9.gif?size=160&name=party&lossless=true"
        );
    }

    #[test]
    fn encodes_names_that_need_it() {
        assert_eq!(encode_name("cat"), "cat");
        assert_eq!(encode_name("party~time"), "party~time");
        assert_eq!(encode_name("a b+c"), "a%20b%2Bc");
    }

    #[test]
    fn replaces_only_locked_emoji() {
        let content = "<:cat:123> and <:dog:456>";
        let out = replace_locked(content, &[Id(456)], &options(true, "{{NAME}}", 48));
        assert_eq!(
            out,
            "<:cat:123> and [dog](https://cdn.discordapp.com/emojis/456.png?size=48&name=dog&lossless=true)"
        );
    }

    #[test]
    fn keeps_links_apart_from_the_words_around_them() {
        let o = options(true, "{{NAME}}", 48);
        let url = "https://cdn.discordapp.com/emojis/123.png?size=48&name=cat&lossless=true";
        assert_eq!(replace_locked("hi<:cat:123>", &[Id(123)], &o), format!("hi [cat]({url})"));
        assert_eq!(replace_locked("<:cat:123>hi", &[Id(123)], &o), format!("[cat]({url}) hi"));
        assert_eq!(replace_locked("hi <:cat:123> there", &[Id(123)], &o), format!("hi [cat]({url}) there"));
        assert_eq!(replace_locked("a<:cat:123>b", &[Id(123)], &o), format!("a [cat]({url}) b"));
    }

    #[test]
    fn sends_the_bare_url_without_hyperlinks() {
        let out = replace_locked("<:cat:123>", &[Id(123)], &options(false, "{{NAME}}", 48));
        assert_eq!(out, "https://cdn.discordapp.com/emojis/123.png?size=48&name=cat&lossless=true");
    }

    #[test]
    fn uses_the_link_text_setting() {
        let out = replace_locked("<:cat:123>", &[Id(123)], &options(true, "the {{NAME}} emoji", 64));
        assert_eq!(
            out,
            "[the cat emoji](https://cdn.discordapp.com/emojis/123.png?size=64&name=cat&lossless=true)"
        );
    }

    #[test]
    fn replaces_several_tokens_and_leaves_the_rest() {
        let content = "look <:cat:123> and <a:party:9>!";
        let out = replace_locked(content, &[Id(123), Id(9)], &options(false, "{{NAME}}", 48));
        assert_eq!(
            out,
            "look https://cdn.discordapp.com/emojis/123.png?size=48&name=cat&lossless=true and \
             https://cdn.discordapp.com/emojis/9.gif?size=48&name=party&lossless=true !"
        );
    }

    #[test]
    fn leaves_everything_alone_when_nothing_is_locked() {
        let content = "<:cat:123> hi";
        assert_eq!(replace_locked(content, &[], &options(true, "{{NAME}}", 48)), content);
    }

    #[test]
    fn before_send_can_be_switched_off() {
        let s = settings(true, "{{NAME}}", "48");
        let mut m = OutgoingMessage { content: "<:cat:123>".into(), ..Default::default() };
        FakeNitro.before_send(&Cx { me: None, settings: &s, locked_emoji: &[Id(123)] }, &mut m);
        assert!(m.content.starts_with("[cat]("), "{}", m.content);

        let mut off = PluginSettings::new(FakeNitro.settings(), Default::default());
        off.set("enableEmojiBypass", SettingValue::Bool(false));
        FakeNitro.before_send(&Cx { me: None, settings: &off, locked_emoji: &[Id(123)] }, &mut m);
        assert_eq!(m.content, "[cat](https://cdn.discordapp.com/emojis/123.png?size=48&name=cat&lossless=true)");
    }

    #[test]
    fn before_edit_rewrites_the_new_content() {
        let s = settings(false, "{{NAME}}", "48");
        let mut text = "<:cat:123> edited".to_string();
        FakeNitro.before_edit(&Cx { me: None, settings: &s, locked_emoji: &[Id(123)] }, Id(1), &mut text);
        assert_eq!(
            text,
            "https://cdn.discordapp.com/emojis/123.png?size=48&name=cat&lossless=true edited"
        );
    }

    #[test]
    fn works_through_rencord_manager() {
        let mut r = Rencord::load(None);
        let idx = r.entries().iter().position(|e| e.meta.id == ID).expect("FakeNitro registered");
        assert!(!r.entries()[idx].enabled);

        // Disabled: the token goes out as typed.
        let mut m = OutgoingMessage { content: "<:cat:123>".into(), ..Default::default() };
        assert!(r.before_send(&mut m, &[Id(123)]));
        assert_eq!(m.content, "<:cat:123>");

        r.set_enabled(idx, true);
        let mut m = OutgoingMessage { content: "<:cat:123>".into(), ..Default::default() };
        assert!(r.before_send(&mut m, &[]));
        assert_eq!(m.content, "<:cat:123>", "no locked emoji, nothing to do");

        let mut m = OutgoingMessage { content: "<:cat:123>".into(), ..Default::default() };
        assert!(r.before_send(&mut m, &[Id(123)]));
        assert!(m.content.starts_with("[cat](https://cdn.discordapp.com/emojis/123.png"), "{}", m.content);
    }
}