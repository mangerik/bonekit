shader_type canvas_item;
// Takes the finished eye (white, iris, lids) and shows it only within the eye shape, with one soft edge.
uniform sampler2D inside : hint_screen_texture, repeat_disable, filter_nearest;
varying float cover;

void vertex() {
	cover = COLOR.a > 0.0 ? 1.0 : 0.0;
}

void fragment() {
	float per_pixel = max(length(vec2(dFdx(cover), dFdy(cover))), 1e-6);
	vec4 c = textureLod(inside, SCREEN_UV, 0.0);
	c.rgb /= max(c.a, 0.0001);
	COLOR = vec4(c.rgb, COLOR.a / max(cover, 1e-4) * clamp(1.0 - (1.0 - cover) / per_pixel, 0.0, 1.0));
}
