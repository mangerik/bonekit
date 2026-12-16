shader_type canvas_item;
// Vertex alpha runs from 1 at a shape's edge to 0 at the end of its rim. Fading it over one screen pixel
// gives smooth edges at every zoom, without MSAA. `bend` arcs an eyelid: its sides move down when > 0.
uniform float bend = 0.0;
uniform float half_width = 50.0;
varying float cover;

void vertex() {
	cover = COLOR.a > 0.0 ? 1.0 : 0.0;     // COLOR already holds the node's modulate, so only zero or not zero counts
	VERTEX.y += bend * pow(VERTEX.x / half_width, 2.0);
}

void fragment() {
	float per_pixel = max(length(vec2(dFdx(cover), dFdy(cover))), 1e-6);
	// COLOR arrives as texture x vertex colour x modulate; swap the wide alpha ramp for a one-pixel one.
	COLOR.a *= clamp(1.0 - (1.0 - cover) / per_pixel, 0.0, 1.0) / max(cover, 1e-4);
}
