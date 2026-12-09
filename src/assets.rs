use gpui_kit::assets::{Assets, icon_assets};
use gpui_kit::{AssetSource, Result, SharedString};
use std::borrow::Cow;

icon_assets!(LedgerIcons, [BookOpenText, Gavel, Pencil, Trash, Users]);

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
