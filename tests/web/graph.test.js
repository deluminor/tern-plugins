"use strict";

const test = require("node:test");
const assert = require("node:assert/strict");
const path = require("node:path");

const WEB = path.join(__dirname, "../../plugins/knowledge/web");
["camera", "octree", "simulation", "emphasis", "labels", "model", "frame"].forEach((name) =>
	require(path.join(WEB, name + ".js")),
);
const { camera, Octree, simulation, emphasis, labels, model, frame } = globalThis.KG;

function graph(paths, links, positions) {
	return model.build({
		nodes: paths.map((name) => [name, name, links.filter((link) => link.includes(paths.indexOf(name))).length]),
		positions: positions || paths.flatMap((_, index) => [index * 10, 0, 0]),
		edges: links.flat(),
	});
}

test("unproject inverts project at the projected depth", () => {
	const eye = { yaw: 0.7, pitch: -0.4, distance: 500 };
	const out = camera.projection(1);
	camera.projectAll(eye, [12, -30, 44], 800, 600, out);
	const back = camera.unproject(eye, out.x[0], out.y[0], out.depth[0], 800, 600);
	[12, -30, 44].forEach((value, axis) => assert.ok(Math.abs(back[axis] - value) < 1e-3));
});

test("pick takes the nearest disc under the pointer and ignores hidden nodes", () => {
	const projected = {
		x: [100, 102, 100],
		y: [100, 100, 100],
		depth: [300, 200, 100],
		visible: [1, 1, 0],
	};
	assert.equal(camera.pick(projected, [8, 8, 8], 101, 100), 1);
	assert.equal(camera.pick(projected, [8, 8, 8], 400, 400), -1);
});

test("fit distance frames the farthest point and stays clamped", () => {
	assert.ok(camera.fitDistance([300, 0, 0], 800, 600) > 300);
	assert.equal(camera.fitDistance([1e7, 0, 0], 800, 600), camera.MAX_DISTANCE);
});

test("octree repulsion matches the exact pairwise sum for nearby points", () => {
	const points = [0, 0, 0, 10, 0, 0, 0, 12, 0, 0, 0, -9, 10, 0, 0];
	const tree = new Octree().build(Float32Array.from(points));
	const count = points.length / 3;
	for (let index = 0; index < count; index++) {
		const exact = [0, 0, 0];
		for (let other = 0; other < count; other++) {
			if (other === index) continue;
			const delta = [0, 1, 2].map((axis) => points[index * 3 + axis] - points[other * 3 + axis]);
			const squared = Math.max(delta.reduce((sum, value) => sum + value * value, 0), 1);
			delta.forEach((value, axis) => (exact[axis] += (value / Math.sqrt(squared)) * (100 / squared)));
		}
		const approximate = tree.force(index, 100, [0, 0, 0]);
		exact.forEach((value, axis) => assert.ok(Math.abs(value - approximate[axis]) < 0.05 * Math.max(Math.abs(value), 1)));
	}
});

test("a pinned note stays under the pointer and pulls its link along", () => {
	const live = new simulation.Simulation(Float32Array.from([0, 0, 0, 60, 0, 0, -60, 0, 0]), Int32Array.from([0, 1]));
	live.reheat(simulation.DRAG_ALPHA);
	for (let tick = 0; tick < 40; tick++) live.tick({ index: 0, point: [200, 0, 0] });
	assert.deepEqual(Array.from(live.positions.slice(0, 3)), [200, 0, 0]);
	assert.ok(live.positions[3] > 100, "the linked note follows");
	for (let tick = 0; tick < 400; tick++) live.tick(null);
	assert.ok(live.settled(), "the spring-back cools and stops");
});

test("the open note and its links stay light and the rest recedes", () => {
	const shape = graph(["a", "b", "c", "d"], [[0, 1], [1, 2]]);
	const levels = emphasis.targets(shape, 0, -1);
	assert.deepEqual(Array.from(levels.nodes), [emphasis.FOCUS, emphasis.NEIGHBOR, emphasis.SECOND, emphasis.REST_NODE].map(Math.fround));
	assert.equal(levels.glow[0], 1);
	assert.equal(levels.edges[0], Math.fround(emphasis.LIT_EDGE));
	const hovered = emphasis.targets(shape, -1, 3);
	assert.equal(hovered.nodes[3], Math.fround(emphasis.HOVER_NODE));
	assert.equal(hovered.nodes[0], Math.fround(emphasis.IDLE_NODE));
});

test("emphasis eases gradually and settles exactly", () => {
	const shape = graph(["a", "b", "c", "d"], [[0, 1], [1, 2]]);
	const current = emphasis.targets(shape, -1, -1);
	const goal = emphasis.targets(shape, 0, -1);
	assert.ok(emphasis.ease(current, goal, 0.25));
	assert.ok(current.nodes[3] < Math.fround(emphasis.IDLE_NODE) && current.nodes[3] > Math.fround(emphasis.REST_NODE));
	for (let step = 0; step < 80; step++) emphasis.ease(current, goal, 0.25);
	assert.equal(emphasis.ease(current, goal, 0.25), false);
	assert.deepEqual(current, goal);
});

test("overlapping labels yield to earlier ones", () => {
	const first = labels.rect(0, 0, "Goals & Life Plans", 12, 4);
	const second = labels.rect(20, 4, "Weekly MOC", 11, 0);
	const third = labels.rect(0, 60, "Home", 11, 0);
	assert.deepEqual(labels.place([first, second, third]), [true, false, true]);
});

test("labels name the open note, the hovered one, then its links by weight", () => {
	const shape = graph(["hub", "a", "b", "c"], [[0, 1], [0, 2], [2, 3], [1, 2]]);
	assert.deepEqual(labels.order(shape, 1, 3), [1, 3, 2, 0]);
	assert.deepEqual(labels.order(shape, -1, -1).slice(0, 2), [2, 0]);
});

test("nodes paint far to near and lit links carry more alpha and width", () => {
	const shape = graph(["a", "b", "c"], [[0, 1]], [-50, 0, 100, 0, 0, -100, 50, 0, 0]);
	const levels = emphasis.targets(shape, 0, -1);
	const built = frame.build(shape, shape.positions, { yaw: 0, pitch: 0, distance: 600 }, 800, 600, levels, frame.scratch(3, 1));
	const stride = frame.NODE_STRIDE;
	assert.equal(built.nodeCount, 3);
	const last = (built.nodeCount - 1) * stride;
	assert.equal(built.nodes[last + 4], 1, "the nearest, open note paints last and glows");
	const alphas = [0, 1, 2].map((slot) => built.nodes[slot * stride + 3]);
	assert.ok(Math.min(...alphas) < 0.1, "unrelated notes recede");
	assert.equal(built.edgeCount, 1);
	assert.ok(built.edges[4] > 0.3 && built.edges[5] > 1);
});

test("faded links are not sent to the GPU", () => {
	const shape = graph(["a", "b", "c", "d"], [[0, 1], [2, 3]]);
	const levels = emphasis.targets(shape, 0, -1);
	const built = frame.build(shape, shape.positions, { yaw: 0, pitch: 0, distance: 600 }, 800, 600, levels, frame.scratch(4, 2));
	assert.equal(built.edgeCount, 1);
});

test("a new layout glides from old places by path and newcomers start near the centre", () => {
	const before = graph(["a", "b"], [], [10, 0, 0, 20, 0, 0]);
	const after = graph(["b", "new"], [], [200, 0, 0, 100, 100, 100]);
	assert.deepEqual(Array.from(model.startFrom(before, before.positions, after)), [20, 0, 0, 5, 5, 5]);
});

test("link values escape every character the plugin bridge refuses", () => {
	assert.equal(model.linkValue("Meeting (2024)!*'.md"), "Meeting%20%282024%29%21%2A%27.md");
	assert.match(model.linkValue("Нотатки/дім.md"), /^[A-Za-z0-9\-._~%]+$/);
});
