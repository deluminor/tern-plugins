(function (root) {
	"use strict";

	const IDLE_NODE = 0.6;
	const IDLE_EDGE = 0.07;
	const FOCUS = 1;
	const NEIGHBOR = 0.85;
	const SECOND = 0.2;
	const REST_NODE = 0.07;
	const LIT_EDGE = 0.55;
	const SECOND_EDGE = 0.07;
	const REST_EDGE = 0.02;
	const HOVER_NODE = 0.95;
	const HOVER_GLOW = 0.45;
	const HOVER_EDGE = 0.3;
	const SETTLED = 0.004;

	function neighbors(graph, index) {
		return graph.adjacency[index] || [];
	}

	function focusLevels(graph, levels, focus) {
		const near = new Set(neighbors(graph, focus));
		const second = new Set();
		near.forEach((index) => neighbors(graph, index).forEach((other) => second.add(other)));

		for (let index = 0; index < levels.nodes.length; index++) {
			if (index === focus) {
				levels.nodes[index] = FOCUS;
			} else if (near.has(index)) {
				levels.nodes[index] = NEIGHBOR;
			} else if (second.has(index)) {
				levels.nodes[index] = SECOND;
			} else {
				levels.nodes[index] = REST_NODE;
			}
		}

		const edges = graph.edges;
		for (let edge = 0; edge < levels.edges.length; edge++) {
			const source = edges[edge * 2];
			const target = edges[edge * 2 + 1];
			if (source === focus || target === focus) {
				levels.edges[edge] = LIT_EDGE;
			} else if (near.has(source) || near.has(target)) {
				levels.edges[edge] = SECOND_EDGE;
			} else {
				levels.edges[edge] = REST_EDGE;
			}
		}
		levels.glow[focus] = 1;
	}

	function hoverLevels(graph, levels, hover) {
		levels.nodes[hover] = Math.max(levels.nodes[hover], HOVER_NODE);
		levels.glow[hover] = Math.max(levels.glow[hover], HOVER_GLOW);
		const edges = graph.edges;
		for (let edge = 0; edge < levels.edges.length; edge++) {
			if (edges[edge * 2] === hover || edges[edge * 2 + 1] === hover) {
				levels.edges[edge] = Math.max(levels.edges[edge], HOVER_EDGE);
			}
		}
	}

	function targets(graph, selected, hovered) {
		const count = graph.paths.length;
		const levels = {
			nodes: new Float32Array(count).fill(IDLE_NODE),
			edges: new Float32Array(graph.edges.length / 2).fill(IDLE_EDGE),
			glow: new Float32Array(count),
		};
		if (selected >= 0 && selected < count) {
			focusLevels(graph, levels, selected);
		}
		if (hovered >= 0 && hovered < count) {
			hoverLevels(graph, levels, hovered);
		}
		return levels;
	}

	function approach(current, target, blend) {
		let moving = false;
		for (let index = 0; index < current.length; index++) {
			const goal = target[index];
			current[index] += (goal - current[index]) * blend;
			if (Math.abs(goal - current[index]) > SETTLED) {
				moving = true;
			} else {
				current[index] = goal;
			}
		}
		return moving;
	}

	function copy(levels) {
		return {
			nodes: Float32Array.from(levels.nodes),
			edges: Float32Array.from(levels.edges),
			glow: Float32Array.from(levels.glow),
		};
	}

	function ease(current, target, blend) {
		const nodes = approach(current.nodes, target.nodes, blend);
		const edges = approach(current.edges, target.edges, blend);
		const glow = approach(current.glow, target.glow, blend);
		return nodes || edges || glow;
	}

	root.KG = root.KG || {};
	root.KG.emphasis = {
		IDLE_NODE,
		REST_NODE,
		FOCUS,
		NEIGHBOR,
		SECOND,
		LIT_EDGE,
		HOVER_NODE,
		targets,
		ease,
		copy,
	};
})(globalThis);
