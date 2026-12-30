use std::{
    env, fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use perihelion_game::Card;
use perihelion_window::STATE_COUNT;

/// The file that holds the contents of the game card, and the one next to it with more slots.
#[derive(Debug)]
pub struct Storage {
    path: PathBuf,
    card: Arc<Card>,
    /// What follows the contents. Some emulators add something of their own.
    rest: Vec<u8>,
}

impl Storage {
    /// Reads a file, or prepares to create it if it does not exist.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let contents = read(&path)?;
        let more = read(&beside(&path, ".more"))?;

        Ok(Self {
            path,
            card: Arc::new(Card::from_bytes(&contents).with_more(&more)),
            rest: contents.get(Card::SIZE..).unwrap_or_default().to_vec(),
        })
    }

    /// Returns what is in the file.
    pub const fn card(&self) -> &Arc<Card> {
        &self.card
    }

    /// Replaces what is in the file, unless it is the same already.
    pub fn store(&mut self, card: &Arc<Card>) -> io::Result<()> {
        if Arc::ptr_eq(&self.card, card) || self.card == *card {
            return Ok(());
        }

        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }

        if self.card.bytes() != card.bytes() {
            replace(&self.path, &[card.bytes(), &self.rest])?;
        }
        if !self.card.has_same_more(card) {
            replace(&beside(&self.path, ".more"), &[&card.more_bytes()])?;
        }

        self.card = Arc::clone(card);
        Ok(())
    }

    /// Reads the save states, which are beside the file. Those that do not exist are empty.
    pub fn states(&self) -> io::Result<Vec<Vec<u8>>> {
        (0..STATE_COUNT)
            .map(|place| read(&self.state_path(place)))
            .collect()
    }

    /// Replaces a save state.
    pub fn store_state(&self, place: usize, file: &[u8]) -> io::Result<()> {
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }

        replace(&self.state_path(place), &[file])
    }

    fn state_path(&self, place: usize) -> PathBuf {
        beside(&self.path, &format!(".state{place}"))
    }

    /// Returns where the file is.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Reads a file, which is empty if it does not exist.
fn read(path: &Path) -> io::Result<Vec<u8>> {
    match fs::read(path) {
        Err(problem) if problem.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        result => result,
    }
}

/// Replaces what is in a file. The old one stays as it is until the new one is complete.
fn replace(path: &Path, parts: &[&[u8]]) -> io::Result<()> {
    let name = beside(path, ".new");
    let mut file = fs::File::create(&name)?;
    for part in parts {
        file.write_all(part)?;
    }
    file.sync_all()?;
    fs::rename(&name, path)
}

/// Adds something to the name of a file.
fn beside(path: &Path, ending: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(ending);
    name.into()
}

/// Returns where saves go unless the player says otherwise.
pub fn default_path() -> Option<PathBuf> {
    const USUAL: &str = if cfg!(target_os = "macos") {
        "Library/Application Support"
    } else {
        ".local/share"
    };

    let data = env::var_os("XDG_DATA_HOME")
        .or_else(|| env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(USUAL)))?;

    Some(data.join("perihelion").join("perihelion.sav"))
}
