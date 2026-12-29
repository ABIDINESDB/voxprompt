param(
    [switch]$SkipShortcut
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
$ExeSource = Join-Path $RepoRoot "target\release\voxprompt.exe"

if (-not (Test-Path $ExeSource)) {
    Write-Error "Binaire release introuvable : $ExeSource`nLancez d'abord : cargo build --release -j 2"
}

$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\VoxPrompt"
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null

$ExeDest = Join-Path $InstallDir "voxprompt.exe"
Copy-Item -Force $ExeSource $ExeDest

$ExampleSrc = Join-Path $RepoRoot "examples\demo_youtube_fr.md"
if (Test-Path $ExampleSrc) {
    Copy-Item -Force $ExampleSrc (Join-Path $InstallDir "demo_youtube_fr.md")
}

Write-Host "VoxPrompt installé dans : $ExeDest" -ForegroundColor Green

if (-not $SkipShortcut) {
    $WshShell = New-Object -ComObject WScript.Shell

    # Raccourci Bureau
    $DesktopLink = Join-Path ([Environment]::GetFolderPath("Desktop")) "VoxPrompt.lnk"
    $Shortcut = $WshShell.CreateShortcut($DesktopLink)
    $Shortcut.TargetPath = $ExeDest
    $Shortcut.WorkingDirectory = $InstallDir
    $Shortcut.Description = "VoxPrompt — Prompteur YouTube & Voix Off (Rust)"
    $Shortcut.Save()
    Write-Host "Raccourci Bureau créé : $DesktopLink" -ForegroundColor Cyan

    # Raccourci Menu Démarrer
    $StartMenuDir = Join-Path ([Environment]::GetFolderPath("StartMenu")) "Programs"
    $StartMenuLink = Join-Path $StartMenuDir "VoxPrompt.lnk"
    $Shortcut2 = $WshShell.CreateShortcut($StartMenuLink)
    $Shortcut2.TargetPath = $ExeDest
    $Shortcut2.WorkingDirectory = $InstallDir
    $Shortcut2.Description = "VoxPrompt — Prompteur YouTube & Voix Off (Rust)"
    $Shortcut2.Save()
    Write-Host "Raccourci Menu Démarrer créé : $StartMenuLink" -ForegroundColor Cyan
}

Write-Host "`nInstallation terminée ! Double-cliquez sur VoxPrompt sur votre Bureau." -ForegroundColor Green
