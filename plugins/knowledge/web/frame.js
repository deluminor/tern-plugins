(function (root) {
	"use strict";

	const NODE_BASE = 1.8;
	const NODE_DEGREE = 0.85;
	const MIN_RADIUS = 1.6;
	const MAX_RADIUS = 14;
	const GLOW_GROWTH = 1.5;
	const WIDE_EDGE = 0.3;
	const EDGE_WIDTH = 1;
	const WIDE_EDGE_WIDTH = 1.3;
	const EDGE_DEPTH_FADE = 0.45;
	const EDGE_INVISIBLE = 0.5 / 24;
	const NODE_STRIDE = 5;
	const EDGE_STRIDE = 6;

	// Instance data is written into buffers that live across frames, so a
	// steady 60 fps drag allocates nothing.
	function scratch(count, edges) {
		return {
			radii: new Float32Array(count),
			order: new Uint32Array(count),
			nodes: new Float32Array(count * NODE_STRIDE),
			edges: new Float32Array(edges * EDGE_STRIDE),
			projected: root.KG.camera.projection(count),
		};
	}

	function depthRange(projected, count) {
		let near = Infinity;
		let far = -Infinity;
		for (let index = 0; index < count; index++) {
			if (projected.visible[index]) {
				near = Math.min(near, projected.depth[index]);
				far = Math.max(far, projected.depth[index]);
			}
		}
		return { near, span: Math.max(far - near, 1) };
	}

	function writeEdges(graph, levels, range, buffers) {
		const { x, y, depth, visible } = buffers.projected;
		const edges = graph.edges;
		const out = buffers.edges;
		let count = 0;

		for (let edge = 0; edge < edges.length / 2; edge++) {
			const source = edges[edge * 2];
			const target = edges[edge * 2 + 1];
			if (!visible[source] || !visible[target]) {
				continue;
			}
			const level = levels.edges[edge];
			const middle = ((depth[source] + depth[target]) / 2 - range.near) / range.span;
			const alpha = level * (1 - EDGE_DEPTH_FADE * middle);
			if (alpha < EDGE_INVISIBLE) {
				continue;
			}
			const at = count * EDGE_STRIDE;
			out[at] = x[source];
			out[at + 1] = y[source];
			out[at + 2] = x[target];
			out[at + 3] = y[target];
			out[at + 4] = alpha;
			out[at + 5] = level > WIDE_EDGE ? WIDE_EDGE_WIDTH : EDGE_WIDTH;
			count++;
		}
		return count;
	}

	function writeNodes(graph, levels, range, buffers) {
		const { x, y, depth, scale, visible } = buffers.projected;
		const order = buffers.order;
		let count = 0;

		for (let index = 0; index < graph.paths.length; index++) {
			buffers.radii[index] = 0;
			if (!visible[index]) {
				continue;
			}
			const glow = levels.glow[index];
			const size = NODE_BASE + Math.sqrt(graph.degree[index]) * NODE_DEGREE;
			buffers.radii[index] = Math.min(MAX_RADIUS, Math.max(MIN_RADIUS, size * scale[index])) + glow * GLOW_GROWTH;
			order[count++] = index;
		}

		const painted = order.subarray(0, count).sort((left, right) => depth[right] - depth[left]);
		painted.forEach((index, position) => {
			const fade = 1 - (depth[index] - range.near) / range.span;
			const glow = levels.glow[index];
			const at = position * NODE_STRIDE;
			buffers.nodes[at] = x[index];
			buffers.nodes[at + 1] = y[index];
			buffers.nodes[at + 2] = buffers.radii[index];
			buffers.nodes[at + 3] = levels.nodes[index] * (0.62 + 0.38 * Math.max(fade, glow));
			buffers.nodes[at + 4] = glow;
		});
		return count;
	}

	function build(graph, positions, camera, width, height, levels, buffers) {
		root.KG.camera.projectAll(camera, positions, width, height, buffers.projected);
		const range = depthRange(buffers.projected, graph.paths.length);
		return {
			projected: buffers.projected,
			radii: buffers.radii,
			nodes: buffers.nodes,
			nodeCount: writeNodes(graph, levels, range, buffers),
			edges: buffers.edges,
			edgeCount: writeEdges(graph, levels, range, buffers),
		};
	}

	root.KG = root.KG || {};
	root.KG.frame = { build, scratch, NODE_STRIDE, EDGE_STRIDE };
})(globalThis);
