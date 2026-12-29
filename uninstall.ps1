# VantixColor uninstaller:
#   irm https://raw.githubusercontent.com/kl0xzewiakk/VantixColor/main/uninstall.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    $dir = Join-Path $env:LOCALAPPDATA 'Programs\VantixColor'
    $cli = Join-Path $dir 'vantix.exe'
    if ((Test-Path $cli) -and (Get-Process VantixColor -ErrorAction SilentlyContinue)) {
        & $cli quit | Out-Null
        Wait-Process VantixColor -Timeout 10 -ErrorAction SilentlyContinue
    }
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name VantixColor -ErrorAction SilentlyContinue

    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if (($path -split ';') -contains $dir) {
        $key.SetValue('Path', (($path -split ';' | Where-Object { $_ -ne $dir }) -join ';'), 'ExpandString')
    }
    $key.Close()

    foreach ($p in $dir, (Join-Path $env:LOCALAPPDATA 'VantixColor'), (Join-Path ([Environment]::GetFolderPath('Programs')) 'VantixColor.lnk')) {
        if (Test-Path $p) { Remove-Item $p -Recurse -Force }
    }
    Write-Host 'VantixColor odinstalowany, kolory przywrocone.' -ForegroundColor Green
}
