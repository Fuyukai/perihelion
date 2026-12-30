// Draws the triangles of a scene in three dimensions, as the hardware of the original would.

struct Settings {
    // Colours that are added to highlighted polygons, from dark to bright.
    highlights: array<vec4f, 32>,
    // Colour of the fog, and how opaque things become in it.
    fog: vec4f,
    // Depth at which fog starts, how often the distance between densities is halved, and whether
    // there is any fog.
    fog_place: vec4u,
    // How dense fog is at regular distances, up to 127.
    densities: array<vec4u, 8>,
}

@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var texels: texture_2d<u32>;
@group(0) @binding(2) var palettes: texture_2d<u32>;

struct Corner {
    @location(0) place: vec4f,
    @location(1) shade: vec3f,
    @location(2) point: vec2f,
    // Attributes, texture, and start of the palette.
    @location(3) look: vec3u,
}

struct Point {
    @builtin(position) place: vec4f,
    @location(0) shade: vec3f,
    @location(1) point: vec2f,
    @location(2) distance: f32,
    @location(3) @interpolate(flat, either) look: vec3u,
}

struct Pixel {
    // The colour is multiplied with the alpha.
    @location(0) colour: vec4f,
    @builtin(frag_depth) depth: f32,
}

struct OpaquePixel {
    @location(0) colour: vec4f,
    // Group and depth, from which the lines around polygons are found.
    @location(1) mark: u32,
    @builtin(frag_depth) depth: f32,
}

const FARTHEST = 16777215.0;

@vertex
fn place_corner(corner: Corner) -> Point {
    return Point(corner.place, corner.shade, corner.point, corner.place.w, corner.look);
}

fn byte(at: u32) -> u32 {
    let within = at & 0x7ffffu;
    return textureLoad(texels, vec2u(within & 1023u, within >> 10u), 0).r;
}

fn palette_colour(at: u32) -> u32 {
    let within = at & 0xffffu;
    return textureLoad(palettes, vec2u(within & 255u, within >> 8u), 0).r;
}

// Finds the place of a texel that lies outside the texture.
fn wrap(picture: u32, axis: u32, at: i32) -> u32 {
    let extent = 8 << (picture >> (20u + axis * 3u) & 7u);
    let repeats = (picture >> (16u + axis) & 1u) != 0u;
    let mirrors = (picture >> (18u + axis) & 1u) != 0u;

    if !repeats {
        return u32(clamp(at, 0, extent - 1));
    }
    let within = at & (extent - 1);
    if mirrors && (at & extent) != 0 {
        return u32(extent - 1 - within);
    }
    return u32(within);
}

// Returns the packed colour and the alpha, up to 31, at a point of a texture.
fn texel(look: vec3u, point: vec2f) -> vec2u {
    let picture = look.y;
    let palette = look.z;
    let place = vec2i(floor(point));
    let width = 8u << (picture >> 20u & 7u);
    let at = wrap(picture, 1u, place.y) * width + wrap(picture, 0u, place.x);
    let start = (picture & 0xffffu) << 3u;

    var index = 0u;
    switch picture >> 26u & 7u {
        case 1u: {
            let value = byte(start + at);
            return vec2u(palette_colour(palette + (value & 31u)), (value >> 5u << 2u) + (value >> 6u));
        }
        case 2u: { index = byte(start + at / 4u) >> (at % 4u * 2u) & 3u; }
        case 3u: { index = byte(start + at / 2u) >> (at % 2u * 4u) & 15u; }
        case 4u: { index = byte(start + at); }
        case 6u: {
            let value = byte(start + at);
            return vec2u(palette_colour(palette + (value & 7u)), value >> 3u);
        }
        case 7u: {
            let colour = byte(start + at * 2u) | byte(start + at * 2u + 1u) << 8u;
            return vec2u(colour, select(0u, 31u, (colour & 0x8000u) != 0u));
        }
        // The game has no compressed textures.
        default: { return vec2u(0u, 0u); }
    }

    let is_clear = index == 0u && (picture >> 29u & 1u) != 0u;
    return vec2u(palette_colour(palette + index), select(31u, 0u, is_clear));
}

fn unpack(colour: u32) -> vec3f {
    let parts = vec3u(colour, colour >> 5u, colour >> 10u) & vec3u(31u);
    return select(vec3f(parts * 2u + 1u) / 63.0, vec3f(0.0), parts == vec3u(0u));
}

// Returns the colour that is added to a highlighted polygon.
fn highlight(shade: f32) -> vec3f {
    let level = clamp((shade - 15.0) / 16.0, 0.0, 31.0);
    let below = u32(level);
    let above = min(below + 1u, 31u);
    return mix(settings.highlights[below].rgb, settings.highlights[above].rgb, fract(level));
}

// Returns the colour of a point, and its alpha up to 31.
fn look_of(point: Point) -> vec4f {
    let attributes = point.look.x;
    let own_alpha = attributes >> 16u & 31u;
    let is_decal = (attributes & 0x10u) != 0u;
    let is_highlight = (attributes & 0x30u) == 0x20u;

    var shade = clamp((point.shade - 7.0) / 504.0, vec3f(0.0), vec3f(1.0));
    if is_highlight {
        shade = shade.rrr;
    }

    var colour = shade;
    var alpha = own_alpha;
    if (point.look.y >> 26u & 7u) != 0u {
        let texel = texel(point.look, point.point);
        if is_decal {
            colour = mix(shade, unpack(texel.x), f32(texel.y) / 31.0);
        } else {
            colour = unpack(texel.x) * shade;
            alpha = ((texel.y + 1u) * (own_alpha + 1u) - 1u) >> 5u;
        }
    }

    if is_highlight {
        colour = min(colour + highlight(point.shade.r), vec3f(1.0));
    }
    return vec4f(colour, f32(alpha));
}

// Returns how much of what is at a depth is covered by fog.
fn density(depth: f32) -> f32 {
    let way = max(depth - f32(settings.fog_place.x), 0.0) / 4.0 * exp2(f32(settings.fog_place.y));
    let index = min(way / 131072.0, 32.0);

    // Before the first density and after the last one, the same goes on.
    let below = clamp(u32(index), 1u, 32u) - 1u;
    let above = clamp(u32(index) + 1u, 1u, 32u) - 1u;
    let ends = vec2f(
        f32(settings.densities[below / 4u][below % 4u]),
        f32(settings.densities[above / 4u][above % 4u]),
    );
    return mix(ends.x, ends.y, fract(index)) / 127.0;
}

// Covers a colour in fog, if the polygon can be covered.
fn cloud(point: Point, colour: vec3f) -> vec3f {
    if settings.fog_place.z == 0u || (point.look.x & 0x8000u) == 0u {
        return colour;
    }
    return mix(colour, settings.fog.rgb, density(point.distance));
}

fn depth_of(point: Point) -> f32 {
    return clamp(floor(point.distance + 0.5), 0.0, FARTHEST);
}

// Draws the points of opaque polygons.
@fragment
fn draw_opaque(point: Point) -> OpaquePixel {
    let look = look_of(point);
    if look.a < 0.5 {
        discard;
    }

    let depth = depth_of(point);
    let group = point.look.x >> 24u & 63u;
    let colour = vec4f(cloud(point, look.rgb), 1.0);
    return OpaquePixel(colour, group << 24u | u32(depth), depth / FARTHEST);
}

// Draws the points of opaque polygons in scenes without lines around them.
@fragment
fn draw_plain(point: Point) -> Pixel {
    let look = look_of(point);
    if look.a < 0.5 {
        discard;
    }
    return Pixel(vec4f(cloud(point, look.rgb), 1.0), depth_of(point) / FARTHEST);
}

// Draws the opaque points of polygons whose other points are not.
@fragment
fn draw_opaque_points(point: Point) -> Pixel {
    let look = look_of(point);
    if look.a < 30.5 {
        discard;
    }
    return Pixel(vec4f(cloud(point, look.rgb), 1.0), depth_of(point) / FARTHEST);
}

// Draws the points that let through what is behind them.
@fragment
fn draw_veil(point: Point) -> Pixel {
    let look = look_of(point);
    if look.a < 0.5 || look.a > 30.5 {
        discard;
    }

    let alpha = (look.a + 1.0) / 32.0;
    return Pixel(vec4f(cloud(point, look.rgb) * alpha, alpha), depth_of(point) / FARTHEST);
}
