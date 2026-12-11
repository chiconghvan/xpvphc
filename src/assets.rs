use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

icon_assets!(
    LedgerIcons,
    [
        BookOpenText,
        Download,
        Gavel,
        LockKeyhole,
        Pencil,
        Trash,
        Upload,
        Users
    ]
);

pub struct LedgerAssets;

impl AssetSource for LedgerAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        match LedgerIcons.load(path)? {
            Some(bytes) => Ok(Some(bytes)),
            None => Assets.load(path),
        }
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut paths = Assets.list(path)?;
        paths.extend(LedgerIcons.list(path)?);
        paths.sort_unstable();
        paths.dedup();
        Ok(paths)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_card_icons_are_embedded() {
        for name in ["external-link", "download", "trash"] {
            let svg = LedgerAssets
                .load(&format!("icons/{name}.svg"))
                .unwrap()
                .unwrap();
            assert!(std::str::from_utf8(&svg).unwrap().contains("<svg"));
        }
    }

    #[test]
    fn sidebar_toggle_icons_are_embedded() {
        for name in ["menu", "panel-left-close", "upload"] {
            assert!(
                LedgerAssets
                    .load(&format!("icons/{name}.svg"))
                    .unwrap()
                    .is_some()
            );
        }
    }
}
