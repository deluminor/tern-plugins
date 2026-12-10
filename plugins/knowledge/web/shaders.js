(function (root) {
	"use strict";

	// Everything is in CSS pixels with y down; `u_pixel` is one device pixel
	// in CSS pixels, the width of every anti-aliased edge.
	const COMMON = `#version 300 es
precision highp float;
uniform vec2 u_viewport;
uniform float u_pixel;
uniform vec3 u_ink;
uniform vec3 u_background;
vec4 clip(vec2 point) {
	vec2 unit = point / u_viewport * 2.0 - 1.0;
	return vec4(unit.x, -unit.y, 0.0, 1.0);
}
`;

	const NODE_VERTEX = `${COMMON}
layout(location = 0) in vec2 a_corner;
layout(location = 1) in vec2 i_center;
layout(location = 2) in float i_radius;
layout(location = 3) in float i_alpha;
layout(location = 4) in float i_glow;
out vec2 v_local;
out float v_radius;
out float v_alpha;
out float v_glow;
void main() {
	float reach = i_glow > 0.01 ? max(i_radius * (2.4 + i_glow), i_radius + 4.0) : i_radius;
	v_local = a_corner * (reach + 2.0 * u_pixel);
	v_radius = i_radius;
	v_alpha = i_alpha;
	v_glow = i_glow;
	gl_Position = clip(i_center + v_local);
}
`;

	const NODE_FRAGMENT = `${COMMON}
in vec2 v_local;
in float v_radius;
in float v_alpha;
in float v_glow;
out vec4 color;
float cover(float radial, float radius) {
	return clamp((radius - radial) / u_pixel + 0.5, 0.0, 1.0);
}
void over(vec3 tint, float alpha) {
	color = vec4(tint * alpha, alpha) + color * (1.0 - alpha);
}
void main() {
	float radial = length(v_local);
	color = vec4(0.0);
	if (v_glow > 0.01) {
		float halo = v_radius * (2.4 + v_glow);
		float falloff = 1.0 - smoothstep(v_radius, halo, radial);
		over(u_ink, 0.16 * v_glow * falloff * falloff);
		over(u_ink, 0.85 * v_glow * cover(radial, v_radius + 3.2));
		over(u_background, v_glow * cover(radial, v_radius + 1.7));
	}
	over(u_ink, v_alpha * cover(radial, v_radius));
	if (v_radius > 4.0) {
		float shine = length(v_local - vec2(-0.3, -0.35) * v_radius);
		over(vec3(1.0), 0.2 * v_alpha * cover(shine, v_radius * 0.34));
	}
	if (color.a < 0.002) {
		discard;
	}
}
`;

	const EDGE_VERTEX = `${COMMON}
layout(location = 0) in vec2 a_corner;
layout(location = 1) in vec4 i_ends;
layout(location = 2) in float i_alpha;
layout(location = 3) in float i_width;
out float v_across;
out float v_alpha;
out float v_width;
void main() {
	vec2 from = i_ends.xy;
	vec2 delta = i_ends.zw - from;
	float span = max(length(delta), 0.0001);
	vec2 normal = vec2(-delta.y, delta.x) / span;
	float spread = i_width * 0.5 + u_pixel;
	v_across = a_corner.y * spread;
	v_alpha = i_alpha;
	v_width = i_width;
	gl_Position = clip(from + delta * a_corner.x + normal * v_across);
}
`;

	const EDGE_FRAGMENT = `${COMMON}
in float v_across;
in float v_alpha;
in float v_width;
out vec4 color;
void main() {
	float alpha = v_alpha * clamp((v_width * 0.5 - abs(v_across)) / u_pixel + 0.5, 0.0, 1.0);
	color = vec4(u_ink * alpha, alpha);
}
`;

	root.KG = root.KG || {};
	root.KG.shaders = { NODE_VERTEX, NODE_FRAGMENT, EDGE_VERTEX, EDGE_FRAGMENT };
})(globalThis);
