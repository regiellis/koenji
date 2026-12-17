// Solari's copy of the scene, for drawing shaders to trace rays through. The structs and bindings
// mirror bevy_solari's scene/bindings.wesl, moved to the group rays.rs uses.

import bevy_render::maths::affine3_to_square;

enable wgpu_ray_query;
enable wgpu_binding_array;

struct InstanceGeometryIds {
    vertex_buffer_id: u32,
    vertex_buffer_offset: u32,
    index_buffer_id: u32,
    index_buffer_offset: u32,
    triangle_count: u32,
}

struct VertexBuffer { vertices: array<PackedVertex> }

struct IndexBuffer { indices: array<u32> }

// Position, normal and UV run on from one another through `a` and `b`.
struct PackedVertex {
    a: vec4<f32>,
    b: vec4<f32>,
    tangent: vec4<f32>,
}

struct SceneMaterial {
    normal_map_texture_id: u32,
    base_color_texture_id: u32,
    emissive_texture_id: u32,
    metallic_roughness_texture_id: u32,

    base_color: vec3<f32>,
    perceptual_roughness: f32,
    emissive: vec3<f32>,
    metallic: f32,
    _padding: vec3<f32>,
    reflectance: f32,
}

@group(4) @binding(0) var<storage> vertex_buffers: binding_array<VertexBuffer>;
@group(4) @binding(1) var<storage> index_buffers: binding_array<IndexBuffer>;
@group(4) @binding(2) var textures: binding_array<texture_2d<f32>>;
@group(4) @binding(3) var samplers: binding_array<sampler>;
@group(4) @binding(4) var<storage> materials: array<SceneMaterial>;
@group(4) @binding(5) var tlas: acceleration_structure;
@group(4) @binding(7) var<storage> transforms: array<mat3x4<f32>>;
@group(4) @binding(9) var<storage> geometry_ids: array<InstanceGeometryIds>;
@group(4) @binding(10) var<storage> material_ids: array<u32>;

const NO_TEXTURE: u32 = 0xFFFFFFFFu;
const ANY_HIT_WILL_DO: u32 = 4u;

struct Hit {
    // Metres along the ray, or negative for a miss.
    distance: f32,
    normal: vec3<f32>,
    base_color: vec3<f32>,
    emissive: vec3<f32>,
}

fn shoot(origin: vec3<f32>, direction: vec3<f32>, reach: f32, ray_flags: u32) -> RayIntersection {
    var query: ray_query;
    rayQueryInitialize(&query, tlas, RayDesc(ray_flags, 0xFFu, 0.01, reach, origin, direction));
    rayQueryProceed(&query);
    return rayQueryGetCommittedIntersection(&query);
}

/// Whether nothing solid stands along a ray.
fn is_clear(origin: vec3<f32>, direction: vec3<f32>, reach: f32) -> bool {
    return shoot(origin, direction, reach, ANY_HIT_WILL_DO).kind == RAY_QUERY_INTERSECTION_NONE;
}

/// The first surface along a ray. `spread` is how much wider the ray grows each metre, which picks
/// how much detail to read from textures.
fn first_hit(origin: vec3<f32>, direction: vec3<f32>, reach: f32, spread: f32) -> Hit {
    let found = shoot(origin, direction, reach, 0u);
    if found.kind == RAY_QUERY_INTERSECTION_NONE { return Hit(-1.0, vec3(0.0), vec3(0.0), vec3(0.0)); }

    let instance = found.instance_custom_data;
    let ids = geometry_ids[instance];
    let index_buffer = &index_buffers[ids.index_buffer_id].indices;
    let vertex_buffer = &vertex_buffers[ids.vertex_buffer_id].vertices;
    let first = found.primitive_index * 3u + ids.index_buffer_offset;
    let a = (*vertex_buffer)[(*index_buffer)[first] + ids.vertex_buffer_offset];
    let b = (*vertex_buffer)[(*index_buffer)[first + 1u] + ids.vertex_buffer_offset];
    let c = (*vertex_buffer)[(*index_buffer)[first + 2u] + ids.vertex_buffer_offset];
    let share = vec3(1.0 - found.barycentrics.x - found.barycentrics.y, found.barycentrics);

    let world = affine3_to_square(transforms[instance]);
    let turn = mat3x3(world[0].xyz, world[1].xyz, world[2].xyz);
    let cofactor = mat3x3(cross(turn[1], turn[2]), cross(turn[2], turn[0]), cross(turn[0], turn[1]));
    let local_normal = mat3x3(vec3(a.a.w, a.b.xy), vec3(b.a.w, b.b.xy), vec3(c.a.w, c.b.xy)) * share;
    var normal = normalize(cofactor * local_normal);
    if dot(normal, direction) > 0.0 { normal = -normal; }

    let uv = mat3x2(a.b.zw, b.b.zw, c.b.zw) * share;
    let uv_ab = b.b.zw - a.b.zw;
    let uv_ac = c.b.zw - a.b.zw;
    let uv_area = abs(uv_ab.x * uv_ac.y - uv_ab.y * uv_ac.x);
    let area = length(cross(turn * (b.a.xyz - a.a.xyz), turn * (c.a.xyz - a.a.xyz)));
    let width = found.t * spread * sqrt(uv_area / max(area, 1e-8));

    let material = materials[material_ids[instance]];
    var base_color = material.base_color;
    if material.base_color_texture_id != NO_TEXTURE { base_color *= read(material.base_color_texture_id, uv, width); }
    var emissive = material.emissive;
    if material.emissive_texture_id != NO_TEXTURE { emissive *= read(material.emissive_texture_id, uv, width); }
    return Hit(found.t, normal, base_color, emissive);
}

fn read(id: u32, uv: vec2<f32>, width: f32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(textures[id]));
    let lod = log2(max(width * max(size.x, size.y), 1.0));
    return textureSampleLevel(textures[id], samplers[id], uv, lod).rgb;
}
