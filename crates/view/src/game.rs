use std::{borrow::Cow, sync::Arc};

use perihelion_game::{Dialogue, Game, GameData, SceneState};
use perihelion_graphics::{Command, Fade, Frame, Keepsake, Picture, Share, Viewpoint, both};

use crate::{
    Shot, ViewError,
    battle::BattleView,
    blueprints::BlueprintsView,
    config::ConfigView,
    crew_editor::CrewEditorView,
    cutscene::CutsceneView,
    encounter::EncounterView,
    fighter_editor::FighterEditorView,
    formation::FormationView,
    gate_map::GateMapView,
    help::HelpView,
    library::LibraryView,
    logo::LogoView,
    map::MapView,
    module_editor::ModuleEditorView,
    movie::MovieView,
    port::PortView,
    ranking::RankingView,
    results::ResultsView,
    saves::SavesView,
    ship_menu::ShipMenuView,
    shot::{Moment, Reel},
    stage::StageView,
    status::StatusView,
    title::TitleView,
    title_menu::TitleMenuView,
    voyage::VoyageView,
    weapon_editor::WeaponEditorView,
};

const SCENE_PRIORITY: u8 = 3;

/// What draws the pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    /// The processor, as the original draws them.
    Software,
    /// The graphics card, which keeps pictures from which later ones are made.
    Hardware,
}

/// Draws the scenes.
#[derive(Debug)]
pub struct GameView {
    logo: LogoView,
    movie: MovieView,
    stage: StageView,
    cutscenes: CutsceneView,
    map: MapView,
    gate_map: GateMapView,
    voyage: VoyageView,
    port: PortView,
    saves: SavesView,
    title: TitleView,
    title_menu: TitleMenuView,
    config: ConfigView,
    library: LibraryView,
    ship_menu: ShipMenuView,
    formation: FormationView,
    blueprints: BlueprintsView,
    crew_editor: CrewEditorView,
    module_editor: ModuleEditorView,
    weapon_editor: WeaponEditorView,
    fighter_editor: FighterEditorView,
    status: StatusView,
    help: HelpView,
    ranking: RankingView,
    encounter: EncounterView,
    battle: BattleView,
    results: ResultsView,
    /// What each screen showed last.
    reels: [Reel; 2],
    /// Pictures so far that the graphics card keeps.
    kept: u32,
}

impl GameView {
    /// Loads the pictures that scenes always need.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        Ok(Self {
            logo: LogoView::new(data)?,
            movie: MovieView::default(),
            stage: StageView::new(data)?,
            cutscenes: CutsceneView::new(data)?,
            map: MapView::new(data)?,
            gate_map: GateMapView::new(data)?,
            voyage: VoyageView::new(data)?,
            port: PortView::new(data)?,
            saves: SavesView::new(data)?,
            title: TitleView::new(data)?,
            title_menu: TitleMenuView::new(data)?,
            config: ConfigView::new(data)?,
            library: LibraryView::new(data)?,
            ship_menu: ShipMenuView::new(data)?,
            formation: FormationView::new(data)?,
            blueprints: BlueprintsView::new(data)?,
            crew_editor: CrewEditorView::new(data)?,
            module_editor: ModuleEditorView::new(data)?,
            weapon_editor: WeaponEditorView::new(data)?,
            fighter_editor: FighterEditorView::new(data)?,
            status: StatusView::new(data)?,
            help: HelpView::new(data)?,
            ranking: RankingView::new(data)?,
            encounter: EncounterView::new(data)?,
            battle: BattleView::new(data)?,
            results: ResultsView::new(data)?,
            reels: Default::default(),
            kept: 0,
        })
    }

    /// Takes in what a screen shows after a step of the game: the lower one for layer 0, and the
    /// upper one for layer 1.
    ///
    /// The lower one can have a copy of the upper one, which has to come first then. Returns whether
    /// there is anything new, which scenes that do not work yet never have. Only its renderer can draw
    /// all of it.
    pub fn step(
        &mut self,
        data: &GameData,
        game: &Game,
        layer: usize,
        renderer: Renderer,
    ) -> Result<bool, ViewError> {
        let Some(shot) = self.arrange(data, game, layer)? else {
            return Ok(false);
        };

        // Only the upper screen fades in when a film starts.
        let is_bare = layer == 0 && game.movie().is_some();
        let whiteness = if is_bare { 0 } else { game.curtain.whiteness() };
        let is_kept = renderer == Renderer::Hardware && has_later_uses(game, layer);
        self.kept += u32::from(is_kept);
        let keepsake = is_kept.then_some(Keepsake {
            layer,
            number: self.kept,
        });
        let shot = shot.with(|picture| Picture {
            whiteness,
            scene_priority: SCENE_PRIORITY,
            ..picture
        });
        let shot = Arc::new(shot.named(keepsake));
        self.watch(game, &shot, layer);
        self.reels[layer].push(shot);
        Ok(true)
    }

    /// Returns a screen as the original draws it, once there is something to see.
    pub fn frame(&self, layer: usize) -> Option<&Frame> {
        self.reels[layer].frame()
    }

    /// Forgets how the last steps came about, because the game went on somewhere else.
    pub fn cut(&mut self) {
        self.reels.iter_mut().for_each(Reel::cut);
    }

    /// Returns the tangent of half the angle that the narrowest lens on a screen sees, if there is one.
    pub fn narrowest_view(&self, layer: usize) -> Option<f64> {
        self.reels[layer].narrowest_view()
    }

    /// Draws both screens at a moment between their last two steps, seen from viewpoints if there are
    /// any.
    pub fn between(
        &self,
        shares: [Share; 2],
        viewpoints: [Option<Viewpoint>; 2],
    ) -> [Option<Cow<'_, Frame>>; 2] {
        let [lower, upper] = &self.reels;

        both(
            || lower.between(shares[0], viewpoints[0]),
            || upper.between(shares[1], viewpoints[1]),
        )
        .into()
    }

    /// Returns what there is to draw on both screens at a moment between their last two steps, seen
    /// from viewpoints if there are any.
    pub fn moments(
        &self,
        shares: [Share; 2],
        viewpoints: [Option<Viewpoint>; 2],
    ) -> [Option<Moment<'_>>; 2] {
        std::array::from_fn(|layer| self.reels[layer].moment(shares[layer], viewpoints[layer]))
    }

    /// Keeps pictures that later ones depend on.
    fn watch(&mut self, game: &Game, shot: &Arc<Shot>, layer: usize) {
        match game.scene_state() {
            SceneState::Voyage(voyage) if layer == 1 => {
                self.voyage.watch(shot, voyage.passes);
            }
            SceneState::Title(_) => self.title.watch(shot, layer),
            SceneState::Encounter(_) => self.encounter.watch(shot, layer),
            SceneState::Results(_) => self.results.watch(shot, layer),
            SceneState::Battle(_) if layer == 1 => {
                self.battle.watch(shot, game.world.clock);
            }
            _ => {}
        }
    }

    /// Returns what a screen shows, if its scene works.
    fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        layer: usize,
    ) -> Result<Option<Shot>, ViewError> {
        let shot = match game.scene_state() {
            SceneState::Logo(logo) => Ok(self.logo.arrange(logo, layer)),
            SceneState::Movie(movie) => self.movie.arrange(data, movie, layer),
            SceneState::Map(map) => self.map.arrange(data, game, map, layer),
            SceneState::GateMap(map) => self.gate_map.arrange(data, game, map, layer),
            SceneState::Voyage(voyage) => self.voyage.arrange(data, game, voyage, layer),
            SceneState::Port(port) => self.port.arrange(data, game, port, layer),
            SceneState::Saves(saves) => self.saves.arrange(data, game, saves, layer),
            SceneState::Title(title) => self.title.arrange(data, game, title, layer),
            SceneState::TitleMenu(menu) => self.title_menu.arrange(data, game, menu, layer),
            SceneState::Config(config) => self.config.arrange(data, game, config, layer),
            SceneState::Status(status) => self.status.arrange(data, game, status, layer),
            SceneState::Help(help) => self.help.arrange(data, game, help, layer),
            SceneState::Ranking(ranking) => self.ranking.arrange(data, game, ranking, layer),
            SceneState::Library(library) => self.library.arrange(data, game, library, layer),
            SceneState::ShipMenu(menu) => self.ship_menu.arrange(data, game, menu, layer),
            SceneState::Formation(formation) => {
                self.formation.arrange(data, game, formation, layer)
            }
            SceneState::Blueprints(shop) => self.blueprints.arrange(data, game, shop, layer),
            SceneState::CrewEditor(editor) => self.crew_editor.arrange(data, game, editor, layer),
            SceneState::ModuleEditor(editor) => {
                self.module_editor.arrange(data, game, editor, layer)
            }
            SceneState::WeaponEditor(editor) => {
                self.weapon_editor.arrange(data, game, editor, layer)
            }
            SceneState::FighterEditor(editor) => {
                self.fighter_editor.arrange(data, game, editor, layer)
            }
            SceneState::Encounter(encounter) => {
                self.encounter.arrange(data, game, encounter, layer)
            }
            SceneState::Battle(battle) => self.battle.arrange(data, game, battle, layer),
            SceneState::Results(results) => self.results.arrange(data, game, results, layer),
            SceneState::Dialogue(dialogue) => {
                let scene = self.cutscenes.record(data, &game.world, dialogue, layer)?;
                let picture = self.picture(data, dialogue, layer)?;
                Ok(Shot::new(Some(scene), picture))
            }
            SceneState::None => return Ok(None),
        };

        shot.map(Some)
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

    /// Returns the geometry commands that draw a layer, as the hardware gets them.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let commands = match game.scene_state() {
            SceneState::Map(map) => self.map.commands(data, game, map, layer),
            SceneState::GateMap(map) => self.gate_map.commands(data, game, map, layer),
            SceneState::Voyage(voyage) => self.voyage.commands(data, game, voyage, layer),
            SceneState::Port(port) => self.port.commands(data, game, port, layer),
            SceneState::Saves(saves) => self.saves.commands(data, game, saves, layer),
            SceneState::Title(title) => self.title.commands(data, game, title, layer),
            SceneState::TitleMenu(menu) => self.title_menu.commands(data, game, menu, layer),
            SceneState::Config(config) => self.config.commands(data, game, config, layer),
            SceneState::Status(status) => self.status.commands(data, game, status, layer),
            SceneState::Help(help) => self.help.commands(data, help, layer),
            SceneState::Ranking(ranking) => self.ranking.commands(data, game, ranking, layer),
            SceneState::Library(library) => self.library.commands(data, game, library, layer),
            SceneState::ShipMenu(menu) => self.ship_menu.commands(data, game, menu, layer),
            SceneState::Formation(formation) => {
                self.formation.commands(data, game, formation, layer)
            }
            SceneState::Blueprints(shop) => self.blueprints.commands(data, game, shop, layer),
            SceneState::CrewEditor(editor) => self.crew_editor.commands(data, game, editor, layer),
            SceneState::ModuleEditor(editor) => {
                self.module_editor.commands(data, game, editor, layer)
            }
            SceneState::WeaponEditor(editor) => {
                self.weapon_editor.commands(data, game, editor, layer)
            }
            SceneState::FighterEditor(editor) => {
                self.fighter_editor.commands(data, game, editor, layer)
            }
            SceneState::Encounter(encounter) => {
                self.encounter.commands(data, game, encounter, layer)
            }
            SceneState::Battle(battle) => self.battle.commands(data, game, battle, layer),
            SceneState::Results(results) => self.results.commands(data, game, results, layer),
            SceneState::Dialogue(dialogue) => {
                self.cutscenes.commands(data, &game.world, dialogue, layer)
            }
            SceneState::Logo(_) | SceneState::Movie(_) | SceneState::None => Ok(Vec::new()),
        };

        Ok(Command::spread(&commands?))
    }
}

/// Tells whether later pictures are made from what a screen shows.
const fn has_later_uses(game: &Game, layer: usize) -> bool {
    match game.scene_state() {
        SceneState::Voyage(_) | SceneState::Battle(_) => layer == 1,
        SceneState::Title(_) | SceneState::Encounter(_) | SceneState::Results(_) => true,
        _ => false,
    }
}
