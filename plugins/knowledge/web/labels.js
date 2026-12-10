(function (root) {
	"use strict";

	const LABEL_LIMIT = 28;
	const HUB_LABELS = 10;
	const MAX_LABEL_WIDTH = 220;
	const CHAR_WIDTH = 0.56;

	function rect(x, y, title, size, pad) {
		const width = Math.min(title.length * size * CHAR_WIDTH, MAX_LABEL_WIDTH) + pad * 2;
		return { x, y: y - size * 0.9, width, height: size * 1.8 };
	}

	function overlaps(left, right) {
		return (
			left.x < right.x + right.width &&
			right.x < left.x + left.width &&
			left.y < right.y + right.height &&
			right.y < left.y + left.height
		);
	}

	function place(candidates) {
		const kept = [];
		return candidates.map((candidate) => {
			const free = kept.every((other) => !overlaps(other, candidate));
			if (free) {
				kept.push(candidate);
			}
			return free;
		});
	}

	function byWeight(graph, indices) {
		return indices.sort((left, right) => graph.degree[right] - graph.degree[left] || left - right);
	}

	function order(graph, selected, hovered) {
		const wanted = [];
		if (selected >= 0) {
			wanted.push(selected);
		}
		if (hovered >= 0) {
			wanted.push(hovered);
		}

		if (selected >= 0) {
			wanted.push(...byWeight(graph, (graph.adjacency[selected] || []).slice()));
		} else {
			wanted.push(...graph.hubs.slice(0, HUB_LABELS));
		}

		const seen = new Set();
		return wanted.filter((index) => !seen.has(index) && seen.add(index)).slice(0, LABEL_LIMIT);
	}

	root.KG = root.KG || {};
	root.KG.labels = { rect, place, order, byWeight, MAX_LABEL_WIDTH };
})(globalThis);
