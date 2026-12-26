# Regenerate every PNG referenced from README.md Preview (synthetic demo only).
#
#   pwsh -File scripts/capture-readme-screenshots.ps1
#
# Requires: release build, ffmpeg on PATH (for the demo video folder).
[CmdletBinding()]
param(
    [string]$Exe = "",
    [string]$Mcp = ""
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
if (-not $Exe) { $Exe = Join-Path $repo 'target\release\magpiecraft.exe' }
if (-not $Mcp) { $Mcp = Join-Path $repo 'target\release\magpiecraft-mcp.exe' }
$capture = Join-Path $repo 'scripts\capture-window.ps1'
if (-not (Test-Path $Exe)) { throw "build the app first: cargo build --release -p magpiecraft-app -p magpiecraft-mcp" }
if (-not (Test-Path $Mcp)) { throw "missing $Mcp" }

function Invoke-Capture {
    param(
        [string]$DataHome,
        [string]$Name,
        [string]$Key = "",
        [string]$Page = "",
        [int]$WaitSeconds = 12
    )
    $args = @{
        Exe          = $Exe
        DataHome     = $DataHome
        Name         = $Name
        WaitSeconds  = $WaitSeconds
        HideRail     = $true
        Width        = 1650
        Height       = 980
    }
    if ($Key) { $args.Key = $Key }
    if ($Page) { $args.Page = $Page }
    & $capture @args
}

function Reset-Home {
    param([string]$Path)
    if (Test-Path $Path) { Remove-Item -Recurse -Force $Path }
    New-Item -ItemType Directory -Force -Path $Path | Out-Null
}

# README shots show browse/organise without the chat/metadata rail (settings persist right_open).
function Set-RailClosed {
    param([string]$DataHome)
    $path = Join-Path $DataHome 'settings.json'
    if (Test-Path $path) {
        $raw = [System.IO.File]::ReadAllText($path)
        $json = $raw | ConvertFrom-Json
    }
    else {
        $json = [pscustomobject]@{ }
    }
    $json | Add-Member -NotePropertyName 'right_open' -NotePropertyValue $false -Force
    $json | Add-Member -NotePropertyName 'left_open' -NotePropertyValue $true -Force
    $text = ($json | ConvertTo-Json -Depth 12 -Compress:$false)
    [System.IO.File]::WriteAllText($path, $text)
}

# A real Plex library on this machine must not end up in the pictures.
$env:MAGPIECRAFT_PLEX_HOME = Join-Path $repo 'data\no-plex'

Write-Output '--- demo media (four libraries) ---'
& (Join-Path $repo 'scripts\make-demo-libraries.ps1')
$mediaRoot = Join-Path $repo 'data\demo-media'
$demoHome = Join-Path $repo 'data\readme-demo-home'
Reset-Home $demoHome
& $Mcp --home $demoHome library-add 'Demo Comics' (Join-Path $mediaRoot 'comics') --kind comics 2>&1 | Out-Null
& $Mcp --home $demoHome library-add 'Demo Video' (Join-Path $mediaRoot 'video') --kind video 2>&1 | Out-Null
& $Mcp --home $demoHome library-add 'Demo Audio' (Join-Path $mediaRoot 'audio') --kind audio 2>&1 | Out-Null
& $Mcp --home $demoHome library-add 'Demo Photos' (Join-Path $mediaRoot 'photos') --kind photo 2>&1 | Out-Null
& $Mcp --home $demoHome scan 2>&1 | Out-Null
& $Mcp --home $demoHome poster-sweep --limit 0 2>&1 | Out-Null
& $Mcp --home $demoHome plan-rename --preset auto 2>&1 | Out-Null
Set-RailClosed $demoHome

$treeWait = 16

Invoke-Capture -DataHome $demoHome -Page 'browse' -Name 'library-grid' -WaitSeconds $treeWait
Invoke-Capture -DataHome $demoHome -Page 'browse' -Key 'lib:1|Thimble Theatre' -Name 'browse-volumes' -WaitSeconds $treeWait
Invoke-Capture -DataHome $demoHome -Key 'lib:1|Steamboat Willie/Steamboat Willie (1928).cbz' -Name 'reader-page' -WaitSeconds 14
Invoke-Capture -DataHome $demoHome -Page 'photo' -Key 'lib:4|Steamboat Willie (1928) still 01.png' -Name 'photo-viewer' -WaitSeconds 14
Invoke-Capture -DataHome $demoHome -Page 'video' -Key 'lib:2|Steamboat Willie (1928).mkv' -Name 'video-viewer' -WaitSeconds 20
Invoke-Capture -DataHome $demoHome -Page 'organise' -Name 'organise' -WaitSeconds 14
Invoke-Capture -DataHome $demoHome -Page 'browse' -Key 'lib:2|' -Name 'library-video' -WaitSeconds $treeWait

Write-Output '--- skins ---'
& $Mcp --home $demoHome set-settings --skin neon-shelf 2>&1 | Out-Null
Set-RailClosed $demoHome
Invoke-Capture -DataHome $demoHome -Page 'browse' -Key 'lib:1|' -Name 'skins-neon-grid' -WaitSeconds $treeWait
Invoke-Capture -DataHome $demoHome -Key 'lib:1|Steamboat Willie/Steamboat Willie (1928).cbz' -Name 'skins-neon-reader' -WaitSeconds 14
& $Mcp --home $demoHome set-settings --skin paper-library 2>&1 | Out-Null
Set-RailClosed $demoHome
Invoke-Capture -DataHome $demoHome -Page 'browse' -Key 'lib:1|Moby-Dick' -Name 'skins-paper-volumes' -WaitSeconds $treeWait
Set-RailClosed $demoHome
Invoke-Capture -DataHome $demoHome -Page 'settings' -Name 'skins-settings' -WaitSeconds 14

Write-Output '--- done; see docs\screenshots ---'