use kmcore::{Error, Result};
use std::{env, fs, io, path::PathBuf};

fn path(name: &str) -> Result<PathBuf> {
    let base = env::var_os("APPDATA")
        .or_else(|| env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")));
    let base = base.ok_or_else(|| Error::Io("no folder to keep settings in".into()))?;
    Ok(base.join("keymouse").join(name))
}

pub fn read(name: &str) -> Result<String> {
    match fs::read_to_string(path(name)?) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(Error::Io(format!("could not read {name}: {e}"))),
    }
}

pub fn write(name: &str, text: &str) -> Result<()> {
    let path = path(name)?;
    let unfinished = path.with_extension("new");
    let folder = path.parent().map_or(Ok(()), fs::create_dir_all);
    folder
        .and_then(|()| fs::write(&unfinished, text))
        .and_then(|()| fs::rename(&unfinished, &path))
        .map_err(|e| Error::Io(format!("could not write {name}: {e}")))
}
