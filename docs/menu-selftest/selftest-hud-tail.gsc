
// ---------------------------------------------------------------- self-test
// Test harness only (never shipped): appended to a copy of
// servermaker_hud.gsc. Waits for a player (the menu self-test's bot), runs
// the HUD script's own functions and reports through dvars read over rcon.

bsm_hud_selftest()
{
    if (GetDvarInt("bsm_selftest") == 0)
    {
        return;
    }
    SetDvar("bsm_t_hud", "waiting");
    for (i = 0; i < 2400; i++)
    {
        players = GetPlayers();
        if (players.size > 0 && isdefined(players[0].bsm_hud_started))
        {
            break;
        }
        wait 0.1;
    }
    players = GetPlayers();
    if (players.size == 0 || !isdefined(players[0].bsm_hud_started))
    {
        SetDvar("bsm_t_hud", "no player");
        return;
    }
    wait 2;
    left = bsm_hud_zombies_left();
    if (!isdefined(left))
    {
        left = "undefined";
    }
    SetDvar("bsm_t_hud", "started=" + isdefined(players[0].bsm_hud_started) + ",zombies=" + left + ",game_s=" + bsm_hud_game_seconds() + ",titles=" + bsm_powerup_title("full_ammo") + "/" + bsm_powerup_title("zombie_blood_x"));
    t = level.bsm_theme;
    SetDvar("bsm_t_theme", "right=" + t.right + ",scale=" + t.scale + ",row=" + t.row + ",panel=" + isdefined(t.panel) + ",title=" + level.bsm_hud_title);
    level thread bsm_hud_banner(7);
    wait 1;
    SetDvar("bsm_t_banner", isdefined(level.bsm_banner_label));
    bsm_hud_feed("Self-test feed line");
    wait 4;
    SetDvar("bsm_t_banner_gone", !isdefined(level.bsm_banner_label));
}
