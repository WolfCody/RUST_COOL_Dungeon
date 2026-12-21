// SPDX-License-Identifier: GPL-3.0-or-later
use dungeon_audio::signals::BANK;
use std::{env, fs, io, path::PathBuf};

fn main() -> io::Result<()> {
    let dir =
        PathBuf::from(env::args_os().nth(1).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "Expected output directory")
        })?);
    fs::create_dir_all(&dir)?;
    for (name, cue) in BANK {
        fs::write(dir.join(format!("{name}.wav")), cue.wave())?;
    }
    Ok(())
}
