#version 450

layout(location = 0) in vec4 position;

layout(set = 0, binding = 0) uniform GlobalUBO {
    mat4 light_space_matrix;
} ubo;

layout(push_constant) uniform PushConstants {
    mat4 model;
} pcs;

void main() {
    gl_Position = ubo.light_space_matrix * (pcs.model * position);
}