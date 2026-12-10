--!strict
export type Entry = {
	pane: number,
	cx: any,
	view: any,
	title: string?,
	save: any,
	blobs: { [string]: string },
	remapped: boolean,
	timers: { [any]: boolean },
	link: { string }?,
}

local Panes = {}
Panes.__index = Panes

export type Panes = typeof(setmetatable({} :: { entries: { [number]: Entry } }, Panes))

function Panes.new(): Panes
	return setmetatable({ entries = {} }, Panes)
end

function Panes.add(self: Panes, cx: any, saved: any): Entry
	local entry: Entry = {
		pane = cx.pane,
		cx = cx,
		view = nil,
		title = nil,
		save = saved,
		blobs = {},
		remapped = false,
		timers = {},
		link = nil,
	}
	self.entries[cx.pane] = entry
	return entry
end

function Panes.get(self: Panes, pane: any): Entry?
	if type(pane) ~= "number" then
		return nil
	end
	return self.entries[pane]
end

function Panes.cancel_timers(entry: Entry)
	for handle in entry.timers do
		handle:cancel()
	end
	table.clear(entry.timers)
end

function Panes.remove(self: Panes, pane: number)
	local entry = self.entries[pane]
	if entry == nil then
		return
	end

	Panes.cancel_timers(entry)
	self.entries[pane] = nil
end

function Panes.each(self: Panes, fn: (entry: Entry) -> ())
	for _, entry in self.entries do
		fn(entry)
	end
end

function Panes.live(): { [number]: boolean }
	local live = {}
	for _, info in tern.pane.list() do
		live[info.pane] = true
	end
	return live
end

function Panes.sweep(self: Panes): { number }
	local live = Panes.live()
	local closed = {}
	for pane in self.entries do
		if not live[pane] then
			table.insert(closed, pane)
		end
	end

	for _, pane in closed do
		self:remove(pane)
	end
	return closed
end

return Panes
