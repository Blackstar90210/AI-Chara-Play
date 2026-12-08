# ==============================================================================
# AI Chara-Play — Script di Packaging Portatile Windows
# Genera releases/AI-Chara-Play-v<version>.zip con Python 3.12 Embedded
# Esclude rigorosamente dati utente, modelli, runtime, test e file di sviluppo.
# ==============================================================================

param(
    [switch]$SkipEmbeddedPython,
    [string]$OutputDir = ""
)

$ErrorActionPreference = "Stop"

$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$InitFile = Join-Path $RootDir "engine\__init__.py"
$InitContent = Get-Content $InitFile -Raw
if ($InitContent -notmatch 'APP_VERSION\s*=\s*"([^"]+)"') {
    throw "Impossibile leggere APP_VERSION da engine\__init__.py"
}
$Version = $Matches[1]
$ReleasesDir = if ($OutputDir) { $OutputDir } else { Join-Path $RootDir "releases" }
$ArchiveDir = Join-Path $RootDir "archive"
$ZipName = "AI-Chara-Play-v$Version.zip"
$ZipPath = Join-Path $ReleasesDir $ZipName

New-Item -ItemType Directory -Path $ReleasesDir -Force | Out-Null

# Se esiste gia' uno ZIP con lo stesso nome nella cartella locale releases/, archivialo
if ((-not $OutputDir) -and (Test-Path $ZipPath)) {
    New-Item -ItemType Directory -Path $ArchiveDir -Force | Out-Null
    $Stamp = Get-Date -Format "yyyyMMdd_HHmmss"
    $Moved = Join-Path $ArchiveDir "AI-Chara-Play-v${Version}_${Stamp}.zip"
    Move-Item -Path $ZipPath -Destination $Moved
    Write-Host "Archiviato pacchetto precedente in: $Moved"
}

$StageRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("aicp_release_stage_" + [Guid]::NewGuid().ToString("N"))
$AppStage = Join-Path $StageRoot "AI-Chara-Play"
New-Item -ItemType Directory -Path $AppStage -Force | Out-Null

try {
    # 1. Copia file principali autorizzati
    $RootFiles = @(
        "Avvia_AI_Chara-Play.bat",
        "Configura_Firewall_WiFi.bat",
        "LEGGIMI_GUIDA_RAPIDA.md",
        "LEGGIMI_GUIDA_RAPIDA.html",
        "README.md",
        "CHANGELOG.md"
    )
    foreach ($rf in $RootFiles) {
        $src = Join-Path $RootDir $rf
        if (Test-Path $src) {
            Copy-Item -Path $src -Destination (Join-Path $AppStage $rf) -Force
        }
    }

    # 2. Copia engine/ (solo codice runtime, esclusi tests/ e __pycache__)
    $EngineStage = Join-Path $AppStage "engine"
    New-Item -ItemType Directory -Path $EngineStage -Force | Out-Null
    Get-ChildItem -Path (Join-Path $RootDir "engine") -File | Where-Object {
        $_.Extension -in @(".py", ".txt", ".md") -and $_.Name -ne "CONTRATTO_API.md"
    } | ForEach-Object {
        Copy-Item -Path $_.FullName -Destination (Join-Path $EngineStage $_.Name) -Force
    }

    # 3. Copia ui/ completa (100% locale offline)
    Copy-Item -Path (Join-Path $RootDir "ui") -Destination (Join-Path $AppStage "ui") -Recurse -Force

    # 4. Prepara cartelle vuote pulite per l'utente finale (data, models, runtime)
    foreach ($emptyDir in @("data", "models", "runtime")) {
        $dPath = Join-Path $AppStage $emptyDir
        New-Item -ItemType Directory -Path $dPath -Force | Out-Null
        Set-Content -Path (Join-Path $dPath ".keep") -Value "" -Encoding Ascii
    }

    # 5. Integra Python 3.12 Embedded + librerie runtime (zero installazione per l'utente)
    if (-not $SkipEmbeddedPython) {
        $PyEmbedUrl = "https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip"
        $PyEmbedExpectedSha256 = "4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3"
        $PyZip = Join-Path $StageRoot "python-embed.zip"
        $PyDest = Join-Path $AppStage "python_embedded"
        New-Item -ItemType Directory -Path $PyDest -Force | Out-Null

        Write-Host "Scaricamento Python 3.12 Embedded (Windows x64)..."
        Invoke-WebRequest -Uri $PyEmbedUrl -OutFile $PyZip -UseBasicParsing
        $ActualPyHash = (Get-FileHash -Path $PyZip -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($ActualPyHash -ne $PyEmbedExpectedSha256) {
            throw "Verifica SHA-256 Python 3.12 Embedded fallita: atteso $PyEmbedExpectedSha256, ottenuto $ActualPyHash"
        }
        Expand-Archive -Path $PyZip -DestinationPath $PyDest -Force

        # Abilita import site + percorso radice del progetto in python312._pth
        $PthFile = Join-Path $PyDest "python312._pth"
        $PthLines = @(
            "python312.zip",
            ".",
            "..",
            "Lib/site-packages",
            "import site"
        )
        Set-Content -Path $PthFile -Value ($PthLines -join "`r`n") -Encoding Ascii

        $SitePackages = Join-Path $PyDest "Lib\site-packages"
        New-Item -ItemType Directory -Path $SitePackages -Force | Out-Null

        $VenvPy = Join-Path $RootDir ".venv\Scripts\python.exe"
        if (-not (Test-Path $VenvPy)) { $VenvPy = "python" }

        Write-Host "Installazione dipendenze runtime (FastAPI, Uvicorn, HTTPX, Pydantic, Segno, PyWebView) per Python 3.12..."
        & $VenvPy -m pip install `
            --quiet `
            --disable-pip-version-check `
            --target $SitePackages `
            --python-version 3.12 `
            --platform win_amd64 `
            --implementation cp `
            --only-binary=:all: `
            "fastapi>=0.115.0,<1.0.0" `
            "uvicorn>=0.32.0,<1.0.0" `
            "httpx>=0.27.0,<1.0.0" `
            "pydantic>=2.9.0,<3.0.0" `
            "segno>=1.6.0,<2.0.0" `
            "pythonnet>=3.0.0,<4.0.0" `
            "bottle>=0.13.0,<1.0.0"

        if ($LASTEXITCODE -ne 0) {
            throw "Installazione dipendenze binarie per Python Embedded fallita."
        }

        # pywebview 6.x usa proxy_tools (puro Python senza wheel su PyPI): installazione separata pulita
        & $VenvPy -m pip install `
            --quiet `
            --disable-pip-version-check `
            --target $SitePackages `
            --no-deps `
            --only-binary=:all: `
            "pywebview>=6.0,<7.0"

        if ($LASTEXITCODE -ne 0) {
            throw "Installazione pywebview per Python Embedded fallita."
        }

        & $VenvPy -m pip install `
            --quiet `
            --disable-pip-version-check `
            --target $SitePackages `
            --no-deps `
            "proxy_tools>=0.1.0,<1.0.0"

        if ($LASTEXITCODE -ne 0) {
            throw "Installazione proxy_tools per Python Embedded fallita."
        }

        # Rimuove eventuali __pycache__ dentro site-packages per ridurre peso
        Get-ChildItem -Path $SitePackages -Directory -Recurse -Filter "__pycache__" -ErrorAction SilentlyContinue |
            Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    }

    # 6. Genera lo ZIP con soli forward slash '/'
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem

    $ZipStream = [System.IO.File]::Open($ZipPath, [System.IO.FileMode]::Create)
    $Archive = New-Object System.IO.Compression.ZipArchive($ZipStream, [System.IO.Compression.ZipArchiveMode]::Create)

    $Files = Get-ChildItem -Path $AppStage -Recurse -File
    foreach ($File in $Files) {
        $Rel = $File.FullName.Substring($AppStage.Length).TrimStart('\', '/')
        $EntryName = "AI-Chara-Play/" + ($Rel -replace '\\', '/')
        $Entry = $Archive.CreateEntry($EntryName, [System.IO.Compression.CompressionLevel]::Optimal)
        $EntryStream = $Entry.Open()
        $FileStream = [System.IO.File]::OpenRead($File.FullName)
        $FileStream.CopyTo($EntryStream)
        $FileStream.Dispose()
        $EntryStream.Dispose()
    }

    $Archive.Dispose()
    $ZipStream.Dispose()

    $ZipHash = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash.ToLowerInvariant()
    $ShaPath = "$ZipPath.sha256"
    "$ZipHash  $ZipName" | Set-Content -Path $ShaPath -Encoding Ascii

    $SizeMb = [Math]::Round((Get-Item $ZipPath).Length / 1MB, 2)
    Write-Host "ZIP_RELEASE_CREATED: $ZipPath ($SizeMb MB, $($Files.Count) file)"
    Write-Host "SHA256_CREATED: $ShaPath ($ZipHash)"
}
finally {
    if (Test-Path $StageRoot) {
        Remove-Item -Path $StageRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}
