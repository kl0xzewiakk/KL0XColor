using System;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Reflection;
using System.Text;

[assembly: AssemblyTitle("KL0XColor CLI")]
[assembly: AssemblyProduct("KL0XColor")]
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]

/// <summary>kl0x.exe: passes one command to the running KL0XColor app, starting it when needed.</summary>
static class Cli
{
    const string Help =
@"KL0XColor - podkręca kolory całego ekranu

  kl0x                     otwiera okno
  kl0x on | off | toggle   włącza / wyłącza kolory
  kl0x preset <nazwa>      ustawia preset, np. kl0x preset neon
  kl0x presets             lista presetów
  kl0x set <co> <ile>      zywosc 0-100, nasycenie 0-300, gamma 50-250,
                           jasnosc -50-50, kontrast 50-200, temperatura -50-50
  kl0x status              co jest teraz ustawione
  kl0x mode always|games   kolory zawsze albo tylko w grach z listy
  kl0x game add <exe>      dodaje grę, np. kl0x game add cs2.exe
  kl0x game remove <exe>   usuwa grę
  kl0x autostart on|off    start razem z Windowsem
  kl0x update check        sprawdza, czy jest nowa wersja
  kl0x update              aktualizuje do najnowszej wersji
  kl0x reset               naprawia kolory (ustawienia fabryczne)
  kl0x quit                zamyka program i przywraca kolory

  Skrót w grze: Ctrl+Alt+F9";

    static int Main(string[] args)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        string cmd = args.Length == 0 ? "show" : string.Join(" ", args);
        string first = args.Length == 0 ? "show" : args[0].ToLowerInvariant();
        if (first == "help" || first == "--help" || first == "-h" || first == "/?") { Console.WriteLine(Help); return 0; }

        if (first == "update") return Update(args.Length > 1 && args[1].ToLowerInvariant() == "check");

        string reply = Send(cmd, 300);
        if (reply == null)
        {
            if (first == "quit") { Console.WriteLine("KL0XColor nie jest uruchomiony."); return 0; }
            string app = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "KL0XColor.exe");
            if (!File.Exists(app)) { Console.Error.WriteLine("Nie ma pliku KL0XColor.exe obok kl0x.exe."); return 1; }
            // Shell execute keeps the app from holding this console's output handles.
            Process.Start(new ProcessStartInfo(app, "--tray") { UseShellExecute = true });
            reply = Send(cmd, 15000);
        }
        if (reply == null) { Console.Error.WriteLine("KL0XColor nie odpowiada."); return 1; }
        bool error = reply.StartsWith("!");
        (error ? Console.Error : Console.Out).WriteLine(error ? reply.Substring(1) : reply);
        return error ? 1 : 0;
    }

    /// <summary>Runs update.ps1 from the repository in this console.</summary>
    static int Update(bool checkOnly)
    {
        var info = new ProcessStartInfo("powershell.exe",
            "-NoProfile -ExecutionPolicy Bypass -Command \"irm https://raw.githubusercontent.com/kl0xzewiakk/KL0XColor/main/update.ps1 | iex\"") { UseShellExecute = false };
        info.EnvironmentVariables["KL0XCOLOR_CHECK_ONLY"] = checkOnly ? "1" : "";
        using (Process p = Process.Start(info)) { p.WaitForExit(); return p.ExitCode; }
    }

    static string Send(string cmd, int timeoutMs)
    {
        try
        {
            using (var pipe = new NamedPipeClientStream(".", "KL0XColor-" + Process.GetCurrentProcess().SessionId, PipeDirection.InOut))
            {
                pipe.Connect(timeoutMs);
                var w = new StreamWriter(pipe, new UTF8Encoding(false)) { AutoFlush = true };
                w.WriteLine(cmd);
                return new StreamReader(pipe, Encoding.UTF8).ReadToEnd().TrimEnd();
            }
        }
        catch (TimeoutException) { return null; }
        catch (IOException) { return null; }
    }
}
