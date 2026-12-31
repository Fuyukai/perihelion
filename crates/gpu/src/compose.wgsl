// Puts the flat parts of a screen over a scene in three dimensions.

struct Settings {
    // Pixels of the result for each one of the original, and points of the scene for each of those.
    scale: i32,
    points: i32,
    // How far the scene moves to the left, in pixels of the original.
    shift: i32,
    has_scene: u32,
    // Fade of the scene to white or black, and that of the whole screen to white.
    fade: f32,
    whiteness: f32,
    has_outlines: u32,
    padding: u32,
    // Colours of the lines around polygons.
    outlines: array<vec4f, 8>,
    // How bright glitter and what is behind it show.
    glow: vec2f,
    // The first row of the original with glitter, and how many rows have it.
    first_row: i32,
    rows: i32,
    // Column of the first spot in each of those.
    starts: array<vec4i, 5>,
}

@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var marks: texture_2d<u32>;
// The front and the back of each pane, each with its brightness last.
@group(0) @binding(3) var panes: texture_2d<u32>;
// The sprites of glitter next to each other.
@group(0) @binding(4) var looks: texture_2d<u32>;
// The earlier picture that has glitter on its white spots.
@group(1) @binding(0) var earlier: texture_2d<f32>;

// Group and depth of what lies behind all polygons.
const NOTHING = 0x3fffffffu;
// What is added to the brightness of the front where no glitter shows.
const BARE = 128.0;

@vertex
fn cover_screen(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

fn mark(at: vec2i) -> u32 {
    let extent = vec2i(textureDimensions(marks));
    if any(at < vec2i(0)) || any(at >= extent) {
        return NOTHING;
    }
    return textureLoad(marks, at, 0).r;
}

// Tells whether a point is in front of another one, which is in another group.
fn is_before(own: u32, at: vec2i) -> bool {
    let other = mark(at);
    return (other >> 24u) != (own >> 24u) && (own & 0xffffffu) < (other & 0xffffffu);
}

// Tells whether a point is on the line around a polygon, in front of one from another group.
fn is_outline(at: vec2i, own: u32) -> bool {
    let reach = max(settings.scale * settings.points / 2, 1);
    let slant = max(reach * 7 / 10, 1);
    return is_before(own, at + vec2i(reach, 0))
        || is_before(own, at + vec2i(-reach, 0))
        || is_before(own, at + vec2i(0, reach))
        || is_before(own, at + vec2i(0, -reach))
        || is_before(own, at + vec2i(slant, slant))
        || is_before(own, at + vec2i(-slant, slant))
        || is_before(own, at + vec2i(slant, -slant))
        || is_before(own, at + vec2i(-slant, -slant));
}

// Returns a point of the scene over what is behind it.
fn scene_point(at: vec2i, back: vec3f) -> vec3f {
    let extent = vec2i(textureDimensions(scene));
    if any(at < vec2i(0)) || any(at >= extent) {
        return back;
    }

    var colour = textureLoad(scene, at, 0);
    if settings.has_outlines != 0u {
        let own = mark(at);
        if own != NOTHING && is_outline(at, own) {
            colour = vec4f(settings.outlines[own >> 27u].rgb, 1.0);
        }
    }

    if settings.fade < 0.0 {
        colour = vec4f(colour.rgb * (1.0 + settings.fade), colour.a);
    } else {
        colour = vec4f(mix(colour.rgb, vec3f(colour.a), settings.fade), colour.a);
    }
    return colour.rgb + back * (1.0 - colour.a);
}

// Splits four numbers that were packed as bytes.
fn unpack(bytes: u32) -> vec4f {
    return vec4f((vec4u(bytes) >> vec4u(0u, 8u, 16u, 24u)) & vec4u(0xffu));
}

// Returns the foremost sprite of glitter on a pixel of the original, and whether there is one.
fn glitter(cell: vec2i) -> vec4f {
    // Sprites have twice the size of the distance between spots, so four can cover a pixel.
    for (var near = 0; near < 4; near++) {
        let row = (cell.y - settings.first_row >> 3u) + (near >> 1u);
        if row < 0 || row >= settings.rows {
            continue;
        }

        let start = settings.starts[row / 4][row % 4];
        let column = (cell.x - start >> 3u) + (near & 1);
        let spot = vec2i(start + column * 8, settings.first_row + row * 8);
        if column < 0 || spot.x >= 256 {
            continue;
        }

        let at = cell - spot + 8;
        let colour = textureLoad(looks, vec2i(spot.x / 4 % 7 * 16 + at.x, at.y), 0);
        if colour.a == 0u {
            continue;
        }

        // White has the highest five bits of each component.
        let source = textureLoad(earlier, spot, 0).rgb;
        if all(source > vec3f(61.5 / 63.0)) {
            return vec4f(vec3f(colour.rgb) / 63.0, 1.0);
        }
    }
    return vec4f(0.0);
}

// Returns the colour of a pixel of the original in front of what is behind its pane.
fn finish(cell: vec2i, front: vec4f, behind: vec3f, back_glow: f32) -> vec3f {
    let is_bare = front.a >= BARE;
    let front_glow = select(front.a, front.a - BARE, is_bare);
    let colour = min((front.rgb / 63.0 * front_glow + behind * back_glow) / 16.0, vec3f(1.0));
    if is_bare || settings.rows == 0 {
        return colour;
    }

    let sprite = glitter(cell);
    if sprite.a == 0.0 {
        return colour;
    }
    // Only two layers show together, so a front that lets the scene through hides it here.
    let next = select(colour, front.rgb / 63.0, front_glow > 0.0 && back_glow > 0.0);
    return min((sprite.rgb * settings.glow.x + next * settings.glow.y) / 16.0, vec3f(1.0));
}

@fragment
fn compose(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(place.xy);
    let cell = pixel / settings.scale;
    let pane = textureLoad(panes, cell, 0);
    let back = unpack(pane.g);

    var behind = back.rgb / 63.0;
    if settings.has_scene != 0u && back.a > 0.0 {
        let corner = (pixel + vec2i(settings.shift * settings.scale, 0)) * settings.points;
        var sum = vec3f(0.0);
        for (var y = 0; y < settings.points; y++) {
            for (var x = 0; x < settings.points; x++) {
                sum += scene_point(corner + vec2i(x, y), back.rgb / 63.0);
            }
        }
        behind = sum / f32(settings.points * settings.points);
    }

    let colour = finish(cell, unpack(pane.r), behind, back.a);
    return vec4f(mix(colour, vec3f(1.0), settings.whiteness), 1.0);
}

// Draws the screen in the size of the original, without its fade to white.
@fragment
fn keep(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let cell = vec2i(place.xy);
    let pane = textureLoad(panes, cell, 0);
    let back = unpack(pane.g);

    var behind = back.rgb / 63.0;
    if settings.has_scene != 0u && back.a > 0.0 {
        let extent = settings.scale * settings.points;
        let middle = (cell + vec2i(settings.shift, 0)) * extent + extent / 2;
        behind = scene_point(middle, back.rgb / 63.0);
    }
    return vec4f(finish(cell, unpack(pane.r), behind, back.a), 1.0);
}
