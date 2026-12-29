# KL0XColor uninstaller:
#   irm https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/uninstall.ps1 | iex
& {
    $ErrorActionPreference = 'Stop'
    $dir = Join-Path $env:LOCALAPPDATA 'Programs\KL0XColor'
    $cli = Join-Path $dir 'kl0x.exe'
    if ((Test-Path $cli) -and (Get-Process KL0XColor -ErrorAction SilentlyContinue)) {
        & $cli quit | Out-Null
        Wait-Process KL0XColor -Timeout 10 -ErrorAction SilentlyContinue
    }
    Remove-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run' -Name KL0XColor -ErrorAction SilentlyContinue

    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if (($path -split ';') -contains $dir) {
        $key.SetValue('Path', (($path -split ';' | Where-Object { $_ -ne $dir }) -join ';'), 'ExpandString')
    }
    $key.Close()

    foreach ($p in $dir, (Join-Path $env:LOCALAPPDATA 'KL0XColor'), (Join-Path ([Environment]::GetFolderPath('Programs')) 'KL0XColor.lnk')) {
        if (Test-Path $p) { Remove-Item $p -Recurse -Force }
    }
    Write-Host 'KL0XColor odinstalowany, kolory przywrocone.' -ForegroundColor Green
}
