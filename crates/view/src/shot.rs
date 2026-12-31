use std::{
    borrow::Cow,
    sync::{Arc, OnceLock},
};

use perihelion_graphics::{
    Frame, Glitter, Keepsake, Mesh, Motion, Picture, Rows, Share, SpaceScene, Viewpoint,
};

/// What a screen shows at a moment, ready to be drawn at any size.
#[derive(Debug)]
pub struct Moment<'reel> {
    /// The scene in three dimensions, if there is one.
    pub mesh: Option<Mesh>,
    /// What lies over it.
    pub picture: Cow<'reel, Picture>,
    /// The glitter on it, if there is any.
    pub glitter: Option<&'reel Glitter>,
    /// Its name, if later pictures are made from it.
    pub keepsake: Option<Keepsake>,
    /// Whether anything is on its way to the next step.
    pub moves: bool,
}

/// Everything that a screen shows after a step of the game.
#[derive(Debug)]
pub struct Shot {
    scene: Option<SpaceScene>,
    picture: Picture,
    /// The glitter on it that only the graphics card can draw.
    glitter: Option<Glitter>,
    /// Its name, if the graphics card keeps it for later pictures.
    keepsake: Option<Keepsake>,
    frame: OnceLock<Frame>,
}

impl Shot {
    /// Combines a scene in three dimensions with what lies over it.
    pub const fn new(scene: Option<SpaceScene>, picture: Picture) -> Self {
        Self {
            scene,
            picture,
            glitter: None,
            keepsake: None,
            frame: OnceLock::new(),
        }
    }

    /// Adds glitter that the graphics card draws, if there is any.
    pub fn with_glitter(self, glitter: Option<Glitter>) -> Self {
        Self { glitter, ..self }
    }

    /// Gives it a name, if the graphics card keeps it for later pictures.
    pub fn named(self, keepsake: Option<Keepsake>) -> Self {
        Self { keepsake, ..self }
    }

    /// Returns its name, if the graphics card keeps it for later pictures.
    pub const fn keepsake(&self) -> Option<Keepsake> {
        self.keepsake
    }

    /// Changes what is not in three dimensions.
    pub fn with(self, change: impl FnOnce(Picture) -> Picture) -> Self {
        Self {
            picture: change(self.picture),
            ..self
        }
    }

    /// Returns the screen as the original draws it.
    pub fn frame(&self) -> &Frame {
        self.frame.get_or_init(|| self.draw(Rows::ALL))
    }

    /// Returns some rows of the screen as the original draws it.
    pub fn rows(&self, rows: Rows) -> Frame {
        match self.frame.get() {
            Some(frame) => frame.rows(rows),
            None => self.draw(rows),
        }
    }

    fn draw(&self, rows: Rows) -> Frame {
        let scene = self.scene.as_ref().map(|scene| scene.draw(rows));
        self.picture.draw(&scene.unwrap_or_default(), rows)
    }
}

/// The last two steps of a screen, and how the first turns into the second.
#[derive(Debug, Default)]
pub struct Reel {
    before: Option<Arc<Shot>>,
    now: Option<Arc<Shot>>,
    motion: Motion,
}

impl Reel {
    /// Adds the next step.
    pub fn push(&mut self, shot: Arc<Shot>) {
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
        self.now.as_deref().map(Shot::frame)
    }

    /// Returns the tangent of half the angle that the narrowest lens of the last step sees.
    pub fn narrowest_view(&self) -> Option<f64> {
        self.now.as_deref()?.scene.as_ref()?.narrowest_view()
    }

    /// Draws a moment between the last two steps, seen from a viewpoint if there is one.
    pub fn between(&self, share: Share, viewpoint: Option<Viewpoint>) -> Option<Cow<'_, Frame>> {
        let (shot, next) = self.at(share)?;
        if next.is_none() && viewpoint.is_none() {
            return Some(Cow::Borrowed(shot.frame()));
        }

        let still = Motion::default();
        let motion = if next.is_some() { &self.motion } else { &still };
        let scene = shot.scene.as_ref();
        let scene = scene.map(|scene| scene.draw_moved(motion, share, viewpoint));
        let picture = match next {
            Some(next) => Cow::Owned(shot.picture.between(&next.picture, share)),
            None => Cow::Borrowed(&shot.picture),
        };
        Some(Cow::Owned(
            picture.draw(&scene.unwrap_or_default(), Rows::ALL),
        ))
    }

    /// Returns what there is to draw at a moment between the last two steps, seen from a viewpoint if
    /// there is one.
    pub fn moment(&self, share: Share, viewpoint: Option<Viewpoint>) -> Option<Moment<'_>> {
        let (shot, next) = self.at(share)?;
        let scene = shot.scene.as_ref();

        let still = Motion::default();
        let motion = if next.is_some() { &self.motion } else { &still };

        Some(Moment {
            mesh: scene.map(|scene| scene.mesh(motion, share, viewpoint)),
            picture: match next {
                Some(next) => Cow::Owned(shot.picture.between(&next.picture, share)),
                None => Cow::Borrowed(&shot.picture),
            },
            glitter: shot.glitter.as_ref(),
            keepsake: shot.keepsake,
            moves: next.is_some(),
        })
    }

    /// Returns the step to show at a moment, and the one that it is on its way to, if it moves.
    fn at(&self, share: Share) -> Option<(&Shot, Option<&Shot>)> {
        const WHOLE: Share = 4096;

        let now = self.now.as_deref()?;
        let Some(before) = self.before.as_deref().filter(|_| share < WHOLE) else {
            return Some((now, None));
        };

        let is_still = self.motion.is_still() && before.picture.is_still(&now.picture);
        let moves = !self.motion.is_cut && !is_still && share > 0;
        Some((before, moves.then_some(now)))
    }
}
