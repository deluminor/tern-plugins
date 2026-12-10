(function (root) {
	"use strict";

	const FIELD_OF_VIEW = 0.9;
	const MIN_DISTANCE = 40;
	const MAX_DISTANCE = 6000;
	const PITCH_LIMIT = 1.45;
	const FIT_MARGIN = 1.15;
	const MIN_RADIUS = 20;
	const MIN_PICK_RADIUS = 6;

	function clamp(value, low, high) {
		return Math.min(high, Math.max(low, value));
	}

	function create() {
		return { yaw: 0.6, pitch: 0.35, distance: 600 };
	}

	function orbit(camera, yaw, pitch) {
		camera.yaw += yaw;
		camera.pitch = clamp(camera.pitch + pitch, -PITCH_LIMIT, PITCH_LIMIT);
	}

	function focal(height) {
		return height / 2 / Math.tan(FIELD_OF_VIEW / 2);
	}

	function fitDistance(positions, width, height) {
		let radius = MIN_RADIUS;
		for (let index = 0; index < positions.length; index += 3) {
			const x = positions[index];
			const y = positions[index + 1];
			const z = positions[index + 2];
			radius = Math.max(radius, Math.sqrt(x * x + y * y + z * z));
		}

		const aspect = Math.min(width / Math.max(height, 1), 1);
		const half = Math.tan(FIELD_OF_VIEW / 2) * aspect;
		return clamp((radius / half) * FIT_MARGIN + radius, MIN_DISTANCE, MAX_DISTANCE);
	}

	function projectAll(camera, positions, width, height, out) {
		const sinYaw = Math.sin(camera.yaw);
		const cosYaw = Math.cos(camera.yaw);
		const sinPitch = Math.sin(camera.pitch);
		const cosPitch = Math.cos(camera.pitch);
		const lens = focal(height);
		const count = positions.length / 3;

		for (let index = 0; index < count; index++) {
			const px = positions[index * 3];
			const py = positions[index * 3 + 1];
			const pz = positions[index * 3 + 2];
			const x = px * cosYaw - pz * sinYaw;
			const turned = px * sinYaw + pz * cosYaw;
			const y = py * cosPitch - turned * sinPitch;
			const z = py * sinPitch + turned * cosPitch;
			const depth = camera.distance - z;

			out.visible[index] = depth > 1 ? 1 : 0;
			if (depth <= 1) {
				continue;
			}
			const scale = lens / depth;
			out.x[index] = width / 2 + x * scale;
			out.y[index] = height / 2 - y * scale;
			out.depth[index] = depth;
			out.scale[index] = scale;
		}
	}

	function unproject(camera, x, y, depth, width, height) {
		const scale = focal(height) / Math.max(depth, 1);
		const sinYaw = Math.sin(camera.yaw);
		const cosYaw = Math.cos(camera.yaw);
		const sinPitch = Math.sin(camera.pitch);
		const cosPitch = Math.cos(camera.pitch);
		const viewX = (x - width / 2) / scale;
		const viewY = (height / 2 - y) / scale;
		const viewZ = camera.distance - depth;
		const worldY = viewY * cosPitch + viewZ * sinPitch;
		const turnedZ = -viewY * sinPitch + viewZ * cosPitch;

		return [viewX * cosYaw + turnedZ * sinYaw, worldY, -viewX * sinYaw + turnedZ * cosYaw];
	}

	function pick(projected, radii, x, y) {
		let best = -1;
		let nearest = Infinity;
		for (let index = 0; index < radii.length; index++) {
			if (!projected.visible[index]) {
				continue;
			}
			const radius = Math.max(radii[index], MIN_PICK_RADIUS);
			const dx = projected.x[index] - x;
			const dy = projected.y[index] - y;
			if (dx * dx + dy * dy <= radius * radius && projected.depth[index] < nearest) {
				best = index;
				nearest = projected.depth[index];
			}
		}
		return best;
	}

	function projection(count) {
		return {
			x: new Float32Array(count),
			y: new Float32Array(count),
			depth: new Float32Array(count),
			scale: new Float32Array(count),
			visible: new Uint8Array(count),
		};
	}

	root.KG = root.KG || {};
	root.KG.camera = {
		MIN_DISTANCE,
		MAX_DISTANCE,
		create,
		orbit,
		fitDistance,
		projectAll,
		unproject,
		pick,
		projection,
	};
})(globalThis);
