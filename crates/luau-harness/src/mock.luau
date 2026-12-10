local native = __native

local test = {
	now = 0,
	spawned = {},
	timers = {},
	panes = {},
	files = {},
	kv = {},
	logs = {},
	blocks = {},
	handlers = {},
	commands = {},
	overrides = {},
	binds = {},
	settings = {},
	tabs = {},
	toasts = {},
	routes = {},
	runs = {},
	pane_info = {},
	blob_ids = {},
	spawn_error = nil,
	new_tab_result = 1,
}

local function record_log(level)
	return function(...)
		local parts = {}
		for i = 1, select("#", ...) do
			parts[i] = tostring(select(i, ...))
		end
		table.insert(test.logs, { level = level, msg = table.concat(parts, "\t") })
	end
end

local function node(kind, props, children)
	return { k = kind, p = props, c = children }
end

tern = {
	context = "host",
	plugin = { id = "knowledge", name = "Knowledge", dir = "", data = "" },
	runtime = { os = "macos", jit = false },
	json = {
		encode = native.json_encode,
		decode = native.json_decode,
		null = native.null,
		array = function(t)
			return setmetatable(t or {}, native.array_mt)
		end,
	},
	base64 = { encode = native.base64_encode, decode = native.base64_decode },
	sha256 = native.sha256,
	now = function()
		return test.now
	end,
	log = {
		debug = record_log("debug"),
		info = record_log("info"),
		warn = record_log("warn"),
		error = record_log("error"),
	},
	kv = {
		get = function(key)
			return test.kv[key]
		end,
		set = function(key, value)
			test.kv[key] = value
		end,
	},
	fs = {
		exists = function(path)
			return test.files[path] == true
		end,
	},
	timer = function(ms, fn)
		local handle = { ms = ms, fn = fn, cancelled = false, fired = false }
		function handle:cancel()
			self.cancelled = true
		end
		table.insert(test.timers, handle)
		return handle
	end,
	pane = {
		list = function()
			local list = {}
			for pane in test.panes do
				table.insert(list, { pane = pane, title = "" })
			end
			return list
		end,
	},
	process = {
		spawn = function(argv, opts)
			if test.spawn_error then
				error(test.spawn_error)
			end
			local child = { pid = #test.spawned + 1, argv = argv, opts = opts, stdin = {}, killed = nil, ended = false }
			function child:write(data)
				if self.ended then
					error("stdin closed")
				end
				table.insert(self.stdin, data)
			end
			function child:kill(signal)
				self.killed = signal or "terminate"
			end
			function child:close_stdin() end
			table.insert(test.spawned, child)
			return child
		end,
	},
	block = {
		define = function(id, def)
			test.blocks[id] = def
		end,
	},
	on = function(name, fn)
		test.handlers[name] = test.handlers[name] or {}
		table.insert(test.handlers[name], fn)
	end,
	route = {
		link = function(fn)
			table.insert(test.routes, fn)
		end,
	},
	command = function(def)
		table.insert(test.commands, def)
	end,
	override = function(id, fn)
		table.insert(test.overrides, { id = id, fn = fn })
	end,
	bind = function(chord, action)
		table.insert(test.binds, { chord = chord, action = action })
	end,
	ui = {
		span = function(t, s)
			return { t = t, s = s }
		end,
		text = function(spans)
			return node("text", { spans = spans })
		end,
		col = function(children)
			return node("col", nil, children)
		end,
		row = function(children)
			return node("row", nil, children)
		end,
		button = function(text, props)
			local p = table.clone(props or {})
			p.text = text
			return node("button", p)
		end,
		node = node,
		el = function(tag, props, children)
			local p = table.clone(props or {})
			p.tag = tag
			return node("el", p, children)
		end,
	},
}

function test.child()
	return test.spawned[#test.spawned]
end

function test.sent(child)
	local out = {}
	for _, line in (child or test.child()).stdin do
		table.insert(out, tern.json.decode(string.sub(line, 1, -2)))
	end
	return out
end

function test.sent_types(child)
	local out = {}
	for _, msg in test.sent(child) do
		table.insert(out, msg.t)
	end
	return table.concat(out, ",")
end

function test.line(line)
	test.child().opts.stdout(line)
end

function test.reply(msg)
	test.line(tern.json.encode(msg))
end

function test.exit(status)
	local child = test.child()
	child.ended = true
	child.opts.exit({ pid = child.pid, status = status, stderr = "" })
end

function test.fire_timers()
	local due = test.timers
	test.timers = {}
	for _, handle in due do
		if not handle.cancelled then
			handle.fired = true
			handle.fn()
		end
	end
end

function test.emit(name, ...)
	for _, fn in test.handlers[name] or {} do
		fn(...)
	end
end

__test = test
