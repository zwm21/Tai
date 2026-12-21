[CmdletBinding()]
param(
    [string]$Toolchain
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

function Resolve-Tool {
    param(
        [string[]]$Names,
        [string]$Hint
    )

    foreach ($name in $Names) {
        $command = Get-Command $name -ErrorAction SilentlyContinue | Select-Object -First 1
        if ($null -ne $command) {
            return $command.Source
        }
    }

    throw $Hint
}

function Remove-TreeToRecycleBin {
    param([string]$Path)

    if (Test-Path -LiteralPath $Path) {
        Add-Type -AssemblyName Microsoft.VisualBasic
        [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory(
            $Path,
            [Microsoft.VisualBasic.FileIO.UIOption]::OnlyErrorDialogs,
            [Microsoft.VisualBasic.FileIO.RecycleOption]::SendToRecycleBin
        )
    }
}

function Assert-File {
    param(
        [string]$Root,
        [string]$RelativePath
    )

    $path = Join-Path $Root $RelativePath
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) {
        throw "便携包缺少文件: $RelativePath"
    }
    if ((Get-Item -LiteralPath $path).Length -eq 0) {
        throw "便携包文件为空: $RelativePath"
    }
}

function Get-JsonVersion {
    param(
        [string]$Path,
        [string]$Label
    )

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "找不到文件: $Path"
    }
    $json = Get-Content -LiteralPath $Path -Raw -Encoding UTF8 | ConvertFrom-Json
    $value = [string]$json.version
    if ([string]::IsNullOrWhiteSpace($value)) {
        throw "无法从 $Label 读取版本号"
    }
    return $value.Trim()
}

function Get-CargoWorkspaceVersion {
    param([string]$Path)

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        throw "找不到文件: $Path"
    }
    $text = (Get-Content -LiteralPath $Path -Raw -Encoding UTF8) -replace "`r`n", "`n"
    $match = [regex]::Match(
        $text,
        '(?ms)^\[workspace\.package\][ \t]*\n(?:(?!^\[).)*?^version[ \t]*=[ \t]*"([^"]+)"'
    )
    if (-not $match.Success) {
        throw "无法从 rust/Cargo.toml 的 [workspace.package] 读取版本号"
    }
    return $match.Groups[1].Value.Trim()
}

function Get-PinnedRustChannel {
    param([string]$Path)

    if (-not (Test-Path -LiteralPath $Path -PathType Leaf)) {
        return $null
    }
    $text = (Get-Content -LiteralPath $Path -Raw -Encoding UTF8) -replace "`r`n", "`n"
    $match = [regex]::Match($text, '(?m)^channel[ \t]*=[ \t]*"([^"]+)"')
    if (-not $match.Success) {
        return $null
    }
    return $match.Groups[1].Value.Trim()
}

function Get-PeMachine {
    param([string]$Path)

    $stream = [System.IO.File]::OpenRead($Path)
    try {
        $reader = New-Object System.IO.BinaryReader($stream)
        if ($reader.ReadUInt16() -ne 0x5A4D) {
            throw "文件不是有效的 PE 可执行文件: $Path"
        }
        $stream.Seek(0x3C, [System.IO.SeekOrigin]::Begin) | Out-Null
        $peOffset = $reader.ReadInt32()
        $stream.Seek($peOffset, [System.IO.SeekOrigin]::Begin) | Out-Null
        if ($reader.ReadUInt32() -ne 0x00004550) {
            throw "文件缺少有效的 PE 签名: $Path"
        }
        return $reader.ReadUInt16()
    }
    finally {
        $stream.Dispose()
    }
}

$originalToolchain = $env:RUSTUP_TOOLCHAIN
$hasOriginalToolchain = Test-Path Env:RUSTUP_TOOLCHAIN

try {
    $repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
    $rustRoot = Join-Path $repoRoot 'rust'
    $appRoot = Join-Path $rustRoot 'app'
    $tauriRoot = Join-Path $appRoot 'src-tauri'

    $cargoToml = Join-Path $rustRoot 'Cargo.toml'
    $packageJson = Join-Path $appRoot 'package.json'
    $tauriConf = Join-Path $tauriRoot 'tauri.conf.json'
    $toolchainToml = Join-Path $rustRoot 'rust-toolchain.toml'
    $nodeModules = Join-Path $appRoot 'node_modules'
    $tauriBin = Join-Path (Join-Path $nodeModules '.bin') 'tauri.cmd'

    if (-not (Test-Path -LiteralPath $rustRoot -PathType Container)) {
        throw "找不到 rust 目录: $rustRoot"
    }
    if (-not (Test-Path -LiteralPath $nodeModules -PathType Container) -or
        -not (Test-Path -LiteralPath $tauriBin -PathType Leaf)) {
        throw '未找到 rust\app\node_modules 或项目本地 Tauri CLI，请先在 rust\app 目录执行 npm ci。'
    }

    $node = Resolve-Tool -Names @('node.exe', 'node') -Hint '未找到 Node.js，请先安装 Node.js 20.19+ 或 22.12+。'
    $npm = Resolve-Tool -Names @('npm.cmd', 'npm') -Hint '未找到 npm，请确认 Node.js 已正确安装并加入 PATH。'
    $cargo = Resolve-Tool -Names @('cargo.exe', 'cargo') -Hint '未找到 cargo，请先安装 Rust 工具链（https://www.rust-lang.org/tools/install）。'
    $rustupCmd = Get-Command rustup.exe -ErrorAction SilentlyContinue | Select-Object -First 1

    $confVersion = Get-JsonVersion -Path $tauriConf -Label 'rust/app/src-tauri/tauri.conf.json'
    $pkgVersion = Get-JsonVersion -Path $packageJson -Label 'rust/app/package.json'
    $cargoVersion = Get-CargoWorkspaceVersion -Path $cargoToml

    Write-Host "tauri.conf.json: $confVersion"
    Write-Host "package.json:    $pkgVersion"
    Write-Host "Cargo.toml:      $cargoVersion"

    if ($confVersion -ne $pkgVersion -or $confVersion -ne $cargoVersion) {
        throw "版本号不一致（tauri.conf.json=$confVersion, package.json=$pkgVersion, Cargo.toml=$cargoVersion）。请先运行: node rust/scripts/set-version.mjs <version>"
    }

    $version = $confVersion
    if ($version -notmatch '^\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?$') {
        throw "版本号格式无效: $version"
    }

    Write-Host "使用 Node.js: $node"
    Write-Host "使用 npm: $npm"
    Write-Host "使用 cargo: $cargo"

    if (-not [string]::IsNullOrWhiteSpace($Toolchain)) {
        $env:RUSTUP_TOOLCHAIN = $Toolchain.Trim()
        Write-Host "使用指定 Rust 工具链: $env:RUSTUP_TOOLCHAIN"
    }
    else {
        $pinnedChannel = Get-PinnedRustChannel -Path $toolchainToml
        if (-not [string]::IsNullOrWhiteSpace($pinnedChannel) -and $null -ne $rustupCmd) {
            $installed = @(& $rustupCmd.Source toolchain list)
            $pattern = '^' + [regex]::Escape($pinnedChannel) + '(-|\s|$)'
            $matched = @($installed | Where-Object { $_ -match $pattern })
            if ($matched.Count -eq 0) {
                Write-Host "提示: rust/rust-toolchain.toml 指定的工具链 $pinnedChannel 尚未安装，rustup 将自动下载；如需改用已安装工具链，可传入 -Toolchain <名称>。"
            }
        }
    }

    Write-Host "开始构建 Tai 2.0 ($version) Release 免安装版..."

    Push-Location -LiteralPath $appRoot
    try {
        & $npm run tauri -- build --no-bundle --ci
        if ($LASTEXITCODE -ne 0) {
            throw "Tauri 构建失败，退出码: $LASTEXITCODE"
        }
    }
    finally {
        Pop-Location
    }

    $releaseDir = Join-Path (Join-Path $rustRoot 'target') 'release'
    $builtExe = Join-Path $releaseDir 'tai-app.exe'
    Assert-File -Root $releaseDir -RelativePath 'tai-app.exe'

    $machine = Get-PeMachine -Path $builtExe
    if ($machine -ne 0x8664) {
        throw "构建产物不是 x64 可执行文件: $builtExe (Machine=0x$($machine.ToString('X4')))"
    }

    $folderName = "Tai-$version-x64-portable"
    $publishRoot = Join-Path $repoRoot 'publish'
    $stagingRoot = Join-Path $publishRoot '.staging'
    $staging = Join-Path $stagingRoot $folderName
    $target = Join-Path $publishRoot $folderName

    New-Item -ItemType Directory -Path $stagingRoot -Force | Out-Null
    Remove-TreeToRecycleBin -Path $staging
    New-Item -ItemType Directory -Path $staging -Force | Out-Null

    $stagedExe = Join-Path $staging 'tai-app.exe'
    Copy-Item -LiteralPath $builtExe -Destination $stagedExe -Force
    Assert-File -Root $staging -RelativePath 'tai-app.exe'

    $versionInfo = (Get-Item -LiteralPath $stagedExe).VersionInfo
    $productVersion = [string]$versionInfo.ProductVersion
    $fileVersion = [string]$versionInfo.FileVersion
    $baseVersion = ($version -split '-')[0]
    $versionOk = $false
    if (-not [string]::IsNullOrWhiteSpace($productVersion)) {
        $versionOk = ($productVersion -eq $version -or $productVersion -like "$version+*")
    }
    elseif (-not [string]::IsNullOrWhiteSpace($fileVersion)) {
        $versionOk = ($fileVersion -eq $baseVersion -or $fileVersion -eq "$baseVersion.0")
    }
    if (-not $versionOk) {
        throw "便携包版本校验失败，源码版本为 $version，tai-app.exe ProductVersion='$productVersion', FileVersion='$fileVersion'"
    }

    $files = @(Get-ChildItem -LiteralPath $staging -Recurse -File)
    $fileCount = $files.Count
    $totalSize = 0
    if ($fileCount -gt 0) {
        $totalSize = ($files | Measure-Object -Property Length -Sum).Sum
    }

    if (Test-Path -LiteralPath $target) {
        if (Test-Path -LiteralPath (Join-Path $target 'Data')) {
            Write-Host "注意: 已有目录包含 Data 目录，将整体移入回收站: $target"
        }
        else {
            Write-Host "替换已有便携目录（旧目录移入回收站）: $target"
        }
        Remove-TreeToRecycleBin -Path $target
    }
    Move-Item -LiteralPath $staging -Destination $target

    if ((Test-Path -LiteralPath $stagingRoot) -and
        @(Get-ChildItem -LiteralPath $stagingRoot -Force).Count -eq 0) {
        Remove-TreeToRecycleBin -Path $stagingRoot
    }

    Write-Host "便携包发布完成: $target"
    Write-Host "版本: $version"
    Write-Host "文件数: $fileCount"
    Write-Host ("大小: {0:N2} MiB" -f ($totalSize / 1MB))
    Write-Host '提示: 运行时数据保存在 tai-app.exe 同目录，目标电脑需具备 Microsoft Edge WebView2 运行时。'
}
catch {
    Write-Error "发布失败: $($_.Exception.Message)"
    exit 1
}
finally {
    if ($hasOriginalToolchain) {
        $env:RUSTUP_TOOLCHAIN = $originalToolchain
    }
    else {
        Remove-Item Env:RUSTUP_TOOLCHAIN -ErrorAction SilentlyContinue
    }
}
