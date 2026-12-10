(function (root) {
	"use strict";

	const { camera: Camera, emphasis, labels: Labels, model, frame: Frame, simulation } = root.KG;

	const TRANSITION_MS = 900;
	const LEVEL_RATE = 10;
	const ZOOM_RATE = 9;
	const LABEL_FADE = 0.2;
	const LABEL_SETTLED = 0.02;
	const MAX_ELAPSED = 0.1;
	const ZOOM_SETTLED = 0.5;

	function easeOut(t) {
		const clamped = Math.min(1, Math.max(0, t));
		return 1 - Math.pow(1 - clamped, 3);
	}

	function View(paint) {
		this.paint = paint;
		this.graph = null;
		this.positions = new Float32Array(0);
		this.from = null;
		this.transition = null;
		this.simulation = null;
		this.levels = null;
		this.goal = null;
		this.fading = false;
		this.labelAlpha = new Map();
		this.labelsFading = false;
		this.camera = Camera.create();
		this.targetDistance = this.camera.distance;
		this.fitPending = true;
		this.hovered = -1;
		this.selectedPath = null;
		this.drag = null;
		this.buffers = Frame.scratch(0, 0);
		this.projected = this.buffers.projected;
		this.radii = this.buffers.radii;
		this.size = { width: 0, height: 0, ratio: 1 };
		this.lastFrame = null;
		this.reduceMotion = false;
		this.scheduled = false;
	}

	View.prototype.selected = function () {
		if (!this.graph || this.selectedPath === null) {
			return -1;
		}
		const index = this.graph.index.get(this.selectedPath);
		return index === undefined ? -1 : index;
	};

	View.prototype.retarget = function () {
		if (!this.graph) {
			return;
		}
		this.goal = emphasis.targets(this.graph, this.selected(), this.hovered);
		if (!this.levels || this.levels.nodes.length !== this.goal.nodes.length) {
			this.levels = emphasis.copy(this.goal);
		}
		this.fading = true;
		this.schedule();
	};

	View.prototype.current = function (now) {
		if (this.transition === null) {
			return this.positions;
		}
		const t = easeOut((now - this.transition) / TRANSITION_MS);
		const out = new Float32Array(this.positions.length);
		for (let index = 0; index < out.length; index++) {
			out[index] = this.from[index] + (this.positions[index] - this.from[index]) * t;
		}
		return out;
	};

	View.prototype.setGraph = function (graph, now) {
		const first = this.graph === null || this.graph.paths.length === 0;
		const shown = this.current(now);
		this.from = model.startFrom(this.graph, shown, graph);
		this.positions = Float32Array.from(graph.positions);
		this.transition = this.reduceMotion ? null : now;
		this.simulation = new simulation.Simulation(this.positions, graph.edges);
		this.graph = graph;
		this.buffers = Frame.scratch(graph.paths.length, graph.edges.length / 2);
		this.projected = this.buffers.projected;
		this.radii = this.buffers.radii;
		this.hovered = -1;
		this.drag = null;
		this.labelAlpha.clear();
		this.fitPending = this.fitPending || first;
		this.levels = null;
		this.retarget();
	};

	View.prototype.settleTransition = function () {
		if (this.transition === null) {
			return;
		}
		this.positions = this.current(performance.now());
		this.transition = null;
		this.simulation = new simulation.Simulation(this.positions, this.graph.edges);
	};

	View.prototype.pinned = function () {
		const drag = this.drag;
		return drag && drag.kind === "node" && drag.target ? { index: drag.index, point: drag.target } : null;
	};

	View.prototype.simulating = function () {
		return this.pinned() !== null || (this.simulation !== null && !this.simulation.settled());
	};

	View.prototype.step = function () {
		const pinned = this.pinned();
		if (!this.simulation || (!pinned && this.simulation.settled())) {
			return;
		}
		this.simulation.tick(pinned);
		this.positions = this.simulation.positions;
	};

	View.prototype.advance = function (now) {
		const elapsed = this.lastFrame === null ? 0 : Math.min((now - this.lastFrame) / 1000, MAX_ELAPSED);
		this.lastFrame = now;
		if (this.fitPending && this.positions.length > 0 && this.size.height > 0) {
			this.targetDistance = Camera.fitDistance(this.positions, this.size.width, this.size.height);
			this.fitPending = false;
		}
		if (this.transition !== null && now - this.transition >= TRANSITION_MS) {
			this.transition = null;
		}

		const zooming = Math.abs(this.camera.distance - this.targetDistance) > ZOOM_SETTLED;
		const simulating = this.simulating();
		if (simulating) {
			this.step();
		}

		if (this.reduceMotion) {
			this.levels = this.goal ? emphasis.copy(this.goal) : null;
			this.fading = false;
			this.camera.distance = this.targetDistance;
			this.transition = null;
		} else {
			if (this.fading && this.levels) {
				this.fading = emphasis.ease(this.levels, this.goal, 1 - Math.exp(-elapsed * LEVEL_RATE));
			}
			this.camera.distance += (this.targetDistance - this.camera.distance) * (1 - Math.exp(-elapsed * ZOOM_RATE));
		}
		return zooming || simulating || this.fading || this.labelsFading || this.transition !== null;
	};

	View.prototype.labelItems = function (built) {
		const graph = this.graph;
		const selected = this.selected();
		const { x, y, visible } = built.projected;
		const showing = (index) => (this.labelAlpha.get(index) || 0) > 0.5;
		const candidates = Labels.order(graph, selected, this.hovered)
			.filter((index) => visible[index])
			.map((index) => ({ index, focused: index === this.hovered || index === selected }));
		candidates.sort((left, right) => right.focused - left.focused || showing(right.index) - showing(left.index));

		const items = candidates.map((candidate) => {
			const size = candidate.focused ? 12 : 11;
			const pad = candidate.focused ? 6 : 0;
			const left = x[candidate.index] + built.radii[candidate.index] + root.KG.paint.LABEL_GAP;
			const title = graph.titles[candidate.index];
			return { ...candidate, size, pad, title, rect: Labels.rect(left, y[candidate.index], title, size, pad) };
		});
		const kept = Labels.place(items.map((item) => item.rect));

		const blend = this.reduceMotion ? 1 : LABEL_FADE;
		const alphas = new Map();
		let fading = false;
		items.forEach((item, position) => {
			const goal = kept[position] ? 1 : 0;
			const current = this.labelAlpha.get(item.index) || 0;
			let next = current + (goal - current) * blend;
			fading = fading || Math.abs(goal - next) > LABEL_SETTLED;
			if (Math.abs(goal - next) <= LABEL_SETTLED) {
				next = goal;
			}
			if (next > LABEL_SETTLED || kept[position]) {
				alphas.set(item.index, next);
			}
		});
		this.labelAlpha = alphas;
		this.labelsFading = fading;

		return items
			.filter((item) => alphas.has(item.index))
			.map((item) => ({ ...item, alpha: alphas.get(item.index), level: this.levels.nodes[item.index] }));
	};

	View.prototype.render = function (now) {
		this.scheduled = false;
		if (!this.graph || !this.levels || this.size.height === 0) {
			return;
		}
		const busy = this.advance(now);
		const positions = this.current(now);
		const { width, height } = this.size;
		const built = Frame.build(this.graph, positions, this.camera, width, height, this.levels, this.buffers);
		this.paint(built, this.labelItems(built));
		if (busy || this.labelsFading) {
			this.schedule();
		} else {
			this.lastFrame = null;
		}
	};

	View.prototype.schedule = function () {
		if (!this.scheduled) {
			this.scheduled = true;
			root.requestAnimationFrame((now) => this.render(now));
		}
	};

	View.prototype.fit = function () {
		this.fitPending = true;
		this.schedule();
	};

	root.KG = root.KG || {};
	root.KG.View = View;
})(globalThis);
