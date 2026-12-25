use std::{
    env, fs,
    io::{self, ErrorKind},
    path::{Path, PathBuf},
};

use perihelion_game::TextSpeed;
use serde::{Deserialize, Serialize};

/// What the player prefers, whichever game is played.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Whether everything moves as smoothly as the display can show it, and not in the original's
    /// steps.
    pub is_smooth: bool,
    /// Whether scenes in three dimensions are drawn in the size of the window, and not in that of
    /// the original.
    pub is_sharp: bool,
    /// How fast text appears.
    pub text_speed: TextSpeed,
    /// Whether buttons light up in any case when they are pressed.
    pub lights_buttons: bool,
    /// Whether things can be touched wherever they are seen.
    pub widens_touch: bool,
    /// Whether the program starts at the title screen.
    pub skips_logos: bool,
    /// How loud the sound is, where one is as loud as the original.
    pub volume: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            is_smooth: true,
            is_sharp: true,
            text_speed: TextSpeed::Fast,
            lights_buttons: true,
            widens_touch: true,
            skips_logos: false,
            volume: 1.0,
        }
    }
}

/// The file that holds the settings.
#[derive(Debug)]
pub struct SettingsFile {
    /// Where the file is, if there is a place for it.
    path: Option<PathBuf>,
    /// What was read or written last.
    stored: Settings,
}

impl SettingsFile {
    /// Reads the settings of the current user, which are the usual ones if they cannot be read.
    pub fn open() -> Self {
        let path = default_path();
        let stored = path.as_deref().map(read).transpose();
        let stored = stored.unwrap_or_else(|problem| {
            eprintln!("The options cannot be read, so they are the usual ones: {problem}");
            None
        });

        Self {
            path,
            stored: stored.unwrap_or_default(),
        }
    }

    /// Returns what is in the file.
    pub const fn settings(&self) -> &Settings {
        &self.stored
    }

    /// Replaces what is in the file, unless it is the same already.
    pub fn store(&mut self, settings: &Settings) -> io::Result<()> {
        if self.stored == *settings {
            return Ok(());
        }

        if let Some(path) = &self.path {
            if let Some(directory) = path.parent() {
                fs::create_dir_all(directory)?;
            }
            fs::write(path, serde_json::to_string_pretty(settings)?)?;
        }

        self.stored = settings.clone();
        Ok(())
    }
}

/// Reads the settings from a file, which are the usual ones if there is no file yet.
fn read(path: &Path) -> io::Result<Settings> {
    match fs::read(path) {
        Ok(contents) => Ok(serde_json::from_slice(&contents)?),
        Err(problem) if problem.kind() == ErrorKind::NotFound => Ok(Settings::default()),
        Err(problem) => Err(problem),
    }
}

/// Returns where the settings of the current user are.
fn default_path() -> Option<PathBuf> {
    let configuration = env::var_os("XDG_CONFIG_HOME")
        .or_else(|| env::var_os("APPDATA"))
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(".config")))?;

    Some(configuration.join("perihelion").join("settings.json"))
}
