# 一键构建 RD-EverSearch 1.0.0 的两套独立发行物（GUI 安装版 + CLI zip）
# 用法：pwsh -NoProfile -ExecutionPolicy Bypass -File .\scripts\build-dist.ps1
$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$env:RUSTUP_HOME = 'E:\Agent\Rust\rustup'
$env:CARGO_HOME  = 'E:\Agent\Rust\cargo'
$env:Path        = "E:\Agent\Rust\cargo\bin;$env:Path"

Push-Location $root
try {
    # 1. CLI-only（RD-EverSearch-CLI.exe，不含任何 GUI 代码）
    cargo build --release --no-default-features --features cli --bin rd-eversearch-cli
    New-Item -ItemType Directory -Force -Path staging\cli | Out-Null
    Copy-Item target\release\rd-eversearch-cli.exe staging\cli\RD-EverSearch-CLI.exe -Force

    # 2. GUI-only（RD-EverSearch.exe，不含任何 CLI 文案/参数解析）
    cargo build --release --no-default-features --features gui --bin rd-eversearch
    New-Item -ItemType Directory -Force -Path staging\gui, installer\staging | Out-Null
    Copy-Item target\release\rd-eversearch.exe staging\gui\RD-EverSearch.exe -Force
    Copy-Item target\release\rd-eversearch.exe installer\staging\RD-EverSearch.exe -Force

    # 3. 安装程序（只内嵌 GUI-only RD-EverSearch.exe）
    Push-Location installer
    cargo build --release
    Pop-Location

    # 4. 组装 dist
    $dist = Join-Path $root 'dist'
    if (Test-Path $dist) { Remove-Item -Recurse -Force $dist }
    New-Item -ItemType Directory -Path "$dist\_stage\RD-EverSearch-CLI-1.0.0" -Force | Out-Null
    Copy-Item installer\target\release\rd-eversearch-setup.exe "$dist\RD-EverSearch-Setup-1.0.0.exe"
    Copy-Item staging\cli\RD-EverSearch-CLI.exe "$dist\_stage\RD-EverSearch-CLI-1.0.0\RD-EverSearch-CLI.exe"
    Copy-Item packaging\RD-EverSearch-CLI-1.0.0\使用说明.txt "$dist\_stage\RD-EverSearch-CLI-1.0.0\使用说明.txt"
    Compress-Archive -Path "$dist\_stage\RD-EverSearch-CLI-1.0.0" -DestinationPath "$dist\RD-EverSearch-CLI-1.0.0-win64.zip" -CompressionLevel Optimal -Force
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