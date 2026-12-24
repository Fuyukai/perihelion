use perihelion_game::{Battle, GameData};
use perihelion_graphics::{Command, Finish, Fog, Lens, Model, Skin, Texture, TextureMemory};

use crate::{
    Moment, ViewError,
    battlefield::around,
    effects::EffectView,
    glimmer::Glimmer,
    props::{Prop, aim, look_through, parse, stand},
    sky::LENS,
};

const MELEE_LENS: Lens = Lens {
    angle: [0x579, 0xf09],
    range: [800, 0x6_4000],
    shift: 0,
    ..LENS
};

/// Fog that darkens the far end of the room.
pub fn fog() -> Fog {
    const COLOUR: u16 = 0x3108;
    const STEP: usize = 4;

    Fog {
        colour: COLOUR,
        alpha: 0,
        start: 0,
        halvings: 2,
        densities: std::array::from_fn(|index| (index * STEP) as u8),
    }
}

/// The models of a melee.
#[derive(Debug)]
pub struct CrowdCast {
    /// The room in which it happens.
    room: Prop,
    /// The lights in that room.
    lights: Glimmer,
    crews: Option<Crews>,
}

/// The people in a melee, who are effects like shots and explosions.
#[derive(Debug)]
struct Crews {
    /// Number of their uniform.
    uniform: i32,
    effects: EffectView,
    glimmer: Glimmer,
}

impl CrowdCast {
    /// Prepares a melee in a room.
    pub fn new(memory: &TextureMemory, room: Prop) -> Self {
        Self {
            lights: Glimmer::room(memory, room.skin),
            room,
            crews: None,
        }
    }

    /// Loads the people. Their texture takes the place of `skin`.
    pub fn dress(
        &mut self,
        data: &GameData,
        uniform: i32,
        skin: Skin,
        memory: &mut TextureMemory,
    ) -> Result<(), ViewError> {
        const MODELS: [&str; 5] = ["E010", "E011", "E012", "E013", "E014"];
        const FIRST_TEXTURE: i32 = 2330;

        if self
            .crews
            .as_ref()
            .is_some_and(|crews| crews.uniform == uniform)
        {
            return Ok(());
        }

        let texture = texture(data, FIRST_TEXTURE + uniform)?;
        let model = |name: &str| parse(data, format!("/data/Cg/Model/{name}.mdl"), Model::parse);
        let effects = EffectView {
            skin: texture.load(memory, skin.texels(), skin.colours()),
            sets: MODELS
                .iter()
                .map(|name| model(name).map(Some))
                .collect::<Result<_, _>>()?,
        };
        self.crews = Some(Crews {
            uniform,
            glimmer: Glimmer::effects(memory, effects.skin),
            effects,
        });
        Ok(())
    }

    /// Lets the people go, and tells whether there were any.
    pub fn dismiss(&mut self) -> bool {
        self.crews.take().is_some()
    }

    /// Puts the colours of a moment in memory.
    pub fn glimmer(&self, memory: &mut TextureMemory, clock: Option<u32>) {
        self.lights.show(memory, clock);
        if let Some(crews) = &self.crews {
            crews.glimmer.show(memory, clock);
        }
    }

    /// Returns the commands that draw the melee.
    pub fn commands(&self, battle: &Battle) -> Vec<Command> {
        const FINISH: Finish = Finish {
            alpha: None,
            group: 0,
            has_fog: true,
        };

        let field = &*battle.battlefield;
        let camera = around(field.melee_view());
        let mut commands = Vec::new();
        if !battle.began_in_melee() {
            commands.extend(aim(&around(field.view)));
        }
        commands.extend(look_through(&MELEE_LENS));
        commands.extend(aim(&camera));

        let poses = stand(&self.room, None, [0; 3], 0);
        self.room
            .model
            .draw(&poses, &camera, self.room.skin, Some(FINISH), &mut commands);
        if let Some(crews) = &self.crews {
            crews
                .effects
                .draw(&field.effects, &camera, Moment::Now, &mut commands);
        }
        commands
    }
}

/// Reads a texture.
pub fn texture(data: &GameData, number: i32) -> Result<Texture, ViewError> {
    parse(
        data,
        format!("/data/Cg/Texture/{number:04}.tex"),
        Texture::parse,
    )
}
