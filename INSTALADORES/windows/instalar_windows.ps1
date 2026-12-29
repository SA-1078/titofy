# ==============================================================================
# Titofy — Instalador Portable / Local para Windows (PowerShell)
# ==============================================================================
$ErrorActionPreference = "Stop"

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "         🚀 INSTALADOR DE TITOFY PARA WINDOWS             " -ForegroundColor Cyan
Write-Host "==========================================================" -ForegroundColor Cyan

$RepoDir = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$BundleSrc = Join-Path $RepoDir "desktop\build\windows\x64\runner\Release"
$InstallDir = Join-Path $env:LocalAppData "Titofy"
$DesktopShortcut = Join-Path ([Environment]::GetFolderPath("Desktop")) "Titofy.lnk"
$StartMenuDir = Join-Path ([Environment]::GetFolderPath("Programs")) "Titofy"

# 1. Compilar motor nativo Rust (titofy_ffi.dll) y release Flutter si no existen
$RustDll = Join-Path $RepoDir "rust\target\release\titofy_ffi.dll"
if (-not (Test-Path $RustDll)) {
    Write-Host "🦀 Compilando motor nativo Rust (titofy_ffi.dll con Vulkan)..." -ForegroundColor Yellow
    Push-Location (Join-Path $RepoDir "rust")
    # Carpeta corta: la ruta por defecto supera MAX_PATH al compilar los shaders de Vulkan
    $env:CARGO_TARGET_DIR = "C:\t"
    cargo build --release -p titofy-ffi --features vulkan
    Remove-Item Env:CARGO_TARGET_DIR
    Pop-Location
    New-Item -ItemType Directory -Force -Path (Split-Path $RustDll) | Out-Null
    Copy-Item "C:\t\release\titofy_ffi.dll" $RustDll -Force
}

if (-not (Test-Path "$BundleSrc\desktop.exe")) {
    Write-Host "⚙️ Compilando release nativo de Titofy en Windows..." -ForegroundColor Yellow
    Push-Location (Join-Path $RepoDir "desktop")
    flutter build windows --release
    Pop-Location
}

# 2. Copiar bundle nativo autocontenido (Flutter + titofy_ffi.dll)
Write-Host "📦 Copiando archivos de Titofy a $InstallDir..." -ForegroundColor Green
if (Test-Path $InstallDir) {
    # Se conserva backend\ (y su .venv) entre reinstalaciones: recrearlo descarga cientos de MB.
    Get-ChildItem $InstallDir -Force | Where-Object { $_.Name -ne "backend" } | Remove-Item -Recurse -Force
}
New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
Copy-Item "$BundleSrc\*" -Destination $InstallDir -Recurse -Force

# 2b. Motor de IA Python (opcional): backend\ junto al .exe + entorno virtual.
# Sin Python se usa solo el motor Rust (modelo base). NO PROBADO en Windows todavía.
Write-Host "🐍 Instalando motor de IA Python (opcional)..." -ForegroundColor Green
$BackendDst = Join-Path $InstallDir "backend"
robocopy (Join-Path $RepoDir "backend") $BackendDst /E /XD .venv __pycache__ logs lrc /NFL /NDL /NJH /NJS | Out-Null
$Py = Get-Command python -ErrorAction SilentlyContinue
if ($Py) {
    $Venv = Join-Path $BackendDst ".venv"
    $VenvPy = Join-Path $Venv "Scripts\python.exe"
    if (-not (Test-Path $VenvPy)) { & python -m venv $Venv }
    if (Test-Path $VenvPy) {
        & $VenvPy -m pip install -q -r (Join-Path $BackendDst "requirements-ai.txt")
        if ($LASTEXITCODE -ne 0) { Write-Host "⚠️ Falló la instalación de dependencias Python; se usará el motor Rust." -ForegroundColor Yellow }
        elseif (Get-Command nvidia-smi -ErrorAction SilentlyContinue) {
            Write-Host "   GPU NVIDIA detectada: instalando librerías CUDA (~1.5 GB)..." -ForegroundColor Green
            & $VenvPy -m pip install -q -r (Join-Path $BackendDst "requirements-cuda.txt")
        }
    }
} else {
    Write-Host "⚠️ Python no encontrado; Titofy usará el motor Rust. Instala Python 3.10+ (con Add to PATH) y repite para mejor calidad de IA." -ForegroundColor Yellow
}

# 3. Crear accesos directos
Write-Host "🖥️ Creando accesos directos..." -ForegroundColor Green
$WshShell = New-Object -ComObject WScript.Shell
$ExePath = Join-Path $InstallDir "desktop.exe"

# Acceso directo en escritorio
$Shortcut = $WshShell.CreateShortcut($DesktopShortcut)
$Shortcut.TargetPath = $ExePath
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.IconLocation = $ExePath
$Shortcut.Description = "Titofy - Reproductor de Música y Letras IA"
$Shortcut.Save()

# Acceso directo en Menú Inicio
New-Item -ItemType Directory -Path $StartMenuDir -Force | Out-Null
$MenuShortcut = $WshShell.CreateShortcut((Join-Path $StartMenuDir "Titofy.lnk"))
$MenuShortcut.TargetPath = $ExePath
$MenuShortcut.WorkingDirectory = $InstallDir
$MenuShortcut.IconLocation = $ExePath
$MenuShortcut.Description = "Titofy - Reproductor de Música y Letras IA"
$MenuShortcut.Save()

Write-Host "==========================================================" -ForegroundColor Cyan
Write-Host "  ✅ ¡Instalación completada con éxito en Windows!        " -ForegroundColor Green
Write-Host "  • Puedes abrir Titofy desde tu Escritorio o Menú Inicio." -ForegroundColor Green
Write-Host "==========================================================" -ForegroundColor Cyan
