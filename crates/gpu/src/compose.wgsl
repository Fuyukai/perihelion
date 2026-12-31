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
}

@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var marks: texture_2d<u32>;
// The front and the back of each pane, each with its brightness last.
@group(0) @binding(3) var panes: texture_2d<u32>;

// Group and depth of what lies behind all polygons.
const NOTHING = 0x3fffffffu;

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

@fragment
fn compose(@builtin(position) place: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(place.xy);
    let cell = pixel / settings.scale;
    let pane = textureLoad(panes, cell, 0);
    let front = unpack(pane.r);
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

    let colour = min((front.rgb / 63.0 * front.a + behind * back.a) / 16.0, vec3f(1.0));
    return vec4f(mix(colour, vec3f(1.0), settings.whiteness), 1.0);
}
