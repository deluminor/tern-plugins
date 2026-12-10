(function (root) {
	"use strict";

	const { shaders, frame: Frame } = root.KG;
	const FLOAT = 4;
	const QUAD = new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]);
	const SEGMENT = new Float32Array([0, -1, 1, -1, 0, 1, 1, 1]);

	function compile(gl, type, source) {
		const shader = gl.createShader(type);
		gl.shaderSource(shader, source);
		gl.compileShader(shader);
		if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
			throw new Error("graph shader: " + gl.getShaderInfoLog(shader));
		}
		return shader;
	}

	function program(gl, vertex, fragment) {
		const linked = gl.createProgram();
		gl.attachShader(linked, compile(gl, gl.VERTEX_SHADER, vertex));
		gl.attachShader(linked, compile(gl, gl.FRAGMENT_SHADER, fragment));
		gl.linkProgram(linked);
		if (!gl.getProgramParameter(linked, gl.LINK_STATUS)) {
			throw new Error("graph program: " + gl.getProgramInfoLog(linked));
		}
		const uniforms = {};
		["u_viewport", "u_pixel", "u_ink", "u_background"].forEach((name) => {
			uniforms[name] = gl.getUniformLocation(linked, name);
		});
		return { linked, uniforms };
	}

	// One vertex array per layer: a shared corner strip plus one instance
	// buffer whose `layout` lists each attribute's float count.
	function layer(gl, corners, layout) {
		const vao = gl.createVertexArray();
		gl.bindVertexArray(vao);
		gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
		gl.bufferData(gl.ARRAY_BUFFER, corners, gl.STATIC_DRAW);
		gl.enableVertexAttribArray(0);
		gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);

		const instances = gl.createBuffer();
		gl.bindBuffer(gl.ARRAY_BUFFER, instances);
		const stride = layout.reduce((sum, size) => sum + size, 0) * FLOAT;
		let offset = 0;
		layout.forEach((size, position) => {
			const location = position + 1;
			gl.enableVertexAttribArray(location);
			gl.vertexAttribPointer(location, size, gl.FLOAT, false, stride, offset);
			gl.vertexAttribDivisor(location, 1);
			offset += size * FLOAT;
		});
		gl.bindVertexArray(null);
		return { vao, instances, capacity: 0 };
	}

	function Renderer(canvas) {
		const gl = canvas.getContext("webgl2", { antialias: false, alpha: false, premultipliedAlpha: true });
		if (!gl) {
			throw new Error("WebGL2 is unavailable");
		}
		this.gl = gl;
		this.nodeProgram = program(gl, shaders.NODE_VERTEX, shaders.NODE_FRAGMENT);
		this.edgeProgram = program(gl, shaders.EDGE_VERTEX, shaders.EDGE_FRAGMENT);
		this.nodes = layer(gl, QUAD, [2, 1, 1, 1]);
		this.edges = layer(gl, SEGMENT, [4, 1, 1]);
		gl.enable(gl.BLEND);
		gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
	}

	Renderer.prototype.upload = function (target, data, floats) {
		const gl = this.gl;
		gl.bindBuffer(gl.ARRAY_BUFFER, target.instances);
		if (floats > target.capacity) {
			target.capacity = Math.max(floats, target.capacity * 2);
			gl.bufferData(gl.ARRAY_BUFFER, target.capacity * FLOAT, gl.DYNAMIC_DRAW);
		}
		gl.bufferSubData(gl.ARRAY_BUFFER, 0, data, 0, floats);
	};

	Renderer.prototype.use = function (used, size, palette) {
		const gl = this.gl;
		gl.useProgram(used.linked);
		gl.uniform2f(used.uniforms.u_viewport, size.width, size.height);
		gl.uniform1f(used.uniforms.u_pixel, 1 / size.ratio);
		gl.uniform3fv(used.uniforms.u_ink, palette.unit.ink);
		gl.uniform3fv(used.uniforms.u_background, palette.unit.background);
	};

	Renderer.prototype.draw = function (built, palette, size) {
		const gl = this.gl;
		gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight);
		const background = palette.unit.background;
		gl.clearColor(background[0], background[1], background[2], 1);
		gl.clear(gl.COLOR_BUFFER_BIT);

		if (built.edgeCount > 0) {
			this.upload(this.edges, built.edges, built.edgeCount * Frame.EDGE_STRIDE);
			this.use(this.edgeProgram, size, palette);
			gl.bindVertexArray(this.edges.vao);
			gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, built.edgeCount);
		}
		if (built.nodeCount > 0) {
			this.upload(this.nodes, built.nodes, built.nodeCount * Frame.NODE_STRIDE);
			this.use(this.nodeProgram, size, palette);
			gl.bindVertexArray(this.nodes.vao);
			gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, built.nodeCount);
		}
		gl.bindVertexArray(null);
	};

	root.KG = root.KG || {};
	root.KG.Renderer = Renderer;
})(globalThis);
