# Generates the comics subtree for demo-media (synthetic public-domain titles).
[CmdletBinding()]
param([string]$Root = "")

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

if (-not $Root) {
    $repo = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
    $Root = Join-Path $repo 'data\demo-media\comics'
}

function New-Page {
    param(
        [string]$Path,
        [int]$Page,
        [int]$Pages,
        [System.Drawing.Color]$A,
        [System.Drawing.Color]$B,
        [string]$Series,
        [string]$Volume
    )
    $w = 900
    $h = 1350
    $bmp = New-Object System.Drawing.Bitmap($w, $h)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'
    $rect = New-Object System.Drawing.Rectangle(0, 0, $w, $h)
    $brush = New-Object System.Drawing.Drawing2D.LinearGradientBrush($rect, $A, $B, 45.0)
    $g.FillRectangle($brush, $rect)
    $brush.Dispose()
    $pen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(50, 0, 0, 0), 6)
    for ($i = 0; $i -lt 3; $i++) {
        $g.DrawRectangle($pen, 80, (90 + $i * 400), 740, 340)
    }
    $pen.Dispose()
    $fontBig = New-Object System.Drawing.Font('Segoe UI', 64, [System.Drawing.FontStyle]::Bold)
    $fontSmall = New-Object System.Drawing.Font('Segoe UI', 30)
    $white = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::White)
    $shadow = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(120, 0, 0, 0))
    $g.DrawString($Series, $fontSmall, $shadow, 70, 1360 - 190)
    $g.DrawString($Volume, $fontSmall, $shadow, 70, 1360 - 140)
    $g.DrawString("page $Page of $Pages (synthetic)", $fontSmall, $shadow, 70, 1360 - 90)
    $g.DrawString("$Page", $fontBig, $white, ($w / 2 - 60), 40)
    $fontBig.Dispose()
    $fontSmall.Dispose()
    $white.Dispose()
    $shadow.Dispose()
    $g.Dispose()
    $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

function New-Volume {
    param(
        [string]$Dir,
        [int]$Pages,
        $A,
        $B,
        [string]$Series,
        [string]$Volume,
        [int]$Year = 2026,
        [string]$Writer = 'Synthetic Fixture',
        [string]$Notes = ''
    )
    New-Item -ItemType Directory -Force -Path $Dir | Out-Null
    for ($p = 1; $p -le $Pages; $p++) {
        New-Page -Path (Join-Path $Dir ("{0:D3}.png" -f $p)) -Page $p -Pages $Pages -A $A -B $B -Series $Series -Volume $Volume
    }
    $number = $Volume -replace '[^0-9]', ''
    if ($number -eq '') { $number = '1' }
    $summary = if ($Notes) { "  <Summary>$Notes</Summary>`n" } else { '' }
    $comicInfo = @"
<?xml version="1.0" encoding="utf-8"?>
<ComicInfo>
  <Series>$Series</Series>
  <Number>$number</Number>
  <Title>$Volume</Title>
  <Writer>$Writer</Writer>
  <Publisher>MagpieCraft Demo</Publisher>
  <Year>$Year</Year>
  <PageCount>$Pages</PageCount>
  <LanguageISO>en</LanguageISO>
  <Genre>Public domain demo</Genre>
$summary</ComicInfo>
"@
    Set-Content -Path (Join-Path $Dir 'ComicInfo.xml') -Value $comicInfo.TrimEnd() -Encoding utf8
}

function New-Cbz {
    param(
        [string]$Path,
        [int]$Pages,
        $A,
        $B,
        [string]$Series,
        [string]$Volume,
        [int]$Year = 2026,
        [string]$Writer = 'Synthetic Fixture',
        [string]$Notes = ''
    )
    $stage = Join-Path ([System.IO.Path]::GetTempPath()) ("magpie-demo-" + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Force -Path $stage | Out-Null
    for ($p = 1; $p -le $Pages; $p++) {
        New-Page -Path (Join-Path $stage ("{0:D3}.png" -f $p)) -Page $p -Pages $Pages -A $A -B $B -Series $Series -Volume $Volume
    }
    $number = $Volume -replace '[^0-9]', ''
    if ($number -eq '') { $number = '1' }
    $summary = if ($Notes) { "  <Summary>$Notes</Summary>`n" } else { '' }
    $comicInfo = @"
<?xml version="1.0" encoding="utf-8"?>
<ComicInfo>
  <Series>$Series</Series>
  <Number>$number</Number>
  <Title>$Volume</Title>
  <Writer>$Writer</Writer>
  <Publisher>MagpieCraft Demo</Publisher>
  <Year>$Year</Year>
  <PageCount>$Pages</PageCount>
  <LanguageISO>en</LanguageISO>
  <Genre>Public domain demo</Genre>
$summary</ComicInfo>
"@
    Set-Content -Path (Join-Path $stage 'ComicInfo.xml') -Value $comicInfo.TrimEnd() -Encoding utf8
    $zip = [System.IO.Path]::ChangeExtension($Path, '.zip')
    if (Test-Path $zip) { Remove-Item $zip -Force }
    Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
    Move-Item -Path $zip -Destination $Path -Force
    Remove-Item -Recurse -Force $stage
}

if (Test-Path $Root) {
    Get-ChildItem -Path $Root -Force | Remove-Item -Recurse -Force
}
New-Item -ItemType Directory -Force -Path $Root | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $Root 'Steamboat Willie') | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $Root 'Moby-Dick') | Out-Null
New-Item -ItemType Directory -Force -Path (Join-Path $Root 'Thimble Theatre') | Out-Null

New-Cbz -Path (Join-Path $Root 'Steamboat Willie/Steamboat Willie (1928).cbz') -Pages 10 `
    -A ([System.Drawing.Color]::FromArgb(255, 24, 24, 32)) -B ([System.Drawing.Color]::FromArgb(255, 240, 200, 80)) `
    -Series 'Steamboat Willie' -Volume '1928 theatrical short' -Year 1928 `
    -Writer 'Ub Iwerks, Walt Disney (historical; synthetic pages)'

New-Cbz -Path (Join-Path $Root 'Moby-Dick/Moby-Dick Chapter 01 - Loomings.cbz') -Pages 12 `
    -A ([System.Drawing.Color]::FromArgb(255, 12, 40, 72)) -B ([System.Drawing.Color]::FromArgb(255, 180, 210, 230)) `
    -Series 'Moby-Dick' -Volume 'Chapter 01 Loomings' -Year 1851 -Writer 'Herman Melville'

New-Volume -Dir (Join-Path $Root 'Moby-Dick/Moby-Dick Chapter 02 - The Carpet-Bag') -Pages 9 `
    -A ([System.Drawing.Color]::FromArgb(255, 28, 56, 48)) -B ([System.Drawing.Color]::FromArgb(255, 196, 168, 120)) `
    -Series 'Moby-Dick' -Volume 'Chapter 02 The Carpet-Bag' -Year 1851 -Writer 'Herman Melville'

New-Cbz -Path (Join-Path $Root 'Thimble Theatre/Thimble Theatre 1929-01-17.cbz') -Pages 8 `
    -A ([System.Drawing.Color]::FromArgb(255, 200, 40, 48)) -B ([System.Drawing.Color]::FromArgb(255, 255, 220, 160)) `
    -Series 'Thimble Theatre' -Volume '1929-01-17 daily' -Year 1929 -Writer 'E. C. Segar'

New-Cbz -Path (Join-Path $Root 'Thimble Theatre/Thimble Theatre 1929-01-18.cbz') -Pages 8 `
    -A ([System.Drawing.Color]::FromArgb(255, 160, 32, 64)) -B ([System.Drawing.Color]::FromArgb(255, 255, 180, 100)) `
    -Series 'Thimble Theatre' -Volume '1929-01-18 daily' -Year 1929 -Writer 'E. C. Segar'

$files = Get-ChildItem -Path $Root -Recurse -File
Write-Output ("comics demo at {0}: {1} files" -f $Root, $files.Count)