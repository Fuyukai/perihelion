use std::{borrow::Cow, sync::OnceLock};

use perihelion_graphics::{Frame, Mesh, Motion, Picture, Share, SpaceScene};

/// What a screen shows at a moment, ready to be drawn at any size.
#[derive(Debug)]
pub struct Moment<'reel> {
    /// The scene in three dimensions, if there is one.
    pub mesh: Option<Mesh>,
    /// What lies over it.
    pub picture: Cow<'reel, Picture>,
    /// Whether anything is on its way to the next step.
    pub moves: bool,
}

/// Everything that a screen shows after a step of the game.
#[derive(Debug)]
pub struct Shot {
    scene: Option<SpaceScene>,
    picture: Picture,
    frame: OnceLock<Frame>,
}

impl Shot {
    /// Combines a scene in three dimensions with what lies over it.
    pub const fn new(scene: Option<SpaceScene>, picture: Picture) -> Self {
        Self {
            scene,
            picture,
            frame: OnceLock::new(),
        }
    }

    /// Changes what is not in three dimensions.
    pub fn with(self, change: impl FnOnce(Picture) -> Picture) -> Self {
        Self::new(self.scene, change(self.picture))
    }

    /// Returns the screen as the original draws it.
    pub fn frame(&self) -> &Frame {
        self.frame.get_or_init(|| {
            let scene = self.scene.as_ref().map(SpaceScene::draw);
            self.picture.draw(&scene.unwrap_or_default())
        })
    }
}

/// The last two steps of a screen, and how the first turns into the second.
#[derive(Debug, Default)]
pub struct Reel {
    before: Option<Shot>,
    now: Option<Shot>,
    motion: Motion,
}

impl Reel {
    /// Adds the next step.
    pub fn push(&mut self, shot: Shot) {
        self.before = self.now.take();
        let before = self.before.as_ref().map(|before| before.scene.as_ref());
        self.motion = match (before, shot.scene.as_ref()) {
            (Some(Some(before)), Some(now)) => before.motion(now, &self.motion),
            (Some(None), None) | (None, _) => Motion::default(),
            _ => Motion::cut(),
        };
        self.now = Some(shot);
    }

    /// Forgets how the last step came about, because the game went on somewhere else.
    pub fn cut(&mut self) {
        self.before = None;
        self.motion = Motion::default();
    }

    /// Returns the last step as the original draws it.
    pub fn frame(&self) -> Option<&Frame> {
        self.now.as_ref().map(Shot::frame)
    }

    /// Draws a moment between the last two steps.
    pub fn between(&self, share: Share) -> Option<Cow<'_, Frame>> {
        let (shot, next) = self.at(share)?;
        let Some(next) = next else {
            return Some(Cow::Borrowed(shot.frame()));
        };

        let scene = shot.scene.as_ref();
        let scene = scene.map(|scene| scene.draw_moved(&self.motion, share));
        let picture = shot.picture.between(&next.picture, share);
        Some(Cow::Owned(picture.draw(&scene.unwrap_or_default())))
    }

    /// Returns what there is to draw at a moment between the last two steps.
    pub fn moment(&self, share: Share) -> Option<Moment<'_>> {
        let (shot, next) = self.at(share)?;
        let scene = shot.scene.as_ref();

        Some(match next {
            None => Moment {
                mesh: scene.map(SpaceScene::mesh),
                picture: Cow::Borrowed(&shot.picture),
                moves: false,
            },
            Some(next) => Moment {
                mesh: scene.map(|scene| scene.moved_mesh(&self.motion, share)),
                picture: Cow::Owned(shot.picture.between(&next.picture, share)),
                moves: true,
            },
        })
    }

    /// Returns the step to show at a moment, and the one that it is on its way to, if it moves.
    fn at(&self, share: Share) -> Option<(&Shot, Option<&Shot>)> {
        const WHOLE: Share = 4096;

        let now = self.now.as_ref()?;
        let Some(before) = self.before.as_ref().filter(|_| share < WHOLE) else {
            return Some((now, None));
        };

        let is_still = self.motion.is_still() && before.picture.is_still(&now.picture);
        let moves = !self.motion.is_cut && !is_still && share > 0;
        Some((before, moves.then_some(now)))
    }
}
