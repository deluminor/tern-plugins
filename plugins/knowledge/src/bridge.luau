--!strict
local PROTOCOL = 1
local MAX_AUTO_RESTARTS = 5
local BASE_BACKOFF_MS = 500
local MAX_BACKOFF_MS = 30000
local STABLE_RUN_MS = 30000

export type Health = "idle" | "running" | "missing" | "stopped"

export type Hooks = {
	on_message: (msg: { [string]: any }) -> (),
	on_spawn: (recovering: boolean) -> (),
	on_health: () -> (),
}

local Bridge = {}
Bridge.__index = Bridge

export type Bridge = typeof(setmetatable(
	{} :: {
		bin: string,
		args: { string },
		hooks: Hooks,
		child: any,
		health: Health,
		reason: string?,
		retry_ms: number?,
		attempts: number,
		started_at: number,
		generation: number,
		restart_timer: any,
		closing: boolean,
	},
	Bridge
))

function Bridge.new(bin: string, args: { string }, hooks: Hooks): Bridge
	return setmetatable({
		bin = bin,
		args = args,
		hooks = hooks,
		child = nil,
		health = "idle" :: Health,
		reason = nil,
		retry_ms = nil,
		attempts = 0,
		started_at = 0,
		generation = 0,
		restart_timer = nil,
		closing = false,
	}, Bridge)
end

function Bridge.cancel_restart(self: Bridge)
	if self.restart_timer ~= nil then
		self.restart_timer:cancel()
		self.restart_timer = nil
	end
	self.retry_ms = nil
end

function Bridge.drop_child(self: Bridge)
	self.generation += 1
	local child = self.child
	self.child = nil
	if child ~= nil then
		child:kill()
	end
end

function Bridge.fail(self: Bridge, health: Health, reason: string?)
	self:drop_child()
	self.health = health
	self.reason = reason
	self.hooks.on_health()
end

function Bridge.ensure(self: Bridge)
	if self.child ~= nil or self.closing then
		return
	end
	self:cancel_restart()

	if not tern.fs.exists(self.bin) then
		tern.log.warn("knowledge: helper binary missing at " .. self.bin)
		self:fail("missing", nil)
		return
	end

	self.generation += 1
	local generation = self.generation
	local ok, child = pcall(tern.process.spawn, { self.bin, table.unpack(self.args) }, {
		split = "lines",
		stdout = function(line: string)
			if generation == self.generation then
				self:receive(line)
			end
		end,
		stderr = function(line: string)
			tern.log.warn("knowledge-helper: " .. line)
		end,
		exit = function(result: any)
			if generation == self.generation then
				self:exited(result)
			end
		end,
	})
	if not ok then
		self:fail("stopped", "The helper could not start: " .. tostring(child))
		return
	end

	local recovering = self.health ~= "idle"
	self.child = child
	self.health = "running"
	self.reason = nil
	self.started_at = tern.now()
	self:send({ t = "hello", protocol = PROTOCOL })
	self.hooks.on_spawn(recovering)
end

function Bridge.receive(self: Bridge, line: string)
	local ok, msg = pcall(tern.json.decode, line)
	if not ok or type(msg) ~= "table" or type(msg.t) ~= "string" then
		tern.log.warn("knowledge: ignored malformed helper line")
		return
	end

	if msg.t == "ready" then
		if msg.protocol ~= PROTOCOL then
			local reason = string.format(
				"The helper speaks protocol %s, the plugin needs %d. Rebuild it: scripts/build.sh",
				tostring(msg.protocol),
				PROTOCOL
			)
			self:fail("stopped", reason)
		end
		return
	end

	self.hooks.on_message(msg)
end

function Bridge.exited(self: Bridge, result: any)
	self.child = nil
	if self.closing then
		return
	end

	if tern.now() - self.started_at >= STABLE_RUN_MS then
		self.attempts = 0
	end
	self.attempts += 1
	self.health = "stopped"
	self.reason = string.format("The helper exited with status %s.", tostring(result.status))

	if self.attempts <= MAX_AUTO_RESTARTS then
		local delay = math.min(BASE_BACKOFF_MS * 2 ^ (self.attempts - 1), MAX_BACKOFF_MS)
		self.retry_ms = delay
		self.restart_timer = tern.timer(delay, function()
			self.restart_timer = nil
			self:ensure()
		end)
	end
	self.hooks.on_health()
end

function Bridge.send(self: Bridge, msg: { [string]: any }): boolean
	local child = self.child
	if child == nil then
		return false
	end

	local ok, err = pcall(child.write, child, tern.json.encode(msg) .. "\n")
	if not ok then
		tern.log.warn("knowledge: helper write failed: " .. tostring(err))
	end
	return ok
end

function Bridge.restart(self: Bridge)
	self.attempts = 0
	self:cancel_restart()
	self:ensure()
end

function Bridge.shutdown(self: Bridge)
	self.closing = true
	self:cancel_restart()
	self:drop_child()
end

return Bridge
