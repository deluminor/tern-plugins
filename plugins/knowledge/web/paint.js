(function (root) {
	"use strict";

	const LABEL_GAP = 6;
	const LABEL_RADIUS = 6;
	const FLOATING_ALPHA = 0.88;
	const FOCUSED_INK = 0.95;
	const FONT = "-apple-system, 'SF Pro Text', system-ui, sans-serif";

	function rgba(rgb, alpha) {
		return "rgba(" + rgb[0] + "," + rgb[1] + "," + rgb[2] + "," + alpha.toFixed(3) + ")";
	}

	// Labels repeat frame after frame, so each title is measured and cut to
	// fit once per font.
	function Labels(canvas) {
		this.canvas = canvas;
		this.context = canvas.getContext("2d");
		this.fitted = new Map();
	}

	Labels.prototype.fit = function (title, font, width) {
		const key = font + "\u0000" + title;
		const known = this.fitted.get(key);
		if (known) {
			return known;
		}

		const context = this.context;
		let text = title;
		if (context.measureText(text).width > width) {
			let low = 0;
			let high = title.length;
			while (low < high) {
				const middle = (low + high + 1) >> 1;
				if (context.measureText(title.slice(0, middle) + "…").width <= width) {
					low = middle;
				} else {
					high = middle - 1;
				}
			}
			text = title.slice(0, low) + "…";
		}
		const result = { text, width: context.measureText(text).width };
		this.fitted.set(key, result);
		return result;
	};

	Labels.prototype.draw = function (items, palette, size) {
		const context = this.context;
		context.setTransform(size.ratio, 0, 0, size.ratio, 0, 0);
		context.clearRect(0, 0, size.width, size.height);
		context.textBaseline = "middle";

		for (const item of items) {
			const font = (item.focused ? 500 : 400) + " " + item.size + "px " + FONT;
			context.font = font;
			const fitted = this.fit(item.title, font, root.KG.labels.MAX_LABEL_WIDTH);
			context.globalAlpha = item.alpha;
			if (item.focused) {
				context.fillStyle = rgba(palette.floating, FLOATING_ALPHA);
				context.beginPath();
				context.roundRect(item.rect.x, item.rect.y, fitted.width + item.pad * 2, item.rect.height, LABEL_RADIUS);
				context.fill();
			}
			context.fillStyle = rgba(palette.ink, item.focused ? FOCUSED_INK : 0.15 + 0.5 * item.level);
			context.fillText(fitted.text, item.rect.x + item.pad, item.rect.y + item.rect.height / 2);
		}
		context.globalAlpha = 1;
	};

	Labels.prototype.clear = function () {
		this.context.setTransform(1, 0, 0, 1, 0, 0);
		this.context.clearRect(0, 0, this.canvas.width, this.canvas.height);
	};

	root.KG = root.KG || {};
	root.KG.paint = { Labels, LABEL_GAP };
})(globalThis);
