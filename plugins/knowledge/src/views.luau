--!strict
local ui = tern.ui

local views = {}

views.RETRY = "bridge.retry"
views.RESTART = "bridge.restart"

function views.opening(): any
	return {
		main = ui.col({
			ui.node("spinner", { style = "dots", label = "Opening Knowledge…", grow = 1 }),
		}),
	}
end

function views.missing(): any
	return {
		main = ui.col({
			ui.node("empty", {
				icon = "warn",
				tone = "error",
				title = "Knowledge helper not found",
				text = "Build the helper: scripts/build.sh",
				grow = 1,
			}, {
				ui.button("Retry", { variant = "primary", icon = "redo", actions = { click = views.RETRY } }),
			}),
		}),
	}
end

function views.stopped(reason: string?, retry_ms: number?): any
	local text = reason or "The helper process ended."
	if retry_ms ~= nil then
		text = string.format("%s Restarting in %d s.", text, math.ceil(retry_ms / 1000))
	end

	return {
		main = ui.col({
			ui.node("empty", {
				icon = "warn",
				tone = "error",
				title = "Knowledge engine stopped",
				text = text,
				grow = 1,
			}, {
				ui.button("Restart", { variant = "primary", icon = "redo", actions = { click = views.RESTART } }),
			}),
		}),
	}
end

local function patch_one(view: { [string]: any }, op: any): boolean
	local at = op.at
	if type(at) ~= "table" or type(at[1]) ~= "string" then
		return false
	end

	local region = at[1]
	if #at == 1 and op.node ~= nil then
		view[region] = op.node
		return true
	end
	local parent: any = nil
	local index = 0
	local target: any = view[region]
	for i = 2, #at do
		if type(target) ~= "table" or type(target.c) ~= "table" then
			return false
		end
		parent, index = target, at[i] + 1
		target = target.c[index]
	end
	if type(target) ~= "table" then
		return false
	end

	if op.node ~= nil then
		parent.c[index] = op.node
		return true
	end
	if type(op.set) == "table" then
		target.p = target.p or {}
		for key, value in op.set do
			target.p[key] = value
		end
	end
	if type(op.unset) == "table" and target.p ~= nil then
		for _, key in op.unset do
			target.p[key] = nil
		end
	end
	return true
end

function views.apply_patch(view: { [string]: any }, ops: { any }): boolean
	for _, op in ops do
		if not patch_one(view, op) then
			return false
		end
	end
	return true
end

return views
