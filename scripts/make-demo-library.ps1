# Comics-only slice of the demo media tree (called by make-demo-libraries.ps1).
#
#   pwsh -File scripts/make-demo-library.ps1
# Full four-kind tree: make-demo-libraries.ps1
[CmdletBinding()]
param([string]$Root = "")

if (-not $Root) {
    $repo = Split-Path -Parent (Split-Path -Parent $MyInvocation.MyCommand.Path)
    $Root = Join-Path $repo 'data\demo-media\comics'
}

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$inner = Join-Path $scriptDir '_make-demo-comics.ps1'
if (-not (Test-Path $inner)) {
    throw "missing $inner (comics generator)"
}
& $inner -Root $Root