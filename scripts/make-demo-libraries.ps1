# Synthetic demo media for four library kinds (comics, video, audio, photo).
# Public-domain titles; every byte generated locally (no downloads).
#
#   pwsh -File scripts/make-demo-libraries.ps1
[CmdletBinding()]
param([string]$Root = "")

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

if (-not $Root) {
    $repo = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
    $Root = Join-Path $repo 'data\demo-media'
}

$comicsRoot = Join-Path $Root 'comics'
$videoRoot = Join-Path $Root 'video'
$audioRoot = Join-Path $Root 'audio'
$photosRoot = Join-Path $Root 'photos'

& (Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) 'make-demo-library.ps1') -Root $comicsRoot

function Invoke-Ffmpeg {
    param([string[]]$FfArgs)
    $prev = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        & ffmpeg -hide_banner -loglevel error @FfArgs 2>&1 | Out-Null
    }
    finally {
        $ErrorActionPreference = $prev
    }
}

function New-DemoVideo {
    param([string]$Dir)
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    $clips = @(
        @{ Name = 'Steamboat Willie (1928).mkv'; Hue = 45; Scale = 3 },
        @{ Name = 'Moby-Dick - horizon plate.mkv'; Hue = 200; Scale = 0.4 },
        @{ Name = 'Thimble Theatre - title.mkv'; Hue = 320; Scale = 0.05 }
    )
    foreach ($clip in $clips) {
        $out = Join-Path $Dir $clip.Name
        $hue = $clip.Hue
        $vf = "hue=h=${hue}:s=1,scale=640:360"
        Invoke-Ffmpeg @(
            '-y', '-f', 'lavfi', '-i', ("mandelbrot=size=640x360:rate=12:start_scale={0}" -f $clip.Scale),
            '-f', 'lavfi', '-i', 'sine=frequency=660:duration=2', '-t', '2',
            '-vf', $vf, '-c:v', 'libx264', '-preset', 'ultrafast', '-crf', '30',
            '-c:a', 'aac', '-b:a', '64k', $out
        )
        if (-not (Test-Path $out)) { throw "ffmpeg failed: $out" }
    }
}

function New-DemoAudio {
    param([string]$Dir)
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    foreach ($track in @(
            @{ File = 'Steamboat Willie - steam organ.mp3'; Freq = 440 },
            @{ File = 'Moby-Dick - ship bells.mp3'; Freq = 330 },
            @{ File = 'Thimble Theatre - sailor hornpipe.mp3'; Freq = 523 }
        )) {
        $out = Join-Path $Dir $track.File
        Invoke-Ffmpeg @(
            '-y', '-f', 'lavfi', '-i', ("sine=frequency={0}:duration=8" -f $track.Freq),
            '-c:a', 'libmp3lame', '-b:a', '96k', $out
        )
        if (-not (Test-Path $out)) { throw "ffmpeg failed: $out" }
    }
    # Album art, picked up as a sidecar poster.
    Invoke-Ffmpeg @(
        '-y', '-f', 'lavfi', '-i', 'mandelbrot=size=600x600:start_scale=0.012',
        '-vf', 'hue=h=270', '-frames:v', '1', (Join-Path $Dir 'folder.jpg')
    )
}

function New-Photo {
    param(
        [string]$Path,
        [int]$W,
        [int]$H,
        $A,
        $B,
        [string]$Caption
    )
    $bmp = New-Object System.Drawing.Bitmap($W, $H)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $rect = New-Object System.Drawing.Rectangle(0, 0, $W, $H)
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, $A, $B, 35.0)
    $g.FillRectangle($brush, $rect)
    $brush.Dispose()
    # A sun and three ranges of hills, darker towards the front.
    $sun = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(230, 255, 244, 214))
    $g.FillEllipse($sun, [int]($W * 0.52), [int]($H * 0.18), 150, 150)
    $sun.Dispose()
    $seed = $Caption.Length
    foreach ($range in 1..3) {
        $points = New-Object 'System.Collections.Generic.List[System.Drawing.PointF]'
        $points.Add((New-Object System.Drawing.PointF(0, $H)))
        for ($x = 0; $x -le $W; $x += 16) {
            $wave = [Math]::Sin($x / (150 - 25 * $range) + $seed * $range) + 0.5 * [Math]::Sin($x / 61 + $seed)
            $points.Add((New-Object System.Drawing.PointF($x, ($H * (0.42 + 0.15 * $range) + 42 * $wave))))
        }
        $points.Add((New-Object System.Drawing.PointF($W, $H)))
        $k = 0.75 - 0.2 * $range
        $hill = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(255, [int]($A.R * $k), [int]($A.G * $k), [int]($A.B * $k)))
        $g.FillPolygon($hill, $points.ToArray())
        $hill.Dispose()
    }
    $g.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

function New-DemoPhotos {
    param([string]$Dir)
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    New-Photo -Path (Join-Path $Dir 'Steamboat Willie (1928) still 01.png') -W 1280 -H 960 `
        -A ([System.Drawing.Color]::FromArgb(255, 32, 28, 40)) -B ([System.Drawing.Color]::FromArgb(255, 240, 200, 90)) `
        -Caption 'Steamboat Willie (1928)'
    New-Photo -Path (Join-Path $Dir 'Moby-Dick - white whale horizon.png') -W 1280 -H 960 `
        -A ([System.Drawing.Color]::FromArgb(255, 12, 48, 88)) -B ([System.Drawing.Color]::FromArgb(255, 200, 220, 240)) `
        -Caption 'Moby-Dick'
    New-Photo -Path (Join-Path $Dir 'Thimble Theatre - cast still.png') -W 1280 -H 960 `
        -A ([System.Drawing.Color]::FromArgb(255, 200, 48, 56)) -B ([System.Drawing.Color]::FromArgb(255, 255, 220, 160)) `
        -Caption 'Thimble Theatre'
    New-Photo -Path (Join-Path $Dir 'Harbor morning plate.png') -W 1280 -H 960 `
        -A ([System.Drawing.Color]::FromArgb(255, 48, 72, 56)) -B ([System.Drawing.Color]::FromArgb(255, 180, 210, 180)) `
        -Caption 'Demo still'
}

New-Item -ItemType Directory -Force -Path $Root | Out-Null
New-DemoVideo -Dir $videoRoot
New-DemoAudio -Dir $audioRoot
New-DemoPhotos -Dir $photosRoot

$notice = @'
MagpieCraft synthetic demo media (comics, video, audio, photos).

Titles refer to public-domain works. Every file is generated on this machine
by make-demo-libraries.ps1; nothing is downloaded or scanned from commercial sources.
'@
Set-Content -Path (Join-Path $Root 'DEMO_NOTICE.txt') -Value $notice -Encoding utf8

$files = Get-ChildItem -Path $Root -Recurse -File
Write-Output ("demo media at {0}: {1} files, {2:N1} MB" -f $Root, $files.Count, (($files | Measure-Object Length -Sum).Sum / 1MB))