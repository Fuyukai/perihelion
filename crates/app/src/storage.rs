use std::{
    env, fs,
    io::{self, ErrorKind, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

use perihelion_game::Card;

/// The file that holds the contents of the game card.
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
        let contents = match fs::read(&path) {
            Ok(contents) => contents,
            Err(problem) if problem.kind() == ErrorKind::NotFound => Vec::new(),
            Err(problem) => return Err(problem),
        };

        Ok(Self {
            path,
            card: Arc::new(Card::from_bytes(&contents)),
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

        // The old file stays as it is until the new one is complete.
        let mut name = self.path.clone().into_os_string();
        name.push(".new");
        let mut file = fs::File::create(&name)?;
        file.write_all(card.bytes())?;
        file.write_all(&self.rest)?;
        file.sync_all()?;
        fs::rename(&name, &self.path)?;

        self.card = Arc::clone(card);
        Ok(())
    }

    /// Returns where the file is.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Returns where saves go unless the player says otherwise.
pub fn default_path() -> Option<PathBuf> {
    let data = env::var_os("XDG_DATA_HOME")
        .or_else(|| env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(".local/share")))?;

    Some(data.join("perihelion").join("perihelion.sav"))
}
