# VantixColor installer:
#   irm https://raw.githubusercontent.com/kl0xzewiakk/VantixColor/main/install.ps1 | iex
# Installs for the current user only, no administrator rights. Messages are plain ASCII on purpose.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $base  = 'https://github.com/kl0xzewiakk/VantixColor/releases/latest/download'
    $dir   = Join-Path $env:LOCALAPPDATA 'Programs\VantixColor'
    $files = 'VantixColor.exe', 'vantix.exe'

    if (-not [Environment]::Is64BitOperatingSystem) { throw 'VantixColor wymaga 64-bitowego Windowsa.' }

    Write-Host 'Pobieram VantixColor...'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('VantixColor-' + [guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory $tmp | Out-Null
    try {
        foreach ($f in $files + 'SHA256SUMS.txt') {
            Invoke-WebRequest "$base/$f" -OutFile (Join-Path $tmp $f) -UseBasicParsing
        }
        $sums = Get-Content (Join-Path $tmp 'SHA256SUMS.txt')
        foreach ($f in $files) {
            $hash = (Get-FileHash (Join-Path $tmp $f) -Algorithm SHA256).Hash
            if ($sums -notcontains "$hash  $f") { throw "Zla suma kontrolna pliku $f. Nic nie zainstalowano." }
        }

        # Close a running copy the clean way, so it puts the colours back first.
        $old = Join-Path $dir 'vantix.exe'
        if ((Test-Path $old) -and (Get-Process VantixColor -ErrorAction SilentlyContinue)) {
            & $old quit | Out-Null
            Wait-Process VantixColor -Timeout 10 -ErrorAction SilentlyContinue
        }
        New-Item -ItemType Directory -Force $dir | Out-Null
        foreach ($f in $files) { Copy-Item (Join-Path $tmp $f) $dir -Force }
    }
    finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }

    # Add to the user PATH without expanding the variables other entries may contain.
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if (($path -split ';') -notcontains $dir) {
        $key.SetValue('Path', (($path.TrimEnd(';') + ';' + $dir).TrimStart(';')), 'ExpandString')
        # Setting any variable through .NET tells Windows to reload the environment.
        [Environment]::SetEnvironmentVariable('VANTIXCOLOR_TMP', '1', 'User')
        [Environment]::SetEnvironmentVariable('VANTIXCOLOR_TMP', $null, 'User')
    }
    $key.Close()
    if (($env:Path -split ';') -notcontains $dir) { $env:Path += ";$dir" }

    $lnk = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'VantixColor.lnk'))
    $lnk.TargetPath = Join-Path $dir 'VantixColor.exe'
    $lnk.Save()

    Write-Host 'Gotowe! Otwieram okno. Komendy w terminalu: vantix help' -ForegroundColor Green
    & (Join-Path $dir 'vantix.exe') | Out-Null
}
