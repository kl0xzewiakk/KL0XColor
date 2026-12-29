# Builds KL0XColor with the C# compiler that ships with Windows. No SDK needed.
param([string]$Version = '1.0.0')
$ErrorActionPreference = 'Stop'
$fw  = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
$out = Join-Path $PSScriptRoot 'dist'
$src = Join-Path $PSScriptRoot 'src'
New-Item -ItemType Directory -Force $out | Out-Null

$info = Join-Path $out 'Version.cs'
"[assembly: System.Reflection.AssemblyVersion(`"$Version.0`")]" | Out-File $info -Encoding utf8

$common = '/nologo', '/optimize+', '/platform:x64', '/warn:4', '/codepage:65001', "/win32icon:$src\icon.ico"
& "$fw\csc.exe" $common /target:winexe "/out:$out\KL0XColor.exe" "/resource:$src\Main.xaml,Main.xaml" `
    "/lib:$fw,$fw\WPF" /r:PresentationCore.dll /r:PresentationFramework.dll /r:WindowsBase.dll /r:System.Xaml.dll `
    /r:System.Windows.Forms.dll /r:System.Drawing.dll `
    "$src\App.cs" "$src\ColorEngine.cs" "$src\MainView.cs" "$src\Updater.cs" $info
if ($LASTEXITCODE) { throw 'KL0XColor.exe: build failed' }

& "$fw\csc.exe" $common /target:exe "/out:$out\kl0x.exe" "$src\Cli.cs" $info
if ($LASTEXITCODE) { throw 'kl0x.exe: build failed' }
Remove-Item $info

$sums = foreach ($f in 'KL0XColor.exe', 'kl0x.exe') { "$((Get-FileHash "$out\$f" -Algorithm SHA256).Hash)  $f" }
[IO.File]::WriteAllLines("$out\SHA256SUMS.txt", $sums)
Get-ChildItem $out | Select-Object Name, Length
