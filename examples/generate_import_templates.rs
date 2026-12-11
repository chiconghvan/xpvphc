use so_xu_phat::excel_import::{ImportKind, template};
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let directory = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("docs/import-excel-sample"));
    fs::create_dir_all(&directory)?;
    for kind in ImportKind::ALL {
        fs::write(directory.join(kind.filename()), template(kind)?)?;
    }
    Ok(())
}
