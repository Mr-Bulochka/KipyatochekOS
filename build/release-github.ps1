# kOS GitHub release helper (ASCII only)
# Verifies SHA256SUMS, prepares release notes and runs gh release create.
# Use -DryRun to print the command without calling gh.
param(
    [string]$Version = "",
    [string]$Label = "beta",
    [string]$Tag = "",
    [string]$OutDir = "",
    [string]$NotesFile = "",
    [string]$Repo = "",
    [string]$Title = "",
    [switch]$Draft,
    [switch]$Stable,
    [switch]$Latest,
    [switch]$SkipVerify,
    [switch]$DryRun
)

$ErrorActionPreference = "Stop"
$me = Split-Path -Parent $MyInvocation.MyCommand.Path
$root = Split-Path -Parent $me
if (-not $OutDir) { $OutDir = Join-Path $me 'out' }
$out = (Resolve-Path $OutDir).Path

if (-not $Version) {
    $versionFile = Join-Path $root 'VERSION'
    if (-not (Test-Path $versionFile)) { throw "VERSION file not found: $versionFile" }
    $Version = (Get-Content $versionFile -Raw).Trim()
}
if ($Version -notmatch '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z][0-9A-Za-z.-]*)?$') {
    throw "Invalid version '$Version' (expected semver like 0.2.0-beta)"
}
if (-not $Label) { $Label = 'beta' }
if ($Label -notmatch '^[a-z0-9][a-z0-9-]*$') {
    throw "Invalid label '$Label' (use lowercase letters, digits, hyphen)"
}
if (-not $Tag) { $Tag = "v$Version" }
if ($Tag -notmatch '^v?[0-9A-Za-z][0-9A-Za-z._-]*$') {
    throw "Invalid tag '$Tag'"
}
if (-not $Title) { $Title = "kOS $Version" }

$sums = Join-Path $out 'SHA256SUMS'
if (-not (Test-Path $sums)) {
    throw "Missing SHA256SUMS: $sums (run build-beta.ps1 first)"
}
if (-not $SkipVerify) {
    & python (Join-Path $me 'mkrelease.py') verify --dir $out --sums $sums
    if ($LASTEXITCODE -ne 0) { throw "SHA256SUMS verification failed" }
}

$assets = @()
foreach ($line in (Get-Content $sums)) {
    $text = $line.Trim()
    if (-not $text) { continue }
    if ($text -notmatch '^[0-9a-fA-F]{64} [ *](.+)$') {
        throw "Malformed SHA256SUMS line: $text"
    }
    $name = $Matches[1]
    $path = Join-Path $out $name
    if (-not (Test-Path $path)) { throw "Missing release asset: $path" }
    $assets += $path
}
if ($assets.Count -eq 0) { throw "No assets listed in $sums" }

if (-not $NotesFile) {
    $candidate = Join-Path $root ("docs\release-notes-" + $Version + ".md")
    if (Test-Path $candidate) {
        $NotesFile = $candidate
    } else {
        $generated = Join-Path $out ("kOS-" + $Label + "-release-notes.md")
        & python (Join-Path $me 'mkrelease.py') notes --version $Version --label $Label --tag $Tag --dir $out --changelog (Join-Path $root 'CHANGELOG.md') --out $generated
        if ($LASTEXITCODE -ne 0) { throw "mkrelease notes failed" }
        $NotesFile = $generated
    }
}
if (-not (Test-Path $NotesFile)) { throw "Release notes not found: $NotesFile" }

$isPrerelease = ($Version -match '-(alpha|beta|rc|pre)') -and (-not $Stable)
$ghArgs = @('release', 'create', $Tag)
foreach ($asset in $assets) { $ghArgs += $asset }
$ghArgs += @('--verify-tag', '--title', $Title, '--notes-file', $NotesFile)
if ($isPrerelease) { $ghArgs += '--prerelease' }
if ($Draft) { $ghArgs += '--draft' }
if ($Latest) { $ghArgs += '--latest' }
if ($Repo) { $ghArgs += @('--repo', $Repo) }

if ($DryRun) {
    Write-Host "gh command (dry run):"
    $quoted = @('gh') + ($ghArgs | ForEach-Object {
        if ($_ -match '\s') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ }
    })
    Write-Host ($quoted -join ' ')
    Write-Host ("version={0} tag={1} prerelease={2} draft={3} assets={4}" -f $Version, $Tag, $isPrerelease, [bool]$Draft, $assets.Count)
    exit 0
}

if (-not (Get-Command gh -ErrorAction SilentlyContinue)) {
    throw "gh CLI not found. Install GitHub CLI first."
}
& gh auth status | Out-Null
if ($LASTEXITCODE -ne 0) { throw "gh is not authenticated. Run: gh auth login" }
& gh @ghArgs
if ($LASTEXITCODE -ne 0) { throw "gh release create failed" }
Write-Host ("[kOS] GitHub release {0} created" -f $Tag) -ForegroundColor Green
