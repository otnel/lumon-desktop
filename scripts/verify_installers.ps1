param(
    [Parameter(Mandatory = $true)][string]$Version,
    [Parameter(Mandatory = $true)][string]$SetupPath,
    [Parameter(Mandatory = $true)][string]$MsiPath,
    [Parameter(Mandatory = $true)][string]$DesktopSource,
    [Parameter(Mandatory = $true)][string]$FleetSource,
    [Parameter(Mandatory = $true)][string]$ShellSource,
    [Parameter(Mandatory = $true)][string]$RuntimeSource,
    [string]$PreviousVersion = "",
    [string]$PreviousSetupPath = "",
    [string]$PreviousMsiPath = "",
    [string]$PreviousDesktop = "",
    [string]$PreviousFleet = ""
)

$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"

function Require-File([string]$Path, [string]$Label) {
    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "Falta $Label`: $Path"
    }
}
function Assert-True([bool]$Condition, [string]$Message) {
    if (-not $Condition) { throw "VERIFICACION FALLIDA: $Message" }
}
function Sha256([string]$Path) {
    (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
function Wait-Until([scriptblock]$Condition, [int]$TimeoutSeconds, [string]$Message) {
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    do {
        if (& $Condition) { return }
        Start-Sleep -Milliseconds 500
    } while ((Get-Date) -lt $deadline)
    throw "TIMEOUT: $Message"
}
function Run-Process([string]$FilePath, [string[]]$Arguments, [string]$Label) {
    Write-Host ">> $Label"
    $joined = ($Arguments | ForEach-Object {
        if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ }
    }) -join " "
    $process = Start-Process -FilePath $FilePath -ArgumentList $joined -PassThru -Wait
    if ($process.ExitCode -ne 0) {
        throw "$Label termino con codigo $($process.ExitCode)"
    }
    return $process.ExitCode
}
function Run-Process-AllowFailure([string]$FilePath, [string[]]$Arguments, [string]$Label) {
    Write-Host ">> $Label"
    $joined = ($Arguments | ForEach-Object {
        if ($_ -match '[\s"]') { '"' + ($_ -replace '"', '\"') + '"' } else { $_ }
    }) -join " "
    $process = Start-Process -FilePath $FilePath -ArgumentList $joined -PassThru -Wait
    return $process.ExitCode
}
function Get-RegDefault([string]$Key) {
    if (-not (Test-Path -LiteralPath $Key)) { return $null }
    $item = Get-Item -LiteralPath $Key
    return $item.GetValue("")
}
function Expected-Handler([string]$ExePath) {
    '"{0}" "%1"' -f $ExePath
}

$repo = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$versionDirName = $Version
$setup = (Resolve-Path -LiteralPath $SetupPath).Path
$msi = (Resolve-Path -LiteralPath $MsiPath).Path
$desktop = (Resolve-Path -LiteralPath $DesktopSource).Path
$fleet = (Resolve-Path -LiteralPath $FleetSource).Path
$shell = (Resolve-Path -LiteralPath $ShellSource).Path
$runtime = (Resolve-Path -LiteralPath $RuntimeSource).Path
$temp = if ($env:RUNNER_TEMP) { $env:RUNNER_TEMP } else { [System.IO.Path]::GetTempPath() }
$logDir = Join-Path $temp "lumon-installer-verify"
New-Item -ItemType Directory -Force -Path $logDir | Out-Null

Require-File $setup "Lumon-Setup-x64.exe"
Require-File $msi "Lumon-x64.msi"
Require-File $desktop "lumon-desktop.exe"
Require-File $fleet "fleet-node.exe"
Require-File $shell "lumon-shell.exe"
Require-File $runtime "lumon-runtime.exe"
$desktopHash = Sha256 $desktop
$fleetHash = Sha256 $fleet
$shellHash = Sha256 $shell
$runtimeHash = Sha256 $runtime
$legalFiles = @("LICENSE", "NOTICE.md", "ACKNOWLEDGEMENTS.md", "THIRD_PARTY_NOTICES.md", "PRIVACY.md", "SECURITY.md")

$personalDir = Join-Path $env:LOCALAPPDATA "Lumon"
$personalRootExe = Join-Path $personalDir "lumon-desktop.exe"
$personalShellExe = Join-Path $personalDir "lumon-shell.exe"
$personalRuntimeDir = Join-Path $personalDir "runtimes\versions\$versionDirName"
$personalUninstallKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\LumonDesktop_is1"
$personalProtocolKey = "HKCU:\Software\Classes\pymeshub"
$managedDir = Join-Path $env:ProgramFiles "Lumon"
$managedExe = Join-Path $managedDir "lumon-desktop.exe"
$managedProtocolKey = "HKLM:\Software\Classes\pymeshub"
$userDataMarkerDir = Join-Path $env:APPDATA "lumon-desktop"
$userDataMarker = Join-Path $userDataMarkerDir "installer-verify.marker"

Assert-True (-not (Test-Path -LiteralPath $personalDir)) "Ya existe una instalacion personal previa en $personalDir"
Assert-True (-not (Test-Path -LiteralPath (Join-Path $managedDir "managed.install"))) "Ya existe una instalacion administrada previa en $managedDir"
New-Item -ItemType Directory -Force -Path $userDataMarkerDir | Out-Null
Set-Content -LiteralPath $userDataMarker -Value "preserve-me" -Encoding ASCII

# --- Personal edition (Inno Setup) -----------------------------------------
$hasPrevious = -not [string]::IsNullOrWhiteSpace($PreviousVersion) -and
    -not [string]::IsNullOrWhiteSpace($PreviousSetupPath) -and
    -not [string]::IsNullOrWhiteSpace($PreviousMsiPath)
if ($hasPrevious) {
    Require-File $PreviousSetupPath "Previous Lumon-Setup-x64.exe"
    Require-File $PreviousMsiPath "Previous Lumon-x64.msi"
    Require-File $PreviousDesktop "Previous lumon-desktop.exe"
    Require-File $PreviousFleet "Previous fleet-node.exe"
    $prevSetup = (Resolve-Path -LiteralPath $PreviousSetupPath).Path
    $prevMsi = (Resolve-Path -LiteralPath $PreviousMsiPath).Path
    $prevDesktopHash = Sha256 $PreviousDesktop

    Run-Process $prevSetup @("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/LOG=$logDir\personal-previous-install.log") "Instalacion personal previa $PreviousVersion" | Out-Null
    Wait-Until { (Test-Path -LiteralPath $personalRootExe) -and (Test-Path -LiteralPath (Join-Path $personalDir "setup.json")) } 60 "instalacion personal previa"
    Assert-True ((Sha256 $personalRootExe) -eq $prevDesktopHash) "El ejecutable personal previo coincide con $PreviousVersion"
    Assert-True (Test-Path -LiteralPath (Join-Path $personalDir "runtimes\versions\$PreviousVersion\lumon-runtime.exe")) "Existe runtimes/versions/$PreviousVersion en la instalacion previa"

    Write-Host ">> Actualizacion personal $PreviousVersion -> $Version"
    Run-Process $setup @("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/LOG=$logDir\personal-upgrade.log") "Actualizacion personal a $Version" | Out-Null
} else {
    Run-Process $setup @("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/LOG=$logDir\personal-install.log") "Instalacion personal $Version" | Out-Null
}
Wait-Until { (Test-Path -LiteralPath (Join-Path $personalDir "setup.json")) -and (Test-Path -LiteralPath $personalRuntimeDir) } 60 "archivos personales instalados"
Assert-True ((Sha256 $personalRootExe) -eq $desktopHash) "Launcher personal coincide con lumon-desktop.exe"
Assert-True ((Sha256 $personalShellExe) -eq $shellHash) "Shell personal coincide con lumon-shell.exe"
Assert-True ((Sha256 (Join-Path $personalRuntimeDir "lumon-runtime.exe")) -eq $runtimeHash) "Runtime personal coincide"
Assert-True ((Sha256 (Join-Path $personalRuntimeDir "fleet-node.exe")) -eq $fleetHash) "Fleet Node del runtime coincide"
$runtimeState = Get-Content -LiteralPath (Join-Path $personalDir "runtimes\runtime-state.json") -Raw | ConvertFrom-Json
Assert-True ($runtimeState.current -eq $Version) "runtime-state.json current=$($runtimeState.current)"
$setupMeta = Get-Content -LiteralPath (Join-Path $personalDir "setup.json") -Raw | ConvertFrom-Json
Assert-True ($setupMeta.version -eq $Version) "setup.json version=$($setupMeta.version)"
Assert-True ($setupMeta.channel -eq "stable") "setup.json channel=stable"
foreach ($doc in $legalFiles) {
    Require-File (Join-Path $personalDir "legal\$doc") "Documento legal personal $doc"
}
Assert-True (Test-Path -LiteralPath $personalUninstallKey) "Registro de desinstalacion personal"
Assert-True ((Get-RegDefault "$personalProtocolKey\shell\open\command") -eq (Expected-Handler $personalRootExe)) "Deep link personal HKCU apunta al launcher"
Assert-True ((Get-RegDefault "$personalProtocolKey\DefaultIcon") -like "*$personalRootExe*") "Icono de protocolo personal"

# Reinstall/repair: restore a removed payload without touching user data.
Remove-Item -LiteralPath $personalRootExe -Force
Run-Process $setup @("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/LOG=$logDir\personal-repair.log") "Reparacion personal" | Out-Null
Assert-True (Test-Path -LiteralPath $personalRootExe) "Reinstalar restaura el launcher"
Assert-True ((Sha256 $personalRootExe) -eq $desktopHash) "Reinstalar restaura el hash esperado"
Assert-True ((Get-RegDefault "$personalProtocolKey\shell\open\command") -eq (Expected-Handler $personalRootExe)) "Deep link personal tras reparar"
Assert-True ((Test-Path -LiteralPath $userDataMarker) -and ((Get-Content -LiteralPath $userDataMarker -Raw).Trim() -eq "preserve-me")) "Datos de usuario intactos tras instalar/reparar"

# The per-machine MSI must refuse to install while the personal edition exists.
$guardCode = Run-Process-AllowFailure "msiexec.exe" @("/i", $msi, "/qn", "/norestart", "/L*v", "$logDir\msi-guard-personal.log") "MSI rechaza edicion personal instalada"
Assert-True ($guardCode -ne 0) "MSI debe fallar mientras existe la edicion personal (codigo $guardCode)"
Assert-True (-not (Test-Path -LiteralPath (Join-Path $managedDir "managed.install"))) "MSI bloqueado no crea managed.install"

$personalUninstaller = Join-Path $personalDir "unins000.exe"
Require-File $personalUninstaller "Desinstalador personal"
Write-Host ">> Desinstalacion personal"
Start-Process -FilePath $personalUninstaller -ArgumentList "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /LOG=$logDir\personal-uninstall.log" -Wait | Out-Null
Wait-Until {
    (-not (Test-Path -LiteralPath $personalRootExe)) -and
    (-not (Test-Path -LiteralPath $personalShellExe)) -and
    (-not (Test-Path -LiteralPath $personalUninstaller)) -and
    (-not (Test-Path -LiteralPath $personalUninstallKey)) -and
    (-not (Test-Path -LiteralPath $personalProtocolKey)) -and
    (-not (Test-Path -LiteralPath (Join-Path $personalDir "runtimes")))
} 90 "desinstalacion personal limpia archivos, shell, runtimes, desinstalador, registro y deep link"
Assert-True ((Test-Path -LiteralPath $userDataMarker) -and ((Get-Content -LiteralPath $userDataMarker -Raw).Trim() -eq "preserve-me")) "Datos de usuario intactos tras desinstalar"

# --- Managed edition (WiX MSI) ---------------------------------------------
if ($hasPrevious) {
    Run-Process "msiexec.exe" @("/i", $prevMsi, "/qn", "/norestart", "/L*v", "$logDir\msi-previous-install.log") "Instalacion MSI previa $PreviousVersion" | Out-Null
    Wait-Until { (Test-Path -LiteralPath (Join-Path $managedDir "lumon-desktop.exe")) -and (Test-Path -LiteralPath (Join-Path $managedDir "managed.install")) } 120 "instalacion MSI previa"
    Assert-True ((Sha256 $managedExe) -eq $prevDesktopHash) "MSI previo instala lumon-desktop.exe $PreviousVersion"
    Assert-True ((Get-RegDefault "$managedProtocolKey\shell\open\command") -eq (Expected-Handler $managedExe)) "Deep link HKLM previo"
    Write-Host ">> Actualizacion MSI $PreviousVersion -> $Version"
}
Run-Process "msiexec.exe" @("/i", $msi, "/qn", "/norestart", "/L*v", "$logDir\msi-install.log") "Instalacion/actualizacion MSI $Version" | Out-Null
Wait-Until { (Test-Path -LiteralPath (Join-Path $managedDir "managed.install")) -and ((Sha256 $managedExe) -eq $desktopHash) } 120 "MSI $Version instalado"
Assert-True ((Sha256 (Join-Path $managedDir "fleet-node.exe")) -eq $fleetHash) "Fleet Node administrado coincide"
$marker = Get-Content -LiteralPath (Join-Path $managedDir "managed.install") -Raw
Assert-True ($marker -match "version=$([regex]::Escape($Version))") "managed.install contiene version=$Version"
foreach ($doc in $legalFiles) {
    Require-File (Join-Path $managedDir "legal\$doc") "Documento legal administrado $doc"
}
Assert-True ((Get-RegDefault "$managedProtocolKey\shell\open\command") -eq (Expected-Handler $managedExe)) "Deep link HKLM apunta al ejecutable administrado"

# Repair: remove a versioned payload and run MSI reinstall.
Remove-Item -LiteralPath $managedExe -Force
Run-Process "msiexec.exe" @("/i", $msi, "/qn", "/norestart", "REINSTALL=ALL", "REINSTALLMODE=vomus", "/L*v", "$logDir\msi-repair.log") "Reparacion MSI" | Out-Null
Wait-Until { (Test-Path -LiteralPath $managedExe) -and ((Sha256 $managedExe) -eq $desktopHash) } 120 "reparacion MSI restaura lumon-desktop.exe"
Assert-True ((Get-RegDefault "$managedProtocolKey\shell\open\command") -eq (Expected-Handler $managedExe)) "Deep link HKLM tras reparar MSI"

# The personal setup must refuse to install while the managed MSI exists.
$personalGuardCode = Run-Process-AllowFailure $setup @("/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/SP-", "/LOG=$logDir\personal-guard-managed.log") "Setup personal rechaza edicion administrada"
Assert-True ($personalGuardCode -ne 0) "Setup personal debe fallar mientras existe managed.install (codigo $personalGuardCode)"
Assert-True (-not (Test-Path -LiteralPath $personalRootExe)) "Setup bloqueado no crea launcher personal"
Assert-True ((Get-RegDefault "$managedProtocolKey\shell\open\command") -eq (Expected-Handler $managedExe)) "Setup bloqueado no altera deep link administrado"

Write-Host ">> Desinstalacion MSI"
Run-Process "msiexec.exe" @("/x", $msi, "/qn", "/norestart", "/L*v", "$logDir\msi-uninstall.log") "Desinstalacion MSI" | Out-Null
Wait-Until {
    (-not (Test-Path -LiteralPath $managedExe)) -and
    (-not (Test-Path -LiteralPath (Join-Path $managedDir "managed.install"))) -and
    ($null -eq (Get-RegDefault "$managedProtocolKey\shell\open\command"))
} 120 "desinstalacion MSI limpia ejecutables, marcador y deep link"
Assert-True ((Test-Path -LiteralPath $userDataMarker) -and ((Get-Content -LiteralPath $userDataMarker -Raw).Trim() -eq "preserve-me")) "Datos de usuario intactos tras desinstalar MSI"

Remove-Item -LiteralPath $userDataMarker -Force -ErrorAction SilentlyContinue
Write-Host "OK: instalacion, upgrade, reparacion, desinstalacion y deep links verificados para LUMON Desktop $Version (Setup + MSI)."
