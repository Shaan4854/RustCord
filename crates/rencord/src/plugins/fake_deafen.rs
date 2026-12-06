//! Port of Vencord's FakeDeafen: in a call you show as muted, deafened and
//! with the camera off to everyone else, while your own headphones and
//! microphone keep working — you still hear the call, and still talk if you
//! aren't really muted.
//!
//! Vencord patches `self_mute` / `self_deaf` / `self_video` in Discord's voice
//! state update (op 4) and takes the values from its settings; Rencord's
//! [`Plugin::before_voice_state`] hook is the same seam, so the whole lie is
//! here. The settings are substituted, not merged: with "Show as muted" off
//! you look unmuted even if you really muted yourself, exactly as Vencord
//! does.
//!
//! The keybind is ported: F9 unless another key is chosen, or the custom one
//! when "Use custom keybind" is on, read exactly as Vencord's `parseKeybind`
//! reads it. Vencord has no plain on/off setting — its panel button and this
//! key call `toggleFakeDeafen` — so here the switch is this plugin's "Fake
//! deafen" setting, the key flips it too, and RustCord's right-click menu on
//! you in a call has a "Fake Deafen" entry. What is left out is only the
//! settings-panel button and its icon switch (`hideIcon`): RustCord has no
//! plugin panel buttons. Camera / Mute / Deafen are settings, and "Mute your
//! microphone" is applied when the switch goes on.

use crate::{Cx, OwnVoiceState, Plugin, PluginMeta, PluginSettings, SettingDef};

pub const ID: &str = "FakeDeafen";

/// Vencord's keybind choices, value → label, F9 by default.
const KEYBINDS: &[(&str, &str)] = &[
    ("f1", "F1"),
    ("f2", "F2"),
    ("f3", "F3"),
    ("f4", "F4"),
    ("f5", "F5"),
    ("f6", "F6"),
    ("f7", "F7"),
    ("f8", "F8"),
    ("f9", "F9"),
    ("f10", "F10"),
    ("f11", "F11"),
    ("f12", "F12"),
    ("ctrl+d", "Ctrl+D"),
    ("ctrl+shift+d", "Ctrl+Shift+D"),
    ("alt+d", "Alt+D"),
    ("alt+f", "Alt+F"),
    ("ctrl+alt+d", "Ctrl+Alt+D"),
    ("shift+f9", "Shift+F9"),
    ("shift+f10", "Shift+F10"),
    ("shift+f11", "Shift+F11"),
    ("shift+f12", "Shift+F12"),
];

/// The keybind in force, read Vencord's way: the custom one when
/// `useCustomKeybind` is on and it isn't empty, else the chosen key, else F9.
pub fn chosen_keybind(s: &PluginSettings) -> String {
    let custom = s.text("customKeybind");
    if s.bool("useCustomKeybind") && !custom.trim().is_empty() {
        return custom.trim().to_lowercase();
    }
    let key = s.text("keybind").trim().to_lowercase();
    if key.is_empty() { "f9".to_string() } else { key }
}

/// Vencord's `parseKeybind`: "Ctrl+Shift+D" → (ctrl, shift, alt, "d"). Any
/// part may be "ctrl"/"control", "shift" or "alt"; the last part is the key.
pub fn parse_keybind(keybind: &str) -> (bool, bool, bool, String) {
    let lower = keybind.trim().to_lowercase();
    let parts: Vec<&str> = lower.split('+').map(str::trim).collect();
    let ctrl = parts.contains(&"ctrl") || parts.contains(&"control");
    let shift = parts.contains(&"shift");
    let alt = parts.contains(&"alt");
    (ctrl, shift, alt, parts.last().copied().unwrap_or_default().to_string())
}

/// Whether a key event is the keybind: modifiers compare exactly (Ctrl also
/// counting Cmd, as Vencord does with `metaKey`) and the key is compared
/// without case.
pub fn keybind_matches(keybind: &str, ctrl: bool, shift: bool, alt: bool, key: &str) -> bool {
    let (c, s, a, k) = parse_keybind(keybind);
    !k.is_empty() && c == ctrl && s == shift && a == alt && k == key.to_lowercase()
}

pub struct FakeDeafen;

impl Plugin for FakeDeafen {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ID,
            name: "FakeDeafen",
            description: "You're deafened but you're not: others see you muted, deafened and camera off while the call plays on.",
            authors: &["desu", "viciouscal"],
            vencord_equivalent: Some("FakeDeafen"),
            default_enabled: false,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::bool(
                "fake",
                "Fake deafen",
                "Show yourself as deafened (and as the three below say) while the call keeps playing.",
                false,
            ),
            SettingDef::bool("mute", "Show as muted", "What others see for your microphone while faking.", true),
            SettingDef::bool("deafen", "Show as deafened", "What others see for your headphones while faking.", true),
            SettingDef::bool("cam", "Show as on camera", "What others see for your camera while faking.", false),
            SettingDef::select(
                "keybind",
                "Keybind",
                "Key that switches the fake deafen (Vencord's default: F9).",
                "f9",
                KEYBINDS,
            ),
            SettingDef::bool(
                "useCustomKeybind",
                "Use custom keybind",
                "Use the key written below instead of the chosen key.",
                false,
            ),
            SettingDef::text(
                "customKeybind",
                "Custom keybind",
                "For example \"ctrl+shift+d\". Used only when \"Use custom keybind\" is on.",
                "ctrl+shift+d",
                false,
            ),
            SettingDef::bool(
                "muteUponFakeDeafen",
                "Mute your microphone",
                "Really mute your microphone when the fake deafen is switched on.",
                false,
            ),
        ]
    }

    fn before_voice_state(&mut self, cx: &Cx, state: &mut OwnVoiceState) {
        if !cx.settings.bool("fake") {
            return;
        }
        state.mute = cx.settings.bool("mute");
        state.deaf = cx.settings.bool("deafen");
        state.video = cx.settings.bool("cam");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PluginSettings, SettingValue};

    fn cx(s: &PluginSettings) -> Cx<'_> {
        Cx { me: None, settings: s, locked_emoji: &[] }
    }

    #[test]
    fn metadata_matches_vencord() {
        let meta = FakeDeafen.meta();
        assert_eq!(meta.id, ID);
        assert_eq!(meta.name, "FakeDeafen");
        assert_eq!(meta.vencord_equivalent, Some("FakeDeafen"));
        assert!(!meta.default_enabled);
    }

    #[test]
    fn defaults_match_vencord() {
        let s = PluginSettings::new(FakeDeafen.settings(), Default::default());
        assert!(!s.bool("fake"), "faking is off until asked for");
        assert!(s.bool("mute"), "Vencord shows you muted");
        assert!(s.bool("deafen"), "and deafened");
        assert!(!s.bool("cam"));
        assert!(!s.bool("muteUponFakeDeafen"));
        assert_eq!(s.text("keybind"), "f9", "Vencord's default key");
        assert!(!s.bool("useCustomKeybind"));
        assert_eq!(s.text("customKeybind"), "");
    }

    #[test]
    fn keybinds_parse_like_vencord() {
        assert_eq!(parse_keybind("f9"), (false, false, false, "f9".to_string()));
        assert_eq!(parse_keybind("Ctrl+Shift+D"), (true, true, false, "d".to_string()));
        assert_eq!(parse_keybind("alt+control+f"), (true, false, true, "f".to_string()));
        assert_eq!(parse_keybind("f9").3, "f9");
        assert!(keybind_matches("ctrl+d", true, false, false, "d"));
        assert!(keybind_matches("ctrl+d", true, false, false, "D"), "keys compare without case");
        assert!(!keybind_matches("ctrl+d", true, false, false, "f"), "the key must match");
        assert!(!keybind_matches("ctrl+d", true, false, true, "d"), "modifiers compare exactly");
        assert!(!keybind_matches("ctrl+d", false, false, false, "d"));
        assert!(keybind_matches("f9", false, false, false, "f9"));
        assert!(!keybind_matches("", false, false, false, ""), "an empty keybind never fires");
    }

    #[test]
    fn the_keybind_setting_falls_back_like_vencord() {
        let mut s = PluginSettings::new(FakeDeafen.settings(), Default::default());
        assert_eq!(chosen_keybind(&s), "f9");
        s.set("keybind", SettingValue::Text("F10".into()));
        assert_eq!(chosen_keybind(&s), "f10", "the chosen key, lowercased");
        s.set("useCustomKeybind", SettingValue::Bool(true));
        assert_eq!(chosen_keybind(&s), "f10", "an empty custom key falls back to the choice");
        s.set("customKeybind", SettingValue::Text(" Ctrl+Shift+D ".into()));
        assert_eq!(chosen_keybind(&s), "ctrl+shift+d", "the custom key wins, trimmed");
        s.set("useCustomKeybind", SettingValue::Bool(false));
        assert_eq!(chosen_keybind(&s), "f10");
    }

    #[test]
    fn the_hook_lies_only_while_faking() {
        let mut s = PluginSettings::new(FakeDeafen.settings(), Default::default());
        let real = OwnVoiceState { mute: false, deaf: false, video: true };
        let mut told = real;
        FakeDeafen.before_voice_state(&cx(&s), &mut told);
        assert_eq!(told, real, "off: Discord hears the truth");

        s.set("fake", SettingValue::Bool(true));
        let mut told = real;
        FakeDeafen.before_voice_state(&cx(&s), &mut told);
        assert_eq!(told, OwnVoiceState { mute: true, deaf: true, video: false });

        // Substituted, not merged: showing as unmuted works even while muted.
        s.set("mute", SettingValue::Bool(false));
        s.set("cam", SettingValue::Bool(true));
        let mut told = OwnVoiceState { mute: true, deaf: true, video: false };
        FakeDeafen.before_voice_state(&cx(&s), &mut told);
        assert_eq!(told, OwnVoiceState { mute: false, deaf: true, video: true });
    }

    #[test]
    fn the_setting_reaches_rencord() {
        let mut r = crate::Rencord::load(None);
        let idx = r.entries().iter().position(|e| e.meta.id == ID).expect("FakeDeafen registered");
        r.set_enabled(idx, true);
        let mut told = OwnVoiceState::default();
        r.before_voice_state(&mut told);
        assert!(!told.mute && !told.deaf, "enabled but not faking: the real state passes");
        r.set_setting(idx, "fake", SettingValue::Bool(true));
        let mut told = OwnVoiceState::default();
        r.before_voice_state(&mut told);
        assert!(told.mute && told.deaf, "the client sends the fake state");
        assert!(!told.video);
    }
}
