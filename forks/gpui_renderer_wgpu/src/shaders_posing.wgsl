// Changed for Gemma from gpui_renderer_wgpu 0.3.0.

struct Pose {
    whole: vec2<f32>,
    part: vec2<f32>,
    mask: Bounds,
    clip: Bounds,
    scale: f32,
    opacity: f32,
    fade: f32,
    letters: u32,
}

struct LetterCut {
    bounds: Bounds,
    tile: AtlasTile,
}

struct Run {
    start: u32,
    first: u32,
    named: u32,
    pose: u32,
}

@group(0) @binding(0) var<storage, read> runs: array<Run>;
@group(0) @binding(1) var<storage, read> poses: array<Pose>;
@group(0) @binding(4) var<storage, read> letters: array<LetterCut>;
@group(0) @binding(5) var<storage, read> names: array<u32>;

const RECORD: u32 = 0xffffffu;
const FADES: u32 = 1u << 27u;
const CLIPPED: u32 = 1u << 28u;
const STEPPED: u32 = 1u << 29u;

const FINE: f32 = 1024.0;
const NOISE: f32 = 1.0 / 64.0;
const THIN: f32 = 2.5;
const SMALL: f32 = 64.0;

fn name_of(instance: u32) -> vec3<u32> {
    var low = 0u;
    var high = arrayLength(&runs);
    while (high - low > 1u) {
        let middle = (low + high) / 2u;
        if (runs[middle].start <= instance) {
            low = middle;
        } else {
            high = middle;
        }
    }
    let run = runs[low];
    let place = run.first + instance - run.start;
    if (run.named == 0u) {
        return vec3<u32>(place, run.pose, 0u);
    }
    return vec3<u32>(names[place], run.pose, run.named);
}

fn fine(v: vec2<f32>) -> vec2<f32> {
    return floor(v * FINE + 0.5) / FINE;
}

fn place(at: vec2<f32>, pose: Pose) -> vec2<f32> {
    return fine(at * pose.scale + pose.part) + pose.whole;
}

fn placed(bounds: Bounds, pose: Pose) -> Bounds {
    return Bounds(place(bounds.origin, pose), fine(bounds.size * pose.scale));
}

fn covering(bounds: Bounds) -> Bounds {
    let low = floor(bounds.origin + NOISE);
    if (any(bounds.size <= vec2<f32>(0.0))) {
        return Bounds(low, vec2<f32>(0.0));
    }
    let high = max(ceil(bounds.origin + bounds.size - NOISE), low);
    return Bounds(low, high - low);
}

fn overlap(a: Bounds, b: Bounds) -> Bounds {
    let low = max(a.origin, b.origin);
    let high = min(a.origin + a.size, b.origin + b.size);
    return Bounds(low, max(high - low, vec2<f32>(0.0)));
}

fn between(low: vec2<f32>, high: vec2<f32>) -> Bounds {
    return Bounds(low, high - low);
}

fn masked(name: u32, clip: Bounds, pose: Pose) -> Bounds {
    if ((name & CLIPPED) == 0u) {
        return pose.mask;
    }
    return overlap(covering(placed(clip, pose)), pose.mask);
}

fn seen(name: u32, pose: Pose) -> f32 {
    return pose.opacity * select(1.0, pose.fade, (name & FADES) != 0u);
}

fn faded(background: Background, opacity: f32) -> Background {
    var result = background;
    result.solid.a *= opacity;
    result.colors[0].color.a *= opacity;
    result.colors[1].color.a *= opacity;
    return result;
}

fn is_transparent(background: Background) -> bool {
    if (background.tag == 1u) {
        return background.colors[0].color.a == 0.0 && background.colors[1].color.a == 0.0;
    }
    return background.solid.a == 0.0;
}

fn larger(corners: Corners, scale: f32) -> Corners {
    return Corners(corners.top_left * scale, corners.top_right * scale,
        corners.bottom_right * scale, corners.bottom_left * scale);
}

fn round_free(v: f32) -> f32 {
    return ceil(v - 0.5 - NOISE);
}

fn snapped_span(near: f32, length: f32) -> vec2<f32> {
    if (length <= 0.0) {
        return vec2<f32>(round_free(near), 0.0);
    }
    if (length < THIN) {
        let whole = max(floor(length + 0.5 + NOISE), 1.0);
        return vec2<f32>(round_free(near + (length - whole) * 0.5), whole);
    }
    let whole = round_free(near);
    return vec2<f32>(whole, round_free(near + length) - whole);
}

fn snapped(bounds: Bounds) -> Bounds {
    let x = snapped_span(bounds.origin.x, bounds.size.x);
    let y = snapped_span(bounds.origin.y, bounds.size.y);
    return Bounds(vec2<f32>(x.x, y.x), vec2<f32>(x.y, y.y));
}

fn round_stroke(width: f32) -> f32 {
    return select(max(ceil(width - 0.5), 1.0), 0.0, width == 0.0);
}

fn corner_inset(radius: f32, widths: vec2<f32>, turn: vec2<f32>) -> vec2<f32> {
    return max(widths, radius - (radius - widths) * turn);
}

fn interior(quad: Quad) -> Bounds {
    let diagonal = length(quad.bounds.size);
    if (diagonal == 0.0) {
        return Bounds(vec2<f32>(0.0), vec2<f32>(0.0));
    }
    let turn = quad.bounds.size.yx / diagonal;
    let radii = quad.corner_radii;
    let widths = quad.border_widths;
    let top_left = corner_inset(radii.top_left, vec2<f32>(widths.left, widths.top), turn);
    let top_right = corner_inset(radii.top_right, vec2<f32>(widths.right, widths.top), turn);
    let bottom_right = corner_inset(radii.bottom_right, vec2<f32>(widths.right, widths.bottom), turn);
    let bottom_left = corner_inset(radii.bottom_left, vec2<f32>(widths.left, widths.bottom), turn);
    let low = vec2<f32>(max(top_left.x, bottom_left.x), max(top_left.y, top_right.y));
    let high = vec2<f32>(max(top_right.x, bottom_right.x), max(bottom_left.y, bottom_right.y));
    return between(quad.bounds.origin + low + 1.0, quad.bounds.origin + quad.bounds.size - high - 1.0);
}

fn nothing() -> Quad {
    return Quad();
}

fn part_of(quad: Quad, part: u32) -> Quad {
    let has_background = !is_transparent(quad.background);
    let bordered = has_border(quad.border_widths);
    if (!has_background && !(bordered && quad.border_color.a != 0.0)) {
        return nothing();
    }
    if (part == 5u) {
        return quad;
    }
    let rounded = has_rounded_corners(quad.corner_radii);
    let whole = all(quad.bounds.origin == round(quad.bounds.origin))
        && all(quad.bounds.size == round(quad.bounds.size));
    if (has_background && !bordered && !rounded || !whole) {
        if (part == 0u) {
            return quad;
        }
        return nothing();
    }

    let plain = !rounded && quad.border_style == 0u
        && (!has_background || quad.border_color.a == 1.0);
    let outer = quad.bounds;
    let end = outer.origin + outer.size;
    var inner: Bounds;
    var strip = quad;
    if (plain) {
        let widths = quad.border_widths;
        inner = between(outer.origin + vec2<f32>(widths.left, widths.top),
            end - vec2<f32>(widths.right, widths.bottom));
        strip.background.tag = 0u;
        strip.background.color_space = 0u;
        strip.background.solid = quad.border_color;
        strip.border_widths = Edges();
    } else {
        inner = interior(quad);
    }
    if (any(inner.size <= vec2<f32>(0.0))) {
        if (part == 0u) {
            return strip;
        }
        return nothing();
    }

    let last = inner.origin + inner.size;
    switch part {
        case 0u: {
            if (!has_background) {
                return nothing();
            }
            var middle = quad;
            middle.content_mask = overlap(quad.content_mask, inner);
            middle.border_widths = Edges();
            middle.corner_radii = Corners();
            return middle;
        }
        case 1u: {
            strip.content_mask = between(outer.origin, vec2<f32>(end.x, inner.origin.y));
        }
        case 2u: {
            strip.content_mask = between(vec2<f32>(outer.origin.x, last.y), end);
        }
        case 3u: {
            strip.content_mask = between(vec2<f32>(outer.origin.x, inner.origin.y),
                vec2<f32>(inner.origin.x, last.y));
        }
        default: {
            strip.content_mask = between(vec2<f32>(last.x, inner.origin.y), vec2<f32>(end.x, last.y));
        }
    }
    strip.content_mask = overlap(strip.content_mask, quad.content_mask);
    return strip;
}

fn pose_quad(name: u32, kept: Quad, pose: Pose) -> Quad {
    var quad = kept;
    var bounds = placed(kept.bounds, pose);
    var widths = vec4<f32>(kept.border_widths.top, kept.border_widths.right,
        kept.border_widths.bottom, kept.border_widths.left) * pose.scale;
    let radii = larger(kept.corner_radii, pose.scale);
    if ((name & STEPPED) != 0u) {
        let step = kept.border_widths.left;
        let count = kept.border_widths.right;
        let start = place(kept.bounds.origin - vec2<f32>(step * count, 0.0), pose);
        bounds.origin.x = start.x + count * floor(step * pose.scale + 0.5);
        widths = vec4<f32>(0.0);
    } else {
        let side = max(bounds.size.x, bounds.size.y);
        if (side <= SMALL && all(widths == vec4<f32>(0.0)) && has_rounded_corners(radii)) {
            widths = vec4<f32>(side);
            quad.border_color = Hsla(0.0, 0.0, 0.0, 1.1754944e-38);
        }
    }
    let extent = clamp(bounds.size, vec2<f32>(0.0), vec2<f32>(1.0));
    let opacity = seen(name, pose) * (extent.x * extent.y);
    quad.background = faded(kept.background, opacity);
    quad.border_color.a *= opacity;
    quad.content_mask = masked(name, kept.content_mask, pose);

    let radius = bounds.size.x * 0.5;
    let least = min(min(radii.top_left, radii.top_right), min(radii.bottom_right, radii.bottom_left));
    if (abs(bounds.size.x - bounds.size.y) <= NOISE && least > radius - NOISE) {
        quad.bounds = bounds;
        quad.corner_radii = Corners(radius, radius, radius, radius);
        widths = max(widths, select(vec4<f32>(0.0), vec4<f32>(1.0), widths > vec4<f32>(0.0)));
    } else {
        quad.bounds = snapped(bounds);
        quad.corner_radii = radii;
        widths = vec4<f32>(round_stroke(widths.x), round_stroke(widths.y),
            round_stroke(widths.z), round_stroke(widths.w));
    }
    quad.border_widths = Edges(widths.x, widths.y, widths.z, widths.w);
    return part_of(quad, (name >> 24u) & 7u);
}

@group(0) @binding(2) var<storage, read> kept_quads: array<Quad>;
@group(0) @binding(3) var<storage, read_write> posed_quads: array<Quad>;

@compute @workgroup_size(64)
fn pose_quads(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&posed_quads)) {
        return;
    }
    let name = name_of(id.x);
    if (name.y == 0u) {
        posed_quads[id.x] = kept_quads[name.x];
        return;
    }
    posed_quads[id.x] = pose_quad(name.x, kept_quads[name.x & RECORD], poses[name.y]);
}

@group(0) @binding(2) var<storage, read> kept_shadows: array<Shadow>;
@group(0) @binding(3) var<storage, read_write> posed_shadows: array<Shadow>;

@compute @workgroup_size(64)
fn pose_shadows(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&posed_shadows)) {
        return;
    }
    let name = name_of(id.x);
    if (name.y == 0u) {
        posed_shadows[id.x] = kept_shadows[name.x];
        return;
    }
    let pose = poses[name.y];
    var shadow = kept_shadows[name.x & RECORD];
    let moved = shadow.shape_bounds.origin * pose.scale;
    let spread = shadow.shape_bounds.size * pose.scale;
    let bounds = placed(shadow.bounds, pose);
    var shape = Bounds(bounds.origin + fine(moved - spread), fine(bounds.size + 2.0 * spread));
    shadow.blur_radius *= pose.scale;
    if (shadow.blur_radius < 1.0) {
        shape = covering(shape);
    }
    let tail = vec2<f32>(3.0 * shadow.blur_radius);
    shadow.bounds = Bounds(shape.origin - tail, shape.size + 2.0 * tail);
    shadow.shape_bounds = shape;
    shadow.shape_corner_radii = larger(shadow.shape_corner_radii, pose.scale);
    shadow.color.a *= seen(name.x, pose);
    shadow.content_mask = masked(name.x, shadow.content_mask, pose);
    if (any(shape.size <= vec2<f32>(0.0))) {
        shadow.content_mask.size = vec2<f32>(0.0);
    }
    posed_shadows[id.x] = shadow;
}

@group(0) @binding(2) var<storage, read> kept_paints: array<PathPaint>;
@group(0) @binding(3) var<storage, read_write> posed_paints: array<PathPaint>;

@compute @workgroup_size(64)
fn pose_paints(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&posed_paints)) {
        return;
    }
    let name = name_of(id.x);
    if (name.y == 0u) {
        posed_paints[id.x] = kept_paints[name.x];
        return;
    }
    let pose = poses[name.y];
    var paint = kept_paints[name.x & RECORD];
    let growth = pose.scale / paint.growth;
    let corner = place(paint.offset, pose);
    paint.bounds = Bounds(fine(paint.bounds.origin * growth) + corner, paint.bounds.size * growth);
    paint.offset = corner;
    paint.growth = growth;
    paint.color = faded(paint.color, seen(name.x, pose));
    if ((name.x & CLIPPED) != 0u) {
        paint.content_mask = overlap(placed(paint.content_mask, pose), pose.clip);
    } else {
        paint.content_mask = pose.clip;
    }
    posed_paints[id.x] = paint;
}

@group(0) @binding(2) var<storage, read> kept_path_tiles: array<PathTile>;
@group(0) @binding(3) var<storage, read_write> posed_path_tiles: array<PathTile>;

@compute @workgroup_size(64)
fn pose_path_tiles(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&posed_path_tiles)) {
        return;
    }
    let name = name_of(id.x);
    var tile = kept_path_tiles[name.x];
    tile.paint = name.y;
    posed_path_tiles[id.x] = tile;
}

@group(0) @binding(2) var<storage, read> kept_mono_sprites: array<MonochromeSprite>;
@group(0) @binding(3) var<storage, read_write> posed_mono_sprites: array<MonochromeSprite>;

@compute @workgroup_size(64)
fn pose_mono_sprites(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x >= arrayLength(&posed_mono_sprites)) {
        return;
    }
    let name = name_of(id.x);
    if (name.y == 0u) {
        posed_mono_sprites[id.x] = kept_mono_sprites[name.x];
        return;
    }
    let pose = poses[name.y];
    var sprite = kept_mono_sprites[name.x & RECORD];
    let cut = letters[pose.letters + sprite.tile.tile_id];
    let at = place(sprite.bounds.origin, pose);
    let baseline = vec2<f32>(at.x, round_free(at.y));
    sprite.tile = cut.tile;
    sprite.bounds = Bounds(fine(cut.bounds.origin) + baseline, cut.bounds.size);
    if (name.z > 1u && cut.tile.texture_id.index != name.z - 2u) {
        sprite.bounds.size = vec2<f32>(0.0);
    }
    sprite.color.a *= seen(name.x, pose);
    sprite.content_mask = masked(name.x, sprite.content_mask, pose);
    posed_mono_sprites[id.x] = sprite;
}

@group(0) @binding(2) var<storage, read> kept_underlines: array<Underline>;
@group(0) @binding(3) var<storage, read_write> posed_underlines: array<Underline>;

@compute @workgroup_size(64)
fn pose_underlines(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < arrayLength(&posed_underlines)) {
        posed_underlines[id.x] = kept_underlines[name_of(id.x).x];
    }
}

@group(0) @binding(2) var<storage, read> kept_poly_sprites: array<PolychromeSprite>;
@group(0) @binding(3) var<storage, read_write> posed_poly_sprites: array<PolychromeSprite>;

@compute @workgroup_size(64)
fn pose_poly_sprites(@builtin(global_invocation_id) id: vec3<u32>) {
    if (id.x < arrayLength(&posed_poly_sprites)) {
        posed_poly_sprites[id.x] = kept_poly_sprites[name_of(id.x).x];
    }
}
