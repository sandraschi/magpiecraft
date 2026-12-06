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

function New-DemoVideoLibrary {
    param([string]$Root)
    New-Item -ItemType Directory -Force -Path $Root | Out-Null
    $clips = @(
        @{ Name = 'Synthetic Clip 01 - Test pattern.mkv'; Hue = 120 },
        @{ Name = 'Synthetic Clip 02 - Colour bars.mkv'; Hue = 200 },
        @{ Name = 'Synthetic Clip 03 - Grid.mkv'; Hue = 30 }
    )
    foreach ($clip in $clips) {
        $out = Join-Path $Root $clip.Name
        $hue = $clip.Hue
        $vf = "hue=h=${hue}:s=1,scale=640:360"
        $prevEap = $ErrorActionPreference
        $ErrorActionPreference = 'Continue'
        try {
            $null = & ffmpeg -hide_banner -loglevel error -y -f lavfi -i 'testsrc=size=640x360:rate=12' -f lavfi -i 'sine=frequency=880:duration=2' -t 2 -vf $vf -c:v libx264 -preset ultrafast -crf 30 -c:a aac -b:a 64k $out 2>&1
        }
        finally {
            $ErrorActionPreference = $prevEap
        }
        if (-not (Test-Path $out)) { throw "ffmpeg failed to create $out" }
    }
}

Write-Output '--- demo comics library ---'
& (Join-Path $repo 'scripts\make-demo-library.ps1')
$comicsHome = Join-Path $repo 'data\readme-demo-home'
Reset-Home $comicsHome
$demoRoot = Join-Path $repo 'data\demo'
& $Mcp --home $comicsHome library-add Demo $demoRoot --kind comics 2>&1 | Out-Null
& $Mcp --home $comicsHome scan 2>&1 | Out-Null
& $Mcp --home $comicsHome plan-rename --preset auto 2>&1 | Out-Null

Invoke-Capture -DataHome $comicsHome -Page 'browse' -Key 'lib:1|' -Name 'library-grid'
Invoke-Capture -DataHome $comicsHome -Page 'browse' -Key 'lib:1|Neon Tales' -Name 'browse-volumes'
Invoke-Capture -DataHome $comicsHome -Key 'lib:1|Neon Tales/Neon Tales v01 The Long Night.cbz' -Name 'reader-page'
Invoke-Capture -DataHome $comicsHome -Page 'organise' -Name 'organise' -WaitSeconds 14

Write-Output '--- demo video library ---'
$videoRoot = Join-Path $repo 'data\demo-video'
New-DemoVideoLibrary -Root $videoRoot
$videoHome = Join-Path $repo 'data\readme-video-home'
Reset-Home $videoHome
& $Mcp --home $videoHome library-add 'Demo Video' $videoRoot --kind video 2>&1 | Out-Null
& $Mcp --home $videoHome scan 2>&1 | Out-Null
Invoke-Capture -DataHome $videoHome -Page 'browse' -Key 'lib:1|' -Name 'library-video' -WaitSeconds 14

Write-Output '--- skins (comics home) ---'
& $Mcp --home $comicsHome set-settings --skin neon-shelf 2>&1 | Out-Null
Invoke-Capture -DataHome $comicsHome -Page 'browse' -Key 'lib:1|' -Name 'skins-neon-grid'
Invoke-Capture -DataHome $comicsHome -Key 'lib:1|Neon Tales/Neon Tales v01 The Long Night.cbz' -Name 'skins-neon-reader' -WaitSeconds 14
& $Mcp --home $comicsHome set-settings --skin paper-library 2>&1 | Out-Null
Invoke-Capture -DataHome $comicsHome -Page 'browse' -Key 'lib:1|Neon Tales' -Name 'skins-paper-volumes'
Invoke-Capture -DataHome $comicsHome -Page 'settings' -Name 'skins-settings' -WaitSeconds 14

Write-Output '--- done; see docs\screenshots ---'