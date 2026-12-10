--!strict
-- The graph page is a web view whose only way out is a link. The window claims
-- `tern-knowledge:` links and types them into the block's pane between two
-- private-use marks; the host collects that run instead of treating it as keys.
local Link = {}

Link.SCHEME = "tern-knowledge:"
Link.START = "\u{E000}"
Link.STOP = "\u{E001}"

local MAX_PAYLOAD = 4096
local ACTIONS = { open = "g.open", neighborhood = "g.neighborhood" }

-- Percent-encoded ASCII only: nothing the page sends can type a control key.
function Link.typed(url: string): string?
	if string.sub(url, 1, #Link.SCHEME) ~= Link.SCHEME then
		return nil
	end
	local payload = string.sub(url, #Link.SCHEME + 1)
	if #payload > MAX_PAYLOAD or string.find(payload, "[^%w%-%._~%%%?=&]") then
		return nil
	end
	return Link.START .. payload .. Link.STOP
end

local function decode(text: string): string
	return (string.gsub(text, "%%(%x%x)", function(hex)
		return string.char(tonumber(hex, 16) :: number)
	end))
end

function Link.action(payload: string): (string?, string?)
	local verb, query = string.match(payload, "^(%a+)%??(.*)$")
	local act = if verb then ACTIONS[verb] else nil
	if act == nil then
		return nil, nil
	end
	local value = string.match(query or "", "^p=(.*)$")
	return act, if value then decode(value) else nil
end

-- A run only ever holds payload characters, so anything else ends it: a
-- lost stop mark cannot swallow the user's typing.
function Link.part(text: any): boolean
	return type(text) == "string" and #text == 1 and string.find(text, "[%w%-%._~%%%?=&]") ~= nil
end

function Link.too_long(parts: { string }): boolean
	return #parts >= MAX_PAYLOAD
end

return Link
