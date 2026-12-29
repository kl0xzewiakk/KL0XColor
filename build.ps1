# Builds KL0XColor into dist. Needs Rust (https://rustup.rs) with the MSVC toolchain.
$ErrorActionPreference = 'Stop'
$out = Join-Path $PSScriptRoot 'dist'
$cargo = if (Get-Command cargo -ErrorAction SilentlyContinue) { 'cargo' } else { "$env:USERPROFILE\.cargo\bin\cargo.exe" }
& $cargo build --release --manifest-path "$PSScriptRoot\Cargo.toml" --target-dir "$PSScriptRoot\target"
if ($LASTEXITCODE) { throw 'build failed' }

New-Item -ItemType Directory -Force $out | Out-Null
$sums = foreach ($f in 'KL0XColor.exe', 'kl0x.exe') {
    Copy-Item "$PSScriptRoot\target\release\$f" $out -Force
    "$((Get-FileHash "$out\$f" -Algorithm SHA256).Hash)  $f"
}
[IO.File]::WriteAllLines("$out\SHA256SUMS.txt", $sums)
Get-ChildItem $out | Select-Object Name, Length
