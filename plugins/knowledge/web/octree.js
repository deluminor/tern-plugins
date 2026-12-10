(function (root) {
	"use strict";

	const THETA_SQUARED = 0.81;
	const MAX_DEPTH = 24;
	const NONE = -1;

	// Barnes–Hut: distant clusters repel as one mass, so a tick costs
	// O(n log n) instead of O(n²). Cells live in flat arrays to keep the
	// per-frame rebuild free of allocations beyond growth.
	function Octree() {
		this.size = 0;
		this.capacity = 0;
		this.grow(64);
	}

	Octree.prototype.grow = function (capacity) {
		const copy = (Type, old, width) => {
			const next = new Type(capacity * width);
			if (old) {
				next.set(old);
			}
			return next;
		};
		this.center = copy(Float64Array, this.center, 3);
		this.half = copy(Float64Array, this.half, 1);
		this.mass = copy(Float64Array, this.mass, 1);
		this.massCenter = copy(Float64Array, this.massCenter, 3);
		this.point = copy(Int32Array, this.point, 1);
		this.children = copy(Int32Array, this.children, 8);
		this.capacity = capacity;
	};

	Octree.prototype.cell = function (x, y, z, half) {
		if (this.size === this.capacity) {
			this.grow(this.capacity * 2);
		}
		const cell = this.size++;
		this.center[cell * 3] = x;
		this.center[cell * 3 + 1] = y;
		this.center[cell * 3 + 2] = z;
		this.half[cell] = half;
		this.mass[cell] = 0;
		this.massCenter[cell * 3] = x;
		this.massCenter[cell * 3 + 1] = y;
		this.massCenter[cell * 3 + 2] = z;
		this.point[cell] = NONE;
		this.children.fill(NONE, cell * 8, cell * 8 + 8);
		return cell;
	};

	Octree.prototype.leaf = function (cell) {
		for (let octant = 0; octant < 8; octant++) {
			if (this.children[cell * 8 + octant] !== NONE) {
				return false;
			}
		}
		return true;
	};

	Octree.prototype.build = function (positions) {
		this.positions = positions;
		this.size = 0;
		let extent = 1;
		for (let index = 0; index < positions.length; index++) {
			extent = Math.max(extent, Math.abs(positions[index]));
		}
		this.cell(0, 0, 0, extent * 1.01);
		const count = positions.length / 3;
		for (let index = 0; index < count; index++) {
			this.insert(0, index, 0);
		}
		this.summarise(0);
		return this;
	};

	Octree.prototype.insert = function (cell, index, depth) {
		if (this.leaf(cell)) {
			const existing = this.point[cell];
			if (existing === NONE && this.mass[cell] === 0) {
				this.point[cell] = index;
				this.mass[cell] = 1;
				return;
			}
			if (existing !== NONE && depth < MAX_DEPTH) {
				this.point[cell] = NONE;
				this.mass[cell] = 0;
				this.descend(cell, existing, depth);
			} else {
				this.mass[cell] += 1;
				return;
			}
		}
		this.descend(cell, index, depth);
	};

	Octree.prototype.descend = function (cell, index, depth) {
		const p = this.positions;
		const cx = this.center[cell * 3];
		const cy = this.center[cell * 3 + 1];
		const cz = this.center[cell * 3 + 2];
		const octant =
			(p[index * 3] >= cx ? 1 : 0) | (p[index * 3 + 1] >= cy ? 2 : 0) | (p[index * 3 + 2] >= cz ? 4 : 0);
		let child = this.children[cell * 8 + octant];
		if (child === NONE) {
			const quarter = this.half[cell] / 2;
			const offset = (bit, center) => (octant & bit ? center + quarter : center - quarter);
			child = this.cell(offset(1, cx), offset(2, cy), offset(4, cz), quarter);
			this.children[cell * 8 + octant] = child;
		}
		this.insert(child, index, depth + 1);
	};

	Octree.prototype.summarise = function (cell) {
		const point = this.point[cell];
		if (point !== NONE) {
			for (let axis = 0; axis < 3; axis++) {
				this.massCenter[cell * 3 + axis] = this.positions[point * 3 + axis];
			}
			return;
		}

		let mass = 0;
		const weighted = [0, 0, 0];
		for (let octant = 0; octant < 8; octant++) {
			const child = this.children[cell * 8 + octant];
			if (child === NONE) {
				continue;
			}
			this.summarise(child);
			mass += this.mass[child];
			for (let axis = 0; axis < 3; axis++) {
				weighted[axis] += this.massCenter[child * 3 + axis] * this.mass[child];
			}
		}
		this.mass[cell] = mass;
		if (mass > 0) {
			for (let axis = 0; axis < 3; axis++) {
				this.massCenter[cell * 3 + axis] = weighted[axis] / mass;
			}
		}
	};

	Octree.prototype.force = function (index, strength, out) {
		const p = this.positions;
		const x = p[index * 3];
		const y = p[index * 3 + 1];
		const z = p[index * 3 + 2];
		const stack = [0];
		out[0] = 0;
		out[1] = 0;
		out[2] = 0;

		while (stack.length > 0) {
			const cell = stack.pop();
			const mass = this.mass[cell];
			const own = this.point[cell] === index;
			if (mass === 0 || (own && mass <= 1)) {
				continue;
			}
			const dx = x - this.massCenter[cell * 3];
			const dy = y - this.massCenter[cell * 3 + 1];
			const dz = z - this.massCenter[cell * 3 + 2];
			const squared = Math.max(dx * dx + dy * dy + dz * dz, 1);
			const half = this.half[cell];
			const size = half * 2;
			const holds =
				Math.abs(x - this.center[cell * 3]) <= half &&
				Math.abs(y - this.center[cell * 3 + 1]) <= half &&
				Math.abs(z - this.center[cell * 3 + 2]) <= half;

			if (this.leaf(cell) || (!holds && (size * size) / squared < THETA_SQUARED)) {
				const push = (strength * (own ? mass - 1 : mass)) / squared;
				const length = Math.sqrt(squared);
				out[0] += (dx / length) * push;
				out[1] += (dy / length) * push;
				out[2] += (dz / length) * push;
				continue;
			}
			for (let octant = 0; octant < 8; octant++) {
				const child = this.children[cell * 8 + octant];
				if (child !== NONE) {
					stack.push(child);
				}
			}
		}
		return out;
	};

	root.KG = root.KG || {};
	root.KG.Octree = Octree;
})(globalThis);
