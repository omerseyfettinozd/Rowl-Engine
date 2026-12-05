#version 450
// SDL GPU (Vulkan): parça gölgelendiricisinde örneklenen dokular set 2'de.
layout(set = 2, binding = 0) uniform sampler2D tex;
layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec4 v_color;
layout(location = 0) out vec4 frag;
void main() { frag = texture(tex, v_uv) * v_color; }
