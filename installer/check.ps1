<#
Proves that the two packages in dist\ work: installs silently into a
temporary folder, installs again over it, updates from an older version, and
removes everything again. Then it tries the portable zip.

    cargo xtask package
    powershell -ExecutionPolicy Bypass -File installer\check.ps1

It uses the real list of apps and the real Start Menu of this Windows
account, so it refuses to run where the program is installed or in use. CI
runs it on a clean machine; elsewhere, use a virtual machine or Windows Sandbox.
#>
param(
    [string]$Dist = (Join-Path $PSScriptRoot '..\dist'),
    # The installer of an older version, to try an update from it.
    [string]$OldSetup = ''
)
$ErrorActionPreference = 'Stop'

$entry = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\BoiiiServerMaker'
$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Boiii Server Maker.lnk'
$inUse = @(
    $entry, $link,
    (Join-Path $env:LOCALAPPDATA 'BoiiiServerMaker'),
    (Join-Path $env:ProgramData 'BoiiiServerMaker')
) | Where-Object { Test-Path $_ }
if ($inUse) { throw "Boiii Server Maker is in use on this PC ($($inUse -join ', ')). Run this on a clean one." }

$setup = (Resolve-Path (Join-Path $Dist 'BoiiiServerMakerSetup.exe')).Path
$zip = (Resolve-Path (Join-Path $Dist 'BoiiiServerMaker-portable.zip')).Path
$cargoToml = Get-Content (Join-Path $PSScriptRoot '..\Cargo.toml')
$version = ($cargoToml | Select-String '^version = "(.+)"$')[0].Matches[0].Groups[1].Value

# Settings, server and logs of the trial are its own, too.
$work = Join-Path ([IO.Path]::GetTempPath()) "bsm check $PID"
$steam = Join-Path $work 'steam'
New-Item -ItemType Directory -Force (Join-Path $steam 'steamapps'), (Join-Path $work 'temp') | Out-Null
$changed = 'BSM_DATA_DIR', 'BSM_STEAM_DIR', 'BSM_RELEASES_ADDRESS', 'LOCALAPPDATA', 'TEMP', 'TMP'
$before = @{}
foreach ($name in $changed) { $before[$name] = [Environment]::GetEnvironmentVariable($name) }
$env:BSM_DATA_DIR = Join-Path $work 'data'
$env:BSM_STEAM_DIR = $steam
$env:BSM_RELEASES_ADDRESS = 'http://127.0.0.1:9/' # nothing is asked on the internet
$env:LOCALAPPDATA = Join-Path $work 'local'
$env:TEMP = $env:TMP = Join-Path $work 'temp'

function Confirm-That([bool]$holds, [string]$what) {
    if (-not $holds) { throw "FAILED: $what" }
    Write-Host "  ok  $what"
}

function Invoke-Setup([string]$program, [string]$arguments, [int]$expected) {
    $p = Start-Process -FilePath $program -ArgumentList $arguments -PassThru
    $null = $p.Handle # or the exit code is lost
    if (-not $p.WaitForExit(120000)) {
        $p.Kill()
        throw "FAILED: $arguments did not end within two minutes"
    }
    Confirm-That ($p.ExitCode -eq $expected) "$(Split-Path $program -Leaf) $arguments ends with $expected (got $($p.ExitCode))"
}

function Confirm-Version([string]$folder, [string]$wanted) {
    $said = & (Join-Path $folder 'bsm.exe') --version
    Confirm-That (($LASTEXITCODE -eq 0) -and ($said -eq "Boiii Server Maker $wanted")) "bsm --version says $wanted (got $said)"
}

function Wait-Until([scriptblock]$holds) {
    for ($i = 0; $i -lt 120; $i++) {
        if (& $holds) { return $true }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

function Test-Window([string]$program) {
    $p = Start-Process -FilePath $program -PassThru
    $open = Wait-Until { $p.Refresh(); $p.HasExited -or $p.MainWindowHandle -ne [IntPtr]::Zero }
    $open = $open -and -not $p.HasExited -and $p.MainWindowTitle -like 'Boiii Server Maker*'
    if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
    return $open
}

function Confirm-Removed([string]$folder) {
    # The uninstaller itself goes a few seconds after it has ended.
    Confirm-That (Wait-Until { -not (Test-Path (Join-Path $folder 'uninstall.exe')) }) 'the uninstaller is gone'
    Confirm-That (Wait-Until { -not (Test-Path (Join-Path $folder 'install-manifest.txt')) }) 'the list is gone'
    Confirm-That (-not (Test-Path $entry)) 'the entry in the list of apps is gone'
    Confirm-That (-not (Test-Path $link)) 'the shortcut is gone'
}

$notices = 'LICENSE.txt', 'LICENSE-icons.txt', 'THIRD-PARTY-LICENSES.txt', 'LICENSES-rust-library.html'
$programs = 'BoiiiServerMaker.exe', 'BoiiiServerMakerClassic.exe', 'bsm.exe'
$ours = $programs + $notices + 'README.txt'
$ok = $false
try {
    Write-Host "Install $version"
    $app = Join-Path $work 'the app'
    New-Item -ItemType Directory $app | Out-Null
    Set-Content (Join-Path $app 'my notes.txt') 'mine'
    Invoke-Setup $setup "--silent --dir `"$app`"" 0
    foreach ($file in $ours + 'uninstall.exe' + 'install-manifest.txt') {
        Confirm-That (Test-Path (Join-Path $app $file)) "$file is there"
    }
    Confirm-Version $app $version
    $apps = Get-ItemProperty $entry
    Confirm-That ($apps.InstallLocation -eq $app -and $apps.DisplayVersion -eq $version) 'the list of apps has it'
    Confirm-That ($apps.URLInfoAbout -like 'https://github.com/*') 'and names its website'
    Confirm-That (Test-Path $link) 'the Start Menu has it'

    Write-Host 'Both windows'
    Confirm-That (Test-Window (Join-Path $app 'BoiiiServerMakerClassic.exe')) 'the classic window opens'
    if (Test-Window (Join-Path $app 'BoiiiServerMaker.exe')) {
        Write-Host '  ok  the main window opens'
    } else {
        # Machines of a build service have no graphics card, so this proves nothing.
        Write-Host '::warning::The main window did not open on this machine. Try it on a real PC before the release.'
    }

    Write-Host 'Install again, without naming the folder'
    Remove-Item (Join-Path $app 'README.txt')
    Invoke-Setup $setup '--silent' 0
    Confirm-That (Test-Path (Join-Path $app 'README.txt')) 'it went to the same folder'
    Confirm-Version $app $version

    Write-Host 'An update that fails changes nothing'
    Set-Content (Join-Path $app 'README.txt') 'before'
    $held = [IO.File]::Open((Join-Path $app 'bsm.exe'), 'Open', 'Read', 'None')
    try { Invoke-Setup $setup '--silent' 1 } finally { $held.Close() }
    Confirm-That ((Get-Content (Join-Path $app 'README.txt')) -eq 'before') 'the old files are back'
    Confirm-Version $app $version

    Write-Host 'A folder with a README.txt of the user'
    $tools = Join-Path $work 'tools'
    New-Item -ItemType Directory $tools | Out-Null
    Set-Content (Join-Path $tools 'README.txt') 'mine'
    Invoke-Setup $setup "--silent --dir `"$tools`"" 1
    Confirm-That ((Get-Content (Join-Path $tools 'README.txt')) -eq 'mine') 'it is untouched'
    Confirm-That (@(Get-ChildItem $tools -Force).Count -eq 1) 'nothing was added'

    Write-Host 'Uninstall'
    Invoke-Setup (Join-Path $app 'uninstall.exe') '--uninstall --silent' 0
    Confirm-Removed $app
    $left = @(Get-ChildItem $app -Force)
    Confirm-That ($left.Count -eq 1 -and $left[0].Name -eq 'my notes.txt') 'only the file of the user is left'

    if ($OldSetup) {
        Write-Host 'Update from the older version'
        $old = Join-Path $work 'older'
        Invoke-Setup (Resolve-Path $OldSetup).Path "--silent --dir `"$old`"" 0
        Set-Content (Join-Path $old 'my notes.txt') 'mine'
        $settings = Join-Path $env:BSM_DATA_DIR 'my settings.txt'
        New-Item -ItemType Directory -Force $env:BSM_DATA_DIR | Out-Null
        Set-Content $settings 'mine'
        Invoke-Setup $setup '--silent' 0
        Confirm-Version $old $version
        Confirm-That (Test-Path (Join-Path $old 'THIRD-PARTY-LICENSES.txt')) 'the new files are there'
        Confirm-That ((Get-ItemProperty $entry).DisplayVersion -eq $version) 'the list of apps has the new version'
        Invoke-Setup (Join-Path $old 'uninstall.exe') '--uninstall --silent' 0
        Confirm-Removed $old
        Confirm-That (Test-Path (Join-Path $old 'my notes.txt')) 'the file of the user survives'
        Confirm-That (Test-Path $settings) 'and so does the data folder'
    }

    Write-Host 'Portable zip'
    Expand-Archive $zip (Join-Path $work 'portable')
    $portable = Join-Path $work 'portable\BoiiiServerMaker'
    foreach ($file in $ours + 'portable.txt') {
        Confirm-That (Test-Path (Join-Path $portable $file)) "$file is there"
    }
    Confirm-Version $portable $version
    Remove-Item Env:BSM_DATA_DIR
    $said = (& (Join-Path $portable 'bsm.exe') status) -join "`n"
    Confirm-That ($LASTEXITCODE -eq 0 -and $said.Contains((Join-Path $portable 'data'))) 'its data is beside it'
    $ok = $true
} finally {
    $log = Join-Path $work 'temp\BoiiiServerMakerSetup.log'
    if (-not $ok -and (Test-Path $log)) {
        Write-Host '--- What Setup wrote ---'
        Get-Content $log | Write-Host
    }
    foreach ($name in $changed) { [Environment]::SetEnvironmentVariable($name, $before[$name]) }
    if ($ok) { Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue }
    else { Write-Host "Left for a look: $work" }
}
Write-Host 'All checks passed.'
