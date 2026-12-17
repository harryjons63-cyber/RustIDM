param(
    [string]$ExtensionId = ""
)

$ErrorActionPreference = "Stop"

$scriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
$rootDir = Split-Path -Parent $scriptDir

$candidates = @(
    (Join-Path $rootDir "rust-idm-host.exe"),
    (Join-Path $rootDir "release\rust-idm-host.exe"),
    "$env:LOCALAPPDATA\RustIDM\rust-idm-host.exe",
    "C:\Program Files\RustIDM\rust-idm-host.exe"
)

$hostExe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $hostExe) {
    throw "rust-idm-host.exe not found in any expected location."
}

$hostDir = Split-Path -Parent $hostExe
$manifestPath = Join-Path $hostDir "com.rustidm.host.json"

$origins = New-Object System.Collections.Generic.List[string]

if ($ExtensionId.Trim() -ne "") {
    $cleanId = $ExtensionId.Trim()
    $origins.Add("chrome-extension://$cleanId/")
} else {
    $prefFiles = @(
        "$env:LOCALAPPDATA\Google\Chrome\User Data\Default\Preferences",
        "$env:LOCALAPPDATA\Microsoft\Edge\User Data\Default\Preferences"
    )

    foreach ($pref in $prefFiles) {
        if (Test-Path $pref) {
            try {
                $json = Get-Content $pref -Raw -Encoding UTF8 | ConvertFrom-Json
                $settings = $json.extensions.settings
                if ($settings) {
                    foreach ($prop in $settings.PSObject.Properties) {
                        $extPath = $prop.Value.path
                        $extName = $prop.Value.manifest.name
                        if (($extPath -and $extPath -like "*rust-idm\extension*") -or ($extName -and $extName -like "*RustIDM*")) {
                            $origin = "chrome-extension://$($prop.Name)/"
                            if (-not $origins.Contains($origin)) {
                                $origins.Add($origin)
                            }
                        }
                    }
                }
            } catch {
                # ignore unreadable browser profile
            }
        }
    }
}

if ($origins.Count -eq 0) {
    Write-Host "Could not auto-detect unpacked RustIDM extension ID from Chrome/Edge." -ForegroundColor Yellow
    $manualId = Read-Host "Paste your RustIDM Extension ID from chrome://extensions or edge://extensions"
    if ([string]::IsNullOrWhiteSpace($manualId)) {
        throw "Extension ID is required."
    }
    $origins.Add("chrome-extension://$($manualId.Trim())/")
}

$manifestObj = [ordered]@{
    name = "com.rustidm.host"
    description = "RustIDM Native Messaging Auto-Launcher"
    path = $hostExe
    type = "stdio"
    allowed_origins = @($origins)
}

$manifestJson = $manifestObj | ConvertTo-Json -Depth 4
try {
    [System.IO.File]::WriteAllText($manifestPath, $manifestJson, (New-Object System.Text.UTF8Encoding($false)))
} catch {
    $fallbackDir = "$env:LOCALAPPDATA\RustIDM"
    New-Item -ItemType Directory -Force -Path $fallbackDir | Out-Null
    $manifestPath = Join-Path $fallbackDir "com.rustidm.host.json"
    [System.IO.File]::WriteAllText($manifestPath, $manifestJson, (New-Object System.Text.UTF8Encoding($false)))
}

$regPaths = @(
    "HKCU:\Software\Google\Chrome\NativeMessagingHosts\com.rustidm.host",
    "HKCU:\Software\Microsoft\Edge\NativeMessagingHosts\com.rustidm.host"
)

foreach ($rp in $regPaths) {
    New-Item -Path $rp -Force | Out-Null
    Set-ItemProperty -Path $rp -Name "(Default)" -Value $manifestPath
}

Write-Host "Registered RustIDM Native Messaging Host successfully!" -ForegroundColor Green
Write-Host "Manifest: $manifestPath"
Write-Host "Allowed origins: $($origins -join ', ')"
