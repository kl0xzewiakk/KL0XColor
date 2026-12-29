# KL0XColor

Podkręca kolory całego ekranu w Windows 11, w grach i poza nimi. Darmowy, bez klucza i bez konta. Napisany w Ruście, bez .NET i bez przeglądarki w środku.

![Okno KL0XColor](assets/okno.png)

## Instalacja

Wklej w PowerShell:

```powershell
irm https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/install.ps1 | iex
```

Nie potrzeba uprawnień administratora.

## Aktualizacje

W oknie kliknij **Sprawdź aktualizacje**, a potem **Zaktualizuj**. To samo w PowerShell:

```powershell
kl0x update check   # tylko sprawdza
kl0x update         # sprawdza i aktualizuje
```

Suwaki, preset Moje i lista gier zostają po aktualizacji. Są w `%LOCALAPPDATA%\KL0XColor`, osobno od programu.

## Co ustawisz

| Suwak | Zakres | Jak działa |
|---|---|---|
| Żywość | 0 do 100 | sterownik NVIDIA (na AMD i Intel zastępuje ją nasycenie) |
| Nasycenie | 0 do 300% | macierz kolorów Windows |
| Gamma, jasność, kontrast, temperatura | | krzywa kolorów monitora |

Do tego 8 gotowych presetów i jeden własny. Kolory mogą działać zawsze albo tylko wtedy, gdy gra z listy jest na wierzchu.

Skrót włącz / wyłącz: **Ctrl+Alt+F9**

## Działanie w tle

Kolory są, dopóki program działa, bo Windows cofa nasycenie razem z zamknięciem programu. Dlatego KL0XColor sam startuje z Windowsem i siedzi obok zegara, bez otwierania okna. Ustawienia zapisują się same i wracają po każdym uruchomieniu.

Nie chcesz autostartu? Wyłącz **Uruchamiaj z Windowsem** w oknie albo wpisz `kl0x autostart off`.

## Komendy

```powershell
kl0x                    # otwiera okno
kl0x preset neon        # ustawia preset
kl0x set zywosc 85      # zmienia jeden suwak
kl0x toggle             # włącza / wyłącza
kl0x game add cs2.exe   # kolory tylko w tej grze
kl0x reset              # naprawia kolory ekranu
kl0x help               # wszystkie komendy
```

## Dobrze wiedzieć

- W grze ustaw **okno bez ramek**. W wyłącznym pełnym ekranie nasycenie może nie działać; żywość i gamma zwykle działają.
- Przy włączonym HDR Windows może ignorować krzywą kolorów (gammę, jasność, kontrast, temperaturę).
- Kolorów może nie być widać na zrzutach ekranu i nagraniach.
- Nie używaj jednocześnie z innym programem do kolorów, bo będą się nadpisywać.
- Program nie dotyka plików ani pamięci gry. O tym, co wolno, decydują jednak zasady danej gry.
- Po zamknięciu wracają kolory sprzed włączenia. Po awarii wracają przy następnym uruchomieniu.

## Odinstalowanie

```powershell
irm https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/uninstall.ps1 | iex
```

## Budowanie ze źródeł

Potrzebny jest [Rust](https://rustup.rs) z narzędziami MSVC. Uruchom `.\build.ps1`, pliki trafią do `dist`.
