// Copies a quarter of the rows and columns of a picture into the memory for textures.

@group(0) @binding(0) var picture: texture_2d<f32>;
// The byte at which the texture starts.
@group(1) @binding(0) var<uniform> start: vec4u;

// Bytes in a row of the memory.
const ROW = 1024u;
// Width of the texture, and its bytes.
const WIDTH = 64u;
const EXTENT = 6144u;
// Rows and columns of the picture for each one of the texture.
const STEP = 4u;

@vertex
fn cover_texels(@builtin(vertex_index) index: u32) -> @builtin(position) vec4f {
    return vec4f(f32(index & 1u) * 4.0 - 1.0, f32(index >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}

@fragment
fn copy(@builtin(position) place: vec4f) -> @location(0) vec4u {
    let cell = vec2u(place.xy);
    let address = cell.y * ROW + cell.x;
    if address < start.x || address >= start.x + EXTENT {
        discard;
    }

    let at = address - start.x;
    let texel = at / 2u;
    let from_cell = vec2u(texel % WIDTH, texel / WIDTH) * STEP;
    let parts = vec3u(textureLoad(picture, from_cell, 0).rgb * 63.0 + 0.5) >> vec3u(1u);
    let colour = parts.r | parts.g << 5u | parts.b << 10u | 0x8000u;
    return vec4u(colour >> (at % 2u * 8u) & 0xffu, 0u, 0u, 0u);
}
