# Tests the installer on this machine: install, update with a window open,
# and uninstall. It installs and removes lkterm for the current user, so it
# is for the build machine of GitHub, not for a machine in use.
#
# Usage: installer\test.ps1 -Setup dist\lkterm-1.2.3-setup.exe
param([Parameter(Mandatory)][string]$Setup)

$ErrorActionPreference = 'Stop'

$silent = '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', '/SP-'
$directory = Join-Path $env:LOCALAPPDATA 'Programs\lkterm'
# The AppId of installer\lkterm.iss.
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{AB3AC631-8506-403B-A614-C6A0C32C82B7}_is1'

function Show-Step($text) {
    Write-Host "`n== $text"
}

function Show-Check($condition, $text) {
    if (-not $condition) { throw "FAILED: $text" }
    Write-Host "ok: $text"
}

function Install {
    $setup = Start-Process $Setup -ArgumentList $silent -Wait -PassThru
    Show-Check ($setup.ExitCode -eq 0) 'the installer ends without an error'
}

function Uninstall {
    Start-Process "$directory\unins000.exe" -ArgumentList $silent -Wait
}

# `lk list` on the window of this process id. True: the window answered.
function Answers($window) {
    & "$directory\lk.exe" --socket "lkterm-$($window.Id)" list *> $null
    return $LASTEXITCODE -eq 0
}

Show-Step 'install'
Install
Show-Check (Test-Path "$directory\lkterm.exe") 'lkterm.exe is in place'
Show-Check (Test-Path "$directory\lk.exe") 'lk.exe is in place'
Show-Check (Test-Path "$directory\unins000.exe") 'the uninstaller is in place'
Show-Check (Test-Path $key) 'Windows knows the program'
$version = & "$directory\lk.exe" --version
Show-Check ($LASTEXITCODE -eq 0) "lk runs: $version"

Show-Step 'update while a window is open'
$window = Start-Process "$directory\lkterm.exe" -PassThru
$answered = $false
foreach ($try in 1..60) {
    if (Answers $window) { $answered = $true; break }
    Start-Sleep -Milliseconds 500
}
Show-Check $answered 'the window opens and answers lk'
Install
$window.Refresh()
Show-Check (-not $window.HasExited) 'the window is still open after the update'
Show-Check (@(Get-ChildItem "$directory\lkterm.old-*.exe").Count -eq 1) 'the program in use got another name'
Show-Check (Test-Path "$directory\lkterm.exe") 'the new lkterm.exe is in place'
Show-Check (Answers $window) 'the open window still answers lk'

Show-Step 'the uninstaller waits for the open window'
Uninstall
Show-Check (Test-Path "$directory\lkterm.exe") 'the program stays while a window is open'
Show-Check (Test-Path $key) 'Windows still knows the program'

Show-Step 'uninstall'
Stop-Process -Id $window.Id -Force
$window.WaitForExit()
Uninstall
# The uninstaller runs a copy of itself. Wait until the copy is done.
foreach ($try in 1..60) {
    if (-not (Test-Path $directory)) { break }
    Start-Sleep -Milliseconds 500
}
Show-Check (-not (Test-Path $directory)) 'the program directory is gone'
Show-Check (-not (Test-Path $key)) 'Windows forgot the program'
Show-Check (-not (Test-Path (Join-Path $env:APPDATA 'lkterm'))) 'the preferences are gone'

Write-Host "`nThe installer works."
