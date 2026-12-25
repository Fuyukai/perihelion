use std::{borrow::Cow, sync::OnceLock};

use perihelion_graphics::{Frame, Motion, Picture, Share, SpaceScene};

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
        const WHOLE: Share = 4096;

        let now = self.now.as_ref()?;
        let Some(before) = self.before.as_ref().filter(|_| share < WHOLE) else {
            return Some(Cow::Borrowed(now.frame()));
        };

        let is_still = self.motion.is_still() && before.picture.is_still(&now.picture);
        if self.motion.is_cut || is_still || share <= 0 {
            return Some(Cow::Borrowed(before.frame()));
        }

        let scene = before.scene.as_ref();
        let scene = scene.map(|scene| scene.draw_moved(&self.motion, share));
        let picture = before.picture.between(&now.picture, share);
        Some(Cow::Owned(picture.draw(&scene.unwrap_or_default())))
    }
}
