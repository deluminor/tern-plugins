(function (root) {
	"use strict";

	const { camera: Camera, simulation } = root.KG;

	const ORBIT_PER_PIXEL = 0.006;
	const CLICK_TRAVEL = 4;
	const ZOOM_PER_PIXEL = 0.0018;
	const LINE_PIXELS = 16;

	function local(canvas, event) {
		const box = canvas.getBoundingClientRect();
		return { x: event.clientX - box.left, y: event.clientY - box.top };
	}

	function hit(view, point) {
		if (!view.graph) {
			return -1;
		}
		return Camera.pick(view.projected, view.radii, point.x, point.y);
	}

	function hover(view, point) {
		const hovered = hit(view, point);
		if (hovered !== view.hovered) {
			view.hovered = hovered;
			view.retarget();
		}
	}

	function press(view, point) {
		const index = hit(view, point);
		view.drag =
			index >= 0
				? { kind: "node", index, depth: view.projected.depth[index], origin: point, target: null, travel: 0 }
				: { kind: "orbit", last: point, travel: 0 };
	}

	function pull(view, point) {
		const drag = view.drag;
		if (drag.kind === "orbit") {
			const dx = point.x - drag.last.x;
			const dy = point.y - drag.last.y;
			drag.last = point;
			drag.travel += Math.abs(dx) + Math.abs(dy);
			Camera.orbit(view.camera, -dx * ORBIT_PER_PIXEL, dy * ORBIT_PER_PIXEL);
			return;
		}

		const moved = Math.abs(point.x - drag.origin.x) + Math.abs(point.y - drag.origin.y);
		drag.travel = Math.max(drag.travel, moved);
		if (drag.travel < CLICK_TRAVEL) {
			return;
		}
		const { width, height } = view.size;
		drag.target = Camera.unproject(view.camera, point.x, point.y, drag.depth, width, height);
		if (view.hovered !== drag.index) {
			view.hovered = drag.index;
			view.retarget();
		}
		view.settleTransition();
		view.simulation.reheat(simulation.DRAG_ALPHA);
	}

	function release(view, point, open) {
		const drag = view.drag;
		view.drag = null;
		if (!drag || drag.travel >= CLICK_TRAVEL) {
			return;
		}
		const picked = drag.kind === "node" ? drag.index : hit(view, point);
		if (picked >= 0) {
			view.selectedPath = view.graph.paths[picked];
			view.retarget();
			open(view.selectedPath);
		}
	}

	function cursor(canvas, view) {
		if (view.drag && view.drag.travel >= CLICK_TRAVEL) {
			canvas.style.cursor = "grabbing";
		} else {
			canvas.style.cursor = view.hovered >= 0 ? "pointer" : "default";
		}
	}

	function attach(canvas, view, open) {
		canvas.addEventListener("pointerdown", (event) => {
			if (event.button !== 0) {
				return;
			}
			canvas.setPointerCapture(event.pointerId);
			press(view, local(canvas, event));
			view.schedule();
		});

		canvas.addEventListener("pointermove", (event) => {
			const point = local(canvas, event);
			if (view.drag && event.buttons & 1) {
				pull(view, point);
			} else {
				view.drag = null;
				hover(view, point);
			}
			cursor(canvas, view);
			view.schedule();
		});

		canvas.addEventListener("pointerup", (event) => {
			release(view, local(canvas, event), open);
			cursor(canvas, view);
			view.schedule();
		});

		canvas.addEventListener("pointercancel", () => {
			view.drag = null;
			view.schedule();
		});

		canvas.addEventListener("pointerleave", () => {
			if (!view.drag && view.hovered >= 0) {
				view.hovered = -1;
				view.retarget();
			}
		});

		canvas.addEventListener(
			"wheel",
			(event) => {
				event.preventDefault();
				const delta = event.deltaMode === 1 ? event.deltaY * LINE_PIXELS : event.deltaY;
				view.targetDistance = Math.min(
					Camera.MAX_DISTANCE,
					Math.max(Camera.MIN_DISTANCE, view.targetDistance * Math.exp(delta * ZOOM_PER_PIXEL)),
				);
				view.schedule();
			},
			{ passive: false },
		);
	}

	root.KG = root.KG || {};
	root.KG.input = { attach };
})(globalThis);
