--!strict
local Link = require("./src/link")

local BLOCK_KIND = "knowledge.knowledge"

local motion_key: string? = nil

-- The plugin docs do not name the Reduce Motion preference, so its dotted key is found among the settings leaves.
local function find_motion_key(cx: any): string?
	if motion_key ~= nil then
		return motion_key
	end

	for key in cx.settings:list() do
		if key == "reduce_motion" or string.match(key, "%.reduce_motion$") ~= nil then
			motion_key = key
			return key
		end
	end
	return nil
end

local function as_reduce_motion(value: any): boolean?
	if type(value) == "boolean" then
		return value
	elseif value == "on" or value == "true" then
		return true
	elseif value == "off" or value == "false" then
		return false
	end
	return nil
end

local function mirror_reduce_motion(cx: any)
	local ok, err = pcall(function()
		local key = find_motion_key(cx)
		local wanted = if key ~= nil then as_reduce_motion(cx.settings:get(key)) else nil
		if tern.kv.get("reduce_motion") ~= wanted then
			tern.kv.set("reduce_motion", wanted)
		end
	end)
	if not ok then
		tern.log.warn("knowledge: reduce motion mirror failed: " .. tostring(err))
	end
end

tern.command({
	id = "open",
	title = "Open Knowledge",
	icon = "brain",
	keys = { "cmd+alt+k" },
	run = function(cx: any)
		if cx.layout:new_tab({ block = BLOCK_KIND }) == nil then
			cx:toast("error", "Knowledge is not ready", "Reload plugins, then try again.")
		end
	end,
})

tern.on("window_start", function(cx: any)
	mirror_reduce_motion(cx)
end)

tern.on("focus", function(_ev: any, cx: any)
	mirror_reduce_motion(cx)
end)

tern.route.link(function(link: any, cx: any): any
	local typed = Link.typed(link.url)
	if typed == nil then
		return nil
	end

	local pane = if link.pane ~= nil then cx.session:pane(link.pane) else nil
	if pane ~= nil and pane.block == BLOCK_KIND then
		cx:run(link.pane, typed)
	end
	return { handled = true }
end)
