param([string[]]$SetupArgs, [int]$MaxSeconds = 420, [switch]$InGame)
# Starts the test server with the given map/mod and the temporary self-test
# script, waits until the self-test reports "finished", prints its results.
# -InGame: switches on the Graphics and In-game options instead and runs
# self-test mode 5 (saves, chat commands, live commands, HUD script), then
# the CLI's live commands, and finally stops with the countdown.
$sp = $PSScriptRoot
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)   # the project folder
if (-not $env:BSM_DATA_DIR) { throw "Set BSM_DATA_DIR to an empty test folder first, e.g. D:\BSM-test-data" }
$ErrorActionPreference = 'Stop'
$bsm = Join-Path $root 'target\release\bsm.exe'
$srv = Join-Path ([IO.Path]::GetFullPath($env:BSM_DATA_DIR)) 'server\UnrankedServer'
if (-not (Test-Path -LiteralPath $bsm)) { throw 'Build the CLI first with cargo build --release --locked.' }
& $bsm stop | Out-Null
if ($LASTEXITCODE -ne 0) { throw 'Could not stop the test server.' }
$onoff = if ($InGame) { 'on' } else { 'off' }
$ingameArgs = @('--hud-zombies', $onoff, '--hud-health', $onoff, '--hud-timers', $onoff, '--hud-round', $onoff,
    '--feed-joins', $onoff, '--feed-downs', $onoff, '--feed-powerups', $onoff, '--dof-off', $onoff,
    '--fog-off', $onoff, '--live', $onoff, '--chat-saves', $onoff, '--save-announce', $onoff, '--save-on-stop', $onoff)
$look = if ($InGame) { 'bw' } else { 'none' }
$ingameArgs += @('--map-look', $look)
if ($InGame) {
    $ingameArgs += @('--countdown', '3', '--welcome', 'Self-test welcome', '--messages', 'Self-test one|Self-test two', '--messages-every', '1')
} else {
    $ingameArgs += @('--countdown', '0', '--welcome', 'none', '--messages', 'none')
}
& $bsm setup @SetupArgs --server-dir $srv --port 27045 --menu off --start-points 0 @ingameArgs | Select-String "^Map:|Linked|error|script|Fog"
if ($LASTEXITCODE -ne 0) { throw 'Test server setup failed.' }
New-Item -ItemType Directory -Path "$srv\boiii\custom_scripts\zm" -Force | Out-Null
$menu = [IO.File]::ReadAllText("$root\crates\bsm-core\assets\servermaker_menu.gsc")
$menu = $menu.Replace("`r`n", "`n"); $hook = "    level thread bsm_level_keep();`n"; if (-not $menu.Contains($hook)) { "hook missing"; exit 1 }
$tail = [IO.File]::ReadAllText("$sp\selftest-tail.gsc")
[IO.File]::WriteAllText("$srv\boiii\custom_scripts\zm\bsm_menu_selftest.gsc", $menu.Replace($hook, $hook + "    level thread bsm_selftest();`n") + $tail)
$mode = if ($InGame) { 5 } else { 1 }
if ($InGame) {
    $hud = [IO.File]::ReadAllText("$root\crates\bsm-core\assets\servermaker_hud.gsc").Replace("`r`n", "`n")
    $hudHook = "    level thread bsm_hud_on_connect();`n"; if (-not $hud.Contains($hudHook)) { "hud hook missing"; exit 1 }
    $hudTail = [IO.File]::ReadAllText("$sp\selftest-hud-tail.gsc")
    [IO.File]::WriteAllText("$srv\boiii\custom_scripts\zm\bsm_hud_selftest.gsc", $hud.Replace($hudHook, $hudHook + "    level thread bsm_hud_selftest();`n") + $hudTail)
} else {
    Remove-Item "$srv\boiii\custom_scripts\zm\bsm_hud_selftest.gsc" -ErrorAction SilentlyContinue
}
[IO.File]::WriteAllText("$srv\zone\servermaker_custom.cfg", "set rcon_password `"bsmtest`"`nset bsm_menu `"1`"`nset bsm_selftest `"$mode`"`n")
& $bsm start --wait 240 | Select-Object -Last 2
if ($LASTEXITCODE -ne 0) { throw 'Test server start failed.' }
$deadline = (Get-Date).AddSeconds($MaxSeconds); $stage = ""
while ((Get-Date) -lt $deadline) {
    Start-Sleep 20
    $stage = (& "$sp\rcon.ps1" -Port 27045 -Password bsmtest -Commands @("bsm_t_stage")) -join " "
    if ($stage -match '"(finished|no_bot|bot_never_spawned)') { break }
}
"stage: " + (($stage -replace '\^7.*', '') -replace '.*is: ', '')
& "$sp\rcon.ps1" -Port 27045 -Password bsmtest -Commands @("mapname","fs_game","workshop_id","bsm_t_menus","bsm_t_select","bsm_t_actions","bsm_t_points","bsm_t_perks","bsm_t_give","bsm_t_give_bad","bsm_t_pap","bsm_t_powerups","bsm_t_state") | ForEach-Object { ($_ -split "`n")[0] -replace '\^7', '' -replace ' default: .*', '' -replace '^print ', '  ' }
if ($InGame) {
    & "$sp\rcon.ps1" -Port 27045 -Password bsmtest -Commands @("bsm_t_chat","bsm_t_save2","bsm_t_chatsave","bsm_t_live","bsm_t_ack","bsm_t_countdown","bsm_t_status","bsm_hud_loaded","bsm_t_hud","bsm_t_theme","bsm_t_banner","bsm_t_banner_gone","bsm_visuals_loaded","bsm_visuals_look","bsm_display_loaded") | ForEach-Object { ($_ -split "`n")[0] -replace '\^7', '' -replace ' default: .*', '' -replace '^print ', '  ' }
    "live commands from the CLI:"
    & $bsm status | Select-String "In-game script|BOIII in server"
    & $bsm say "Self-test message from the app"
    Remove-Item "$srv\boiii\scriptdata\servermaker\save_3.txt" -ErrorAction SilentlyContinue
    & $bsm save 3
    "save_3.txt written: " + (Test-Path "$srv\boiii\scriptdata\servermaker\save_3.txt")
}
& $bsm status | Select-Object -Last 1
# The test server's own process (another BOIII, such as a game, may be running too).
$p = Get-Process boiii -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq (Join-Path $srv 'boiii.exe') } | Select-Object -First 1
if ($p) {
    Remove-Item "$sp\console.txt" -ErrorAction SilentlyContinue
    Start-Process powershell -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$sp\read-console.ps1`" -ProcessId $($p.Id) -Out `"$sp\console.txt`"" -Wait -WindowStyle Hidden
    $c = Get-Content "$sp\console.txt"
    "console: " + @($c | Select-String "Loaded script 'custom_scripts/zm/bsm_menu_selftest.gsc' into the VM").Count + " x script loaded into the VM; script error lines: " + @($c | Select-String -Pattern "Unresolved|script error|runtime error|Compile error|COMPILE ERROR|failed to compile|Error compiling").Count
    $c | Select-String -Pattern "Loaded script 'custom_scripts/zm/" | ForEach-Object { "  " + $_.Line.Trim() }
    $c | Select-String -Pattern "Unresolved|script error|runtime error|Compile error|COMPILE ERROR|failed to compile|Error compiling" | Select-Object -First 8 | ForEach-Object { "  " + $_.Line }
}
if ($InGame) {
    "stop with countdown and save:"
    & $bsm stop
}
