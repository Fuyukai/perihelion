use std::sync::{
    Arc,
    mpsc::{Receiver, Sender, channel},
};

use eframe::egui::{Button, Grid, Ui};
use perihelion_debugger::{Heading, Session, SnapshotError};
use perihelion_script::Scene;

use crate::Keeper;

/// Places for save states. The first one has keys of its own.
pub const STATE_COUNT: usize = 9;
/// The place that the keys use.
pub const QUICK: usize = 0;

/// What the player wants to do with a save state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// To write one to a place.
    Save(usize),
    /// To go on from the one in a place.
    Load(usize),
}

/// A save state.
struct State {
    file: Arc<Vec<u8>>,
    heading: Result<Heading, SnapshotError>,
}

/// The save states of the player.
pub struct Shelf {
    states: [Option<State>; STATE_COUNT],
    sender: Sender<Result<(), String>>,
    receiver: Receiver<Result<(), String>>,
}

impl Shelf {
    /// Takes over the files that are kept already. Places without one are empty.
    pub fn new(files: Vec<Vec<u8>>) -> Self {
        let (sender, receiver) = channel();
        let mut files = files.into_iter();
        let states = std::array::from_fn(|_| {
            let file = files.next().filter(|file| !file.is_empty())?;
            Some(State::new(Arc::new(file)))
        });

        Self {
            states,
            sender,
            receiver,
        }
    }

    /// Does what the player wants, and says what became of it.
    pub fn fulfil(
        &mut self,
        wish: Wish,
        session: &mut Session,
        keeper: &mut dyn Keeper,
    ) -> Result<String, String> {
        match wish {
            Wish::Save(place) => {
                let file = session.snapshot().map_err(not_saved)?;
                let state = State::new(Arc::new(file));
                keeper.keep_state(place, Arc::clone(&state.file), self.sender.clone());
                self.states[place] = Some(state);
                Ok(format!("Saved {}", name(place)))
            }
            Wish::Load(place) => {
                let name = name(place);
                let state = self.states[place]
                    .as_ref()
                    .ok_or_else(|| format!("There is no {name} yet"))?;
                session
                    .restore(&state.file)
                    .map_err(|problem| format!("The {name} cannot be loaded: {problem}"))?;
                Ok(format!("Loaded {name}"))
            }
        }
    }

    /// Returns why a state could not be kept, if that has happened since the last time.
    pub fn problem(&self) -> Option<String> {
        self.receiver
            .try_iter()
            .find_map(Result::err)
            .map(not_saved)
    }

    /// Lists the states, and returns what the player wants.
    pub fn show(&self, ui: &mut Ui) -> Option<Wish> {
        let mut wish = None;

        Grid::new("states").show(ui, |ui| {
            for (place, state) in self.states.iter().enumerate() {
                if place == QUICK {
                    ui.label("Quick");
                } else {
                    ui.label(place.to_string());
                }
                ui.label(state.as_ref().map_or("Empty".to_owned(), State::describe));

                if ui.button("Save").clicked() {
                    wish = Some(Wish::Save(place));
                }
                let load = ui.add_enabled(state.is_some(), Button::new("Load"));
                if load.clicked() {
                    wish = Some(Wish::Load(place));
                }
                ui.end_row();
            }
        });

        ui.separator();
        ui.weak("F4 saves the quick state, and F9 loads it.\nStates may not work in later versions, so save in the game as well.");
        wish
    }
}

impl State {
    fn new(file: Arc<Vec<u8>>) -> Self {
        Self {
            heading: Heading::read(&file),
            file,
        }
    }

    /// Says where in the game it is.
    fn describe(&self) -> String {
        let Ok(heading) = &self.heading else {
            return "Unusable".to_owned();
        };
        let minutes = heading.seconds / 60;

        format!(
            "{}, {}:{:02}:{:02}",
            place_name(heading.scene),
            minutes / 60,
            minutes % 60,
            heading.seconds % 60
        )
    }
}

fn not_saved(problem: String) -> String {
    format!("The state could not be saved: {problem}")
}

fn name(place: usize) -> String {
    if place == QUICK {
        "quick state".to_owned()
    } else {
        format!("state {place}")
    }
}

/// Returns what a player would call a scene.
const fn place_name(scene: Scene) -> &'static str {
    match scene {
        Scene::Logo | Scene::Logo2 => "Logos",
        Scene::Title | Scene::TitleMenu => "Title",
        Scene::Text => "Story",
        Scene::Encounter => "Before a battle",
        Scene::Game => "Battle",
        Scene::Result => "After a battle",
        Scene::Spaceport => "Space port",
        Scene::Navi => "Voyage",
        Scene::Map3 => "Star map",
        Scene::Map4 => "Void gate",
        Scene::ShipMenu => "Shipyard",
        Scene::ShipEdit => "Modules",
        Scene::WeaponEdit => "Weapons",
        Scene::FighterEdit => "Fighters",
        Scene::Plan => "Blueprints",
        Scene::Formation => "Formation",
        Scene::Library => "Database",
        Scene::Help => "Help",
        Scene::Ranking => "Ranking",
        Scene::Save => "List of saves",
        Scene::Movie => "Film",
        Scene::CrewEdit => "Crew",
        Scene::Status => "Status",
        Scene::Config => "Settings",
        Scene::NetPlay => "Multiplayer",
    }
}
