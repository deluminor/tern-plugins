(function (root) {
	"use strict";

	// Data files arrive as `KG.load({nodes: [[path, title, degree], …],
	// positions: [x, y, z, …], edges: [source, target, …]})`.
	function build(data) {
		const count = data.nodes.length;
		const graph = {
			paths: new Array(count),
			titles: new Array(count),
			degree: new Uint32Array(count),
			edges: Int32Array.from(data.edges),
			positions: Float32Array.from(data.positions),
			adjacency: new Array(count),
			index: new Map(),
			hubs: [],
		};

		data.nodes.forEach((node, index) => {
			graph.paths[index] = node[0];
			graph.titles[index] = node[1];
			graph.degree[index] = node[2];
			graph.adjacency[index] = [];
			graph.index.set(node[0], index);
		});
		for (let edge = 0; edge < graph.edges.length; edge += 2) {
			graph.adjacency[graph.edges[edge]].push(graph.edges[edge + 1]);
			graph.adjacency[graph.edges[edge + 1]].push(graph.edges[edge]);
		}
		graph.hubs = root.KG.labels.byWeight(graph, Array.from({ length: count }, (_, index) => index));
		return graph;
	}

	// Where each node of `next` starts its glide: its old place by path, or
	// close to the centre for a newcomer.
	function startFrom(previous, previousPositions, next) {
		const from = new Float32Array(next.positions.length);
		for (let index = 0; index < next.paths.length; index++) {
			const old = previous ? previous.index.get(next.paths[index]) : undefined;
			for (let axis = 0; axis < 3; axis++) {
				from[index * 3 + axis] =
					old === undefined ? next.positions[index * 3 + axis] * 0.05 : previousPositions[old * 3 + axis];
			}
		}
		return from;
	}

	// The plugin takes only unreserved characters and percent escapes from a
	// link, and encodeURIComponent leaves `!'()*` bare.
	function linkValue(text) {
		return encodeURIComponent(text).replace(/[!'()*]/g, (char) => "%" + char.charCodeAt(0).toString(16).toUpperCase());
	}

	root.KG = root.KG || {};
	root.KG.model = { build, startFrom, linkValue };
})(globalThis);
