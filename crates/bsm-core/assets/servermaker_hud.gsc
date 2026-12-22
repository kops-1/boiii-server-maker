// Boiii Server Maker - on-screen info, feed lines and announcements for BOIII Zombies servers.
//
// Switched on by dvars that Boiii Server Maker writes into the server config:
//   bsm_hud_zombies       1 = each player sees the zombies left this round
//   bsm_hud_health        1 = each player sees their own health
//   bsm_hud_timers        1 = each player sees the time of this round and of the game
//   bsm_hud_round         1 = a banner with the round number when a round starts
//   bsm_feed_joins        1 = a feed line when a player joins or leaves
//   bsm_feed_downs        1 = a feed line when a player goes down, is revived or bleeds out
//   bsm_feed_powerups     1 = a feed line when a power-up drops
//   bsm_hud_style         look: classic, blood, neon, gold, toxic or ghost
//   bsm_hud_position      left or right: where the on-screen info sits
//   bsm_hud_size          small, normal or large
//   bsm_hud_title         a line above the on-screen info; empty = none
//   bsm_welcome           shown to each player on their first spawn; empty = none
//   bsm_messages          messages separated by | shown to everyone in turn; empty = none
//   bsm_messages_minutes  minutes between two messages
//
// Everything here only reads the game's own state and notifies, so on a map
// without something (for example its own round system) that part shows
// nothing or stays quiet. Numbers use SetValue, which needs no new text
// strings from the engine; the labels are a handful of fixed texts.
#using scripts\shared\ai\zombie_utility;

autoexec function main()
{
    if (isdefined(level.bsm_hud_running))
    {
        return;
    }
    level.bsm_hud_running = true;
    SetDvar("bsm_hud_loaded", "1");

    level.bsm_hud_zombies = GetDvarInt("bsm_hud_zombies") != 0;
    level.bsm_hud_health = GetDvarInt("bsm_hud_health") != 0;
    level.bsm_hud_timers = GetDvarInt("bsm_hud_timers") != 0;
    level.bsm_feed_joins = GetDvarInt("bsm_feed_joins") != 0;
    level.bsm_feed_downs = GetDvarInt("bsm_feed_downs") != 0;
    level.bsm_welcome = GetDvarString("bsm_welcome");
    level.bsm_hud_title = GetDvarString("bsm_hud_title");
    level.bsm_hud_game_start = undefined;
    level.bsm_theme = bsm_hud_theme(GetDvarString("bsm_hud_style"), GetDvarString("bsm_hud_position"), GetDvarString("bsm_hud_size"));

    level thread bsm_hud_on_connect();
    level thread bsm_hud_round_watch(GetDvarInt("bsm_hud_round") != 0);
    if (GetDvarInt("bsm_feed_powerups") != 0)
    {
        level thread bsm_feed_powerups();
    }
    if (GetDvarString("bsm_messages") != "")
    {
        level thread bsm_hud_messages(GetDvarString("bsm_messages"), GetDvarInt("bsm_messages_minutes"));
    }
}

bsm_hud_on_connect()
{
    level endon("end_game");
    for (;;)
    {
        level waittill("connected", player);
        if (level.bsm_feed_joins)
        {
            bsm_hud_feed(player.name + " joined");
            player thread bsm_feed_leave();
        }
        player thread bsm_hud_player();
    }
}

bsm_hud_player()
{
    self endon("disconnect");
    self waittill("spawned_player");
    if (isdefined(self.bsm_hud_started))
    {
        return;
    }
    self.bsm_hud_started = true;

    if (level.bsm_feed_downs)
    {
        self thread bsm_feed_downs();
    }
    if (level.bsm_hud_zombies || level.bsm_hud_health || level.bsm_hud_timers || level.bsm_hud_title != "")
    {
        self thread bsm_hud_info();
    }
    if (level.bsm_welcome != "")
    {
        wait 3;
        self iprintlnbold(level.bsm_theme.code + level.bsm_welcome);
    }
}

// A line in every player's kill feed (top left), in the style's colour.
bsm_hud_feed(text)
{
    players = GetPlayers();
    foreach (player in players)
    {
        player iprintln(level.bsm_theme.code + text);
    }
}

// ------------------------------------------------------------------ styles
//
// Colours are red, green, blue from 0 to 1. The host app has the same
// table (bsm-core hud_style.rs); a unit test keeps them in step.

bsm_hud_theme(style, position, size)
{
    t = SpawnStruct();
    t.panel = undefined;
    t.panel_alpha = 0;
    t.alpha = 0.95;
    switch (style)
    {
        case "blood":
            t.label = (0.85, 0.25, 0.2);
            t.value = (1, 0.9, 0.85);
            t.accent = (0.9, 0.05, 0.05);
            t.panel = (0.08, 0, 0);
            t.panel_alpha = 0.55;
            t.code = "^1";
            break;
        case "neon":
            t.label = (0.2, 0.85, 1);
            t.value = (0.85, 1, 1);
            t.accent = (1, 0.25, 0.85);
            t.panel = (0, 0.04, 0.12);
            t.panel_alpha = 0.55;
            t.code = "^5";
            break;
        case "gold":
            t.label = (0.85, 0.7, 0.3);
            t.value = (1, 0.95, 0.8);
            t.accent = (1, 0.8, 0.2);
            t.panel = (0.06, 0.05, 0);
            t.panel_alpha = 0.5;
            t.code = "^3";
            break;
        case "toxic":
            t.label = (0.45, 1, 0.3);
            t.value = (0.9, 1, 0.85);
            t.accent = (0.55, 1, 0.15);
            t.panel = (0, 0.08, 0);
            t.panel_alpha = 0.5;
            t.code = "^2";
            break;
        case "ghost":
            t.label = (1, 1, 1);
            t.value = (1, 1, 1);
            t.accent = (1, 1, 1);
            t.alpha = 0.55;
            t.code = "^7";
            break;
        case "classic":
        default:
            t.label = (0.75, 0.75, 0.75);
            t.value = (1, 1, 1);
            t.accent = (0.85, 0.1, 0.1);
            t.alpha = 0.9;
            t.code = "";
            break;
    }
    switch (size)
    {
        case "small":
            t.scale = 1;
            t.row = 14;
            t.column = 80;
            break;
        case "large":
            t.scale = 1.5;
            t.row = 20;
            t.column = 110;
            break;
        default:
            t.scale = 1.2;
            t.row = 16;
            t.column = 90;
            break;
    }
    t.right = position == "right";
    t.width = t.column + 70;
    return t;
}

// ------------------------------------------------------------------ on-screen info

// Zombies still to come this round plus those alive now; undefined when
// the map does not use the base game's round counter.
bsm_hud_zombies_left()
{
    if (!isdefined(level.zombie_total) || !isdefined(level.zombie_team))
    {
        return undefined;
    }
    return level.zombie_total + zombie_utility::get_current_zombie_count();
}

// Seconds since the first round started (0 before that).
bsm_hud_game_seconds()
{
    if (!isdefined(level.bsm_hud_game_start))
    {
        return 0;
    }
    return Int((GetTime() - level.bsm_hud_game_start) / 1000);
}

// Left edge of the info block, from the side of the screen it sits on.
bsm_hud_left()
{
    if (level.bsm_theme.right)
    {
        return -20 - level.bsm_theme.width;
    }
    return 20;
}

// One label and one number, under each other from the top.
bsm_hud_row(row, label)
{
    t = level.bsm_theme;
    y = 20 + row * t.row;
    name = NewClientHudElem(self);
    bsm_hud_style(name, bsm_hud_left(), y);
    name.color = t.label;
    name SetText(label);
    value = NewClientHudElem(self);
    bsm_hud_style(value, bsm_hud_left() + t.column, y);
    value.color = t.value;
    value SetValue(0);
    return value;
}

// The title line above the info, in the accent colour.
bsm_hud_title_line()
{
    title = NewClientHudElem(self);
    bsm_hud_style(title, bsm_hud_left(), 20);
    title.color = level.bsm_theme.accent;
    title.fontScale = level.bsm_theme.scale + 0.1;
    title SetText(level.bsm_hud_title);
}

// The style's panel behind rows rows of info (none for some styles).
bsm_hud_panel(rows)
{
    t = level.bsm_theme;
    if (!isdefined(t.panel) || rows == 0)
    {
        return;
    }
    panel = NewClientHudElem(self);
    bsm_hud_style(panel, bsm_hud_left() - 8, 14);
    panel.color = t.panel;
    panel.alpha = t.panel_alpha;
    panel.sort = 4;
    panel.foreground = false;
    panel SetShader("white", t.width + 16, rows * t.row + 12);
}

bsm_hud_style(elem, x, y)
{
    if (level.bsm_theme.right)
    {
        elem.horzAlign = "right";
    }
    else
    {
        elem.horzAlign = "left";
    }
    elem.vertAlign = "top";
    elem.alignX = "left";
    elem.alignY = "top";
    elem.x = x;
    elem.y = y;
    elem.fontScale = level.bsm_theme.scale;
    elem.alpha = level.bsm_theme.alpha;
    elem.sort = 5;
    elem.foreground = true;
    elem.hidewheninmenu = true;
    elem.color = (1, 1, 1);
}

bsm_hud_info()
{
    self endon("disconnect");
    zombies = undefined;
    health = undefined;
    row = 0;
    if (level.bsm_hud_title != "")
    {
        self bsm_hud_title_line();
        row++;
    }
    if (level.bsm_hud_zombies)
    {
        zombies = self bsm_hud_row(row, "Zombies left");
        row++;
    }
    if (level.bsm_hud_health)
    {
        health = self bsm_hud_row(row, "Health");
        row++;
    }
    if (level.bsm_hud_timers)
    {
        round_time = self bsm_hud_row(row, "Round time");
        row++;
        game_time = self bsm_hud_row(row, "Game time");
        row++;
        game_time SetTimerUp(bsm_hud_game_seconds());
        round_time SetTimerUp(0);
        self thread bsm_hud_round_timer(round_time);
    }
    self bsm_hud_panel(row);
    for (;;)
    {
        if (isdefined(zombies))
        {
            left = bsm_hud_zombies_left();
            if (isdefined(left))
            {
                zombies SetValue(left);
            }
        }
        if (isdefined(health) && isdefined(self.health))
        {
            health SetValue(self.health);
        }
        wait 0.5;
    }
}

// Restarts the round timer when a round starts.
bsm_hud_round_timer(elem)
{
    self endon("disconnect");
    for (;;)
    {
        level waittill("start_of_round");
        elem SetTimerUp(0);
    }
}

// Notes when the first round starts and shows the round banner if wanted.
bsm_hud_round_watch(banner)
{
    level endon("end_game");
    for (;;)
    {
        level waittill("start_of_round");
        if (!isdefined(level.bsm_hud_game_start))
        {
            level.bsm_hud_game_start = GetTime();
        }
        if (banner && isdefined(level.round_number))
        {
            level thread bsm_hud_banner(level.round_number);
        }
    }
}

// "ROUND 12" in the middle of the screen for a few seconds.
bsm_hud_banner(round)
{
    level notify("bsm_hud_banner");
    level endon("bsm_hud_banner");
    if (isdefined(level.bsm_banner_label))
    {
        level.bsm_banner_label Destroy();
        level.bsm_banner_value Destroy();
    }
    label = bsm_hud_banner_elem("right", -6);
    label SetText("ROUND");
    value = bsm_hud_banner_elem("left", 6);
    value SetValue(round);
    level.bsm_banner_label = label;
    level.bsm_banner_value = value;
    label FadeOverTime(0.5);
    value FadeOverTime(0.5);
    label.alpha = 1;
    value.alpha = 1;
    wait 3;
    label FadeOverTime(1);
    value FadeOverTime(1);
    label.alpha = 0;
    value.alpha = 0;
    wait 1;
    label Destroy();
    value Destroy();
    level.bsm_banner_label = undefined;
    level.bsm_banner_value = undefined;
}

bsm_hud_banner_elem(align, x)
{
    elem = NewHudElem();
    elem.horzAlign = "center";
    elem.vertAlign = "middle";
    elem.alignX = align;
    elem.alignY = "middle";
    elem.x = x;
    elem.y = -90;
    elem.fontScale = 2.5;
    elem.alpha = 0;
    elem.sort = 25;
    elem.foreground = true;
    elem.hidewheninmenu = true;
    elem.color = level.bsm_theme.accent;
    return elem;
}

// ------------------------------------------------------------------ feed lines

bsm_feed_leave()
{
    name = self.name;
    self waittill("disconnect");
    bsm_hud_feed(name + " left");
}

bsm_feed_downs()
{
    self endon("disconnect");
    self thread bsm_feed_revived();
    self thread bsm_feed_bled_out();
    last = -10000;
    for (;;)
    {
        self waittill("player_downed");
        // The game may send this twice for one down.
        if (GetTime() - last > 1000)
        {
            bsm_hud_feed(self.name + " is down");
        }
        last = GetTime();
    }
}

bsm_feed_revived()
{
    self endon("disconnect");
    last = -10000;
    for (;;)
    {
        self waittill("player_revived", reviver);
        if (GetTime() - last > 1000)
        {
            if (isdefined(reviver) && IsPlayer(reviver) && reviver != self)
            {
                bsm_hud_feed(reviver.name + " revived " + self.name);
            }
            else
            {
                bsm_hud_feed(self.name + " is back up");
            }
        }
        last = GetTime();
    }
}

bsm_feed_bled_out()
{
    self endon("disconnect");
    for (;;)
    {
        self waittill("bled_out");
        bsm_hud_feed(self.name + " bled out");
    }
}

bsm_feed_powerups()
{
    level endon("end_game");
    for (;;)
    {
        level waittill("powerup_dropped", powerup);
        if (isdefined(powerup) && isdefined(powerup.powerup_name))
        {
            bsm_hud_feed("Power-up: " + bsm_powerup_title(powerup.powerup_name));
        }
    }
}

// "full_ammo" -> "Max Ammo"; unknown names lose their underscores.
bsm_powerup_title(name)
{
    switch (name)
    {
        case "full_ammo":
            return "Max Ammo";
        case "insta_kill":
            return "Insta-Kill";
        case "double_points":
            return "Double Points";
        case "nuke":
            return "Nuke";
        case "carpenter":
            return "Carpenter";
        case "fire_sale":
            return "Fire Sale";
        case "free_perk":
            return "Free Perk";
        case "minigun":
            return "Death Machine";
        case "bonus_points_player":
        case "bonus_points_team":
            return "Bonus Points";
    }
    words = StrTok(name, "_");
    title = "";
    foreach (word in words)
    {
        if (title != "")
        {
            title = title + " ";
        }
        title = title + word;
    }
    return title;
}

// ------------------------------------------------------------------ announcements

// Shows the messages one after another, one every few minutes, in the
// middle of every player's screen.
bsm_hud_messages(text, minutes)
{
    level endon("end_game");
    messages = StrTok(text, "|");
    if (messages.size == 0)
    {
        return;
    }
    if (minutes < 1)
    {
        minutes = 5;
    }
    next = 0;
    for (;;)
    {
        wait minutes * 60;
        players = GetPlayers();
        if (players.size == 0)
        {
            continue;
        }
        foreach (player in players)
        {
            player iprintlnbold(level.bsm_theme.code + messages[next]);
        }
        next = (next + 1) % messages.size;
    }
}
