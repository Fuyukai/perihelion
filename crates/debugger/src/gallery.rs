//! What the page shows of the models and pictures in the ROM.

use std::collections::{BTreeMap, BTreeSet};

use base64::{Engine, engine::general_purpose::STANDARD};
use perihelion_game::{Cutscene, GameData};
use perihelion_graphics::{
    Animation, Backdrop, Cutout, Model, MotionSet, Pose, SpriteSheet, Surface, Texture, Tint,
    Vertex,
};
use perihelion_script::{Table, TextPart};
use serde::Serialize;

use crate::Session;

// These are written as the ROM index has them.
const MODELS: &str = "/data/cg/model";
const TEXTURES: &str = "/data/cg/texture";
const SPRITES: &str = "/data/cg/obd";
const BACKGROUNDS: &str = "/data/cg/bgd";

/// What models are for whose names start with a letter. Those of other letters are not known.
const FAMILIES: [(char, &str); 21] = [
    ('A', "Screens and faces"),
    ('B', "Space port rooms"),
    ('C', "Cockpits"),
    ('E', "Effects"),
    ('F', "Signs in the galaxy"),
    ('G', "Signs on the star map"),
    ('H', "Melee room"),
    ('I', "Modules on plans, 1"),
    ('J', "Modules on plans, 2"),
    ('K', "Modules on plans, 3"),
    ('M', "Cockpit monitors"),
    ('N', "Places on the star map"),
    ('O', "Cutscene models, O"),
    ('P', "Skies"),
    ('R', "Fighters"),
    ('T', "Modules"),
    ('U', "Stations"),
    ('W', "Cutscene models, W"),
    ('X', "Cutscene models, X"),
    ('Y', "Cutscene models, Y"),
    ('Z', "Cutscene models, Z"),
];

/// Everything that can be looked at.
#[derive(Debug, Serialize)]
pub struct Gallery {
    models: Vec<Item>,
    textures: Vec<Item>,
    sprites: Vec<Item>,
    backgrounds: Vec<Item>,
}

/// A file with something to look at.
#[derive(Debug, Serialize)]
struct Item {
    file: String,
    /// What it belongs with.
    family: &'static str,
    /// What it shows, if that is known.
    name: String,
}

/// A model, ready to be drawn.
#[derive(Debug, Serialize)]
pub struct Exhibit {
    /// Name of the file with its texture.
    texture: String,
    /// Names of the textures that the game uses instead.
    others: Vec<String>,
    surfaces: Vec<Skin>,
    /// The matrices without any motion.
    rest: Vec<[i32; 12]>,
    motions: Vec<Length>,
    /// Cutscenes in which it appears.
    cutscenes: Vec<Appearance>,
}

/// Triangles that look the same.
#[derive(Debug, Serialize)]
struct Skin {
    diffuse: [u8; 3],
    ambient: [u8; 3],
    emission: [u8; 3],
    /// Opacity, up to 31.
    alpha: u8,
    is_lit: bool,
    /// Whether the texture covers the colour, instead of being multiplied with it.
    is_decal: bool,
    shows_front: bool,
    shows_back: bool,
    sets_depth: bool,
    /// Whether the texture repeats and is mirrored on both axes, if there is one.
    wrapping: Option<[bool; 4]>,
    /// Numbers for each corner: its position, whether light colours it, its normal or colour, the
    /// point of the texture, and its matrix.
    corners: Vec<i16>,
}

#[derive(Debug, Serialize)]
struct Length {
    steps: usize,
    repeats: bool,
}

/// A cutscene, and the first place in the scripts that shows it.
#[derive(Debug, Serialize)]
struct Appearance {
    name: String,
    group: u16,
    offset: usize,
}

/// A texture as pixels.
#[derive(Debug, Serialize)]
pub struct Sheet {
    size: [usize; 2],
    /// Red, green, blue, and alpha of every pixel in Base64.
    pixels: String,
    /// Its colours.
    palette: Vec<[u8; 3]>,
    /// The models that name it as theirs.
    models: Vec<Item>,
}

/// A file of sprites or a background.
#[derive(Debug, Serialize)]
pub struct Album {
    palette: Vec<[u8; 3]>,
    /// The whole background, if it is one.
    whole: Option<Print>,
    /// Pictures of which animations consist.
    pictures: Vec<Print>,
    animations: Vec<Film>,
    /// Whether each picture of an animation only covers a part of the one before.
    adds_up: bool,
    /// All tiles next to each other, with the first 16 colours.
    tiles: Print,
}

/// A picture with numbers of colours.
#[derive(Debug, Serialize)]
struct Print {
    corner: [i32; 2],
    size: [usize; 2],
    /// Two bytes for every pixel in Base64: the number of its colour, and whether it is covered.
    pixels: String,
}

#[derive(Debug, Serialize)]
struct Film {
    repeats: bool,
    /// Step and picture.
    keys: Vec<[u16; 2]>,
}

/// The cutscenes in the scripts.
#[derive(Debug, Default)]
pub(crate) struct Casts {
    /// The first segment that shows each cutscene.
    places: BTreeMap<i32, usize>,
    /// The cutscenes in which each model appears.
    models: BTreeMap<String, BTreeSet<i32>>,
}

impl Casts {
    fn new(data: &GameData) -> Self {
        let mut casts = Self::default();
        for (place, segment) in data.script.segments().iter().enumerate() {
            for part in TextPart::parse(data.script.source(segment)) {
                if let TextPart::Cutscene { id, .. } = part {
                    casts.places.entry(id).or_insert(place);
                }
            }
        }

        for id in casts.places.keys() {
            let files = data.script.labels().cutscene_files(*id);
            for name in files.map_or_else(Vec::new, |files| Cutscene::cast(data, files)) {
                casts.models.entry(name).or_default().insert(*id);
            }
        }
        casts
    }
}

impl From<Surface> for Skin {
    fn from(surface: Surface) -> Self {
        let Surface {
            diffuse_ambient,
            specular_emission,
            attributes,
            wrapping,
            corners,
        } = surface;
        let has = |bits: u32| attributes & bits != 0;

        Self {
            diffuse: colour(diffuse_ambient as u16),
            ambient: colour((diffuse_ambient >> 16) as u16),
            emission: colour((specular_emission >> 16) as u16),
            alpha: (attributes >> 16 & 31) as u8,
            is_lit: has(0xf),
            is_decal: attributes & 0x30 == 0x10,
            shows_back: has(0x40),
            shows_front: has(0x80),
            sets_depth: has(0x800),
            wrapping: wrapping.map(|bits| [16, 17, 18, 19].map(|bit| bits >> bit & 1 != 0)),
            corners: corners.into_iter().flat_map(corner).collect(),
        }
    }
}

fn corner(vertex: Vertex) -> [i16; 10] {
    let [x, y, z] = vertex.place;
    let (is_lit, [a, b, c]) = match vertex.tint {
        Tint::Light(normal) => (1, normal),
        Tint::Own(tint) => (0, colour(tint).map(i16::from)),
    };
    let [across, down] = vertex.texture;

    [x, y, z, is_lit, a, b, c, across, down, vertex.slot.into()]
}

/// Returns the parts of a model where the game has them before any motion.
fn still(model: &Model) -> Vec<Pose> {
    let mut poses = model.rest.clone();
    if let Some(root) = poses.first_mut() {
        root.position = [0; 3];
        root.angles = [0; 3];
    }
    poses
}

/// Returns the matrix of each slot, row by row.
fn matrices(model: &Model, poses: &[Pose]) -> Vec<[i32; 12]> {
    let matrices = model.matrices(poses).into_iter();
    matrices
        .map(|[a, b, c, d]| {
            let [[a, b, c], [d, e, f], [g, h, i], [j, k, l]] = [a, b, c, d];
            [a, b, c, d, e, f, g, h, i, j, k, l]
        })
        .collect()
}

/// Returns the components of a colour, up to 255.
fn colour(packed: u16) -> [u8; 3] {
    [0, 5, 10].map(|shift| {
        let part = packed >> shift & 31;
        (part << 3 | part >> 2) as u8
    })
}

impl From<Cutout> for Print {
    fn from(cutout: Cutout) -> Self {
        let pixels = cutout.pixels.iter();
        let pixels = pixels.flat_map(|pixel| [pixel.unwrap_or_default(), pixel.is_some().into()]);

        Self {
            corner: cutout.corner,
            size: cutout.size,
            pixels: STANDARD.encode(pixels.collect::<Vec<_>>()),
        }
    }
}

impl Album {
    fn new(
        palette: &[u16],
        tiles: &[u8],
        whole: Option<Cutout>,
        pictures: impl Iterator<Item = Cutout>,
        animations: &[Animation],
        adds_up: bool,
    ) -> Self {
        let films = animations.iter().map(|animation| Film {
            repeats: animation.repeats,
            keys: animation
                .keys
                .iter()
                .map(|key| [key.step, key.picture])
                .collect(),
        });

        Self {
            palette: palette.iter().copied().map(colour).collect(),
            whole: whole.map(Print::from),
            pictures: pictures.map(Print::from).collect(),
            animations: films.collect(),
            adds_up,
            tiles: Cutout::of_tiles(tiles).into(),
        }
    }
}

impl Session {
    /// Lists everything that can be looked at.
    pub fn gallery(&self) -> Gallery {
        let list = |directory, ending, describe: &dyn Fn(&str) -> (&'static str, String)| {
            let names = self.data.names(directory, ending);
            names
                .map(|file| {
                    let (family, name) = describe(&file);
                    Item { file, family, name }
                })
                .collect()
        };
        let faces = self.faces();

        Gallery {
            models: list(MODELS, ".mdl", &|file| self.model_name(file)),
            textures: list(TEXTURES, ".tex", &|_| ("", String::new())),
            sprites: list(SPRITES, ".obd", &|_| ("", String::new())),
            backgrounds: list(BACKGROUNDS, ".bgd", &|file| {
                self.background_name(file, &faces)
            }),
        }
    }

    fn casts(&self) -> &Casts {
        self.casts.get_or_init(|| Casts::new(&self.data))
    }

    /// Returns the kind of a model, and what it shows.
    fn model_name(&self, file: &str) -> (&'static str, String) {
        let number = file.get(1..4).and_then(|number| number.parse().ok());
        let row = |table| {
            let name = number.and_then(|number| self.phrasing.row(table, number));
            name.unwrap_or_default().to_owned()
        };
        let known = FAMILIES
            .iter()
            .find(|(letter, _)| file.starts_with(*letter));
        let family = known.map_or("Others", |(_, family)| family);

        match file.chars().next() {
            Some('S') => match file.get(4..) {
                Some("BR") => ("Ships, wrecked", row(Table::Ship)),
                Some("LOW") => ("Ships, simple", row(Table::Ship)),
                Some("BRLOW") => ("Ships, wrecked and simple", row(Table::Ship)),
                _ => ("Ships", row(Table::Ship)),
            },
            Some('R') => (family, row(Table::Cv)),
            Some('T') => (family, row(Table::Module)),
            _ => {
                let cutscenes = self.casts().models.get(file);
                let first = cutscenes.and_then(BTreeSet::first);
                let name = first.map(|id| self.cutscene_name(*id));
                (family, name.unwrap_or_default())
            }
        }
    }

    /// Returns the kind of a background, and what it shows.
    fn background_name(&self, file: &str, faces: &BTreeMap<u16, i32>) -> (&'static str, String) {
        let number = |start| file.strip_prefix(start)?.get(..3)?.parse().ok();
        if let Some(face) = number("FACE") {
            let person = faces.get(&face);
            let name = person.and_then(|person| self.phrasing.row(Table::Character, *person));
            return ("Faces", name.unwrap_or_default().to_owned());
        }

        // Three numbers for the nameplate, and two for the look.
        if let Some(nameplate) = number("V") {
            let name = self.phrasing.speakers.get(nameplate);
            return ("Portraits", name.unwrap_or_default().to_owned());
        }

        ("Screens", String::new())
    }

    /// Returns the first person with each face.
    fn faces(&self) -> BTreeMap<u16, i32> {
        /// The constant with the column for the face.
        const FACE: usize = 315;

        let column = self.data.script.variables()[FACE].value;
        let people = self.shown.world.table(Table::Character);
        let rows = 1..i32::try_from(people.rows()).unwrap_or(i32::MAX);

        rows.rev()
            .map(|row| (people.get(row, column.into()), row))
            .collect()
    }

    /// Returns a model by the name of its file.
    pub fn exhibit(&self, file: &str) -> Option<Exhibit> {
        let model = Model::parse(self.data.file(&format!("{MODELS}/{file}.mdl")).ok()?)?;
        let motions = self.motions(file);

        let casts = self.casts();
        let cutscenes = casts.models.get(file).into_iter().flatten();
        // Some models have no texture of their own.
        let others = matches!(file, "A" | "D").then(|| {
            let names = self.data.names(TEXTURES, ".tex");
            names.filter(|name| name.starts_with(file)).collect()
        });

        Some(Exhibit {
            texture: format!("{:04}", model.skin),
            others: others.unwrap_or_default(),
            surfaces: model.surfaces().into_iter().map(Skin::from).collect(),
            rest: matrices(&model, &still(&model)),
            motions: motions.as_ref().map_or_else(Vec::new, |motions| {
                let lengths = motions.lengths();
                lengths
                    .map(|(steps, repeats)| Length { steps, repeats })
                    .collect()
            }),
            cutscenes: cutscenes
                .map(|id| {
                    let place = casts.places[id];
                    Appearance {
                        name: self.cutscene_name(*id),
                        group: self.segment(place).group,
                        offset: self.offset(place),
                    }
                })
                .collect(),
        })
    }

    /// Returns the matrices of a model for every step of one of its motions.
    pub fn performance(&self, file: &str, motion: usize) -> Option<Vec<Vec<[i32; 12]>>> {
        let model = Model::parse(self.data.file(&format!("{MODELS}/{file}.mdl")).ok()?)?;
        let motions = self.motions(file)?;
        let (steps, _) = motions.lengths().nth(motion)?;
        let steps = 0..u32::try_from(steps).ok()?;

        let poses = steps.map(|step| {
            let mut poses = model.rest.clone();
            motions.apply(motion, step, &mut poses);
            matrices(&model, &poses)
        });
        Some(poses.collect())
    }

    /// Returns the motions of a model. Simple ships move like the others.
    fn motions(&self, file: &str) -> Option<MotionSet> {
        let name = file.strip_suffix("LOW").unwrap_or(file);
        let path = format!("/data/cg/motion/{name}.mot");
        MotionSet::parse(self.data.file(&path).ok()?)
    }

    /// Returns a texture by the name of its file.
    pub fn sheet(&self, file: &str) -> Option<Sheet> {
        let texture = Texture::parse(self.data.file(&format!("{TEXTURES}/{file}.tex")).ok()?)?;
        let pixels = texture.colours().into_iter().flat_map(|(packed, alpha)| {
            let [red, green, blue] = colour(packed);
            [red, green, blue, alpha << 3 | alpha >> 2]
        });
        let palette = texture.palette.as_chunks().0.iter();

        let number: Option<usize> = file.parse().ok();
        let models = self.data.names(MODELS, ".mdl").filter(|model| {
            let path = format!("{MODELS}/{model}.mdl");
            let skin = self.data.file(&path).ok().and_then(Model::skin_of);
            skin.is_some() && skin == number
        });

        Some(Sheet {
            size: texture.size(),
            pixels: STANDARD.encode(pixels.collect::<Vec<_>>()),
            palette: palette
                .map(|bytes| colour(u16::from_le_bytes(*bytes)))
                .collect(),
            models: models
                .map(|file| {
                    let (family, name) = self.model_name(&file);
                    Item { file, family, name }
                })
                .collect(),
        })
    }

    /// Returns a file of sprites by its name.
    pub fn sprites(&self, file: &str) -> Option<Album> {
        let file = self.data.file(&format!("{SPRITES}/{file}.obd")).ok()?;
        let sheet = SpriteSheet::parse(file)?;

        Some(Album::new(
            &sheet.palette,
            &sheet.tiles,
            None,
            sheet.cutouts(),
            &sheet.animations,
            false,
        ))
    }

    /// Returns a background by the name of its file.
    pub fn background(&self, file: &str) -> Option<Album> {
        let file = self.data.file(&format!("{BACKGROUNDS}/{file}.bgd")).ok()?;
        let backdrop = Backdrop::parse(file)?;

        Some(Album::new(
            &backdrop.palette,
            backdrop.tiles(),
            Some(backdrop.whole()),
            backdrop.cutouts(),
            &backdrop.animations,
            true,
        ))
    }
}
