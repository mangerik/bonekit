// Bonekit characters in a web page. This file and bonekit.wasm beside it are all it needs.
//
//   import { Stage } from './bonekit.js';
//   const stage = await Stage.on(document.querySelector('canvas'));
//   const hero = await stage.add('kirana.bonekit');
//   hero.move(1, true);
//   hero.addEventListener('footstep', (e) => console.log(e.detail));
//
// Or without a script of your own, also inside a button or a link, see `View` at the end:
//
//   <script type="module" src="bonekit.js"></script>
//   <button><bonekit-view src="send.bonekit"></bonekit-view> Send</button>
//
// What a character does with its orders is written in docs/runtime-spec.md. The world is in px, y points down, and the
// floor is at 0. How to use it in a page: docs/guide.md.

const TICK = 1 / 60;
// In the order of bk_signal in lib.rs.
const SIGNALS = ['attack_started', 'hit_started', 'hit', 'hit_ended', 'attack_finished', 'hurt_finished', 'blocked',
	'stun_finished', 'defeat_finished', 'revived', 'clip_finished', 'landed', 'footstep', 'clip_mark', 'clip_completed', 'clip_cut'];
// What a file can answer by itself, in the order of EVENTS in crates/play/src/pose.rs.
const EVENTS = ['click', 'double_click', 'hold', 'seen'];
const COMMON = ['block', 'stun', 'hurt', 'defeated', 'get_up'];
// The numbers of bk_draw in lib.rs: so many at the beginning, and for each piece.
const HEAD = 5;
const PIECE = 11;
const POINT = 36;

// --- painting ----------------------------------------------------------------

// `by` and `view` bring a point into the world and onto the canvas. Bones move it first, and eyelids bend.
const PLACE = `#version 300 es
layout(std140) uniform Bones { vec4 bones[1024]; };
uniform mat3x2 by;
uniform vec2 arc;
uniform vec4 view;
layout(location = 0) in vec4 point;
layout(location = 1) in uvec4 bone;
layout(location = 2) in vec4 pull;
layout(location = 3) in float inside;
out vec2 uv;
out float solid;
void main() {
	float bow = (point.x - arc.y) / 48.0;
	vec3 p = vec3(point.x, point.y + arc.x * bow * bow, 1.0);
	vec2 q = vec2(0.0);
	for (int i = 0; i < 4; i++) {
		uint b = 2u * bone[i];
		q += pull[i] * vec2(dot(bones[b].xyz, p), dot(bones[b + 1u].xyz, p));
	}
	gl_Position = vec4((by * vec3(q, 1.0)) * view.xy + view.zw, 0.0, 1.0);
	uv = point.zw;
	solid = inside;
}`;
// `solid` falls from 1 to 0 over a wide rim. Only its first pixel on the screen is used, so edges are equally soft at
// every zoom. As godot/addons/bonekit/runtime/vector.gdshader does it.
const EDGE = `#version 300 es
precision highp float;
in vec2 uv;
in float solid;
uniform float seen;
out vec4 color;
float edge() {
	float each = max(length(vec2(dFdx(solid), dFdy(solid))), 1e-6);
	return seen * clamp(1.0 - (1.0 - solid) / each, 0.0, 1.0);
}`;
// Pictures of the page arrive with their colours multiplied by alpha already.
const FILL = `${EDGE}
uniform sampler2D colors;
uniform float ready;
void main() {
	vec4 c = textureLod(colors, uv, 0.0);
	color = vec4(c.rgb * mix(c.a, 1.0, ready), c.a) * edge();
}`;
const PICTURE = FILL.replace('textureLod(colors, uv, 0.0)', 'texture(colors, uv)');
// The eye was painted by itself, `away` from its place on the canvas.
const MASK = `${EDGE}
uniform sampler2D colors;
uniform ivec2 away;
void main() { color = texelFetch(colors, ivec2(gl_FragCoord.xy) + away, 0) * edge(); }`;

function program(gl, paint) {
	const made = gl.createProgram();
	for (const [type, text] of [[gl.VERTEX_SHADER, PLACE], [gl.FRAGMENT_SHADER, paint]]) {
		const shader = gl.createShader(type);
		gl.shaderSource(shader, text);
		gl.compileShader(shader);
		gl.attachShader(made, shader);
	}
	gl.linkProgram(made);
	if (!gl.getProgramParameter(made, gl.LINK_STATUS) && !gl.isContextLost()) throw new Error(`The graphics card refuses a shader: ${gl.getProgramInfoLog(made)}`);
	gl.uniformBlockBinding(made, gl.getUniformBlockIndex(made, 'Bones'), 0);
	const at = { made };
	for (const name of ['by', 'arc', 'view', 'seen', 'ready', 'away']) at[name] = gl.getUniformLocation(made, name);
	return at;
}

function texture(gl, filter, fill) {
	const made = gl.createTexture();
	gl.bindTexture(gl.TEXTURE_2D, made);
	for (const [name, value] of [['MIN_FILTER', filter], ['MAG_FILTER', filter === gl.NEAREST ? filter : gl.LINEAR], ['WRAP_S', gl.CLAMP_TO_EDGE], ['WRAP_T', gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, gl[`TEXTURE_${name}`], value);
	fill();
	return made;
}

// Everything on the graphics card. Made anew when the browser has taken the card away in between.
class Painter {
	constructor(canvas) {
		this.canvas = canvas;
		this.gl = canvas.getContext('webgl2', { alpha: true, antialias: false, depth: false, stencil: false, premultipliedAlpha: true });
		if (!this.gl) throw new Error('This browser has no WebGL 2.');
		this.restore();
	}

	restore() {
		const gl = this.gl;
		this.fill = program(gl, FILL);
		this.picture = program(gl, PICTURE);
		this.mask = program(gl, MASK);
		this.kinds = new Map();
		this.pictures = new Map();
		this.bones = new Map();
		this.eyes = [];
		// One square, for pictures. Its corners are its places and its places in the picture.
		this.square = gl.createVertexArray();
		gl.bindVertexArray(this.square);
		gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
		gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([0, 0, 0, 0, 1, 0, 1, 0, 0, 1, 0, 1, 1, 1, 1, 1]), gl.STATIC_DRAW);
		gl.enableVertexAttribArray(0);
		gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 16, 0);
		gl.vertexAttribI4ui(1, 0, 0, 0, 0);
		gl.vertexAttrib4f(2, 1, 0, 0, 0);
		gl.vertexAttrib1f(3, 1);
		this.still = this.pose(null, new Float32Array([1, 0, 0, 0, 0, 1, 0, 0]));
		gl.enable(gl.BLEND);
		gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
	}

	// The meshes and colours of a character file. They never change.
	kind(kind) {
		if (this.kinds.has(kind)) return this.kinds.get(kind);
		const gl = this.gl;
		const array = gl.createVertexArray();
		gl.bindVertexArray(array);
		gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
		gl.bufferData(gl.ARRAY_BUFFER, kind.bytes('bk_points'), gl.STATIC_DRAW);
		[0, 1, 2, 3].forEach((i) => gl.enableVertexAttribArray(i));
		gl.vertexAttribPointer(0, 4, gl.FLOAT, false, POINT, 0);
		gl.vertexAttribIPointer(1, 4, gl.UNSIGNED_SHORT, POINT, 16);
		gl.vertexAttribPointer(2, 4, gl.UNSIGNED_SHORT, true, POINT, 24);
		gl.vertexAttribPointer(3, 1, gl.FLOAT, false, POINT, 32);
		gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, gl.createBuffer());
		gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, kind.bytes('bk_corners'), gl.STATIC_DRAW);
		gl.bindVertexArray(null);
		const colors = texture(gl, gl.LINEAR, () => {
			gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, ...kind.atlas, 0, gl.RGBA, gl.UNSIGNED_BYTE, kind.bytes('bk_colors'));
		});
		const made = { array, colors };
		this.kinds.set(kind, made);
		return made;
	}

	// The bones of one character, in a buffer as large as the shader sees.
	pose(who, numbers) {
		const gl = this.gl;
		let buffer = this.bones.get(who);
		if (!buffer) {
			buffer = gl.createBuffer();
			this.bones.set(who, buffer);
			gl.bindBuffer(gl.UNIFORM_BUFFER, buffer);
			gl.bufferData(gl.UNIFORM_BUFFER, 16384, gl.DYNAMIC_DRAW);
		}
		gl.bindBuffer(gl.UNIFORM_BUFFER, buffer);
		gl.bufferSubData(gl.UNIFORM_BUFFER, 0, numbers);
		return buffer;
	}

	image(image) {
		if (this.pictures.has(image)) return this.pictures.get(image);
		const gl = this.gl;
		const made = texture(gl, gl.LINEAR_MIPMAP_LINEAR, () => {
			gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
			gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, image);
			gl.generateMipmap(gl.TEXTURE_2D);
		});
		this.pictures.set(image, made);
		return made;
	}

	forget(who) {
		this.gl.deleteBuffer(this.bones.get(who));
		this.bones.delete(who);
	}

	// A canvas of its own for eyes that are painted before they go through their masks.
	page(n) {
		const gl = this.gl;
		const [width, height] = [this.canvas.width, this.canvas.height];
		let page = this.eyes[n];
		if (page?.width !== width || page.height !== height) {
			gl.deleteTexture(page?.colors ?? null);
			const colors = texture(gl, gl.NEAREST, () => gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, width, height));
			const target = page?.target ?? gl.createFramebuffer();
			gl.bindFramebuffer(gl.FRAMEBUFFER, target);
			gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, colors, 0);
			page = this.eyes[n] = { colors, target, width, height };
		}
		return page;
	}

	use(which, view) {
		const gl = this.gl;
		if (this.used === which) return;
		this.used = which;
		gl.useProgram(which.made);
		gl.uniform4fv(which.view, view);
	}

	shape(who, at) {
		const gl = this.gl;
		const { drawn, kind } = who;
		const [first, count] = kind.shapes[drawn[at]];
		gl.uniform1f(this.used.seen, drawn[at + 2]);
		gl.uniformMatrix3x2fv(this.used.by, false, drawn, at + 3, 6);
		gl.uniform2fv(this.used.arc, drawn, at + 9, 2);
		gl.drawElements(gl.TRIANGLES, count, gl.UNSIGNED_INT, first * 4);
	}

	one(image, matrix) {
		const gl = this.gl;
		gl.bindTexture(gl.TEXTURE_2D, this.image(image));
		this.square4(matrix, 1);
	}

	square4(matrix, seen) {
		const gl = this.gl;
		gl.uniform1f(this.used.seen, seen);
		gl.uniformMatrix3x2fv(this.used.by, false, matrix);
		gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
	}

	// `view` is the world point in the middle and the pixels for one px of the world. Only for <bonekit-view> the picture is
	// a part of the canvas: `size`, with its lower left corner at `at`, which has to be even as in `lay`.
	paint({ back = [], cast, front = [], view: [x, y, zoom], at = [0, 0], size: [width, height] = [this.canvas.width, this.canvas.height] }) {
		const gl = this.gl;
		const view = [2 * zoom / width, -2 * zoom / height, -2 * zoom * x / width, 2 * zoom * y / height];
		this.used = null;
		for (const who of cast) {
			who.ready = this.kind(who.kind);
			who.bones = this.pose(who, who.drawn.subarray(HEAD + PIECE * who.pieces, HEAD + PIECE * who.pieces + 8 * who.drawn[1]));
		}
		const masks = this.lay(cast, view, width, height);
		if (masks.length) this.paintEyes(masks, view, width, height);
		gl.bindFramebuffer(gl.FRAMEBUFFER, null);
		gl.viewport(...at, width, height);
		gl.scissor(...at, width, height);
		gl.enable(gl.SCISSOR_TEST);
		gl.clearColor(0, 0, 0, 0);
		gl.clear(gl.COLOR_BUFFER_BIT);
		gl.disable(gl.SCISSOR_TEST);
		for (const m of masks) if (!m.gone) m.away = m.away.map((n, i) => n - at[i]);
		this.backdrop(back, view, x);
		for (const who of cast) this.character(who, view, masks, [...at, width, height]);
		this.backdrop(front, view, x);
	}

	// Finds a place for every eye that can be seen: rows on as few pages as they fit on.
	lay(cast, view, width, height) {
		const masks = [];
		let [page, left, bottom, row] = [0, 0, 0, 0];
		for (const who of cast) {
			const d = who.drawn;
			for (let i = 0, at = HEAD; i < who.pieces; i++, at += PIECE) {
				const layer = d[at + 1];
				if (!layer || layer % 2) continue;
				const [, , x0, y0, x1, y1] = who.kind.shapes[d[at]];
				const xs = [], ys = [];
				for (const [x, y] of [[x0, y0], [x1, y0], [x0, y1], [x1, y1]]) {
					xs.push(((d[at + 3] * x + d[at + 5] * y + d[at + 7]) * view[0] + view[2] + 1) * width / 2);
					ys.push(((d[at + 4] * x + d[at + 6] * y + d[at + 8]) * view[1] + view[3] + 1) * height / 2);
				}
				// Even places: the card compares pixels in pairs to find an edge, and the pairs have to stay the same.
				const from = (list) => Math.max(0, 2 * Math.floor(Math.min(...list) / 2) - 2);
				const to = (list, most) => Math.min(most, 2 * Math.ceil(Math.max(...list) / 2) + 2);
				const [x, y, w, h] = [from(xs), from(ys), to(xs, width) - from(xs), to(ys, height) - from(ys)];
				if (w <= 0 || h <= 0) { masks.push({ who, at, gone: true }); continue; }
				if (left + w > width) [left, bottom, row] = [0, bottom + row, 0];
				if (bottom + h > height) [page, left, bottom, row] = [page + 1, 0, 0, 0];
				masks.push({ who, at, layer, page, x, y, w, h, away: [left - x, bottom - y] });
				left += w + w % 2;
				row = Math.max(row, h + h % 2);
			}
		}
		return masks;
	}

	paintEyes(masks, view, width, height) {
		const gl = this.gl;
		let page = -1;
		for (const m of masks) {
			if (m.gone) continue;
			if (m.page !== page) {
				page = m.page;
				const { target } = this.page(page);
				gl.bindFramebuffer(gl.FRAMEBUFFER, target);
				gl.disable(gl.SCISSOR_TEST);
				gl.clearColor(0, 0, 0, 0);
				gl.clear(gl.COLOR_BUFFER_BIT);
				gl.enable(gl.SCISSOR_TEST);
			}
			gl.viewport(m.away[0], m.away[1], width, height);
			gl.scissor(m.x + m.away[0], m.y + m.away[1], m.w, m.h);
			this.wear(m.who, view);
			for (let i = 0, at = HEAD; i < m.who.pieces; i++, at += PIECE) if (m.who.drawn[at + 1] === m.layer - 1) this.shape(m.who, at);
		}
		gl.disable(gl.SCISSOR_TEST);
	}

	wear(who, view) {
		const gl = this.gl;
		this.use(this.fill, view);
		gl.uniform1f(this.fill.ready, 0);
		gl.bindVertexArray(who.ready.array);
		gl.bindBufferBase(gl.UNIFORM_BUFFER, 0, who.bones);
		gl.bindTexture(gl.TEXTURE_2D, who.ready.colors);
	}

	character(who, view, masks, place) {
		const gl = this.gl;
		this.wear(who, view);
		for (let i = 0, at = HEAD, end, back; ; i++, at += PIECE) {
			if (i === end) {
				back();
				this.wear(who, view);
			}
			if (i === who.pieces) break;
			const layer = who.drawn[at + 1];
			if (layer === 0) this.shape(who, at);
			if (layer === -1) {
				[end, back] = [i + 1 + who.drawn[at], this.whole(who.drawn, at, view, place)];
				// The first time its canvas was made just now, with another texture in hand.
				gl.bindTexture(gl.TEXTURE_2D, who.ready.colors);
			}
			if (layer === 0 || layer % 2) continue;
			const mask = masks.find((m) => m.who === who && m.at === at);
			if (mask.gone) continue;
			this.use(this.mask, view);
			gl.bindTexture(gl.TEXTURE_2D, this.eyes[mask.page].colors);
			gl.uniform2iv(this.mask.away, mask.away);
			this.shape(who, at);
			this.wear(who, view);
		}
		const puffs = who.drawn[2];
		if (!puffs || !who.kind.dust) return;
		this.flat(view);
		const { image, width, height } = who.kind.dust;
		for (let i = 0, at = HEAD + PIECE * who.pieces + 8 * who.drawn[1]; i < puffs; i++, at += 3) {
			const [x, y, scale] = who.drawn.subarray(at, at + 3);
			const [w, h] = [width * scale, height * scale];
			this.one(image, [w, 0, 0, h, x - w / 2, y - h / 2]);
		}
	}

	// What fades as one picture is painted on a canvas of its own from here on, at the same place as on the real one and
	// only inside its box. Gives what lays it down.
	whole(d, at, view, [left, bottom, width, height]) {
		const gl = this.gl;
		const { target, colors } = this.page('whole');
		gl.bindFramebuffer(gl.FRAMEBUFFER, target);
		const span = (from, by, scale, shift, start, most) => {
			const ends = [from, from + by].map((n) => ((n * scale + shift + 1) * most) / 2);
			const low = Math.max(0, Math.floor(Math.min(...ends)));
			return [start + low, Math.max(0, Math.min(most, Math.ceil(Math.max(...ends))) - low)];
		};
		const [x, w] = span(d[at + 7], d[at + 3], view[0], view[2], left, width);
		const [y, h] = span(d[at + 8], d[at + 6], view[1], view[3], bottom, height);
		gl.enable(gl.SCISSOR_TEST);
		gl.scissor(x, y, w, h);
		gl.clear(gl.COLOR_BUFFER_BIT);
		return () => {
			gl.bindFramebuffer(gl.FRAMEBUFFER, null);
			gl.disable(gl.SCISSOR_TEST);
			this.flat(view, this.mask);
			gl.bindTexture(gl.TEXTURE_2D, colors);
			gl.uniform2i(this.mask.away, 0, 0);
			this.square4(d.subarray(at + 3, at + 9), d[at + 2]);
		};
	}

	flat(view, which = this.picture) {
		const gl = this.gl;
		this.use(which, view);
		gl.uniform1f(which.ready, 1);
		gl.uniform2f(which.arc, 0, 0);
		gl.bindVertexArray(this.square);
		gl.bindBufferBase(gl.UNIFORM_BUFFER, 0, this.still);
	}

	backdrop(list, view, middle) {
		if (!list.length) return;
		this.flat(view);
		const half = 1 / view[0];
		for (const p of list) {
			const { width, height, image } = p.picture;
			const [c, s] = [Math.cos(p.angle), Math.sin(p.angle)];
			const [px, py] = p.pivot;
			// With `depth` 1 it stands in the world, with 0 it goes along with the view.
			let x = p.x + middle * (1 - p.depth);
			if (p.every) x += p.every * Math.ceil((middle - half - x - width) / p.every);
			const [wide, shift] = p.flip ? [-width, width] : [width, 0];
			do {
				this.one(image, [c * wide, s * wide, -s * height, c * height, x - c * (px - shift) + s * py, p.y - s * (px - shift) - c * py]);
				x += p.every;
			} while (p.every && x < middle + half);
		}
	}
}

// --- the runtime -------------------------------------------------------------

const WASM = new URL('bonekit.wasm', import.meta.url);
let module;

// The program in bonekit.wasm: once for all stages of a page.
function runtime(url) {
	module ??= (async () => {
		const answer = await fetch(url);
		if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
		// Some servers do not know the type of the file, and then the browser refuses to read it on the way.
		const typed = answer.headers.get('content-type')?.startsWith('application/wasm');
		const { instance } = typed ? await WebAssembly.instantiateStreaming(answer) : await WebAssembly.instantiate(await answer.arrayBuffer());
		return instance.exports;
	})();
	module.catch(() => { module = undefined; });
	return module;
}

const floats = (wasm, at, count, Type = Float32Array) => new Type(wasm.memory.buffer, at, count);
const given = (wasm, at) => new Uint8Array(wasm.memory.buffer, at, wasm.bk_length());
const text = (wasm, at) => new TextDecoder().decode(given(wasm, at));

// Turns an SVG text or a file into a picture that a graphics card takes, `sharp` pixels for each of its own.
async function picture(url, sharp) {
	const image = new Image();
	image.crossOrigin = 'anonymous';
	image.src = url;
	await image.decode();
	const [width, height] = [image.naturalWidth, image.naturalHeight];
	const most = Math.min(sharp, 4096 / width, 4096 / height);
	const paper = document.createElement('canvas');
	paper.width = Math.max(1, Math.round(width * most));
	paper.height = Math.max(1, Math.round(height * most));
	paper.getContext('2d').drawImage(image, 0, 0, paper.width, paper.height);
	return { image: paper, width, height };
}

// A character file. Read once for all stages of a page, also those that are closed and opened again.
const kinds = new Map();
class Kind {
	static async read(wasm, url) {
		const answer = await fetch(url);
		if (!answer.ok) throw new Error(`${url}: ${answer.status}`);
		const bytes = new Uint8Array(await answer.arrayBuffer());
		const room = wasm.bk_room(bytes.length);
		new Uint8Array(wasm.memory.buffer, room, bytes.length).set(bytes);
		const at = wasm.bk_read(room, bytes.length);
		if (!at) throw new Error(`${url} ${text(wasm, wasm.bk_text())}`);
		const kind = new Kind();
		Object.assign(kind, JSON.parse(text(wasm, wasm.bk_describe(at))), { wasm, at });
		if (kind.dust) kind.dust = await picture(`data:image/svg+xml,${encodeURIComponent(kind.dust)}`, 4);
		return kind;
	}

	bytes(what) { return given(this.wasm, this.wasm[what](this.at)); }

	/** Left, top, right and bottom of what a clip draws, or behind the clips a state, at so many moments of it, without the shadow. In the drawing. */
	reach(clip, moments) { return [...new Float32Array(given(this.wasm, this.wasm.bk_reach(this.at, clip, moments)).slice().buffer)]; }
}

// Asks for a character file once for each address.
function kindAt(wasm, url) {
	const key = new URL(url, document.baseURI).href;
	if (!kinds.has(key)) {
		const reading = Kind.read(wasm, key);
		kinds.set(key, reading);
		reading.catch(() => kinds.delete(key));
	}
	return kinds.get(key);
}

/** One character on a stage. Made by `stage.add()`. Its orders and signals are those of docs/runtime-spec.md. */
export class Character extends EventTarget {
	#wasm; #at; #targets = new Map(); #size; #speeds; #wake; #to = null;
	/** How many ticks it has looked the same, and will until something happens. @private */
	rested = 0;

	/** @private */
	constructor(stage, kind, { x = 0, y = 0, size = kind.size, facing = 1, seed = Math.random() * 2 ** 32 } = {}, wake = () => {}) {
		super();
		this.#wake = wake;
		this.stage = stage;
		this.kind = kind;
		this.#wasm = kind.wasm;
		this.#at = this.#wasm.bk_cast(kind.at, x, y, seed >>> 0);
		this.#size = kind.size;
		if (size !== kind.size) this.size = size;
		if (facing < 0) this.faceTowards(-1);
		this.draw(1);
	}

	get name() { return this.kind.name; }
	/** Stands where it was placed and only plays clips: the orders of a game do nothing. */
	get mascot() { return this.kind.mascot; }

	/** Keeps moving: `direction` from -1, left, to 1, right. 0 stops. */
	move(direction, run = false) { this.#wasm.bk_move(this.#at, direction, run); }
	jump() { this.#wasm.bk_jump(this.#at); }
	/** Strikes, or asks for the next strike of the chain. False if it cannot now. `again` starts anew. */
	attack(again = false) { return !!this.#wasm.bk_attack(this.#at, again); }
	block(on = true) { this.#wasm.bk_block(this.#at, on); }
	stun(seconds = 1) { this.#wasm.bk_stun(this.#at, seconds); }
	/** Recoils, pushed by `x` and `y` px per second. False if it does not hurt. */
	hurt(x = 0, y = 0) { return !!this.#wasm.bk_hurt(this.#at, x, y); }
	defeat() { this.#wasm.bk_defeat(this.#at); }
	revive() { this.#wasm.bk_revive(this.#at); }
	/** Plays one of `ownClips`, and then stands idle again. False if it cannot now. */
	play(clip) {
		const at = this.kind.clips.findIndex((c) => c.name === clip);
		const yes = at >= 0 && !!this.#wasm.bk_play(this.#at, at);
		if (yes) this.#wake();
		return yes;
	}
	/** Plays what the file answers to `click`, `double_click`, `hold` or `seen`, the next clip each time. False if it has no answer now. */
	react(event) {
		const at = EVENTS.indexOf(event);
		const yes = at >= 0 && !!this.#wasm.bk_react(this.#at, at);
		if (yes) this.#wake();
		return yes;
	}
	/** Switches one of the file's lasting states on or off, such as `listening`. False if the file has none of this name. */
	set(state, on = true) {
		const at = this.kind.states.indexOf(state);
		if (at >= 0 && this.#wasm.bk_set(this.#at, at, !!on)) this.#wake();
		return at >= 0;
	}
	/** Gives a value of the file, such as `volume`, its number from 0 to 1. False if the file has none of this name. */
	setValue(value, number) {
		const at = this.#value(value);
		if (at >= 0 && this.#wasm.bk_give(this.#at, at, number)) this.#wake();
		return at >= 0;
	}
	/** The number that a value was given last. */
	getValue(value) {
		const at = this.#value(value);
		return at < 0 ? 0 : this.#wasm.bk_number(this.#at, at);
	}
	#value(name) { return this.kind.values.findIndex((v) => v.name === name); }
	/** Its eyes and its head, and whatever `[follow]` of its file names, go after a point of the world until `lookAhead()`. False if nothing of it can follow. */
	lookAt(x, y) {
		const yes = !!this.#wasm.bk_look(this.#at, x, y);
		if (yes && (x !== this.#to?.[0] || y !== this.#to[1])) { this.#to = [x, y]; this.#wake(); }
		return yes;
	}
	lookAhead() { if (this.#to) { this.#to = null; this.#wasm.bk_look_ahead(this.#at); this.#wake(); } }
	/** Holds it still for a moment, to give a hit its weight. */
	hitStop(seconds = 0.07) { this.#wasm.bk_hit_stop(this.#at, seconds); this.#wake(); }
	faceTowards(direction) { this.#wasm.bk_face(this.#at, direction); this.#wake(); }
	/** Something whose middle is at `x` lies in the hit area. `target` comes back with the signal `hit`. */
	touch(target, x) {
		if (!this.#targets.has(target)) this.#targets.set(target, this.#targets.size);
		this.#wasm.bk_touched(this.#at, this.#targets.get(target), x);
	}
	place(x, y = 0) { this.#wasm.bk_place(this.#at, x, y); this.#wake(); }

	#state() { return floats(this.#wasm, this.#wasm.bk_state(this.#at), 14, Float64Array); }
	get x() { return this.#state()[0]; }
	get y() { return this.#state()[1]; }
	/** In px per second. */
	get speed() { const [, , x, y] = this.#state(); return { x, y }; }
	get onFloor() { return this.#state()[4] === 1; }
	/** 1 right, -1 left. */
	get facing() { return this.#state()[5]; }
	get canAct() { return this.#state()[6] === 1; }
	/** Which strike of the chain is running, 0 for none. */
	get strike() { return this.#state()[7]; }
	get down() { return this.#state()[8] === 1; }
	get state() { return text(this.#wasm, this.#wasm.bk_state_name(this.#at)); }
	/** Where an attack hits right now, in the world, or null. */
	get hitArea() {
		const [x, y, , , , , , , , on, left, top, width, height] = this.#state();
		return on ? { x: x + left, y: y + top, width, height } : null;
	}
	/** The clips that only this character has. */
	get ownClips() { return this.kind.clips.filter((c) => c.once && !c.strikes && !COMMON.includes(c.name)).map((c) => c.name); }
	/** Of the drawing in the world. Speeds follow it. */
	get size() { return this.#size; }
	set size(size) { this.#size = size; this.#wasm.bk_size(this.#at, size); this.#wake(); }
	/** Where it was painted last, between two ticks: for a camera. Set by the stage. */
	shown = { x: 0, y: 0 };
	/** Where its first eye was painted last, in the world. Null without a face. */
	get eye() {
		const d = this.drawn;
		for (let i = 0, at = HEAD; i < this.pieces; i++, at += PIECE) {
			if (d[at + 1] !== 2) continue;
			const [, , x0, y0, x1, y1] = this.kind.shapes[d[at]];
			const [x, y] = [(x0 + x1) / 2, (y0 + y1) / 2];
			return { x: d[at + 3] * x + d[at + 5] * y + d[at + 7], y: d[at + 4] * x + d[at + 6] * y + d[at + 8] };
		}
		return null;
	}

	remove() { this.stage.remove(this); }

	/** @private */
	calm(on) { this.#wasm.bk_calm(this.#at, on); }

	/** @private */
	tick(world) {
		if (this.#wasm.bk_tick(this.#at, TICK)) {
			const [x, y, vx, vy, floor] = this.#state();
			const to = world(this, { x, y, vx, vy, floor: floor === 1 }, TICK);
			this.#wasm.bk_arrive(this.#at, to.x, to.y, to.vx, to.vy, to.floor);
		}
		for (let signal; (signal = this.#wasm.bk_signal(this.#at)) >= 0;) {
			const [name, what] = [SIGNALS[signal % 65536], Math.floor(signal / 65536)];
			const clip = this.kind.clips[what % 65536];
			const detail = {
				hit: () => [...this.#targets.keys()][what], footstep: () => this.kind.legs[what],
				clip_finished: () => clip.name, clip_completed: () => clip.name, clip_cut: () => clip.name,
				clip_mark: () => ({ mark: clip.marks[Math.floor(what / 65536)], clip: clip.name }),
			}[name]?.();
			this.dispatchEvent(new CustomEvent(name, { detail }));
			if (!this.#at) return;
		}
		this.#wasm.bk_pose(this.#at);
		this.rested = this.#wasm.bk_rests(this.#at) ? this.rested + 1 : 0;
	}

	/** @private */
	draw(t) { this.#keep(this.#wasm.bk_draw(this.#at, t)); }
	/** A clip by itself at a moment, standing at 0 0, for `stage.show()`. @private */
	still(clip, time) { this.#keep(this.#wasm.bk_still(this.#at, clip, time)); }
	#keep(at) {
		const [pieces, bones, puffs, x, y] = floats(this.#wasm, at, HEAD);
		this.pieces = pieces;
		this.shown = { x, y };
		this.drawn = floats(this.#wasm, at, HEAD + PIECE * pieces + 8 * bones + 3 * puffs).slice();
	}

	/** @private */
	leave() { this.#wasm.bk_leave(this.#at); this.#at = 0; }
}

// --- the stage ---------------------------------------------------------------

/** What stands on the floor stays there, and what falls on it stops. */
function flatFloor(stage) {
	return (who, { x, y, vx, vy }, dt) => {
		const to = { x: x + vx * dt, y: y + vy * dt, vx, vy, floor: false };
		return to.y >= stage.floor ? { ...to, y: stage.floor, vy: 0, floor: true } : to;
	};
}

/** A canvas with characters on it. */
export class Stage {
	#painter; #wasm; #pictures = new Map(); #waiting = 0; #last = 0; #left = 0; #seen = true; #shut = []; #calm = matchMedia('(prefers-reduced-motion: reduce)'); #wish = null;

	/** The characters, from back to front. */
	cast = [];
	/** What the view looks at: the point of the world in the middle, and CSS pixels for one px of the world. */
	view = { x: 0, y: -200, zoom: 1 };
	/** Height of the floor. For walls and platforms give `world` a function of your own. */
	floor = 0;
	world = flatFloor(this);
	/** Called before every tick of 1/60 second: the place for the rules of a game. */
	ontick = null;
	/** Called before every picture, with the seconds since the one before: the place for the camera, see `shown`. */
	onframe = null;
	back = [];
	front = [];
	paused = false;

	/**
	 * @param {HTMLCanvasElement} canvas Its size on the page counts; its pixels follow.
	 * @param {{wasm?: string | URL, pixels?: number}} options `pixels` is the most that one CSS pixel gets in each direction.
	 */
	static async on(canvas, { wasm = WASM, pixels = 2 } = {}) {
		const stage = new Stage();
		stage.#painter = new Painter(canvas);
		stage.#wasm = await runtime(wasm);
		stage.canvas = canvas;
		const listen = (target, name, what) => {
			target.addEventListener(name, what);
			stage.#shut.push(() => target.removeEventListener(name, what));
		};
		// The browser may take the graphics card away at any time, often on phones. It gives it back empty.
		listen(canvas, 'webglcontextlost', (e) => { e.preventDefault(); stage.#halt(); });
		listen(canvas, 'webglcontextrestored', () => { stage.#painter.restore(); stage.#go(); });
		listen(stage.#calm, 'change', () => stage.#settle());
		const fit = () => {
			const scale = Math.min(pixels, devicePixelRatio);
			const [width, height] = [canvas.clientWidth, canvas.clientHeight].map((n) => Math.max(1, Math.round(n * scale)));
			if (canvas.width === width && canvas.height === height) return;
			[canvas.width, canvas.height] = [width, height];
			if (stage.#waiting) stage.paint();
		};
		const size = new ResizeObserver(fit);
		const sight = new IntersectionObserver((all) => { stage.#seen = all.at(-1).isIntersecting; stage.#seen ? stage.#go() : stage.#halt(); });
		size.observe(canvas);
		sight.observe(canvas);
		stage.#shut.push(() => size.disconnect(), () => sight.disconnect());
		fit();
		stage.#go();
		return stage;
	}

	/** Loads a character file, once for each address, and puts a character on the stage. */
	async add(url, options) {
		const who = new Character(this, await kindAt(this.#wasm, url), options);
		who.calm(this.reducedMotion);
		this.cast.push(who);
		return who;
	}

	remove(who) {
		if (!this.cast.includes(who)) return;
		this.cast.splice(this.cast.indexOf(who), 1);
		this.#painter.forget(who);
		who.leave();
	}

	/**
	 * A picture behind the characters, or in front of them, such as a landscape in an SVG file. Its fields may change.
	 * `depth` is 1 for what stands in the world and 0 for what goes along with the view, `every` repeats it every so many px,
	 * `pivot` is the point of the picture that lies at `x` and `y`, `flip` mirrors it, `sharp` is how many pixels one of its
	 * own gets. `angle`, in radians, turns it around its pivot.
	 */
	async addPicture(url, { x = 0, y = 0, depth = 1, every = 0, pivot = [0, 0], flip = false, front = false, sharp = 1 } = {}) {
		const key = `${sharp} ${new URL(url, document.baseURI)}`;
		if (!this.#pictures.has(key)) {
			const reading = picture(url, sharp);
			this.#pictures.set(key, reading);
			reading.catch(() => this.#pictures.delete(key));
		}
		const made = { picture: await this.#pictures.get(key), x, y, depth, every, pivot, flip, angle: 0 };
		(front ? this.front : this.back).push(made);
		return made;
	}

	/** Follows the setting of the system, unless a page sets it to true or false. null follows it again. */
	get reducedMotion() { return this.#wish ?? this.#calm.matches; }
	set reducedMotion(wish) { this.#wish = wish; this.#settle(); }
	#settle() { for (const who of this.cast) who.calm(this.reducedMotion); }

	/** One tick of 1/60 second. The stage does it by itself; only for pages that paint without it. */
	tick() {
		this.ontick?.(TICK);
		for (const who of [...this.cast]) if (this.cast.includes(who)) who.tick(this.world);
	}

	/** Paints, `t` of the way from the tick before to the last one. */
	paint(t = 1) {
		for (const who of this.cast) who.draw(t);
		this.show();
	}

	/** Paints what the characters hold, without asking them anew. @private */
	show() {
		const { x, y, zoom } = this.view;
		const scale = this.canvas.width / (this.canvas.clientWidth || this.canvas.width);
		this.#painter.paint({ back: this.back, cast: this.cast, front: this.front, view: [x, y, zoom * scale] });
	}

	#go() {
		if (this.#waiting || !this.#seen || !this.#painter || this.#painter.gl.isContextLost()) return;
		this.#last = 0;
		this.#waiting = requestAnimationFrame(this.#frame);
	}
	#halt() { cancelAnimationFrame(this.#waiting); this.#waiting = 0; }

	#frame = (now) => {
		this.#waiting = requestAnimationFrame(this.#frame);
		// After a pause it goes on where it was, instead of making up for the time.
		const dt = Math.min((now - (this.#last || now)) / 1000, 0.1);
		this.#last = now;
		if (this.paused) return;
		this.#left += dt;
		for (; this.#left >= TICK; this.#left -= TICK) this.tick();
		for (const who of this.cast) who.draw(this.#left / TICK);
		this.onframe?.(dt);
		this.show();
	};

	/** Stops, and takes everybody off the stage. */
	close() {
		this.#halt();
		this.#shut.forEach((shut) => shut());
		while (this.cast.length) this.remove(this.cast[0]);
		this.#painter = null;
	}
}

// --- one line of HTML --------------------------------------------------------

const HOSTS = 'a[href], button, summary, [tabindex], [contenteditable]';
const OFF = ':disabled, [aria-disabled="true"], [aria-disabled="true"] *';
const ON = ':checked, [aria-checked="true"], [aria-pressed="true"]';
const NEWS = ['clip_mark', 'clip_completed', 'clip_cut'];
// A long press: so many milliseconds, without moving more than so many pixels.
const LONG = 500;
const STILL = 10;
const TOLD = ['disabled', 'aria-disabled', 'checked', 'aria-checked', 'aria-pressed', 'aria-busy', 'value', 'min', 'max'];
// The value that the way of the drawing through the window gives.
const SCROLL = 'scroll';
const GROUND = flatFloor({ floor: 0 });
const LOOK = `:host { display: inline-block; position: relative; vertical-align: middle; contain: layout; }
:host([hidden]) { display: none; }
div { width: 2em; }
canvas, i { position: absolute; pointer-events: none; }
i { left: 0; top: 0; }
i + i { left: 100px; }
i + i + i { left: 0; top: 100px; }`;

/**
 * `<bonekit-view src="send.bonekit">`: one character that fits itself into its element and answers whoever uses the
 * button or link around it, or the element itself if there is none. What they do is hover, press, release, focus and
 * click. Each plays the clip of that name, or the one that an attribute of that name says: `click="wave"`.
 * The lasting states hover, press, focus, on, busy and disabled of its file follow the button as well, for as long as they
 * are true, and `set()` switches every other one. New, and may still change.
 *
 * What `[on]` of its file says about click, double_click, hold and seen is answered without an attribute. The element sends
 * `clip_completed`, `clip_cut` and `clip_mark` for the clips that play. New as well.
 *
 * A file with `[follow]` looks at the mouse or the pen wherever it is on the page, and at a finger while it touches.
 * `follow="off"` leaves that to `lookAt()`. New as well.
 *
 * `for="volume"` names a real `<input type="range">` or `<progress>` of the page, whose number the first `[value.name]` of the file
 * follows. Without one the attribute `value="0.4"` or `setValue()` gives it. A `[value.scroll]` goes with the scrolling by itself.
 * What follows a `<progress>` also answers the mouse on itself, as nobody clicks the bar. New as well.
 *
 * It only listens. The button stays a button of the page, with or without a picture in it. Only the click right after a long
 * press that the file has answered does not reach the page.
 */
class View extends (globalThis.HTMLElement ?? Object) {
	static observedAttributes = ['src', 'label', 'follow', 'value', 'for'];

	// One graphics card for all of them, because a browser gives a page only about 16. Each picture is painted on a canvas
	// that nobody sees, and copied into the canvas of its element.
	static #painter; static #sheet; static #seen = new Set(); static #waiting = 0; static #last = 0; static #left = 0; static #calm; static #sizes; static #sight;
	static #all = new Set(); static #roots = new WeakSet(); static #changes;
	// Those that follow the pointer, where it is in the window, when it moved last, and what waits until one has seen enough of it.
	static #heeding = new Set(); static #pointer = null; static #moved = 0; static #bored = 0; static #ends;

	// Those that go with the scrolling, and what listens to it.
	static #rolling = new Set(); static #wheel;

	#canvas; #paper; #style; #who = null; #src; #asked; #box; #fitted; #ears;
	// What it answers for, whether that is out of use, and whether a mouse is over it and something holds it down.
	#real; #places = []; #off = true; #over = false; #down = false;
	// The states that the page has set, also before the file is there.
	#wishes = new Set();
	// The numbers that the page has given, null for the first value of the file, what its slider said last, and the box that it scrolls in.
	#numbers = new Map(); #slid; #scroller;
	// Whether it was answered that this came into view, and the file that did so once.
	#met = false; #greeted;
	// Something moves, or has to be painted anew.
	#awake = false;
	// The point of the window that the page has chosen, and three corners that tell where the element is, however it is turned.
	#point = null; #corners;

	constructor() {
		super();
		const root = this.attachShadow({ mode: 'open' });
		// Not a <style>, which the Content-Security-Policy of a page may refuse.
		root.adoptedStyleSheets = [this.#style = new CSSStyleSheet()];
		this.#style.replaceSync(`${LOOK} :host { aspect-ratio: 1; }`);
		this.#canvas = document.createElement('canvas');
		this.#canvas.setAttribute('aria-hidden', 'true');
		this.#canvas.width = this.#canvas.height = 0;
		this.#paper = this.#canvas.getContext('2d');
		// The block gives it a width when the page gives none.
		this.#corners = [1, 2, 3].map(() => document.createElement('i'));
		root.append(document.createElement('div'), ...this.#corners, this.#canvas);
	}

	/** Null until its file is there, see the event `load`. */
	get character() { return this.#who; }
	/** Plays a clip by name. False if it cannot now, or has none of this name. */
	play(clip) { return this.#who?.play(clip) ?? false; }
	/** Plays what the file answers to `click`, `double_click`, `hold` or `seen`: another way for whoever cannot press long. */
	react(event) { return this.#who?.react(event) ?? false; }
	/**
	 * Switches a lasting state of the file on or off, until the next call. It may come before the file is there. What the button
	 * says by itself, such as hover, stays on also when it is set to false here. False if there is none of this name yet.
	 */
	set(state, on = true) {
		this.#wishes[on ? 'add' : 'delete'](state);
		this.#feel();
		return this.#who?.kind.states.includes(state) ?? false;
	}

	/**
	 * Gives a value of the file its number from 0 to 1. It may come before the file is there. After `setValue('scroll', 0.5)` the
	 * scrolling counts no more. False if there is none of this name yet.
	 */
	setValue(value, number) {
		if (Number.isNaN(+number)) return !!this.#who?.setValue(value, NaN);
		// The one that was given last counts.
		this.#numbers.delete(value);
		this.#numbers.set(value, +number);
		this.#heed();
		return this.#give();
	}
	/** The number that a value was given last. */
	getValue(value) { return this.#who?.getValue(value) ?? this.#numbers.get(value) ?? 0; }

	#give() {
		let known = false;
		for (const [value, number] of this.#numbers) known = !!this.#who?.setValue(value ?? this.#who.kind.values.find((v) => v.name !== SCROLL)?.name, number);
		return known;
	}

	/**
	 * Looks at a point of the window, such as `clientX` and `clientY` of an event, and no more at the pointer, until
	 * `lookAhead()`. It may come before the file is there.
	 */
	lookAt(x, y) { this.#point = { x, y }; this.#wake(); }
	/** Ends `lookAt()`: with `[follow]` in its file it looks at the pointer again, and otherwise ahead. */
	lookAhead() { this.#point = null; this.#wake(); }

	connectedCallback() {
		this.#join();
		View.#all.add(this);
		View.#follow(this.getRootNode());
		this.#feel();
		if (this.#who) this.#watch();
		this.#heed();
		if (!this.#who || this.#src !== this.getAttribute('src')) this.#load();
	}

	// Finds what it answers for: what `for` names, or the button around it.
	#join() {
		this.#ears?.abort();
		// The label of a checkbox is as good as the checkbox, which often cannot be seen.
		const near = this.closest(`${HOSTS}, label`);
		const far = this.hasAttribute('for') && this.getRootNode().getElementById?.(this.getAttribute('for'));
		const host = far || ((near?.localName === 'label' && !['checkbox', 'radio'].includes(near.control?.type) ? this.closest(HOSTS) : near) ?? this);
		if (host === this && !this.hasAttribute('label') && !this.hasAttribute('aria-label') && !this.closest('[aria-hidden="true"]')) console.warn('<bonekit-view> outside a button or link needs a label="..." for people who cannot see it, or label="" if it only decorates.', this);
		this.#listen(host);
	}

	disconnectedCallback() {
		this.#ears.abort();
		this.#ears = null;
		View.#all.delete(this);
		this.#heed();
		// Whether a mouse is over it where it comes next is asked anew.
		this.#off = true;
		this.#down = false;
		if (View.#painter) {
			View.#sizes.unobserve(this);
			View.#sight.unobserve(this);
			View.#seen.delete(this);
			View.#go();
		}
		// Whoever moves it puts it back at once, and then it goes on where it was.
		queueMicrotask(() => { if (!this.isConnected) this.#leave(); });
	}

	attributeChangedCallback(name, old, now) {
		if (name === 'src') {
			if (this.#ears && old !== now) this.#load();
		} else if (name === 'follow') {
			this.#wake();
		} else if (name === 'value') {
			if (now !== null) this.setValue(null, now);
		} else if (name === 'for') {
			if (this.#ears) { this.#join(); this.#feel(); }
		} else if (now) {
			this.setAttribute('role', 'img');
			this.setAttribute('aria-label', now);
		} else if (old) {
			this.removeAttribute('role');
			this.removeAttribute('aria-label');
		}
	}

	#listen(host) {
		this.#ears = new AbortController();
		const { signal } = this.#ears;
		const real = this.#real = host.localName === 'label' ? host.control : host;
		// Nobody clicks a progress bar, so the drawing that follows one is meant as well. One that lies beside a button is not
		// the button, and must not say that it was clicked.
		const places = this.#places = real?.localName === 'progress' ? [real, this] : [host];
		const hear = (...targets) => (name, what) => { for (const target of targets) target.addEventListener(name, what, { signal, passive: true }); };
		const [on, onReal] = [hear(...places), hear(real)];
		const answer = (what) => {
			if (real.matches(OFF)) return;
			const clip = this.getAttribute(what);
			if (clip !== null || !this.react(what)) this.play(clip ?? what);
		};
		// A long press that the file answers is no click any more. Only a finger or a mouse that lets go is meant, and a page
		// that does not show where the event comes from is asked again at the host.
		let [holding, held, from] = [0, false, null];
		const swallow = (e) => {
			if (!held || !e.isTrusted || !e.detail || !e.composedPath().some((at) => places.includes(at))) return;
			e.preventDefault();
			e.stopImmediatePropagation();
		};
		for (const target of [window, ...places]) for (const name of ['click', 'dblclick']) target.addEventListener(name, swallow, { signal, capture: true });
		let pressed = false;
		on('pointerdown', (e) => {
			if (!e.isPrimary) return;
			clearTimeout(holding);
			held = false;
			if (e.button) return;
			from = e;
			holding = setTimeout(() => {
				if (real.matches(OFF) || !this.react('hold')) return;
				held = true;
				// Its release would cut the answer short.
				pressed = false;
			}, LONG);
		});
		on('pointermove', (e) => { if (!held && from && Math.hypot(e.clientX - from.clientX, e.clientY - from.clientY) > STILL) clearTimeout(holding); });
		// The click comes right after. One that comes later has nothing to do with it.
		for (const name of ['pointerup', 'pointerleave', 'pointercancel']) on(name, () => { clearTimeout(holding); if (held) holding = setTimeout(() => { held = false; }, LONG); });
		signal.addEventListener('abort', () => clearTimeout(holding));
		const release = () => { if (pressed) answer('release'); pressed = false; };
		on('pointerenter', (e) => { if (e.pointerType !== 'touch') answer('hover'); });
		on('pointerdown', (e) => {
			if (!e.isPrimary || e.button) return;
			pressed = true;
			answer('press');
		});
		// The browser cancels a finger that begins to scroll.
		for (const name of ['pointerup', 'pointerleave', 'pointercancel']) on(name, release);
		onReal('focus', () => { if (real.matches(':focus-visible')) answer('focus'); });
		// Before the page hears of it, which often disables the button at once. It covers Enter and space.
		// A label around a progress bar clicks the bar once more, at once, for the same click. A new press is a new one.
		let again = false;
		on('pointerdown', () => { again = false; });
		const click = () => {
			if (again) return;
			if (places.length > 1) {
				again = true;
				setTimeout(() => { again = false; });
			}
			answer('click');
		};
		for (const target of places.length > 1 ? places : [real]) target.addEventListener('click', click, { signal, capture: true });
		for (const target of places) target.addEventListener('dblclick', () => { if (!real.matches(OFF)) this.react('double_click'); }, { signal, capture: true });

		// The lasting states. A finger is never over something, and a mouse may already be there when the button comes.
		const over = (yes) => (e) => { if (e.pointerType !== 'touch' && this.#over !== yes) { this.#over = yes; this.#feel(); } };
		const down = (yes) => { this.#down = yes; this.#feel(); };
		for (const name of ['pointerenter', 'pointermove']) on(name, over(true));
		on('pointerleave', over(false));
		on('pointerdown', (e) => { if (e.isPrimary && !e.button) down(true); });
		for (const name of ['pointerup', 'pointerleave', 'pointercancel']) on(name, () => down(false));
		// Space holds a button down until it is let go. Enter clicks at once, and a link knows no space.
		onReal('keydown', (e) => down(this.#down || e.key === ' ' && e.target === real && !real.matches('a, [contenteditable]')));
		onReal('keyup', (e) => { if (e.key === ' ') down(false); });
		onReal('blur', () => down(false));
		for (const name of ['focus', 'input']) onReal(name, () => this.#feel());
	}

	// Asks the button what is true now, and tells the character.
	#feel() {
		const real = this.#real;
		const off = !real || real.matches(OFF);
		// A button out of use does not always hear that the mouse leaves it.
		if (off) this.#over = this.#down = false;
		else if (this.#off) this.#over = this.#places.some((at) => at.matches(':hover')) && matchMedia('(hover: hover)').matches;
		if (this.#off !== off) this.#wake();
		this.#off = off;
		// A slider or a progress bar says how far it is.
		const slid = real?.type === 'range' ? (real.value - real.min) / ((real.max || 100) - real.min) : real?.position;
		if (slid >= 0 && slid !== this.#slid) this.setValue(null, this.#slid = slid);
		if (!this.#who?.kind.states.length) return;
		const now = {
			hover: this.#over, press: this.#down, disabled: off, on: real.matches(ON),
			focus: real.matches(':focus-visible'), busy: real.matches('[aria-busy="true"]'),
		};
		for (const state of this.#who.kind.states) this.#who.set(state, this.#wishes.has(state) || Object.hasOwn(now, state) && now[state]);
	}

	async #load() {
		const [src, asked] = [this.getAttribute('src'), {}];
		this.#asked = asked;
		if (!src) return this.#leave();
		try {
			const wasm = await runtime(WASM);
			const kind = await kindAt(wasm, src);
			// Something else was asked for in between, or the element is gone.
			if (this.#asked !== asked || !this.isConnected) return;
			View.#open();
			const who = new Character(this, kind, {}, () => this.#wake());
			for (const name of NEWS) who.addEventListener(name, ({ detail }) => this.dispatchEvent(new CustomEvent(name, { detail })));
			// Until now the one before was to be seen, if there was one.
			this.#leave();
			[this.#who, this.#src] = [who, src];
			this.#measure(kind);
			// What `for` names may have come after it.
			if (this.#real === this && this.hasAttribute('for')) this.#join();
			this.#heed();
			if (kind.states.length || kind.values.length) {
				// What is on by now is there from the first picture on, which lies between two ticks.
				this.#feel();
				this.#give();
				if (View.#rolling.has(this)) this.#roll();
				who.calm(View.#calm.matches);
				for (let i = 0; i < 2; i++) who.tick(GROUND);
			}
			View.#show([this], 1);
			this.#watch();
			this.#wake();
			this.dispatchEvent(new Event('load'));
			View.#doubt();
		} catch (error) {
			if (this.#asked === asked) this.#fail(error);
		}
	}

	// A page takes the element away then, and its own control is seen again.
	#fail(error) {
		console.warn(`<bonekit-view> shows nothing: ${error.message}`);
		this.dispatchEvent(new ErrorEvent('error', { error, message: error.message }));
	}

	#leave() {
		if (!this.#who) return;
		View.#painter.forget(this.#who);
		this.#who.leave();
		this.#who = null;
		this.#heed();
		this.#met = false;
		this.#fitted = null;
		this.#canvas.width = this.#canvas.height = 0;
	}

	#wake() {
		this.#awake = true;
		if (this.#who) this.#who.rested = 0;
		View.#go();
	}

	// Joins those that follow the pointer, or leaves them. The page is listened to only while there are any.
	#heed() {
		const heeds = this.isConnected && this.#who?.kind.forget > 0;
		View.#heeding[heeds ? 'add' : 'delete'](this);
		View.#hear();
		const rolls = this.isConnected && !this.#numbers.has(SCROLL) && this.#who?.kind.values.some((v) => v.name === SCROLL);
		View.#rolling[rolls ? 'add' : 'delete'](this);
		View.#spin();
	}

	// The nearest box around it that scrolls up and down, or the page.
	#seek(page) {
		const scrolls = (at) => /auto|scroll/.test(getComputedStyle(at).overflowY);
		for (let at = this; (at = at.assignedSlot ?? at.parentNode ?? at.host);) {
			// What the body says about it counts for the page, unless the page says something itself.
			if (at === page || at.nodeType !== 1 || at === document.body && !scrolls(page)) continue;
			if (at.scrollHeight > at.clientHeight && scrolls(at)) {
				// The window does not hear what scrolls inside a component.
				if (at.getRootNode() !== document) at.addEventListener('scroll', () => this.#wake(), { signal: this.#ears.signal, passive: true });
				return at;
			}
		}
		return page;
	}

	// How far it is on its way through the window: 0 when its upper edge comes in at the bottom, 1 when its lower edge leaves at
	// the top. Where the page cannot scroll that far, at its beginning and at its end, the way is shorter.
	#roll() {
		const page = document.scrollingElement ?? document.documentElement;
		const box = this.#scroller ??= this.#seek(page);
		const { top, height } = this.getBoundingClientRect();
		const { clientHeight: high, scrollTop, scrollHeight } = box;
		const way = high - top + (box === page ? 0 : box.getBoundingClientRect().top + box.clientTop);
		const whole = high + height;
		const [from, to] = [Math.max(0, way - scrollTop), Math.min(whole, way - scrollTop + scrollHeight - high)];
		// On a page that hardly scrolls, all of it would rush by.
		this.#who.setValue(SCROLL, to - from < 0.9 * height ? way / whole : (way - from) / (to - from));
	}

	// Tells the character where to look, before a tick. Reads where the element is by now, so scrolling and any change of its size count.
	#aim(now) {
		const { kind } = this.#who;
		const heeds = View.#heeding.has(this) && this.getAttribute('follow') !== 'off' && now - View.#moved < 1000 * kind.forget;
		const to = this.#off || View.#calm.matches ? null : this.#point ?? (heeds ? View.#pointer : null);
		if (!to || !this.#box?.width) return this.#who.lookAhead();
		const [o, a, b] = this.#corners.map((corner) => corner.getBoundingClientRect());
		const [ax, ay, bx, by, x, y] = [a.x - o.x, a.y - o.y, b.x - o.x, b.y - o.y, to.x - o.x, to.y - o.y];
		const flat = ax * by - ay * bx;
		// Folded away to nothing, it sees nothing.
		if (!flat) return this.#who.lookAhead();
		const at = [100 * (x * by - y * bx) / flat, 100 * (y * ax - x * ay) / flat];
		const { stands, size } = kind;
		const long = [this.#box.width, this.#box.height];
		const zoom = Math.min(...long.map((n, i) => n / (stands[i + 2] - stands[i])));
		const from = [this.#box.x, this.#box.y];
		this.#who.lookAt(...at.map((n, i) => size * ((n - from[i] - long[i] / 2) / zoom + (stands[i] + stands[i + 2]) / 2)));
	}

	#watch() {
		View.#sizes.observe(this);
		// Anew, so that it is told of a file that comes when the element has long been in view.
		View.#sight.unobserve(this);
		View.#sight.observe(this);
	}

	// Answers that at least half of it has come into view: once for each file, or as often as the file asks for it, and then
	// it has to be wholly out of view in between. What is out of use stays silent, and may greet the next time.
	#greet({ isIntersecting, intersectionRatio }) {
		if (!isIntersecting) this.#met = false;
		if (this.#met || intersectionRatio < 0.5 || !this.#who || this.#real.matches(OFF)) return;
		this.#met = true;
		if ((this.#who.kind.again || this.#greeted !== this.#src) && this.react('seen')) this.#greeted = this.#src;
	}

	// The character as it stands fills the element, or the box that it was given. The canvas is larger, by as far as the clips reach.
	#measure(kind) {
		kind.stands ??= kind.fits ?? kind.reach(kind.clips.findIndex((c) => c.name === 'idle'), 1);
		const size = [0, 1].map((i) => kind.stands[i + 2] - kind.stands[i]);
		const most = (n, m, side) => (side < 2 ? Math.min : Math.max)(n, m);
		// All values and states count at once, a clip over them, and all of it can lean towards the pointer.
		const valued = kind.values.map((v) => v.clip);
		const more = [...kind.states, ...(kind.forget ? ['follow'] : [])].map((_, i) => kind.clips.length + i);
		kind.room ??= [...valued, ...more].reduce((room, i) => {
			const reach = kind.reach(i, 12);
			return room.map((n, side) => n + most(0, reach[side] - kind.stands[side], side));
		}, kind.clips.reduce((room, clip, i) => {
			if (valued.includes(i) || clip.name !== 'idle' && (!clip.once || COMMON.includes(clip.name))) return room;
			return kind.reach(i, 12).map((n, side) => most(n, room[side], side));
		}, kind.stands)).map((n, side) => {
			// A little more for what swings, but no canvas of any size for something that is thrown far away.
			const [from, one, way] = [kind.stands[side], size[side % 2], side < 2 ? -1 : 1];
			return from + way * Math.min(one, Math.abs(n - from) + 0.08 * Math.max(...size));
		});
		this.#style.replaceSync(`${LOOK} :host { aspect-ratio: ${size[0]} / ${size[1]}; }`);
	}

	// Where the canvas lies and what it shows, worked out anew only when something changed.
	#fit() {
		const { stands, room, size } = this.#who.kind;
		const { x, y, width, height } = this.#box;
		// CSS pixels for one unit of the drawing.
		const zoom = Math.min(width / (stands[2] - stands[0]), height / (stands[3] - stands[1]));
		const spread = [zoom * (room[2] - room[0]), zoom * (room[3] - room[1])];
		const sharp = Math.min(2, devicePixelRatio, 4096 / Math.max(...spread));
		// Begins on a whole pixel. The browser would move it there, and a file that takes the place of another would jump.
		const axis = (from, long, i) => {
			const [at, center] = [from + long / 2, (stands[i] + stands[i + 2]) / 2];
			const begin = Math.floor((at + zoom * (room[i] - center)) * sharp) / sharp;
			const pixels = Math.max(1, Math.ceil((at + zoom * (room[i + 2] - center) - begin) * sharp));
			return [begin, pixels, center + (begin + pixels / sharp / 2 - at) / zoom];
		};
		const [[left, w, across], [top, h, down]] = [axis(x, width, 0), axis(y, height, 1)];
		[this.#canvas.width, this.#canvas.height] = [w, h];
		for (const [name, value] of Object.entries({ width: w / sharp, height: h / sharp, left, top })) this.#canvas.style[name] = `${value}px`;
		return { who: this.#who, box: this.#box, density: devicePixelRatio, size: [w, h], view: [size * across, size * down, zoom * sharp / size] };
	}

	// Whether there is something to paint, and a place for it.
	#ready() {
		if (!this.#who || !this.#box?.width || !this.#box.height) return false;
		// The density is read every time, because a window may go to another screen.
		const now = this.#fitted;
		if (now?.who !== this.#who || now.box !== this.#box || now.density !== devicePixelRatio) this.#fitted = this.#fit();
		return true;
	}

	// --- for all of them ---

	// Paints them side by side in rows, copies all of it to a second canvas and from there to each. Firefox fetches the
	// whole canvas from the graphics card at every copy, so there must be only one.
	static #show(views, t) {
		const painter = View.#painter;
		if (painter.gl.isContextLost()) return;
		const { canvas } = painter;
		let left = [...views].filter((view) => view.#ready());
		while (left.length) {
			const wide = Math.max(1024, ...left.map((view) => view.#fitted.size[0]));
			const placed = [];
			let [x, y, row] = [0, 0, 0];
			for (const view of left) {
				const [w, h] = view.#fitted.size.map((n) => n + n % 2);
				if (x + w > wide) [x, y, row] = [0, y + row, 0];
				if (placed.length && y + h > 4096) break;
				placed.push([view, x, y]);
				x += w;
				row = Math.max(row, h);
			}
			left = left.slice(placed.length);
			// It grows and never shrinks, because every change makes it anew.
			if (canvas.width < wide) canvas.width = wide;
			if (canvas.height < y + row) canvas.height = y + row;
			for (const [view, ...at] of placed) {
				view.#who.draw(t);
				painter.paint({ ...view.#fitted, cast: [view.#who], at });
			}
			const sheet = View.#sheet.canvas;
			if (sheet.width !== canvas.width || sheet.height !== canvas.height) [sheet.width, sheet.height] = [canvas.width, canvas.height];
			View.#sheet.clearRect(0, 0, sheet.width, sheet.height);
			View.#sheet.drawImage(canvas, 0, 0);
			for (const [view, x, y] of placed) {
				const [w, h] = view.#fitted.size;
				view.#paper.clearRect(0, 0, w, h);
				view.#paper.drawImage(sheet, x, sheet.height - y - h, w, h, 0, 0, w, h);
			}
		}
	}

	// Hears of everything that a page changes about a button after it has made it.
	static #follow(root) {
		if (View.#roots.has(root)) return;
		View.#roots.add(root);
		const ask = () => { for (const view of View.#all) view.#feel(); };
		View.#changes ??= new MutationObserver(ask);
		View.#changes.observe(root, { subtree: true, attributes: true, attributeFilter: TOLD });
		root.addEventListener('change', ask, true);
		// The form is as before when the event comes.
		root.addEventListener('reset', () => setTimeout(ask), true);
	}

	// One listener of each kind for the whole page, however many follow. It only writes down where the pointer is.
	static #hear() {
		if (!View.#heeding.size === !View.#ends) return;
		if (View.#ends) {
			View.#ends.abort();
			clearTimeout(View.#bored);
			[View.#ends, View.#pointer, View.#bored] = [null, null, 0];
			return;
		}
		const { signal } = View.#ends = new AbortController();
		const on = (names, what, target = window) => { for (const name of names) target.addEventListener(name, what, { signal, passive: true, capture: true }); };
		const at = (e) => {
			View.#pointer = { x: e.clientX, y: e.clientY };
			View.#moved = performance.now();
			View.#stir();
			View.#bored ||= setTimeout(View.#tire, 100);
		};
		const gone = () => { View.#pointer = null; View.#stir(); };
		// A finger that scrolls sends no more pointer events, but those of touch go on.
		on(['pointermove', 'pointerdown'], (e) => { if (e.pointerType !== 'touch') at(e); });
		on(['touchstart', 'touchmove'], (e) => at(e.touches[0]));
		on(['touchend', 'touchcancel'], (e) => { if (!e.touches.length) gone(); });
		on(['pointerout'], (e) => { if (e.pointerType !== 'touch' && !e.relatedTarget) gone(); });
		// The pointer stays, and the page moves under it.
		on(['scroll', 'resize'], () => { if (View.#pointer) View.#stir(); });
	}

	// Wakes those that scroll while they can be seen. Where they are is read before the next picture, not here.
	static #spin() {
		if (!View.#rolling.size === !View.#wheel) return;
		if (View.#wheel) { View.#wheel.abort(); View.#wheel = null; return; }
		const { signal } = View.#wheel = new AbortController();
		const move = (e) => {
			if (View.#calm.matches) return;
			for (const view of View.#rolling) {
				if (e?.type !== 'scroll') view.#scroller = null;
				view.#wake();
			}
		};
		for (const name of ['scroll', 'resize']) window.addEventListener(name, move, { signal, passive: true, capture: true });
		// What loads late moves everything below it.
		const grown = new ResizeObserver(() => move());
		for (const all of [document.documentElement, document.body]) grown.observe(all);
		signal.addEventListener('abort', () => grown.disconnect());
	}

	static #stir() {
		if (View.#calm.matches) return;
		for (const view of View.#heeding) if (!view.#off && view.getAttribute('follow') !== 'off') view.#wake();
	}

	// Wakes those that have had enough of a pointer that does not move. One timer does for all of them.
	static #tire = () => {
		const still = performance.now() - View.#moved;
		const left = [...View.#heeding].map((view) => 1000 * view.#who.kind.forget - still);
		View.#bored = left.some((n) => n > 0) ? setTimeout(View.#tire, Math.min(...left.filter((n) => n > 0)) + 1) : 0;
		if (left.some((n) => n <= 0)) View.#stir();
	};

	// The graphics card is gone. Mostly it comes back at once. If not, whoever has no picture from before says so. That is
	// read from the picture itself, because what is painted while the card goes away arrives empty.
	static #doubt() {
		const lost = () => View.#painter.gl.isContextLost();
		if (lost()) setTimeout(() => {
			if (lost()) for (const view of View.#all) {
				const { width, height } = view.#canvas;
				if (view.#who && !(width && view.#paper.getImageData(0, 0, width, height).data.some((n) => n))) view.#fail(new Error('The graphics card is gone.'));
			}
		}, 2000);
	}

	static #open() {
		if (View.#painter) return;
		const canvas = document.createElement('canvas');
		View.#painter = new Painter(canvas);
		View.#sheet = document.createElement('canvas').getContext('2d');
		canvas.addEventListener('webglcontextlost', (e) => { e.preventDefault(); View.#go(); View.#doubt(); });
		canvas.addEventListener('webglcontextrestored', () => {
			// When its graphics process has ended, Chrome copies nothing from this canvas until it gets another size. #show makes it large again.
			canvas.width = canvas.height = 1;
			View.#painter.restore();
			View.#rouse();
		});
		View.#calm = matchMedia('(prefers-reduced-motion: reduce)');
		View.#calm.addEventListener('change', View.#rouse);
		View.#dense();
		View.#sizes = new ResizeObserver((all) => {
			for (const { target, contentRect } of all) {
				target.#box = contentRect;
				if (View.#rolling.has(target)) target.#wake();
			}
			View.#show(all.map((one) => one.target), 1);
		});
		View.#sight = new IntersectionObserver((all) => {
			for (const one of all) {
				const { target, isIntersecting } = one;
				// What changed while it was out of view, such as the density of the screen, is not known.
				if (isIntersecting && !View.#seen.has(target)) { target.#scroller = null; target.#wake(); }
				View.#seen[isIntersecting ? 'add' : 'delete'](target);
				target.#greet(one);
			}
			View.#go();
		}, { threshold: [0, 0.5] });
	}

	static #rouse = () => {
		for (const view of View.#seen) view.#wake();
	};

	// Hears of it once when a window goes to another screen or is zoomed, and then listens for the next time.
	static #dense() {
		matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener('change', () => { View.#dense(); View.#rouse(); }, { once: true });
	}

	// Asks for frames only while there is somebody to be seen who moves.
	static #go() {
		const on = [...View.#seen].some((view) => view.#awake) && !View.#painter.gl.isContextLost();
		if (on === !!View.#waiting) return;
		if (!on) cancelAnimationFrame(View.#waiting);
		View.#last = 0;
		View.#waiting = on ? requestAnimationFrame(View.#frame) : 0;
	}

	static #frame = (now) => {
		View.#waiting = requestAnimationFrame(View.#frame);
		// After a pause it goes on where it was, instead of making up for the time.
		View.#left += Math.min((now - (View.#last || now)) / 1000, 0.1);
		View.#last = now;
		const ticks = Math.floor(View.#left / TICK);
		View.#left -= ticks * TICK;
		const awake = [...View.#seen].filter((view) => view.#awake);
		for (const view of awake) {
			if (!view.#who) continue;
			view.#who.calm(View.#calm.matches);
			view.#aim(performance.now());
			if (View.#rolling.has(view)) view.#roll();
			for (let i = 0; i < ticks; i++) view.#who?.tick(GROUND);
		}
		// A signal may have taken one off the page meanwhile.
		// With reduced motion nothing is painted between two ticks, where a state would be on its way.
		View.#show(awake.filter((view) => View.#seen.has(view)), View.#calm.matches ? 1 : View.#left / TICK);
		// Two ticks that look the same: what was painted now is what stays.
		for (const view of awake) view.#awake = !!view.#who && view.#who.rested < 2;
		View.#go();
	};
}
globalThis.customElements?.define('bonekit-view', View);
