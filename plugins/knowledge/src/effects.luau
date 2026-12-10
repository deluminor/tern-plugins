--!strict
local Panes = require("./panes")
local views = require("./views")

type Entry = Panes.Entry

export type Context = {
	send: (msg: { [string]: any }) -> (),
	alive: (pane: number) -> boolean,
	resync: (pane: number) -> (),
}

local KV_KEYS = { root = true }
local TOAST_LEVELS = { success = true, info = true, error = true }

local effects = {}

local function warn(what: string, err: any)
	tern.log.warn("knowledge: " .. what .. ": " .. tostring(err))
end

local function store_blobs(entry: Entry, blobs: any)
	if type(blobs) ~= "table" then
		return
	end

	for _, blob in blobs do
		local id, mime, data = blob.id, blob.mime, blob.data
		if type(id) ~= "string" or type(mime) ~= "string" or type(data) ~= "string" or entry.blobs[id] then
			continue
		end

		local ok, bytes = pcall(tern.base64.decode, data)
		if not ok then
			warn("bad blob " .. id, bytes)
			continue
		end
		if tern.sha256(bytes) ~= id then
			warn("blob id does not match its bytes", id)
			continue
		end

		local stored, actual = pcall(entry.cx.blob, entry.cx, bytes, mime)
		if not stored then
			warn("blob rejected", actual)
			continue
		end
		entry.blobs[id] = actual
		if actual ~= id then
			entry.remapped = true
		end
	end
end

local function substitute(node: any, ids: { [string]: string })
	if type(node) ~= "table" then
		return
	end

	for key, value in node do
		if key == "blob" and type(value) == "string" and ids[value] then
			node[key] = ids[value]
		elseif type(value) == "table" then
			substitute(value, ids)
		end
	end
end

local function schedule_timer(entry: Entry, effect: any, ctx: Context)
	local ms, token = effect.ms, effect.token
	if type(ms) ~= "number" or ms < 0 or type(token) ~= "string" then
		error("timer needs ms >= 0 and a token")
	end

	local handle
	handle = tern.timer(ms, function()
		entry.timers[handle] = nil
		if ctx.alive(entry.pane) then
			ctx.send({ t = "timer", pane = entry.pane, token = token })
		end
	end)
	entry.timers[handle] = true
end

local function run_effect(entry: Entry, effect: any, ctx: Context)
	local cx = entry.cx
	local kind = effect.t
	if kind == "toast" then
		local level = if TOAST_LEVELS[effect.level] then effect.level else "info"
		cx:toast(level, tostring(effect.text), effect.sub)
	elseif kind == "open" and type(effect.target) == "string" then
		cx:open(effect.target)
	elseif kind == "copy" and type(effect.text) == "string" then
		cx:copy(effect.text)
	elseif kind == "kv" and KV_KEYS[effect.key] then
		if effect.value ~= nil and type(effect.value) ~= "string" then
			error("kv " .. effect.key .. " must be a string or null")
		end
		tern.kv.set(effect.key, effect.value)
	elseif kind == "timer" then
		schedule_timer(entry, effect, ctx)
	else
		error("unsupported effect " .. tostring(kind))
	end
end

local function run_effects(entry: Entry, list: any, ctx: Context)
	if type(list) ~= "table" then
		return
	end

	for _, effect in list do
		local ok, err = pcall(run_effect, entry, effect, ctx)
		if not ok then
			warn("effect failed", err)
		end
	end
end

local function apply_status(entry: Entry, status: any)
	if type(status) ~= "table" then
		return
	end
	if status.state == nil then
		entry.cx:status(nil)
		return
	end

	local ok, err = pcall(entry.cx.status, entry.cx, status.state, { msg = status.msg, progress = status.progress })
	if not ok then
		warn("status rejected", err)
	end
end

function effects.apply_render(entry: Entry, msg: { [string]: any }, ctx: Context)
	local cx = entry.cx
	store_blobs(entry, msg.blobs)

	if msg.view ~= nil then
		entry.view = msg.view
		if entry.remapped then
			substitute(entry.view, entry.blobs)
		end
	elseif type(msg.patch) == "table" then
		if entry.remapped then
			substitute(msg.patch, entry.blobs)
		end
		if entry.view == nil or not views.apply_patch(entry.view, msg.patch) then
			warn("patch did not apply", entry.pane)
			ctx.resync(entry.pane)
		end
	end
	if type(msg.title) == "string" then
		entry.title = msg.title
	end
	local saved = msg.save ~= nil
	if saved then
		entry.save = msg.save
	end

	if type(msg.frames) == "table" and #msg.frames > 0 then
		if entry.remapped then
			substitute(msg.frames, entry.blobs)
		end
		local ok, err = pcall(cx.frame, cx, msg.frames)
		if not ok then
			warn("frame rejected", err)
		end
	end

	run_effects(entry, msg.effects, ctx)
	apply_status(entry, msg.status)
	if saved then
		cx:save()
	end
	cx:render()
end

return effects
