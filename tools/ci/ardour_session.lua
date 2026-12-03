-- Run by ardourN-lua, once to save the session and in a new DAW process to reopen it.
local mode, directory = arg[1], arg[2]
local session_name = "Granular qualification"
local track_name = "ElectroBow test input"
local api = ARDOUR.LuaAPI
local time = Temporal.timepos_t
local product = "ElectroBow Granular"

local function add_plugin(session, route, name, kind, index)
    local processor = api.new_plugin(session, name, kind, "")
    assert(not processor:isnil(), "Ardour could not load " .. name)
    assert(route:add_processor_by_index(processor, index, nil, true) == 0,
        "Ardour could not insert " .. name)
    return processor
end

local function find_controls(proc)
    local plugin = proc:to_plugininsert():plugin(0)
    assert(plugin:get_info().name == product, "Restored a different plugin")
    local found = {}
    for i = 0, plugin:parameter_count() - 1 do
        local port = plugin:nth_parameter(i, false)
        found[plugin:parameter_label(port)] = i
    end
    for _, label in ipairs({"Attack", "Sustain", "Release", "Tail", "Sensitivity", "Attack Response",
            "Dynamics", "Persistence", "Freeze"}) do
        assert(found[label], "Missing host parameter: " .. label)
    end
    for _, prefix in ipairs({"A ", "B "}) do
        for _, suffix in ipairs({"Grain Size", "Density", "Position", "Drift", "Overlap",
                "Texture", "Release", "Level"}) do
            assert(found[prefix .. suffix], "Missing host parameter: " .. prefix .. suffix)
        end
    end
    return found
end

local function automation_control(proc, index)
    local insert = proc:to_plugininsert()
    local port = insert:plugin(0):nth_parameter(index, false)
    return insert:to_automatable():automation_control(Evoral.Parameter(ARDOUR.AutomationType.PluginAutomation, 0, port), false)
end

local function at_fraction(desc, fraction)
    return desc.lower + (desc.upper - desc.lower) * fraction
end

local function check_value(actual, expected)
    assert(math.abs(actual - expected) < 0.0001, string.format("Expected %.6f; got %.6f", expected, actual))
end

local session
if mode == "create" then
    session = assert(create_session(directory, session_name, 48000))
    local routes = session:new_audio_track(2, 2, ARDOUR.RouteGroup(), 1, track_name,
        ARDOUR.PresentationInfo.max_order, ARDOUR.TrackMode.Normal, true)
    local track = routes:front()
    -- This stock generator sends two channels of nonzero audio through the fresh plugin.
    add_plugin(session, track, "ACE Noise", ARDOUR.PluginType.Lua, 0)
    local proc = add_plugin(session, track, product, ARDOUR.PluginType.VST3, 1)
    local p = find_controls(proc)
    local _, _, level = api.plugin_automation(proc, p["B Level"])
    assert(api.set_processor_param(proc, p["B Level"], at_fraction(level, .37)))
    local _, curve, pos = api.plugin_automation(proc, p["A Position"])
    curve:add(time(0), at_fraction(pos, .2), false, false)
    curve:add(time(48000), at_fraction(pos, .8), false, false)
    automation_control(proc, p["A Position"]):set_automation_state(ARDOUR.AutoState.Play)
    session:locations():add_range(time(0), time(96000)):set_name("Two second export")
    assert(session:save_state("") == 0, "Session save failed")
elseif mode == "verify" then
    session = assert(load_session(directory, session_name))
    local track = session:route_by_name(track_name)
    assert(not track:isnil(), "Track missing after restore")
    local proc = track:nth_plugin(1)
    assert(not proc:isnil(), "VST3 insert missing after restore")
    local p = find_controls(proc)
    local _, _, level = api.plugin_automation(proc, p["B Level"])
    local value = api.get_processor_param(proc, p["B Level"], false)
    check_value(value, at_fraction(level, .37))
    local _, curve, pos = api.plugin_automation(proc, p["A Position"])
    assert(automation_control(proc, p["A Position"]):automation_state() == ARDOUR.AutoState.Play, "Automation playback was not restored")
    check_value(curve:eval(time(0)), at_fraction(pos, .2))
    check_value(curve:eval(time(48000)), at_fraction(pos, .8))
else
    error("Expected create or verify")
end
