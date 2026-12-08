-- Settings, in a window of its own (as Rex's and System Settings' are): open while the route's `settings_open` is, at its `settings_page`. The route declares it, as it loads.

local ds = require("@ds")
local locale = require("@ds/locale")
local material = require("@ds/material")
local MenuAt = require("@ds/menu_at")
local control = require("@ds/control")
local boundary = require("@app/screens/shell/boundary")

return function(route: any)
	local function in_front(): boolean
		return route.settings_active:get()
	end
	ui.window {
		id = "settings",
		title = locale.s("settings.shell.heading"),
		width = 960,
		height = 680,
		min_width = 720,
		min_height = 480,
		frame_autosave = "zeron-settings",
		tabbing = "disallowed",
		open = route.settings_open,
		function(win: any): Node
			ui.effect(function()
				route.settings_active:set(win.active:get())
			end)
			return ui.column {
				id = "settings-window",
				-- Its controls the system's (Liquid Glass), where the build has them; popups inside draw their own.
				provide = if (control :: any).NATIVE then { [(control :: any).NATIVE] = true } else nil,
				w_full = true,
				h_full = true,
				theme = function()
					return ds.look.window_theme()
				end,
				bg = function(): string
					-- The window's own translucency: a template may split it from its glass's.
					local window = (material :: any).window_see_through or material.see_through
					return if window() then "$background" else "$zeron.window"
				end,
				focusable = true,
				focus = { outline = 0 },
				on_mount = function(el)
					el:focus()
				end,
				on_key = function(e): boolean
					if e.key == "Escape" and not (e.shift or e.cmd or e.alt or e.ctrl) then
						route.leave_settings()
						return true
					end
					return false
				end,
				boundary.screen(boundary.named("shell.boundary.screen.settings"), "@app/screens/shell/settings", function(settings): Node
					return settings.View()
				end),
				-- What settings asks for shows here, not behind it in the main window: toasts and menus while this window is in front, the project editor when settings opened it.
				ds.toast.Host { front = in_front },
				MenuAt.Host { here = in_front },
				boundary.screen(boundary.named("shell.boundary.screen.settings"), "@app/screens/shell/project_editor", function(editor): Node
					return editor.Dialog("settings")
				end, { pass = true }),
			}
		end,
	}
end
