// Boiii Server Maker - display settings on the players' games for BOIII Zombies servers.
//
// Switched on by dvars that Boiii Server Maker writes into the server config:
//   bsm_fog_off  1 = ask every player's game to turn the fog off (r_fog 0)
//   bsm_dof_off  1 = ask every player's game not to blur the view when
//                    aiming down sights (r_dof_enable 0)
//
// This uses setclientdvar, which BOIII 3.1 and newer have. Boiii Server
// Maker only installs this file when the server's boiii.exe is new enough.
// A player's game applies the settings only when it is BOIII 3.1 or newer
// as well (older ones ignore them), and puts its own values back when the
// player leaves the game. BOIII lets servers set exactly these dvars because
// it made them changeable on the player's side.

autoexec function main()
{
    if (isdefined(level.bsm_display_running))
    {
        return;
    }
    level.bsm_display_fog = GetDvarInt("bsm_fog_off") != 0;
    level.bsm_display_dof = GetDvarInt("bsm_dof_off") != 0;
    if (!level.bsm_display_fog && !level.bsm_display_dof)
    {
        return;
    }
    level.bsm_display_running = true;
    SetDvar("bsm_display_loaded", "1");
    level thread bsm_display_on_connect();
}

bsm_display_on_connect()
{
    for (;;)
    {
        level waittill("connected", player);
        player thread bsm_display_player();
    }
}

// Sent again on every spawn, in case the player's game reset them.
bsm_display_player()
{
    self endon("disconnect");
    for (;;)
    {
        self waittill("spawned_player");
        if (level.bsm_display_fog)
        {
            self setclientdvar("r_fog 0");
        }
        if (level.bsm_display_dof)
        {
            self setclientdvar("r_dof_enable 0");
        }
    }
}
