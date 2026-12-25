use std::{panic::resume_unwind, thread};

use perihelion_game::{Dialogue, Game, GameData, SceneState};
use perihelion_graphics::{Command, Fade, Frame, Picture};

use crate::{
    Moment, ViewError, battle::BattleView, config::ConfigView, cutscene::CutsceneView,
    encounter::EncounterView, library::LibraryView, map::MapView, port::PortView,
    results::ResultsView, saves::SavesView, stage::StageView, title::TitleView,
    title_menu::TitleMenuView, voyage::VoyageView,
};

const SCENE_PRIORITY: u8 = 3;

/// Draws the scenes.
#[derive(Debug)]
pub struct GameView {
    stage: StageView,
    cutscenes: CutsceneView,
    map: MapView,
    voyage: VoyageView,
    port: PortView,
    saves: SavesView,
    title: TitleView,
    title_menu: TitleMenuView,
    config: ConfigView,
    library: LibraryView,
    encounter: EncounterView,
    battle: BattleView,
    results: ResultsView,
}

impl GameView {
    /// Loads the pictures that scenes always need.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            stage: StageView::new(data)?,
            cutscenes: CutsceneView::new(data)?,
            map: MapView::new(data)?,
            voyage: VoyageView::new(data)?,
            port: PortView::new(data)?,
            saves: SavesView::new(data)?,
            title: TitleView::new(data)?,
            title_menu: TitleMenuView::new(data)?,
            config: ConfigView::new(data)?,
            library: LibraryView::new(data)?,
            encounter: EncounterView::new(data)?,
            battle: BattleView::new(data)?,
            results: ResultsView::new(data)?,
        })
    }

    /// Draws the lower screen for layer 0, and the upper one for layer 1.
    ///
    /// `moments` says what to show of each layer, if anything. A layer without a picture
    /// in the result keeps its last one. Scenes that do not work yet have none.
    pub fn draw(
        &mut self,
        data: &GameData,
        game: &Game,
        moments: [Option<Moment>; 2],
    ) -> Result<[Option<Frame>; 2], ViewError> {
        if self.needs_upper(game) && moments.iter().all(Option::is_some) {
            let [lower, upper] = moments;
            let [_, upper] = self.draw(data, game, [None, upper])?;
            let [lower, _] = self.draw(data, game, [lower, None])?;
            return Ok([lower, upper]);
        }

        let mut pictures = [None, None];
        let whiteness = game.curtain.whiteness();

        for (layer, moment) in moments.into_iter().enumerate() {
            let Some(moment) = moment else {
                continue;
            };

            pictures[layer] = self
                .arrange(data, game, layer, moment)?
                .map(|picture| Picture {
                    whiteness,
                    scene_priority: SCENE_PRIORITY,
                    ..picture
                });
        }

        let view = &*self;
        let finish = |layer: usize, picture: Option<Picture>| {
            let picture = picture?;
            let scene = match game.scene_state() {
                SceneState::Map(_) => view.map.draw(layer),
                SceneState::Voyage(_) => view.voyage.draw(layer),
                SceneState::Port(_) => view.port.draw(layer),
                SceneState::Saves(_) => view.saves.draw(layer),
                SceneState::Title(_) => view.title.draw(layer),
                SceneState::TitleMenu(_) => view.title_menu.draw(layer),
                SceneState::Config(_) => view.config.draw(layer),
                SceneState::Library(_) => view.library.draw(layer),
                SceneState::Encounter(_) => view.encounter.draw(layer),
                SceneState::Battle(_) => view.battle.draw(layer),
                SceneState::Results(_) => view.results.draw(layer),
                SceneState::Dialogue(_) | SceneState::None => {
                    view.cutscenes.draw(&game.world, layer)
                }
            };
            Some(picture.draw(&scene))
        };
        let [lower, upper] = pictures;
        if lower.is_none() || upper.is_none() {
            let frames = [finish(0, lower), finish(1, upper)];
            self.watch(game, &frames);
            return Ok(frames);
        }

        let frames = thread::scope(|scope| {
            let upper = scope.spawn(|| finish(1, upper));
            let lower = finish(0, lower);
            [
                lower,
                upper.join().unwrap_or_else(|panic| resume_unwind(panic)),
            ]
        });
        self.watch(game, &frames);
        Ok(frames)
    }

    /// Keeps pictures that later ones depend on.
    fn watch(&mut self, game: &Game, frames: &[Option<Frame>; 2]) {
        for (layer, frame) in frames.iter().enumerate() {
            let Some(frame) = frame else {
                continue;
            };

            match game.scene_state() {
                SceneState::Voyage(voyage) if layer == 1 => {
                    self.voyage.watch(frame, voyage.passes);
                }
                SceneState::Title(_) => self.title.watch(frame, layer),
                SceneState::Encounter(_) => self.encounter.watch(frame, layer),
                SceneState::Results(_) => self.results.watch(frame, layer),
                SceneState::Battle(_) => self.battle.watch(frame, game.world.clock, layer),
                _ => {}
            }
        }
    }

    /// Tells whether the lower screen has a copy of the upper one.
    fn needs_upper(&self, game: &Game) -> bool {
        game.battle().is_some() || game.voyage().is_some() && game.world.shows_outside
    }

    /// Prepares a layer for drawing, and collects what is not in three dimensions.
    fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        layer: usize,
        moment: Moment,
    ) -> Result<Option<Picture>, ViewError> {
        // Only cutscenes can show a moment between two steps.
        if moment == Moment::Ahead && !matches!(game.scene_state(), SceneState::Dialogue(_)) {
            return Ok(None);
        }

        let picture = match game.scene_state() {
            SceneState::Map(map) => self.map.arrange(data, game, map, layer),
            SceneState::Voyage(voyage) => self.voyage.arrange(data, game, voyage, layer),
            SceneState::Port(port) => self.port.arrange(data, game, port, layer),
            SceneState::Saves(saves) => self.saves.arrange(data, game, saves, layer),
            SceneState::Title(title) => self.title.arrange(data, game, title, layer),
            SceneState::TitleMenu(menu) => self.title_menu.arrange(data, game, menu, layer),
            SceneState::Config(config) => self.config.arrange(data, game, config, layer),
            SceneState::Library(library) => self.library.arrange(data, game, library, layer),
            SceneState::Encounter(encounter) => {
                self.encounter.arrange(data, game, encounter, layer)
            }
            SceneState::Battle(battle) => self.battle.arrange(data, game, battle, layer),
            SceneState::Results(results) => self.results.arrange(data, game, results, layer),
            SceneState::Dialogue(dialogue) => {
                let world = &game.world;
                if !self
                    .cutscenes
                    .arrange(data, world, dialogue, layer, moment)?
                {
                    return Ok(None);
                }

                self.picture(data, dialogue, layer)
            }
            SceneState::None => return Ok(None),
        };

        picture.map(Some)
    }

    /// Collects the parts of a dialogue screen that are not in three dimensions.
    fn picture(
        &mut self,
        data: &GameData,
        dialogue: &Dialogue,
        layer: usize,
    ) -> Result<Picture, ViewError> {
        let picture = match layer {
            0 => self.stage.picture(data, dialogue)?,
            _ => Picture::default(),
        };

        let darkness = dialogue.layers[layer].darkness();
        let turns_white = layer == 0 && dialogue.stage.fades_to_white;
        Ok(Picture {
            scene_shift: dialogue.stage.scene_shift,
            scene_fade: Fade(if turns_white { darkness } else { -darkness }),
            ..picture
        })
    }

    /// Returns the geometry commands that draw a layer.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        match game.scene_state() {
            SceneState::Map(map) => self.map.commands(data, game, map, layer),
            SceneState::Voyage(voyage) => self.voyage.commands(data, game, voyage, layer),
            SceneState::Port(port) => self.port.commands(data, game, port, layer),
            SceneState::Saves(saves) => self.saves.commands(data, game, saves, layer),
            SceneState::Title(title) => self.title.commands(data, game, title, layer),
            SceneState::TitleMenu(menu) => self.title_menu.commands(data, game, menu, layer),
            SceneState::Config(config) => self.config.commands(data, game, config, layer),
            SceneState::Library(library) => self.library.commands(data, game, library, layer),
            SceneState::Encounter(encounter) => {
                self.encounter.commands(data, game, encounter, layer)
            }
            SceneState::Battle(battle) => self.battle.commands(data, game, battle, layer),
            SceneState::Results(results) => self.results.commands(data, game, results, layer),
            SceneState::Dialogue(dialogue) => {
                self.cutscenes
                    .commands(data, &game.world, dialogue, layer, Moment::Now)
            }
            SceneState::None => Ok(Vec::new()),
        }
    }
}
