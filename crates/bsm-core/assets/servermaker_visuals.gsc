// Boiii Server Maker - map looks for BOIII Zombies servers.
//
// Switched on by a dvar that Boiii Server Maker writes into the server config:
//   bsm_map_look  bw, negative, flare or turned: every player sees that colour
//                 grade on maps that have it; empty = the map's normal look
//
// A server can only switch to a vision set that the map itself registered,
// on the server and in the players' game (their own copy of the map's
// client scripts). Shadows of Evil registers "zombie_noire"; Kino der Toten
// registers "cheat_bw_contrast", "cheat_bw_invert_contrast", "flare" and
// "zombie_turned". On a map without the chosen one, this script does
// nothing. Vision sets that fade in and out by themselves are skipped,
// because switching them on again would restart the fade.
#using scripts\shared\visionset_mgr_shared;

autoexec function main()
{
    if (isdefined(level.bsm_visuals_running) || GetDvarString("bsm_map_look") == "")
    {
        return;
    }
    level.bsm_visuals_running = true;
    level.bsm_map_look = GetDvarString("bsm_map_look");
    SetDvar("bsm_visuals_loaded", "1");
    level thread bsm_visuals_on_connect();
}

// The vision sets that give a look, in the order they are tried.
bsm_visuals_names(look)
{
    names = [];
    switch (look)
    {
        case "bw":
            names[0] = "zombie_noire";
            names[1] = "cheat_bw_contrast";
            break;
        case "negative":
            names[0] = "cheat_bw_invert_contrast";
            break;
        case "flare":
            names[0] = "flare";
            break;
        case "turned":
            names[0] = "zombie_turned";
            break;
    }
    return names;
}

// The first vision set of the look that this map registered, or undefined.
bsm_visuals_pick(look)
{
    if (!isdefined(level.vsmgr) || !isdefined(level.vsmgr["visionset"]) || !isdefined(level.vsmgr["visionset"].info))
    {
        return undefined;
    }
    names = bsm_visuals_names(look);
    foreach (name in names)
    {
        info = level.vsmgr["visionset"].info[name];
        if (isdefined(info) && isdefined(info.state) && !isdefined(info.state.lerp_thread))
        {
            return name;
        }
    }
    return undefined;
}

bsm_visuals_on_connect()
{
    for (;;)
    {
        level waittill("connected", player);
        player thread bsm_visuals_player();
    }
}

// Switches the look on and keeps it on: the map may turn it off again,
// and switching it on twice changes nothing.
bsm_visuals_player()
{
    self endon("disconnect");
    self waittill("spawned_player");
    name = bsm_visuals_pick(level.bsm_map_look);
    if (!isdefined(name))
    {
        return;
    }
    SetDvar("bsm_visuals_look", name);
    for (;;)
    {
        visionset_mgr::activate("visionset", name, self);
        wait 5;
    }
}
