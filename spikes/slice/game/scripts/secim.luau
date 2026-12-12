-- Choice script for the opening choice (rowl.script on_choice).
-- The engine calls the returned function with the option UUID.
-- Engine API: get(name) reads a story variable, set(name, value) writes it.

local GUVEN_OPTION = "0192a6c0-0000-7000-8000-000000000030"
local YALNIZ_OPTION = "0192a6c0-0000-7000-8000-000000000031"

local function on_choice(option_id)
	if option_id == GUVEN_OPTION then
		set("trusted", true)
		set("affinity_margot", get("affinity_margot") + 2)
	elseif option_id == YALNIZ_OPTION then
		set("trusted", false)
	end
end

return on_choice
