(function (root) {
	"use strict";

	const LINK_DISTANCE = 60;
	const REPULSION = 2800;
	const CENTER_PULL = 0.012;
	const DAMPING = 0.6;
	const MAX_STEP = 24;
	const DRAG_ALPHA = 0.3;
	const LIVE_ALPHA_DECAY = 0.028;
	const LIVE_ALPHA_MIN = 0.004;

	function clamp(value, low, high) {
		return Math.min(high, Math.max(low, value));
	}

	// A live force simulation seeded from a settled layout: it only runs
	// while a note is dragged and for the spring-back after, so a still
	// graph costs nothing.
	function Simulation(positions, edges) {
		const count = positions.length / 3;
		this.positions = Float32Array.from(positions);
		this.velocities = new Float32Array(positions.length);
		this.forces = new Float32Array(positions.length);
		this.edges = edges;
		this.degree = new Uint32Array(count);
		this.alpha = 0;
		this.tree = new root.KG.Octree();
		for (let index = 0; index < edges.length; index++) {
			this.degree[edges[index]] += 1;
		}
	}

	Simulation.prototype.settled = function () {
		return this.alpha < LIVE_ALPHA_MIN;
	};

	Simulation.prototype.reheat = function (alpha) {
		this.alpha = Math.max(this.alpha, alpha);
	};

	Simulation.prototype.tick = function (pinned) {
		this.step(this.alpha, pinned);
		this.alpha *= 1 - LIVE_ALPHA_DECAY;
	};

	Simulation.prototype.repel = function (alpha) {
		const forces = this.forces;
		const push = [0, 0, 0];
		const count = this.positions.length / 3;
		this.tree.build(this.positions);
		for (let index = 0; index < count; index++) {
			this.tree.force(index, REPULSION * alpha, push);
			forces[index * 3] += push[0];
			forces[index * 3 + 1] += push[1];
			forces[index * 3 + 2] += push[2];
		}
	};

	Simulation.prototype.spring = function (alpha) {
		const p = this.positions;
		const forces = this.forces;
		const edges = this.edges;
		for (let index = 0; index < edges.length; index += 2) {
			const source = edges[index];
			const target = edges[index + 1];
			const dx = p[target * 3] - p[source * 3];
			const dy = p[target * 3 + 1] - p[source * 3 + 1];
			const dz = p[target * 3 + 2] - p[source * 3 + 2];
			const length = Math.max(Math.sqrt(dx * dx + dy * dy + dz * dz), 0.01);
			const strength = 1 / Math.max(Math.min(this.degree[source], this.degree[target]), 1);
			const pull = ((length - LINK_DISTANCE) / length) * alpha * strength * 0.5;
			forces[source * 3] += dx * pull;
			forces[source * 3 + 1] += dy * pull;
			forces[source * 3 + 2] += dz * pull;
			forces[target * 3] -= dx * pull;
			forces[target * 3 + 1] -= dy * pull;
			forces[target * 3 + 2] -= dz * pull;
		}
	};

	Simulation.prototype.step = function (alpha, pinned) {
		const p = this.positions;
		const v = this.velocities;
		const forces = this.forces;
		forces.fill(0);
		this.repel(alpha);
		this.spring(alpha);

		for (let index = 0; index < p.length; index++) {
			const force = forces[index] - p[index] * CENTER_PULL * alpha;
			v[index] = clamp((v[index] + force) * DAMPING, -MAX_STEP, MAX_STEP);
			p[index] += v[index];
		}

		if (pinned && pinned.index * 3 < p.length) {
			for (let axis = 0; axis < 3; axis++) {
				p[pinned.index * 3 + axis] = pinned.point[axis];
				v[pinned.index * 3 + axis] = 0;
			}
		}
	};

	root.KG = root.KG || {};
	root.KG.simulation = { Simulation, DRAG_ALPHA };
})(globalThis);
