param(
    [Parameter(Mandatory = $true)][string]$Version,
    [string]$BinDir = "dist",
    [string]$OutDir = "dist",
    [string]$WorkDir = "dist/installer-work",
    [string]$Iscc = "iscc",
    [string]$Wix = "wix"
)

$ErrorActionPreference = "Stop"
$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
function Resolve-Abs([string]$Path) {
    if ([System.IO.Path]::IsPathRooted($Path)) { return $Path }
    return (Join-Path $repo $Path)
}
$binAbs = Resolve-Abs $BinDir
$outAbs = Resolve-Abs $OutDir
$workAbs = Resolve-Abs $WorkDir

if ($Version -notmatch '^\d+\.\d+\.\d+([\-+][0-9A-Za-z.\-+]+)?$') {
    throw "Version inválida: $Version"
}
foreach ($artifact in @("lumon-desktop.exe", "fleet-node.exe", "lumon-shell.exe", "lumon-runtime.exe")) {
    $path = Join-Path $binAbs $artifact
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "Artefacto faltante: $path"
    }
}
foreach ($asset in @("assets/icons/icon.ico", "assets/icons/lumon-app-icon-64.png", "assets/icons/lumon-app-icon-192.png")) {
    if (-not (Test-Path -LiteralPath (Join-Path $repo $asset) -PathType Leaf)) {
        throw "Recurso faltante: $asset"
    }
}

New-Item -ItemType Directory -Force -Path $outAbs | Out-Null
New-Item -ItemType Directory -Force -Path $workAbs | Out-Null

$setupMetadata = [ordered]@{
    schema = 1
    version = $Version
    channel = "stable"
    releaseTag = "v$Version"
    generatedAt = (Get-Date).ToUniversalTime().ToString("o")
}
$setupJson = Join-Path $workAbs "setup.json"
[System.IO.File]::WriteAllText(
    $setupJson,
    ($setupMetadata | ConvertTo-Json -Depth 4) + "`n",
    (New-Object System.Text.UTF8Encoding($false))
)
$runtimeState = [ordered]@{
    schema = 1
    current = $Version
    previous = $null
    pending = $null
}
$runtimeStateJson = Join-Path $workAbs "runtime-state.json"
[System.IO.File]::WriteAllText(
    $runtimeStateJson,
    ($runtimeState | ConvertTo-Json -Depth 4) + "`n",
    (New-Object System.Text.UTF8Encoding($false))
)
$managedMarker = Join-Path $workAbs "managed.install"
[System.IO.File]::WriteAllText(
    $managedMarker,
    "managed-by=WindowsInstaller`nversion=$Version`n",
    (New-Object System.Text.UTF8Encoding($false))
)

Write-Host "Construyendo Lumon-Setup-x64.exe…"
& $Iscc `
    "/DVersion=$Version" `
    "/DOutput=$outAbs" `
    "/DBinDir=$binAbs" `
    "/DWorkDir=$workAbs" `
    "/DRepo=$repo" `
    (Join-Path $repo "resources/windows/setup.iss")
if ($LASTEXITCODE -ne 0) { throw "ISCC falló con código $LASTEXITCODE" }

Write-Host "Construyendo Lumon-x64.msi…"
$msiPath = Join-Path $outAbs "Lumon-x64.msi"
& $Wix build `
    (Join-Path $repo "resources/windows/managed.wxs") `
    -arch x64 `
    -d "Version=$Version" `
    -d "BinDir=$binAbs" `
    -d "WorkDir=$workAbs" `
    -d "Repo=$repo" `
    -d "IconPath=$(Join-Path $repo 'assets/icons/icon.ico')" `
    -o $msiPath
if ($LASTEXITCODE -ne 0) { throw "WiX falló con código $LASTEXITCODE" }

$setupPath = Join-Path $outAbs "Lumon-Setup-x64.exe"
foreach ($installer in @($setupPath, $msiPath)) {
    if (-not (Test-Path -LiteralPath $installer -PathType Leaf)) {
        throw "Instalador no generado: $installer"
    }
    $hash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
    $size = (Get-Item -LiteralPath $installer).Length
    Write-Host "$([System.IO.Path]::GetFileName($installer)) size=$size sha256=$hash"
}
