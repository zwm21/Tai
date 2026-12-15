[CmdletBinding()]
param(
    [string]$MsBuildPath
)

Set-StrictMode -Version 2.0
$ErrorActionPreference = 'Stop'

function Resolve-MSBuild {
    param([string]$ConfiguredPath)

    if (-not [string]::IsNullOrWhiteSpace($ConfiguredPath)) {
        if (Test-Path -LiteralPath $ConfiguredPath -PathType Leaf) {
            return (Resolve-Path -LiteralPath $ConfiguredPath).Path
        }
        throw "指定的 MSBuild 不存在: $ConfiguredPath"
    }

    $command = Get-Command MSBuild.exe -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -ne $command) {
        return $command.Source
    }

    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path -LiteralPath $vswhere -PathType Leaf) {
        $found = & $vswhere -latest -products * -requires Microsoft.Component.MSBuild -find 'MSBuild\**\Bin\MSBuild.exe' |
            Select-Object -First 1
        if (-not [string]::IsNullOrWhiteSpace($found)) {
            return $found
        }
    }

    $candidates = @(
        'E:\Program Files\Microsoft\VisualStudio\2022\BuildTools\MSBuild\Current\Bin\MSBuild.exe',
        'E:\Program Files\Microsoft\VisualStudio\2022\Professional\MSBuild\Current\Bin\MSBuild.exe',
        'E:\Program Files\Microsoft\VisualStudio\2022\Enterprise\MSBuild\Current\Bin\MSBuild.exe',
        'E:\Program Files\Microsoft\VisualStudio\2022\Community\MSBuild\Current\Bin\MSBuild.exe',
        'C:\Program Files\Microsoft Visual Studio\2022\BuildTools\MSBuild\Current\Bin\MSBuild.exe',
        'C:\Program Files\Microsoft Visual Studio\2022\Professional\MSBuild\Current\Bin\MSBuild.exe',
        'C:\Program Files\Microsoft Visual Studio\2022\Enterprise\MSBuild\Current\Bin\MSBuild.exe',
        'C:\Program Files\Microsoft Visual Studio\2022\Community\MSBuild\Current\Bin\MSBuild.exe'
    )

    foreach ($candidate in $candidates) {
        if (Test-Path -LiteralPath $candidate -PathType Leaf) {
            return $candidate
        }
    }

    throw '未找到 MSBuild。请安装 Visual Studio 2022 的 MSBuild 工具，或使用 -MsBuildPath 指定路径。'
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

function Copy-OutputTree {
    param(
        [string]$Source,
        [string]$Destination
    )

    if (-not (Test-Path -LiteralPath $Source -PathType Container)) {
        throw "构建输出目录不存在: $Source"
    }

    $sourceRoot = (Resolve-Path -LiteralPath $Source).Path.TrimEnd('\')
    Get-ChildItem -LiteralPath $sourceRoot -Recurse -File | ForEach-Object {
        $relativePath = $_.FullName.Substring($sourceRoot.Length).TrimStart('\')
        if ($relativePath -match '^(Data|Log|Update)(\\|/)') {
            return
        }
        if ($_.Extension -ieq '.pdb' -or $_.Extension -ieq '.xml') {
            return
        }

        $targetPath = Join-Path $Destination $relativePath
        $targetParent = Split-Path -Parent $targetPath
        if (-not (Test-Path -LiteralPath $targetParent)) {
            New-Item -ItemType Directory -Path $targetParent -Force | Out-Null
        }
        Copy-Item -LiteralPath $_.FullName -Destination $targetPath -Force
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

try {
    $repoRoot = Split-Path -Parent $MyInvocation.MyCommand.Path
    $solution = Join-Path $repoRoot 'Tai.sln'
    if (-not (Test-Path -LiteralPath $solution -PathType Leaf)) {
        throw "找不到解决方案: $solution"
    }

    $packagesRoot = Join-Path $repoRoot 'packages'
    if (-not (Test-Path -LiteralPath $packagesRoot -PathType Container)) {
        throw '未找到 packages 目录，请先还原解决方案的 NuGet 包。'
    }

    $msbuild = Resolve-MSBuild -ConfiguredPath $MsBuildPath
    Write-Host "使用 MSBuild: $msbuild"
    Write-Host '开始构建 Release|x64...'

    & $msbuild $solution /t:Rebuild /p:Configuration=Release /p:Platform=x64 /m /nologo /v:minimal
    if ($LASTEXITCODE -ne 0) {
        throw "MSBuild 构建失败，退出码: $LASTEXITCODE"
    }

    $coreOutput = Join-Path $repoRoot 'Core\bin\x64\Release'
    $uiOutput = Join-Path $repoRoot 'UI\bin\x64\Release'
    $taiBugOutput = Join-Path $repoRoot 'TaiBug\bin\Release'
    $updaterOutput = Join-Path $repoRoot 'Updater\bin\Release'
    $builtTai = Join-Path $uiOutput 'Tai.exe'

    Assert-File -Root $uiOutput -RelativePath 'Tai.exe'
    $version = (Get-Item -LiteralPath $builtTai).VersionInfo.FileVersion
    if ([string]::IsNullOrWhiteSpace($version) -or $version -notmatch '^\d+\.\d+\.\d+\.\d+$') {
        throw "无法从 Tai.exe 读取有效版本号: $version"
    }

    $folderName = "Tai-$version-x64-portable"
    $publishRoot = Join-Path $repoRoot 'publish'
    $stagingRoot = Join-Path $publishRoot '.staging'
    $staging = Join-Path $stagingRoot $folderName
    $target = Join-Path $publishRoot $folderName

    New-Item -ItemType Directory -Path $stagingRoot -Force | Out-Null
    Remove-TreeToRecycleBin -Path $staging
    New-Item -ItemType Directory -Path $staging -Force | Out-Null

    Copy-OutputTree -Source $coreOutput -Destination $staging
    Copy-OutputTree -Source $uiOutput -Destination $staging

    $helperFiles = @(
        (Join-Path $taiBugOutput 'TaiBug.exe'),
        (Join-Path $taiBugOutput 'TaiBug.exe.config'),
        (Join-Path $updaterOutput 'Updater.exe'),
        (Join-Path $updaterOutput 'Updater.exe.config')
    )
    foreach ($file in $helperFiles) {
        if (-not (Test-Path -LiteralPath $file -PathType Leaf)) {
            throw "找不到辅助程序文件: $file"
        }
        Copy-Item -LiteralPath $file -Destination (Join-Path $staging (Split-Path -Leaf $file)) -Force
    }

    $requiredFiles = @(
        'Tai.exe',
        'Tai.exe.config',
        'Core.dll',
        'Core.dll.config',
        'Newtonsoft.Json.dll',
        'TaiBug.exe',
        'TaiBug.exe.config',
        'Updater.exe',
        'Updater.exe.config',
        'EntityFramework.SqlServer.dll',
        'SQLitePCLRaw.core.dll',
        'System.Data.SQLite.dll',
        'System.Data.SQLite.EF6.dll',
        'System.Data.SQLite.Linq.dll',
        'x64\SQLite.Interop.dll',
        'x86\SQLite.Interop.dll'
    )
    foreach ($relativePath in $requiredFiles) {
        Assert-File -Root $staging -RelativePath $relativePath
    }

    $stagedVersion = (Get-Item -LiteralPath (Join-Path $staging 'Tai.exe')).VersionInfo.FileVersion
    if ($stagedVersion -ne $version) {
        throw "便携包版本校验失败，目录版本为 $version，Tai.exe 版本为 $stagedVersion"
    }

    $files = Get-ChildItem -LiteralPath $staging -Recurse -File
    $fileCount = $files.Count
    $totalSize = ($files | Measure-Object -Property Length -Sum).Sum

    if (Test-Path -LiteralPath $target) {
        Write-Host "替换已有便携目录: $target"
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
}
catch {
    Write-Error "发布失败: $($_.Exception.Message)"
    exit 1
}
