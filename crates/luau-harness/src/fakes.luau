local test = __test

function test.cx(pane)
	local cx = { pane = pane, cols = 100, rows = 30, calls = {} }
	local function rec(...)
		table.insert(cx.calls, { ... })
	end
	function cx:render() rec("render") end
	function cx:save() rec("save") end
	function cx:frame(ops) rec("frame", ops) end
	function cx:status(state, opts) rec("status", state, opts) end
	function cx:toast(level, text, sub) rec("toast", level, text, sub) end
	function cx:open(target) rec("open", target) end
	function cx:copy(text) rec("copy", text) end
	function cx:blob(bytes, mime)
		local id = tern.sha256(bytes)
		local actual = test.blob_ids[id] or id
		rec("blob", mime, actual)
		return actual
	end
	function cx:kinds()
		local out = {}
		for _, call in self.calls do
			table.insert(out, call[1])
		end
		return table.concat(out, ",")
	end
	return cx
end

function test.open(pane, saved)
	test.panes[pane] = true
	local cx = test.cx(pane)
	local state = test.blocks.knowledge.init(cx, {}, saved)
	return cx, state
end

function test.window_cx()
	local cx = { calls = {} }
	cx.layout = {
		new_tab = function(_, launch)
			table.insert(test.tabs, launch)
			return test.new_tab_result
		end,
	}
	cx.settings = {
		list = function()
			return table.clone(test.settings)
		end,
		get = function(_, key)
			return test.settings[key]
		end,
	}
	cx.session = {
		pane = function(_, pane)
			return test.pane_info[pane]
		end,
	}
	function cx:toast(level, text, sub)
		table.insert(test.toasts, { level = level, text = text, sub = sub })
	end
	function cx:run(pane, text)
		table.insert(test.runs, { pane = pane, text = text })
	end
	return cx
end
