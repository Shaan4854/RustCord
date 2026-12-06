//! Port of Vencord's BetterFolders: an open server folder's servers in a
//! column of their own beside the rail instead of inline in it, plus the
//! folder clicks Vencord adds (closing other folders when one opens, closing
//! a folder when one of its servers is picked, and so on).
//!
//! Like the other UI plugins, RustCord draws this (see `ui::sidebar`); the
//! plugin carries the switch and the settings.
//!
//! Left out: `sidebarAnim` (Rencord's panels appear at once, with no width
//! animation); Vencord's grid patches and its channel-resize offset fix
//! (RustCord lays the panels out itself, so the column simply takes 72 px
//! from the chat while it is open); and dragging a server out of the column
//! (Rencord's rail drag only knows the rail's own rows as drop targets, and
//! the column draws its servers without drag handling).

use crate::{Plugin, PluginMeta, SettingDef};

pub const ID: &str = "BetterFolders";

/// Vencord's `FolderIconDisplay`, as the select's values.
pub const FOLDER_ICON_NEVER: &str = "0";
pub const FOLDER_ICON_ALWAYS: &str = "1";
/// Shown only while more than one folder is open.
pub const FOLDER_ICON_MORE_THAN_ONE: &str = "2";

const FOLDER_ICONS: &[(&str, &str)] = &[
    (FOLDER_ICON_NEVER, "Never"),
    (FOLDER_ICON_ALWAYS, "Always"),
    (FOLDER_ICON_MORE_THAN_ONE, "When more than one folder is expanded"),
];

/// Vencord's `shouldShowFolderIconAndBackground` for its sidebar: whether
/// a folder's icon and background are drawn above its servers there, given
/// the setting and how many folders are open.
pub fn show_folder_icon(display: &str, expanded: usize) -> bool {
    match display {
        FOLDER_ICON_NEVER => false,
        FOLDER_ICON_MORE_THAN_ONE => expanded > 1,
        _ => true,
    }
}

pub struct BetterFolders;

impl Plugin for BetterFolders {
    fn meta(&self) -> PluginMeta {
        PluginMeta {
            id: ID,
            name: "BetterFolders",
            description: "Shows an open server folder's servers in their own column beside the server list.",
            authors: &["RustCord"],
            vencord_equivalent: Some("BetterFolders"),
            default_enabled: false,
        }
    }

    fn settings(&self) -> Vec<SettingDef> {
        vec![
            SettingDef::bool(
                "sidebar",
                "Dedicated sidebar",
                "Show an open folder's servers in their own column instead of in the server list.",
                true,
            ),
            SettingDef::bool(
                "closeAllFolders",
                "Close folders on a server outside one",
                "Close every open folder when picking a server that isn't in one.",
                false,
            ),
            SettingDef::bool(
                "closeAllHomeButton",
                "Close folders on Home",
                "Close every open folder when clicking Home.",
                false,
            ),
            SettingDef::bool(
                "closeOthers",
                "Close other folders",
                "Close the other open folders when opening one.",
                false,
            ),
            SettingDef::bool(
                "closeServerFolder",
                "Close the folder when picking a server in it",
                "Close the folder whose server was picked.",
                false,
            ),
            SettingDef::bool(
                "forceOpen",
                "Open the folder when switching to its server",
                "Open a folder whenever one of its servers is picked.",
                false,
            ),
            SettingDef::bool(
                "keepIcons",
                "Keep the server icons in the folder",
                "Keep the open folder's tile in the server list showing its servers' icons while they're in the column.",
                false,
            ),
            SettingDef::select(
                "showFolderIcon",
                "Folder icon in the column",
                "When the open folder's icon and background are drawn above its servers.",
                FOLDER_ICON_ALWAYS,
                FOLDER_ICONS,
            ),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PluginSettings;

    #[test]
    fn metadata_matches_spec() {
        let meta = BetterFolders.meta();
        assert_eq!(meta.id, ID);
        assert_eq!(meta.name, "BetterFolders");
        assert_eq!(meta.vencord_equivalent, Some("BetterFolders"));
        assert!(!meta.default_enabled);
    }

    #[test]
    fn defaults_match_vencord() {
        let s = PluginSettings::new(BetterFolders.settings(), Default::default());
        assert!(s.bool("sidebar"), "the sidebar is on by default");
        for key in ["closeAllFolders", "closeAllHomeButton", "closeOthers", "closeServerFolder", "forceOpen", "keepIcons"] {
            assert!(!s.bool(key), "{key} is off by default");
        }
        assert_eq!(s.text("showFolderIcon"), FOLDER_ICON_ALWAYS);
    }

    #[test]
    fn the_folder_icon_shows_like_vencord() {
        assert!(!show_folder_icon(FOLDER_ICON_NEVER, 3));
        assert!(show_folder_icon(FOLDER_ICON_ALWAYS, 1));
        assert!(!show_folder_icon(FOLDER_ICON_MORE_THAN_ONE, 1));
        assert!(show_folder_icon(FOLDER_ICON_MORE_THAN_ONE, 2));
        // Vencord falls back to showing it for a value it doesn't know.
        assert!(show_folder_icon("nonsense", 0));
    }

    #[test]
    fn the_setting_reaches_rencord() {
        let mut r = crate::Rencord::load(None);
        let idx = r.entries().iter().position(|e| e.meta.id == ID).expect("BetterFolders registered");
        assert!(!r.entries()[idx].enabled);
        r.set_enabled(idx, true);
        let e = r.enabled(ID).expect("enabled");
        assert!(e.settings.bool("sidebar"), "the client reads this to draw the column");
        assert!(!e.settings.bool("closeOthers"));
    }
}