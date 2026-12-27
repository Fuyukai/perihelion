use eframe::egui::{Context, Pos2, Rect, Vec2, ViewportCommand, vec2};
use perihelion_graphics::{HEIGHT, WIDTH};

use crate::{Layout, Settings};

/// Size of a screen of the original.
pub const SCREEN: Vec2 = vec2(WIDTH as f32, HEIGHT as f32);
/// How far apart the screens of a DS are, in its pixels. It is about 21 mm.
const GAP: f32 = 92.0;

/// Returns the size of a new window, with both screens at twice their size.
pub fn first_size(settings: &Settings) -> Vec2 {
    const SCALE: f32 = 2.0;
    const CONTROLS: f32 = 36.0;

    extent(settings) * SCALE + vec2(0.0, CONTROLS)
}

/// Places the upper and the lower screen in an area, as large as whole pixels allow.
///
/// The gap takes what the screens leave free.
pub fn arrange(area: Rect, density: f32, settings: &Settings) -> [Rect; 2] {
    let direction = direction(settings.layout);
    let room = area.size() * density;
    let fit = (room / (SCREEN + SCREEN * direction)).min_elem();
    let scale = if fit < 1.0 { fit } else { fit.floor() };

    let size = SCREEN * scale;
    let free = (room.y - size.y * 2.0).max(0.0);
    let gap = (gap(settings) * scale).min(free).floor();
    let step = (size + Vec2::splat(gap)) * direction;

    let middle = area.center().to_vec2() * density;
    let corner = (middle - (size + step) / 2.0).round();
    [Vec2::ZERO, step].map(|offset| {
        let corner = Pos2::ZERO + (corner + offset) / density;
        Rect::from_min_size(corner, size / density)
    })
}

/// Makes a window as large as its screens need, which keep their size if the display has room.
///
/// `area` is the part of the window for the screens, and `scale` how large they are in it, in points.
pub fn fit_window(context: &Context, area: Rect, scale: f32, settings: &Settings) {
    let (window, viewport) =
        context.input(|input| (input.content_rect().size(), input.viewport().clone()));
    if viewport.maximized == Some(true) || viewport.fullscreen == Some(true) {
        return;
    }

    let others = window - area.size();
    let extent = extent(settings);
    let density = context.pixels_per_point();
    let largest = viewport.monitor_size.map_or(scale, |display| {
        let most = ((display - others) / extent).min_elem() * density;
        most.floor().max(1.0) / density
    });

    let size = extent * scale.min(largest) + others;
    context.send_viewport_cmd(ViewportCommand::InnerSize(size));
}

/// Returns the size of both screens with the gap, in pixels of the original.
fn extent(settings: &Settings) -> Vec2 {
    SCREEN + (SCREEN + Vec2::splat(gap(settings))) * direction(settings.layout)
}

const fn direction(layout: Layout) -> Vec2 {
    match layout {
        Layout::Stacked => vec2(0.0, 1.0),
        Layout::SideBySide => vec2(1.0, 0.0),
    }
}

fn gap(settings: &Settings) -> f32 {
    match settings.layout {
        Layout::Stacked if settings.has_gap => GAP,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{Pos2, Rect, pos2, vec2};

    use super::arrange;
    use crate::{Layout, Settings};

    fn place(size: [f32; 2], layout: Layout) -> [Rect; 2] {
        let settings = Settings {
            layout,
            has_gap: true,
            ..Settings::default()
        };
        arrange(Rect::from_min_size(Pos2::ZERO, size.into()), 1.0, &settings)
    }

    #[test]
    fn a_gap_does_not_shrink_the_screens() {
        let [upper, lower] = place([512.0, 800.0], Layout::Stacked);

        assert_eq!(upper.size(), vec2(512.0, 384.0));
        assert_eq!([upper.min.y, lower.min.y], [0.0, 416.0]);
    }

    #[test]
    fn a_gap_has_the_scale_of_the_screens() {
        let [upper, lower] = place([600.0, 1000.0], Layout::Stacked);

        assert_eq!(lower.min.y - upper.max.y, 184.0);
    }

    #[test]
    fn screens_fill_a_wide_window() {
        let [upper, lower] = place([1920.0, 1044.0], Layout::SideBySide);

        assert_eq!(upper.size(), vec2(768.0, 576.0));
        assert_eq!(upper.min, pos2(192.0, 234.0));
        assert_eq!(lower.min, upper.right_top());
    }
}
