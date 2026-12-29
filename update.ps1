# KL0XColor updater: compares the installed version with the latest GitHub release and updates if needed.
#   irm https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/update.ps1 | iex
# Set KL0XCOLOR_CHECK_ONLY=1 to only check.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'
    $exe = Join-Path $env:LOCALAPPDATA 'Programs\KL0XColor\KL0XColor.exe'
    $tag = (Invoke-RestMethod 'https://api.github.com/repos/kl0xzewiakk/KL0XColor/releases/latest').tag_name
    $latest = [version]$tag.TrimStart('v')

    if (Test-Path $exe) {
        $have = [version](Get-Item $exe).VersionInfo.FileVersion
        $have = [version]('{0}.{1}.{2}' -f $have.Major, $have.Minor, $have.Build)
        if ($have -ge $latest) { Write-Host "Masz najnowsza wersje: $have" -ForegroundColor Green; return }
        Write-Host "Jest nowa wersja: $latest (masz $have)" -ForegroundColor Yellow
    }
    else { Write-Host "KL0XColor nie jest zainstalowany. Najnowsza wersja: $latest" }

    if ($env:KL0XCOLOR_CHECK_ONLY -eq '1') { Write-Host 'Aktualizacja: kl0x update'; return }
    Invoke-RestMethod 'https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/install.ps1' | Invoke-Expression
}
