use std::{panic::resume_unwind, thread};

use perihelion_game::{Dialogue, Game, GameData};
use perihelion_graphics::{Command, Fade, Frame, Picture};

use crate::{
    Moment, ViewError, battle::BattleView, config::ConfigView, cutscene::CutsceneView,
    encounter::EncounterView, library::LibraryView, map::MapView, port::PortView, saves::SavesView,
    stage::StageView, title::TitleView, title_menu::TitleMenuView, voyage::VoyageView,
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
            let scene = if game.map().is_some() {
                view.map.draw(layer)
            } else if game.voyage().is_some() {
                view.voyage.draw(layer)
            } else if game.port().is_some() {
                view.port.draw(layer)
            } else if game.saves().is_some() {
                view.saves.draw(layer)
            } else if game.title().is_some() {
                view.title.draw(layer)
            } else if game.title_menu().is_some() {
                view.title_menu.draw(layer)
            } else if game.config().is_some() {
                view.config.draw(layer)
            } else if game.library().is_some() {
                view.library.draw(layer)
            } else if game.encounter().is_some() {
                view.encounter.draw(layer)
            } else if game.battle().is_some() {
                view.battle.draw(layer)
            } else {
                view.cutscenes.draw(&game.world, layer)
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
        if let [_, Some(upper)] = frames
            && let Some(voyage) = game.voyage()
        {
            self.voyage.watch(upper, voyage.passes);
        }

        for (layer, frame) in frames.iter().enumerate() {
            let Some(frame) = frame else {
                continue;
            };
            if game.title().is_some() {
                self.title.watch(frame, layer);
            }
            if game.encounter().is_some() {
                self.encounter.watch(frame, layer);
            }
            if game.battle().is_some() {
                self.battle.watch(frame, game.world.clock, layer);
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
        if let Some(map) = game.map().filter(|_| moment == Moment::Now) {
            return self.map.arrange(data, game, map, layer).map(Some);
        }
        if let Some(voyage) = game.voyage().filter(|_| moment == Moment::Now) {
            return self.voyage.arrange(data, game, voyage, layer).map(Some);
        }
        if let Some(port) = game.port().filter(|_| moment == Moment::Now) {
            return self.port.arrange(data, game, port, layer).map(Some);
        }
        if let Some(saves) = game.saves().filter(|_| moment == Moment::Now) {
            return self.saves.arrange(data, game, saves, layer).map(Some);
        }
        if let Some(title) = game.title().filter(|_| moment == Moment::Now) {
            return self.title.arrange(data, game, title, layer).map(Some);
        }
        if let Some(menu) = game.title_menu().filter(|_| moment == Moment::Now) {
            return self.title_menu.arrange(data, game, menu, layer).map(Some);
        }
        if let Some(config) = game.config().filter(|_| moment == Moment::Now) {
            return self.config.arrange(data, game, config, layer).map(Some);
        }
        if let Some(library) = game.library().filter(|_| moment == Moment::Now) {
            return self.library.arrange(data, game, library, layer).map(Some);
        }
        if let Some(encounter) = game.encounter().filter(|_| moment == Moment::Now) {
            return self
                .encounter
                .arrange(data, game, encounter, layer)
                .map(Some);
        }

        if let Some(battle) = game.battle().filter(|_| moment == Moment::Now) {
            return self.battle.arrange(data, game, battle, layer).map(Some);
        }

        let Some(dialogue) = game.dialogue() else {
            return Ok(None);
        };
        let is_new = self
            .cutscenes
            .arrange(data, &game.world, dialogue, layer, moment)?;

        is_new
            .then(|| self.picture(data, dialogue, layer))
            .transpose()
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
        if let Some(map) = game.map() {
            return self.map.commands(data, game, map, layer);
        }
        if let Some(voyage) = game.voyage() {
            return self.voyage.commands(data, game, voyage, layer);
        }
        if let Some(port) = game.port() {
            return self.port.commands(data, game, port, layer);
        }
        if let Some(saves) = game.saves() {
            return self.saves.commands(data, game, saves, layer);
        }
        if let Some(title) = game.title() {
            return self.title.commands(data, game, title, layer);
        }
        if let Some(menu) = game.title_menu() {
            return self.title_menu.commands(data, game, menu, layer);
        }
        if let Some(config) = game.config() {
            return self.config.commands(data, game, config, layer);
        }
        if let Some(library) = game.library() {
            return self.library.commands(data, game, library, layer);
        }
        if let Some(encounter) = game.encounter() {
            return self.encounter.commands(data, game, encounter, layer);
        }
        if let Some(battle) = game.battle() {
            return self.battle.commands(data, game, battle, layer);
        }
        let Some(dialogue) = game.dialogue() else {
            return Ok(Vec::new());
        };

        self.cutscenes
            .commands(data, &game.world, dialogue, layer, Moment::Now)
    }
}
