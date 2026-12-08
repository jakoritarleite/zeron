-- Each time a settings page opens, a visit (screens/visits, as setup's steps have them): what a page asks Zeron as it opens (your profile, the members, this Mac's

local route = require("@app/screens/shell/route")
local Visits = require("@app/screens/visits")

local v = Visits.new("settings", function(): string?
	return if route.settings_open:get() then route.settings_page:get() else nil
end)

return {
	visit = v.visit,
	once = v.once,
	again = v.again,
}
