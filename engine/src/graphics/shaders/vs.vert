#version 450

layout(location = 0) in vec4 position;
layout(location = 1) in vec4 normal;
layout(location = 2) in vec2 texcoord;
layout(location = 3) in vec4 tangent;

layout(location = 0) out vec4 frag_pos_world;
layout(location = 1) out vec4 v_normal;
layout(location = 2) out vec2 tex_coords;
layout(location = 3) out vec4 frag_pos_light_space;
layout(location = 4) out vec4 v_tangent;

struct PointLight {
    vec4 position;
    vec4 color; // w is intensity
};
layout(set = 0, binding = 0) uniform GlobalUBO {
    mat4 view;
    mat4 proj;
    vec4 view_pos;
    float time;
} ubo;

layout(set = 2, binding = 0) uniform LightUBO {
    mat4 light_space_matrix;
    vec4 ambient_lighting;
    vec4 sun_lighting;
    vec4 sun_direction;
    PointLight[256] lights;
    uint light_amount;
    float shadowmap_resolution;
} lubo;

layout(push_constant) uniform PushConstants {
    mat4 model;
    uint material_index;
    uint albedo_texture_index; // 32
    uint normal_texture_index; // 36
    uint metallic_texture_index; // 40
    uint roughness_texture_index; // 44
    uint ao_texture_index;
    uint sampler_index;
} pcs;

void main() {
    vec4 positionWorld = pcs.model * position;
    mat4 worldview = ubo.view * pcs.model;
    mat3 normal_matrix = transpose(inverse(mat3(pcs.model)));

    frag_pos_world = positionWorld;
    v_normal = normalize(vec4(normal_matrix * normal.xyz, 0.0));
    tex_coords = texcoord;
    frag_pos_light_space = lubo.light_space_matrix * positionWorld;
    v_tangent = vec4(normal_matrix * tangent.xyz, tangent.w);
    gl_Position = ubo.proj * (worldview * position);
}