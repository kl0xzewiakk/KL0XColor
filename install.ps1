# KL0XColor installer:
#   irm https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/install.ps1 | iex
# Installs for the current user only, no administrator rights. Messages are plain ASCII on purpose.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $base  = 'https://github.com/kl0xzewiakk/KL0XColor/releases/latest/download'
    $dir   = Join-Path $env:LOCALAPPDATA 'Programs\KL0XColor'
    $files = 'KL0XColor.exe', 'kl0x.exe'

    if (-not [Environment]::Is64BitOperatingSystem) { throw 'KL0XColor wymaga 64-bitowego Windowsa.' }

    Write-Host 'Pobieram KL0XColor...'
    $tmp = Join-Path ([IO.Path]::GetTempPath()) ('KL0XColor-' + [guid]::NewGuid().ToString('N'))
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
        $old = Join-Path $dir 'kl0x.exe'
        if ((Test-Path $old) -and (Get-Process KL0XColor -ErrorAction SilentlyContinue)) {
            & $old quit | Out-Null
            Wait-Process KL0XColor -Timeout 10 -ErrorAction SilentlyContinue
        }
        New-Item -ItemType Directory -Force $dir | Out-Null
        foreach ($f in $files) {
            # Windows lets a running exe be renamed but not overwritten ("kl0x update" runs from here).
            $target = Join-Path $dir $f
            Remove-Item "$target.*.old" -Force -ErrorAction SilentlyContinue
            if (Test-Path $target) { Move-Item $target ("$target." + [guid]::NewGuid().ToString('N') + '.old') }
            Copy-Item (Join-Path $tmp $f) $target
        }
    }
    finally { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }

    # Add to the user PATH without expanding the variables other entries may contain.
    $key = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment', $true)
    $path = [string]$key.GetValue('Path', '', 'DoNotExpandEnvironmentNames')
    if (($path -split ';') -notcontains $dir) {
        $key.SetValue('Path', (($path.TrimEnd(';') + ';' + $dir).TrimStart(';')), 'ExpandString')
        # Setting any variable through .NET tells Windows to reload the environment.
        [Environment]::SetEnvironmentVariable('KL0XCOLOR_TMP', '1', 'User')
        [Environment]::SetEnvironmentVariable('KL0XCOLOR_TMP', $null, 'User')
    }
    $key.Close()
    if (($env:Path -split ';') -notcontains $dir) { $env:Path += ";$dir" }

    $lnk = (New-Object -ComObject WScript.Shell).CreateShortcut((Join-Path ([Environment]::GetFolderPath('Programs')) 'KL0XColor.lnk'))
    $lnk.TargetPath = Join-Path $dir 'KL0XColor.exe'
    $lnk.Save()

    Write-Host 'Gotowe! Otwieram okno. Komendy w terminalu: kl0x help' -ForegroundColor Green
    & (Join-Path $dir 'kl0x.exe') | Out-Null
}
