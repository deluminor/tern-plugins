(function (root) {
	"use strict";

	const KG = root.KG;
	const DATA_FILE = /^data-[0-9a-f]+-[0-9]+-[0-9]+\.js$/;

	const canvas = document.getElementById("graph");
	const labels = new KG.paint.Labels(document.getElementById("labels"));
	const scope = document.getElementById("scope");
	const notice = document.getElementById("notice");
	const scheme = root.matchMedia("(prefers-color-scheme: dark)");
	let palette = readPalette();
	let dataFile = null;
	let dataScript = null;
	let renderer = start();

	const view = new KG.View((built, items) => {
		if (renderer) {
			renderer.draw(built, palette, view.size);
			labels.draw(items, palette, view.size);
		}
	});

	function start() {
		try {
			return new KG.Renderer(canvas);
		} catch (error) {
			say("The graph could not start: " + error.message);
			return null;
		}
	}

	function readPalette() {
		const style = root.getComputedStyle(document.documentElement);
		const channels = (name) => style.getPropertyValue(name).split(",").map(Number);
		const background = channels("--bg");
		const ink = channels("--ink");
		const unit = (rgb) => Float32Array.from(rgb, (channel) => channel / 255);
		return { background, ink, floating: channels("--floating"), unit: { background: unit(background), ink: unit(ink) } };
	}

	function send(verb, path) {
		const query = path === undefined ? "" : "?p=" + KG.model.linkValue(path);
		root.open("tern-knowledge:" + verb + query);
	}

	function say(text) {
		notice.textContent = text;
		notice.hidden = text === "";
	}

	function load(file) {
		if (file === dataFile || !DATA_FILE.test(file)) {
			return;
		}
		dataFile = file;
		if (dataScript) {
			dataScript.remove();
		}
		const script = document.createElement("script");
		script.src = file;
		script.onerror = () => {
			if (script === dataScript) {
				say("The graph could not load. Reopen the Graph tab.");
			}
		};
		dataScript = script;
		document.head.appendChild(script);
	}

	function applyHash() {
		const params = new URLSearchParams(root.location.hash.slice(1));
		view.reduceMotion = params.get("m") === "1";
		view.selectedPath = params.get("s") || null;
		const neighborhood = params.get("n") === "1";
		scope.querySelector("span").textContent = neighborhood ? "Neighborhood" : "All notes";
		scope.classList.toggle("on", neighborhood);
		load(params.get("d") || "");
		view.retarget();
	}

	function resize() {
		const width = canvas.clientWidth;
		const height = canvas.clientHeight;
		const ratio = root.devicePixelRatio || 1;
		if (view.size.height > 0 && (width !== view.size.width || height !== view.size.height)) {
			view.fitPending = true;
		}
		view.size = { width, height, ratio };
		[canvas, labels.canvas].forEach((layer) => {
			layer.width = Math.round(width * ratio);
			layer.height = Math.round(height * ratio);
		});
		view.schedule();
	}

	// A move to a screen of another pixel density keeps the CSS size, which
	// the resize observer alone would miss.
	function watchDensity() {
		const query = root.matchMedia("(resolution: " + (root.devicePixelRatio || 1) + "dppx)");
		query.addEventListener(
			"change",
			() => {
				resize();
				watchDensity();
			},
			{ once: true },
		);
	}

	KG.load = function (data) {
		if (document.currentScript !== dataScript) {
			return;
		}
		const graph = KG.model.build(data);
		if (renderer) {
			say(graph.paths.length === 0 ? "No notes to show. Try another search or show all notes." : "");
		}
		view.setGraph(graph, performance.now());
	};

	KG.input.attach(canvas, view, (path) => send("open", path));
	scope.addEventListener("click", () => send("neighborhood"));
	document.getElementById("fit").addEventListener("click", () => view.fit());
	scheme.addEventListener("change", () => {
		palette = readPalette();
		view.schedule();
	});
	canvas.addEventListener("webglcontextlost", (event) => {
		event.preventDefault();
		renderer = null;
		labels.clear();
		say("The graph paused while the system reset its graphics.");
	});
	canvas.addEventListener("webglcontextrestored", () => {
		renderer = start();
		if (renderer) {
			say("");
		}
		view.schedule();
	});
	root.addEventListener("hashchange", applyHash);
	new ResizeObserver(resize).observe(canvas);
	watchDensity();
	applyHash();
})(globalThis);
