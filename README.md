# VantixColor

Podkręca kolory całego ekranu w Windows 11, w grach i poza nimi. Darmowy, bez klucza i bez konta.

![Okno VantixColor](assets/okno.png)

## Instalacja

Wklej w PowerShell:

```powershell
irm https://raw.githubusercontent.com/kl0xzewiakk/VantixColor/main/install.ps1 | iex
```

Nie potrzeba uprawnień administratora. Ta sama komenda aktualizuje program.

## Co ustawisz

| Suwak | Zakres | Jak działa |
|---|---|---|
| Żywość | 0 do 100 | sterownik NVIDIA (na AMD i Intel zastępuje ją nasycenie) |
| Nasycenie | 0 do 300% | macierz kolorów Windows |
| Gamma, jasność, kontrast, temperatura | | krzywa kolorów monitora |

Do tego 8 gotowych presetów i jeden własny. Kolory mogą działać zawsze albo tylko wtedy, gdy gra z listy jest na wierzchu.

Skrót włącz / wyłącz: **Ctrl+Alt+F9**

## Komendy

```powershell
vantix                    # otwiera okno
vantix preset neon        # ustawia preset
vantix set zywosc 85      # zmienia jeden suwak
vantix toggle             # włącza / wyłącza
vantix game add cs2.exe   # kolory tylko w tej grze
vantix reset              # naprawia kolory ekranu
vantix help               # wszystkie komendy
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
irm https://raw.githubusercontent.com/kl0xzewiakk/VantixColor/main/uninstall.ps1 | iex
```

## Budowanie ze źródeł

`.\build.ps1` używa kompilatora C#, który jest w każdym Windows 11. Pliki trafiają do `dist`.
