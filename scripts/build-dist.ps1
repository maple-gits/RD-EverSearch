# 一键构建 RD-EverSearch 0.1.0 的两套独立发行物（GUI 安装版 + CLI zip）
# 用法：pwsh -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$env:RUSTUP_HOME = 'E:\Agent\Rust\rustup'
$env:CARGO_HOME  = 'E:\Agent\Rust\cargo'
$env:Path        = "E:\Agent\Rust\cargo\bin;$env:Path"
$ver = '0.1.0'

Push-Location $root
try {
    # 0. 生成应用图标与 PE 资源对象（GUI 与安装程序共用；缺少 windres 时使用纯 Python 实现）
    $makeIcon = Join-Path $root 'scripts\make_icon.py'
    if ((Test-Path $makeIcon) -and (Get-Command python -ErrorAction SilentlyContinue)) {
        python $makeIcon | Out-Host
    }

    # 1. CLI-only（RD-EverSearch-CLI.exe，不含任何 GUI 代码）
    cargo build --release --no-default-features --features cli --bin rd-eversearch-cli
    New-Item -ItemType Directory -Force -Path staging\cli | Out-Null
    Copy-Item target\release\rd-eversearch-cli.exe staging\cli\RD-EverSearch-CLI.exe -Force

    # 2. GUI-only（RD-EverSearch.exe，不含任何 CLI 文案/参数解析）
    cargo build --release --no-default-features --features gui --bin rd-eversearch
    New-Item -ItemType Directory -Force -Path staging\gui, installer\staging | Out-Null
    Copy-Item target\release\rd-eversearch.exe staging\gui\RD-EverSearch.exe -Force
    Copy-Item target\release\rd-eversearch.exe installer\staging\RD-EverSearch.exe -Force

    # 3. 安装程序（只内嵌 GUI-only RD-EverSearch.exe，并嵌入自定义图标资源）
    Push-Location installer
    cargo build --release
    Pop-Location

    # 4. 组装 dist
    $dist = Join-Path $root 'dist'
    if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
    $cliStage = "RD-EverSearch-CLI-$ver"
    New-Item -ItemType Directory -Path "$dist\_stage\$cliStage" -Force | Out-Null
    Copy-Item installer\target\release\rd-eversearch-setup.exe "$dist\RD-EverSearch-Setup-$ver.exe"
    Copy-Item staging\cli\RD-EverSearch-CLI.exe "$dist\_stage\$cliStage\RD-EverSearch-CLI.exe"
    Copy-Item "packaging\$cliStage\使用说明.txt" "$dist\_stage\$cliStage\使用说明.txt"
    Compress-Archive -Path "$dist\_stage\$cliStage" -DestinationPath "$dist\RD-EverSearch-CLI-$ver-win64.zip" -CompressionLevel Optimal -Force
    Remove-Item -Recurse -Force "$dist\_stage"

    # 5. 校验值
    $lines = Get-ChildItem $dist -File | Where-Object { $_.Name -ne 'SHA256SUMS.txt' } | ForEach-Object {
        "{0}  {1}" -f (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower(), $_.Name
    }
    Set-Content -Path "$dist\SHA256SUMS.txt" -Value $lines -Encoding UTF8

    Get-ChildItem $dist -File | ForEach-Object { "{0}  {1:N0} B" -f $_.Name, $_.Length }
}
finally {
    Pop-Location
}