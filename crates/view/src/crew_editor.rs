use perihelion_game::{
    Button, Comparison, CrewEditor, CrewQuestion, CrewRow, Face, Game, GameData, Light, Profile,
};
use perihelion_graphics::{
    Backdrop, Camera, Command, Fade, Lens, List, Picture, Plane, SpriteSheet, Window,
};

use crate::{
    Shot, ViewError,
    panel::{Digits, number, paint, play},
    props::{aim, look_through, reset, stand},
    showroom::{SHIFTS, Sign, knob, question},
    sky::{Sky, UPPER},
    stage::load,
};

const LIST_PRIORITY: u8 = 0;
const PAGE_PRIORITY: u8 = 1;
const FRAME_PRIORITY: u8 = 2;
const FRAME_BANK: u8 = 0;
const PAGE_BANK: u8 = 6;
const LIST_BANK: u8 = 12;

/// The chart, and how many pictures of people there are, whose names go on from the first one.
const CHART: &str = "A030";
const FIRST_FACE: usize = 100;
const FACE_COUNT: usize = 0xa8;

const CHART_LENS: Lens = Lens {
    angle: [0x165, 0xff0],
    range: [0x200, 0x6_4000],
    scale: 0x1000,
    aspect: 0x1555,
    shift: 0,
};
/// Where the camera in front of the chart looks, and how far away it is.
const CHART_TARGET: [i32; 3] = [0x1467, -0xf6c, 0xb160];
const CHART_DISTANCE: i32 = 0x100;
/// Size of a pixel in space, and where the chart is when it has not moved.
const PIXEL: i32 = 0x29;
const CHART_TOP: i32 = -0x477;

/// Where the pictures of people are on the chart.
const PLACES: [[i32; 2]; perihelion_game::POST_COUNT] = [
    [23, 32],
    [39, 56],
    [23, 80],
    [39, 104],
    [23, 169],
    [39, 193],
    [39, 217],
    [23, 280],
    [39, 304],
    [39, 328],
    [23, 351],
    [39, 375],
    [23, 440],
    [39, 464],
    [39, 488],
    [23, 552],
    [39, 576],
    [39, 600],
    [23, 664],
    [39, 688],
    [39, 712],
    [23, 776],
    [39, 800],
    [39, 824],
    [39, 848],
    [23, 912],
    [39, 936],
    [39, 960],
    [23, 1024],
    [39, 1048],
    [39, 1072],
    [23, 1096],
    [39, 1120],
    [23, 1144],
    [39, 1168],
];

/// Draws the screen on which the player gives people their posts.
#[derive(Debug)]
pub struct CrewEditorView {
    frame: Backdrop,
    page: Backdrop,
    list: Backdrop,
    signs: SpriteSheet,
    /// The last large picture, with its number.
    portrait: Option<(i32, Backdrop)>,
    /// Space behind everything, with the chart and the small pictures.
    sky: Option<Box<Sky>>,
    /// The light on them, which is that of the space port.
    light: Light,
}

impl CrewEditorView {
    /// Loads the pictures.
    pub fn new(data: &GameData) -> Result<Self, ViewError> {
        const SIGNS: &str = "/data/Cg/obd/A000OBJ.obd";

        Ok(Self {
            frame: load(data, "A000BG1")?,
            page: load(data, "A000BG2")?,
            list: load(data, "A000BG3")?,
            signs: SpriteSheet::parse(data.file(SIGNS)?)
                .ok_or_else(|| ViewError::Format(SIGNS.to_owned()))?,
            portrait: None,
            sky: None,
            light: Light::default(),
        })
    }

    /// Returns what a screen shows.
    pub fn arrange(
        &mut self,
        data: &GameData,
        game: &Game,
        editor: &CrewEditor,
        layer: usize,
    ) -> Result<Shot, ViewError> {
        let commands = self.commands(data, game, editor, layer)?;
        let picture = if layer == UPPER {
            self.upper(data, editor)?
        } else {
            self.lower(editor)
        };
        let scene = self.sky.as_mut().map(|sky| sky.record(commands));

        Ok(Shot::new(scene, picture))
    }

    /// Returns the commands that draw a screen.
    pub fn commands(
        &mut self,
        data: &GameData,
        game: &Game,
        editor: &CrewEditor,
        layer: usize,
    ) -> Result<Vec<Command>, ViewError> {
        let area = game.world.area;
        let light = game.world.site.orbit.light;
        let sky = match self.sky.take() {
            Some(sky) if sky.area == area && self.light == light => sky,
            _ => {
                let faces = (FIRST_FACE..).take(FACE_COUNT);
                let faces: Vec<_> = faces.map(|number| format!("A{number}")).collect();
                let mut names = vec![CHART];
                names.extend(faces.iter().map(String::as_str));

                let mut sky = Sky::load(data, area, &[], &names)?;
                sky.shifts = SHIFTS;
                sky.light(light);
                self.light = light;
                Box::new(sky)
            }
        };

        // The original counts a picture of the upper screen after it has drawn it.
        let clock = game.world.clock.wrapping_sub(u32::from(layer == UPPER));
        let mut commands = sky.commands(editor.passes, clock, layer);
        if layer != UPPER {
            show_chart(&sky, editor, &mut commands);
        }
        commands.push(Command::Swap);
        self.sky = Some(sky);
        Ok(commands)
    }

    /// Returns what the upper screen says about somebody.
    fn upper(&mut self, data: &GameData, editor: &CrewEditor) -> Result<Picture, ViewError> {
        if let Some(number) = editor.portrait
            && self.portrait.as_ref().is_none_or(|(old, _)| *old != number)
        {
            let picture = load(data, &format!("FACE{number:03}BG"))?;
            self.portrait = Some((number, picture));
        }

        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        let mut page = self.page.plane(PAGE_PRIORITY, PAGE_BANK);
        if let Some(profile) = &editor.labels.profile {
            describe(&self.page, &mut page, profile);
        }

        let mut picture = Picture::default();
        let palette = &mut picture.plane_palette;
        palette.load(FRAME_BANK, &self.frame.palette);
        palette.load(PAGE_BANK, &self.page.palette);
        if let Some((_, portrait)) = self.portrait.as_ref().filter(|_| editor.portrait.is_some()) {
            portrait.replace_tiles(&mut frame, 0);
            palette.load(FRAME_BANK, &portrait.palette);
        }
        picture.planes = vec![(page, Fade::default()), (frame, Fade::default())];
        Ok(picture)
    }

    /// Returns the list, the buttons, and what is in front of them.
    fn lower(&self, editor: &CrewEditor) -> Picture {
        const LOWER_TOP: i32 = 256;

        let mut frame = self.frame.plane(FRAME_PRIORITY, FRAME_BANK);
        frame.scroll[1] = LOWER_TOP;
        write_frame(&self.frame, &mut frame, editor);
        let mut list = self.list.plane(LIST_PRIORITY, LIST_BANK);
        write_rows(&self.list, &mut list, editor);

        let mut picture = Picture {
            planes: vec![(list, Fade::default()), (frame, Fade::default())],
            object_tiles: self.signs.tiles.clone(),
            objects: signs(editor)
                .into_iter()
                .flat_map(|(animation, age, at)| self.signs.objects(animation, age, at))
                .collect(),
            ..Picture::default()
        };
        picture.object_palette.load(0, &self.signs.palette);
        picture.plane_palette.load(FRAME_BANK, &self.frame.palette);
        picture.plane_palette.load(LIST_BANK, &self.list.palette);
        picture
    }
}

/// Adds the commands that draw the chart of all posts, with the people who have them.
fn show_chart(sky: &Sky, editor: &CrewEditor, commands: &mut Vec<Command>) {
    let camera = Camera::around(CHART_TARGET, [0; 2], CHART_DISTANCE);
    commands.extend(reset());
    commands.extend(look_through(&CHART_LENS));
    commands.extend(aim(&camera));

    let Some((chart, faces)) = sky.props.split_first() else {
        return;
    };
    let top = CHART_TOP + editor.chart.position * PIXEL;
    // The captain's post, which nobody can choose, has no light around it.
    let glow = editor.post - 1;
    let poses = stand(
        chart,
        Some((glow, editor.glow[editor.post])),
        [0, top, 0],
        0,
    );
    chart
        .model
        .draw(&poses, &camera, chart.skin, None, commands);

    for (face, [x, y]) in editor.faces.iter().zip(PLACES) {
        let face = face
            .and_then(|face| usize::try_from(face).ok())
            .and_then(|face| faces.get(face));
        if let Some(face) = face {
            let poses = stand(face, None, [x * PIXEL, top - y * PIXEL, 0], 0);
            face.model.draw(&poses, &camera, face.skin, None, commands);
        }
    }
}

/// Writes what is known of somebody.
fn describe(backdrop: &Backdrop, plane: &mut Plane, profile: &Profile) {
    const FIELDS: i32 = 0x33;
    const FIELD_COUNT: usize = 10;
    const NO_SEX: i32 = 0x47;
    const NO_CLASS: i32 = 0x4a;
    const NO_TEAM: i32 = 0x226;
    const TEAMS: i32 = 0x227;
    const NO_POST: i32 = 0x8d;
    const NAMES: i32 = 0x15c;
    const SKILLS: i32 = 0xba;
    const DIGITS: Digits = Digits { zero: 1, blank: 0 };
    const YEARS: Digits = Digits { zero: 11, blank: 0 };
    const VALUES: Digits = Digits { zero: 21, blank: 0 };
    /// Position of the level among the values, which is not in the table of these.
    const LEVEL: usize = 5;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    let candidate = profile.candidate.as_ref();
    let (level, needed) = candidate.map_or((1, 0), |person| (person.values[LEVEL], person.needed));

    if let Some(person) = candidate {
        number(&mut show, person.years, 2, YEARS, [0x1b, 7]);
    }
    number(&mut show, level, 2, DIGITS, [2, 9]);
    show(
        candidate.map_or(NO_SEX, |person| NO_SEX + 1 + person.sex),
        [0, 0],
    );
    show(
        candidate.map_or(NO_CLASS, |person| NO_CLASS + person.class),
        [0, 0],
    );
    show(
        candidate.map_or(NO_TEAM, |person| TEAMS + person.team),
        [0, 0],
    );
    let post = profile.post.and_then(|post| i32::try_from(post).ok());
    show(post.map_or(NO_POST, |post| NO_POST + 1 + post), [0, 0]);
    show(NAMES + candidate.map_or(0, |person| person.person), [0, 0]);
    let skills = candidate.map_or([0; 3], |person| person.skills);
    for (skill, y) in skills.into_iter().zip([0xd, 0x10, 0x13]) {
        show(SKILLS + skill, [0x10, y]);
    }
    number(&mut show, needed, 5, DIGITS, [7, 9]);

    let values = candidate.map_or([0; 11], |person| person.values);
    let columns = [(&values[..LEVEL], 4), (&values[LEVEL + 1..], 10)];
    for (values, x) in columns {
        for (value, y) in values.iter().zip((0xc..).step_by(2)) {
            number(&mut show, *value, 2, VALUES, [x, y]);
        }
    }
    for (field, animation) in (0..FIELD_COUNT).zip((FIELDS..).step_by(2)) {
        show(animation + i32::from(field == profile.duty.field), [0, 0]);
    }
}

/// Writes the buttons, the menu, and what the list is sorted by.
fn write_frame(backdrop: &Backdrop, plane: &mut Plane, editor: &CrewEditor) {
    const TOP: i32 = 0x20;
    const OPENING: usize = 0x1a;
    const CLOSING: [usize; 2] = [0x1b, 0x1c];
    const ENTRIES: i32 = 0x1d;
    const ENTRY_COUNT: usize = 12;
    const KEYS: i32 = 0x37;

    let labels = &editor.labels;
    let buttons = &labels.buttons;
    let mut show = |[ready, pressed, off]: [i32; 3], button: Button| {
        let animation = match button.face {
            Face::Ready => ready,
            Face::Pressed => pressed,
            Face::Off => off,
        };
        paint(backdrop, plane, animation, button.age, [0, TOP]);
    };
    show([2, 3, 1], buttons.assign);
    show([4, 5, 0x10], buttons.jump);
    show([6, 7, 6], buttons.sort);
    show([8, 9, 8], buttons.clear_all);
    show([0xa, 0xb, 0xa], buttons.clear);
    show([0xc, 0xd, 0xc], buttons.back);
    show([0xe, 0xf, 0xe], buttons.done);

    let key = labels.key.map_or(0, |value| value + 1);
    if let Some(age) = labels.menu.age {
        if labels.menu.is_open {
            play(backdrop, plane, OPENING, age, [0, TOP]);
            for (entry, animation) in (0..ENTRY_COUNT).zip((ENTRIES..).step_by(2)) {
                let animation = animation + i32::from(entry == key);
                paint(backdrop, plane, animation, 0, [0, TOP]);
            }
        } else {
            for animation in CLOSING {
                play(backdrop, plane, animation, age, [0, TOP]);
            }
        }
    }
    let key = i32::try_from(key).unwrap_or_default();
    paint(backdrop, plane, KEYS + key, 0, [0, TOP]);
}

/// Writes the part of the list that is in view.
fn write_rows(backdrop: &Backdrop, plane: &mut Plane, editor: &CrewEditor) {
    const ROW_HEIGHT: i32 = 24;
    const TOP: i32 = 4;
    const HEIGHT: usize = 3;

    let mut show = |animation: i32, at: [i32; 2]| paint(backdrop, plane, animation, 0, at);
    for (row, y) in editor.rows.iter().zip((TOP..).step_by(HEIGHT)) {
        write_row(&mut show, row, y);
    }

    let scroll = editor.scroller.position % ROW_HEIGHT;
    plane.scroll[1] = scroll;
    plane.window = Some(Window::Within([0x98..0xf0, 0x20..0x80]));
    plane.list = Some(List {
        passed: editor.scroller.position - scroll,
        start: 0,
    });
}

/// Writes a row of the list.
fn write_row(show: &mut impl FnMut(i32, [i32; 2]), row: &CrewRow, y: i32) {
    const LEFT: i32 = 0x13;
    const NOTHING: i32 = 0x29;
    const PANELS: i32 = 0x2a;
    const KEYS: i32 = 0x2c;
    /// The names of people without a post and with one, each as usual and as chosen.
    const NAMES: [[i32; 2]; 2] = [[0x47, 0x10f], [0x1d7, 0x29f]];
    const DIGITS: [Digits; 2] = [
        Digits { zero: 1, blank: 0 },
        Digits {
            zero: 12,
            blank: 11,
        },
    ];

    let Some(person) = row.person else {
        show(NOTHING, [LEFT, y]);
        return;
    };
    let look = usize::from(row.is_selected);
    let lit = i32::from(row.is_selected);
    let key = row.value.map_or(0, |(value, _)| value + 1);
    let key = i32::try_from(key).unwrap_or_default();

    show(PANELS + lit, [LEFT, y]);
    let names = NAMES[usize::from(row.is_assigned)][look];
    show(names + person, [LEFT + 1, y]);
    show(KEYS + 2 * key + lit, [LEFT + 2, y + 2]);
    if let Some((_, value)) = row.value {
        number(show, value, 2, DIGITS[look], [LEFT + 8, y + 2]);
    }
}

/// Lists everything in front of the list, from front to back.
fn signs(editor: &CrewEditor) -> Vec<Sign> {
    const ANSWERS: usize = 0x10;
    const CHART_TOP: i32 = 0x24;

    let text = |question: CrewQuestion| match question {
        CrewQuestion::Accept => 7,
        CrewQuestion::ClearAll => 8,
        CrewQuestion::Abandon => 9,
    };
    let compared = editor.comparison.iter().flat_map(compare);
    let asked = editor.inquiry.iter();
    let chart_knob = (
        usize::from(editor.menu.is_open),
        0,
        [0, CHART_TOP + editor.chart.knob()],
    );

    compared
        .chain(asked.flat_map(|inquiry| question(inquiry, text(inquiry.question), ANSWERS)))
        .chain([knob(&editor.scroller), chart_knob])
        .collect()
}

/// Lists the signs that say how good somebody would be in a post, from front to back.
fn compare(comparison: &Comparison) -> Vec<Sign> {
    const PANEL: usize = 0x47;
    const FIELDS: usize = 0x48;
    const CURRENT: i32 = 0x1c;
    const OFFERED: i32 = 0x26;
    const GAIN: i32 = 0x30;
    const LOSS: i32 = 0x3a;
    const BLANK: i32 = 0x1b;
    const EQUAL: usize = 0x44;
    const MORE: usize = 0x45;
    const LESS: usize = 0x46;
    const TOP: i32 = 0x10;
    const DIGIT_WIDTH: i32 = 8;

    let Comparison {
        duty,
        current,
        offered,
    } = *comparison;
    let (sign, digits) = match offered - current {
        0 => (EQUAL, GAIN),
        1.. => (MORE, GAIN),
        _ => (LESS, LOSS),
    };

    let mut signs = vec![(PANEL, 0, [0, 0]), (FIELDS + duty.field, 0, [0, 0])];
    for (value, zero, left) in [
        (current, CURRENT, 0x20),
        (offered, OFFERED, 0x40),
        (offered - current, digits, 0x68),
    ] {
        let mut show = |animation: i32, [x, y]: [i32; 2]| {
            let animation = usize::try_from(animation).unwrap_or_default();
            signs.push((animation, 0, [left + x * DIGIT_WIDTH, y]));
        };
        number(&mut show, value, 2, Digits { zero, blank: BLANK }, [0, TOP]);
    }
    signs.push((sign, 0, [0x60, TOP]));
    signs
}
