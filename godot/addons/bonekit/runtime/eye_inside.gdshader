shader_type canvas_item;
// What lies inside an eye while the character fades as one picture. Godot cannot clip children inside such a picture,
// so each shape is cut off at the eye by itself: `outline` holds how far a point lies outside the eye.
uniform float bend = 0.0;
uniform float half_width = 50.0;
uniform sampler2D outline : filter_linear, repeat_disable;
uniform vec4 box;       // of the texture: left, top, width and height, in the space of the eye
uniform vec4 place;     // brings a point of this shape there: grown by xy, moved by zw
varying float cover;
varying vec2 at;

void vertex() {
	cover = COLOR.a > 0.0 ? 1.0 : 0.0;
	VERTEX.y += bend * pow(VERTEX.x / half_width, 2.0);
	at = VERTEX * place.xy + place.zw;
}

void fragment() {
	float per_pixel = max(length(vec2(dFdx(cover), dFdy(cover))), 1e-6);
	float edge = clamp(1.0 - (1.0 - cover) / per_pixel, 0.0, 1.0) / max(cover, 1e-4);
	vec2 past = max(abs(at - box.xy - box.zw * 0.5) - box.zw * 0.5, 0.0);
	float outside = textureLod(outline, (at - box.xy) / box.zw, 0.0).r + length(past);
	float pixel = max(0.5 * (length(dFdx(at)) + length(dFdy(at))), 1e-6);
	COLOR.a *= edge * clamp(1.0 - outside / pixel, 0.0, 1.0);
}
