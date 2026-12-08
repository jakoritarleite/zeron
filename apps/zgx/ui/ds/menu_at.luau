local ContextMenu = require("@self/context_menu")

local M = {}

export type Entry = ContextMenu.Entry

type Host = { open_at: (x: number, y: number) -> boolean, here: (() -> boolean)? }

local hosts: { Host } = {}
local pending: { Entry } = {}

local function rows(entries: { Entry }): { Node }
	local out: { Node } = {}
	for _, e in entries do
		if e.label and not e.disabled then
			table.insert(out, ui.menu_item { label = e.label, on_click = e.on_select })
		end
	end
	return out
end

function M.show(e: PointerEvent, entries: { Entry }?): { Node }?
	if not entries or #entries == 0 then
		return nil
	end
	-- The window in front takes it: the last host whose `here` holds, else the last that has none (the main window's).
	local host: Host?, fallback: Host? = nil, nil
	for i = #hosts, 1, -1 do
		local h = hosts[i]
		if h.here and h.here() then
			host = h
			break
		elseif not h.here and not fallback then
			fallback = h
		end
	end
	host = host or fallback
	if host then
		pending = entries
		host.open_at(e.x, e.y)
		return nil
	end
	return rows(entries)
end

function M.Host(props: { here: (() -> boolean)? }?): Node
	local here = if props then props.here else nil
	local function opener(open_at: (x: number, y: number) -> boolean)
		local host: Host = { open_at = open_at, here = here }
		table.insert(hosts, host)
		ui.on_cleanup(function()
			local i = table.find(hosts, host)
			if i then
				table.remove(hosts, i)
			end
		end)
	end
	return ContextMenu {
		items = function(): { Entry }?
			return pending
		end,
		hook = opener,
		absolute = true,
		left = 0,
		top = 0,
		w = 0,
		h = 0,
		pointer_events = "none",
	}
end

return M
