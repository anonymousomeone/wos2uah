#version 450
#extension GL_EXT_nonuniform_qualifier : require

// MARK: Structs
struct PointLight {
    vec4 position;
    vec4 color; // w is intensity
};

// TODO: allow for non pbr materials
// TODO: make it so we dont have to pass the texture and sampler index here (though that is a major architectural change)
struct Material {
    vec4 albedo; // 16
    float metallic; // 20
    float roughness; // 24
    float ao; // 28
    uint albedo_texture_index; // 32
    uint normal_texture_index; // 36
    uint metallic_texture_index; // 40
    uint roughness_texture_index; // 44
    uint ao_texture_index; // 48
    uint sampler_index; // 36
    uint _pad0; // 52
    uint _pad1; // 56
    uint _pad2; // 60
};

// MARK: Inputs
layout(location = 0) in vec4 frag_pos_world;
layout(location = 1) in vec4 v_normal;
layout(location = 2) in vec2 tex_coords;
layout(location = 3) in vec4 frag_pos_light_space;
layout(location = 4) in vec4 v_tangent;
// MARK: Outputs
layout(location = 0) out vec4 f_color;

// MARK: Descriptors
layout(set = 0, binding = 0) uniform GlobalUBO {
    mat4 view;
    mat4 proj;
    vec4 view_pos;
    float time;
} gubo;


layout(set = 0, binding = 1) readonly buffer Materials {
    Material[] materials;
} materials;


layout(set = 0, binding = 2) uniform sampler samplers[];


layout(set = 1, binding = 0) uniform texture2D textures[];


layout(set = 2, binding = 0) uniform LightUBO {
    mat4 light_space_matrix;
    vec4 ambient_lighting;
    vec4 sun_lighting;
    vec4 sun_direction;
    PointLight[256] lights;
    uint light_amount;
    float shadowmap_resolution;
} lubo;

// TODO: we can bindless this
layout(set = 2, binding = 1) uniform sampler2D shadow_map;

layout(push_constant) uniform PushConstants {
    mat4 model;
    uint material_index;
    uint albedo_texture_index;
    uint normal_texture_index;
    uint metallic_texture_index;
    uint roughness_texture_index;
    uint ao_texture_index;
    uint sampler_index;
} pcs;

// MARK: Constants
const float PI = 3.1415926535;

// MARK: Functions
vec2 hash2(vec2 p) {
    p = fract(p * vec2(123.34, 456.21));
    p += dot(p, p + 45.32);
    return fract(vec2(p.x * p.y, p.x + p.y));
}

vec3 RRTAndODTFit(vec3 v) {
    vec3 a = v * (v + 0.0245786) - 0.000090537;
    vec3 b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return a / b;
}

vec3 ACESFittedTonemap(vec3 color) {
    const float exposure_bias = 2.5;
    color *= exposure_bias;
    color = RRTAndODTFit(color);
    return clamp(color, 0.0, 1.0);
}

// PBR functions, see https://learnopengl.com/PBR/Lighting
vec3 fresnelSchlick(float cosTheta, vec3 F0) {
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}  

float DistributionGGX(vec3 N, vec3 H, float roughness) {
    float a      = roughness*roughness;
    float a2     = a*a;
    float NdotH  = max(dot(N, H), 0.0);
    float NdotH2 = NdotH*NdotH;
	
    float num   = a2;
    float denom = (NdotH2 * (a2 - 1.0) + 1.0);
    denom = PI * denom * denom;
	
    return num / denom;
}

float GeometrySchlickGGX(float NdotV, float roughness) {
    float r = (roughness + 1.0);
    float k = (r*r) / 8.0;

    float num   = NdotV;
    float denom = NdotV * (1.0 - k) + k;
	
    return num / denom;
}

float GeometrySmith(vec3 N, vec3 V, vec3 L, float roughness) {
    float NdotV = max(dot(N, V), 0.0);
    float NdotL = max(dot(N, L), 0.0);
    float ggx2  = GeometrySchlickGGX(NdotV, roughness);
    float ggx1  = GeometrySchlickGGX(NdotL, roughness);
	
    return ggx1 * ggx2;
}

// https://learnopengl.com/Advanced-Lighting/Shadows/Shadow-Mapping
float ShadowCalculation(vec4 fragPosLightSpace, vec4 sun_dir) {
    // check if fragment normal is facing away from sun
    if (dot(v_normal, sun_dir) < 0.0) { return 0.0; }

    // perform perspective divide
    vec3 projCoords = fragPosLightSpace.xyz / fragPosLightSpace.w;
    // transform to [0,1] range
    projCoords.xy = projCoords.xy * 0.5 + 0.5;
    // get closest depth value from light's perspective (using [0,1] range fragPosLight as coords)
    float closestDepth = texture(shadow_map, projCoords.xy).r; 
    // get depth of current fragment from light's perspective
    float currentDepth = projCoords.z;
    // check whether current frag pos is in shadow
    float bias = 0.00005;
    float lit = currentDepth + bias < closestDepth ? 0.0 : 1.0;

    return lit;
}

// MARK: Main
void main() {
    Material material = materials.materials[pcs.material_index];

    vec3 N = normalize(v_normal.xyz);
    vec3 T = normalize(v_tangent.xyz - N * dot(N, v_tangent.xyz));
    vec3 B = cross(N, T) * v_tangent.w;
    mat3 TBN = transpose(mat3(T, B, N));
    vec3 map = texture(sampler2D(textures[pcs.normal_texture_index], samplers[pcs.sampler_index]), tex_coords).rgb;
    map = normalize(map * 2.0 - 1.0);
    // vec3 perturbed_normal = normalize(map * TBN);
    vec3 perturbed_normal = v_normal.xyz;

    vec3 view_dir = normalize(gubo.view_pos.xyz - frag_pos_world.xyz);

    float ao_tex = texture(sampler2D(textures[pcs.ao_texture_index], samplers[pcs.sampler_index]), tex_coords).r;
    float metallic = texture(sampler2D(textures[pcs.metallic_texture_index], samplers[pcs.sampler_index]), tex_coords).r;
    float roughness = texture(sampler2D(textures[pcs.roughness_texture_index], samplers[pcs.sampler_index]), tex_coords).r;
    vec3 ambient_light = lubo.ambient_lighting.xyz * lubo.ambient_lighting.w * material.albedo.xyz * material.ao * ao_tex;

    vec3 light_sum = vec3(0.0);
    mat3 normal_matrix = transpose(inverse(mat3(pcs.model)));

    vec3 F0 = vec3(0.04); 
    F0 = mix(F0, material.albedo.rgb, metallic);
    
    for (uint i = 0; i < lubo.light_amount; i++) {
        vec4 light_position = lubo.lights[i].position;
        vec4 light_color = lubo.lights[i].color;

        vec3 direction_to_light = normalize(light_position.xyz - frag_pos_world.xyz);
        vec3 H = normalize(view_dir.xyz + direction_to_light.xyz); // dunno what this means

        // TODO: refactor swizzle spam
        // calculate radiance lighting
        float attenuation = 1.0 / dot(direction_to_light, direction_to_light); // distance squared
        vec3 radiance = light_color.rgb * light_color.w * attenuation;
        
        // cook-torrance brdf
        float NDF = DistributionGGX(perturbed_normal, H, roughness);        
        float G   = GeometrySmith(perturbed_normal, view_dir, direction_to_light, roughness);      
        vec3 F    = fresnelSchlick(max(dot(H, view_dir), 0.0), F0);  

        vec3 kS = F;
        vec3 kD = vec3(1.0) - kS;
        kD *= 1.0 - metallic;	  
        
        vec3 numerator    = NDF * G * F;
        float denominator = 4.0 * max(dot(perturbed_normal, view_dir), 0.0) * max(dot(perturbed_normal, direction_to_light), 0.0) + 0.0001; // add value to avoid div 0
        vec3 specular     = numerator / denominator;
            
        // add to outgoing radiance
        float NdotL = max(dot(perturbed_normal, direction_to_light), 0.0);                
        light_sum += (kD * material.albedo.rgb / PI + specular) * radiance * NdotL; 
    }
    // do texturing
    vec4 frag_color;
    // if (material.uses_texture) {
        // sample according to material_index, not always texture 0
        frag_color = texture(sampler2D(textures[pcs.albedo_texture_index], samplers[pcs.sampler_index]), tex_coords);
    // } else {
    //     frag_color = material.color;
    // }

    vec3 sun_dir = -lubo.sun_direction.xyz;
    float lit = ShadowCalculation(frag_pos_light_space, vec4(sun_dir, lubo.sun_direction.w));
    vec3 sun_light = lit * lubo.sun_lighting.xyz * lubo.sun_lighting.w;

    vec3 H_sun = normalize(view_dir + sun_dir);
    float NDF_sun = DistributionGGX(perturbed_normal, H_sun, roughness);
    float G_sun = GeometrySmith(perturbed_normal, view_dir, sun_dir, roughness);
    vec3 F_sun = fresnelSchlick(max(dot(H_sun, view_dir), 0.0), F0);

    vec3 kS_sun = F_sun;
    vec3 kD_sun = vec3(1.0) - kS_sun;
    kD_sun *= 1.0 - metallic;

    vec3 numerator_sun = NDF_sun * G_sun * F_sun;
    float denominator_sun = 4.0 * max(dot(perturbed_normal, view_dir), 0.0) * max(dot(perturbed_normal, sun_dir), 0.0) + 0.0001;
    vec3 specular_sun = numerator_sun / denominator_sun;

    float NdotL_sun = max(dot(perturbed_normal, sun_dir), 0.0);
    vec3 sun_radiance = lubo.sun_lighting.xyz * lubo.sun_lighting.w;
    vec3 sun_specular_contrib = specular_sun * sun_radiance * NdotL_sun * lit;

    vec3 color_out = (light_sum + ambient_light + sun_light) * frag_color.rgb;
    color_out += sun_specular_contrib;

    color_out = ACESFittedTonemap(color_out);
    f_color = vec4(color_out, frag_color.a);
}
