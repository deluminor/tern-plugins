--!strict
local Bridge = require("./src/bridge")
local Link = require("./src/link")
local Panes = require("./src/panes")
local effects = require("./src/effects")
local views = require("./src/views")

type Entry = Panes.Entry

local BIN = tern.plugin.dir
	.. "/bin/knowledge-helper"
	.. (if tern.runtime.os == "windows" then ".exe" else "")
local DEFAULT_TITLE = "Knowledge"
local LOG_LEVELS = { debug = true, info = true, warn = true, error = true }
local UNSENT = {}

local panes = Panes.new()
local sent_motion: any = UNSENT
local bridge: Bridge.Bridge

local function nullable(value: any): any
	if value == nil then
		return tern.json.null
	end
	return value
end

local function reduce_motion(): boolean?
	local value = tern.kv.get("reduce_motion")
	return if type(value) == "boolean" then value else nil
end

local function root(): string?
	local value = tern.kv.get("root")
	return if type(value) == "string" then value else nil
end

local function send_open(entry: Entry)
	sent_motion = reduce_motion()
	bridge:send({
		t = "open",
		pane = entry.pane,
		cols = entry.cx.cols,
		rows = entry.cx.rows,
		saved = nullable(entry.save),
		root = nullable(root()),
		reduceMotion = nullable(sent_motion),
	})
end

local function forward(msg: { [string]: any })
	local motion = reduce_motion()
	if motion ~= sent_motion then
		sent_motion = motion
		bridge:send({ t = "prefs", reduceMotion = nullable(motion) })
	end
	bridge:send(msg)
end

local function sweep()
	for _, pane in panes:sweep() do
		bridge:send({ t = "close", pane = pane })
	end
end

local context: effects.Context = {
	send = function(msg)
		bridge:send(msg)
	end,
	alive = function(pane)
		sweep()
		return panes:get(pane) ~= nil
	end,
	resync = function(pane)
		bridge:send({ t = "resync", pane = pane })
	end,
}

local function on_message(msg: { [string]: any })
	if msg.t == "render" then
		sweep()
		local entry = panes:get(msg.pane)
		if entry ~= nil then
			effects.apply_render(entry, msg, context)
		end
	elseif msg.t == "log" then
		local level = if LOG_LEVELS[msg.level] then msg.level else "info"
		tern.log[level]("knowledge-helper: " .. tostring(msg.msg))
	else
		tern.log.debug("knowledge: unhandled helper message " .. tostring(msg.t))
	end
end

local function on_spawn(recovering: boolean)
	panes:each(function(entry)
		Panes.cancel_timers(entry)
		send_open(entry)
		if recovering then
			entry.view = nil
			entry.cx:status(nil)
			entry.cx:render()
		end
	end)
end

local function on_health()
	local down = bridge.health == "missing" or bridge.health == "stopped"
	panes:each(function(entry)
		if down then
			local msg = if bridge.health == "missing" then "Helper not built" else "Knowledge engine stopped"
			entry.cx:status("error", { msg = msg })
		end
		entry.cx:render()
	end)
end

local function collect_link(entry: Entry, text: any): boolean
	if text == Link.START then
		entry.link = {}
		return true
	end
	local parts = entry.link
	if parts == nil then
		return false
	end

	if text ~= Link.STOP then
		if not Link.part(text) or Link.too_long(parts) then
			entry.link = nil
			return false
		end
		table.insert(parts, text)
		return true
	end
	entry.link = nil
	local act, value = Link.action(table.concat(parts))
	if act ~= nil then
		local ev: { [string]: any } = { ev = "action", id = "main.graph", act = act, value = value }
		forward({ t = "event", pane = entry.pane, ev = ev })
	end
	return true
end

bridge = Bridge.new(BIN, { "--data", tern.plugin.data }, { on_message = on_message, on_spawn = on_spawn, on_health = on_health })

tern.block.define("knowledge", {
	font = "sans",
	features = { "edit", "undo" },

	init = function(cx: any, _args: { string }, saved: any): Entry
		local entry = panes:add(cx, saved)
		if bridge.health == "running" then
			send_open(entry)
		else
			bridge:ensure()
		end
		return entry
	end,

	view = function(entry: Entry): any
		if bridge.health == "missing" then
			return views.missing()
		elseif bridge.health == "stopped" then
			return views.stopped(bridge.reason, bridge.retry_ms)
		end
		return entry.view or views.opening()
	end,

	title = function(entry: Entry): string?
		return entry.title or DEFAULT_TITLE
	end,

	key = function(entry: Entry, key: any): boolean?
		if collect_link(entry, key.text) then
			return true
		end
		forward({ t = "key", pane = entry.pane, key = key })
		return false
	end,

	event = function(entry: Entry, ev: any)
		if ev.ev == "action" and (ev.act == views.RETRY or ev.act == views.RESTART) then
			bridge:restart()
			return
		end
		forward({ t = "event", pane = entry.pane, ev = ev })
	end,

	resize = function(entry: Entry, cols: number, rows: number)
		forward({ t = "resize", pane = entry.pane, cols = cols, rows = rows })
	end,

	save = function(entry: Entry): any
		return entry.save
	end,
})

tern.on("unload", function()
	bridge:shutdown()
	panes:each(function(entry)
		panes:remove(entry.pane)
	end)
end)
