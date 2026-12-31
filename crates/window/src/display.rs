use std::{borrow::Cow, sync::Arc};

use eframe::{
    CreationContext,
    egui::{Color32, ColorImage, TextureHandle, TextureId, TextureOptions},
    egui_wgpu::RenderState,
    wgpu::FilterMode,
};
use perihelion_gpu::{Album, Painter, Part as ScreenPart, Screen};
use perihelion_graphics::{Frame, HEIGHT, Share, Viewpoint, WIDTH};
use perihelion_view::GameView;
use web_time::Instant;

use crate::{
    camera::Shot,
    times::{Part, Times},
};

/// The pictures of the lower and the upper screen.
pub struct Display {
    render: RenderState,
    painter: Painter,
    /// Earlier pictures from which later ones are made.
    album: Album,
    /// Pictures in the size of the original, and what they show.
    plain: [(TextureHandle, Arc<ColorImage>); 2],
    /// Pictures in the size of the window, and their names in it.
    sharp: [(Screen, TextureId); 2],
    /// Whether scenes in three dimensions are as sharp as the window can show them.
    is_sharp: bool,
}

impl Display {
    /// Creates black screens.
    pub fn new(creation: &CreationContext<'_>, is_sharp: bool) -> Result<Self, String> {
        let render = creation.wgpu_render_state.clone();
        let render = render.ok_or("There is nothing to draw with")?;
        let painter = Painter::new(render.device.clone(), render.queue.clone());

        let black = Arc::new(ColorImage::filled([WIDTH, HEIGHT], Color32::BLACK));
        let plain = ["lower", "upper"].map(|name| {
            let context = &creation.egui_ctx;
            let texture = context.load_texture(name, Arc::clone(&black), TextureOptions::NEAREST);
            (texture, Arc::clone(&black))
        });
        let sharp = [(); 2].map(|()| {
            let screen = Screen::new(&painter, 1, true);
            let name = render.renderer.write().register_native_texture(
                &render.device,
                screen.view(),
                FilterMode::Linear,
            );
            (screen, name)
        });

        Ok(Self {
            render,
            album: Album::new(&painter),
            painter,
            plain,
            sharp,
            is_sharp,
        })
    }

    /// Chooses how sharp scenes are, how many pixels of the window show one of the original, and whether
    /// edges are smooth in sharp scenes.
    ///
    /// Returns whether the screens have to be drawn again.
    pub fn adapt(&mut self, is_sharp: bool, scale: u32, is_smooth: bool) -> bool {
        let scale = scale.clamp(1, self.painter.largest_scale());
        let is_other = self.is_sharp != is_sharp;
        self.is_sharp = is_sharp;
        let fits = |screen: &Screen| screen.scale() == scale && screen.is_smooth() == is_smooth;
        if !is_sharp || self.sharp.iter().all(|(screen, _)| fits(screen)) {
            return is_other;
        }

        let mut renderer = self.render.renderer.write();
        for (screen, name) in &mut self.sharp {
            *screen = Screen::new(&self.painter, scale, is_smooth);
            renderer.update_egui_texture_from_wgpu_texture(
                &self.render.device,
                screen.view(),
                FilterMode::Linear,
                *name,
            );
        }
        true
    }

    /// Draws both screens at a moment between their last two steps, seen from viewpoints if there are
    /// any, and tells whether anything on them moves.
    pub fn draw(
        &mut self,
        view: &GameView,
        shares: [Share; 2],
        viewpoints: [Option<Viewpoint>; 2],
        times: &mut Times,
    ) -> bool {
        if self.is_sharp {
            return self.draw_sharp(view, shares, viewpoints, times);
        }

        let frames = view.between(shares, viewpoints);
        let mut moves = false;
        for ((texture, shown), frame) in self.plain.iter_mut().zip(frames) {
            let Some(frame) = frame else {
                continue;
            };

            moves |= matches!(frame, Cow::Owned(_));
            *shown = Arc::new(image(&frame));
            texture.set(Arc::clone(shown), TextureOptions::NEAREST);
        }

        moves
    }

    fn draw_sharp(
        &mut self,
        view: &GameView,
        shares: [Share; 2],
        viewpoints: [Option<Viewpoint>; 2],
        times: &mut Times,
    ) -> bool {
        let start = Instant::now();
        let moments = view.moments(shares, viewpoints);
        times.add(Part::Mesh, start.elapsed());

        let start = Instant::now();
        // The lower screen can have a copy of the upper one.
        let screens = self.sharp.iter_mut().zip(&moments).rev();
        let parts = screens.filter_map(|((screen, _), moment)| {
            let moment = moment.as_ref()?;
            let part = ScreenPart {
                mesh: moment.mesh.as_ref(),
                picture: &moment.picture,
                glitter: moment.glitter,
                keepsake: moment.keepsake,
            };
            Some((screen, part))
        });
        let commands = self.painter.prepare(&mut self.album, parts);
        times.add(Part::Upload, start.elapsed());

        let start = Instant::now();
        self.painter.submit(commands);
        times.add(Part::Submit, start.elapsed());

        moments.iter().flatten().any(|moment| moment.moves)
    }

    /// Takes a picture of both screens as they are now, with the upper one on top.
    pub fn shoot(&self) -> Shot {
        if self.is_sharp {
            let [lower, upper] = &self.sharp;
            Shot::Sharp(self.painter.expose(&[&upper.0, &lower.0]))
        } else {
            let [lower, upper] = &self.plain;
            Shot::Plain([Arc::clone(&upper.1), Arc::clone(&lower.1)])
        }
    }

    /// Returns the name of the picture of a screen.
    pub fn picture(&self, layer: usize) -> TextureId {
        if self.is_sharp {
            self.sharp[layer].1
        } else {
            self.plain[layer].0.id()
        }
    }
}

fn image(frame: &Frame) -> ColorImage {
    let widen = |component: u8| component << 2 | component >> 4;
    // The original alternates between both. The copy is steady, and also what it shows last.
    let pixels = frame
        .copied()
        .map(|[red, green, blue]| Color32::from_rgb(widen(red), widen(green), widen(blue)))
        .collect();

    ColorImage::new([WIDTH, HEIGHT], pixels)
}
