using System;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Reflection;
using System.Text;

[assembly: AssemblyTitle("VantixColor CLI")]
[assembly: AssemblyProduct("VantixColor")]
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]

/// <summary>vantix.exe: passes one command to the running VantixColor app, starting it when needed.</summary>
static class Cli
{
    const string Help =
@"VantixColor - podkręca kolory całego ekranu

  vantix                     otwiera okno
  vantix on | off | toggle   włącza / wyłącza kolory
  vantix preset <nazwa>      ustawia preset, np. vantix preset neon
  vantix presets             lista presetów
  vantix set <co> <ile>      zywosc 0-100, nasycenie 0-300, gamma 50-250,
                             jasnosc -50-50, kontrast 50-200, temperatura -50-50
  vantix status              co jest teraz ustawione
  vantix mode always|games   kolory zawsze albo tylko w grach z listy
  vantix game add <exe>      dodaje grę, np. vantix game add cs2.exe
  vantix game remove <exe>   usuwa grę
  vantix autostart on|off    start razem z Windowsem
  vantix reset               naprawia kolory (ustawienia fabryczne)
  vantix quit                zamyka program i przywraca kolory

  Skrót w grze: Ctrl+Alt+F9";

    static int Main(string[] args)
    {
        Console.OutputEncoding = new UTF8Encoding(false);
        string cmd = args.Length == 0 ? "show" : string.Join(" ", args);
        string first = args.Length == 0 ? "show" : args[0].ToLowerInvariant();
        if (first == "help" || first == "--help" || first == "-h" || first == "/?") { Console.WriteLine(Help); return 0; }

        string reply = Send(cmd, 300);
        if (reply == null)
        {
            if (first == "quit") { Console.WriteLine("VantixColor nie jest uruchomiony."); return 0; }
            string app = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "VantixColor.exe");
            if (!File.Exists(app)) { Console.Error.WriteLine("Nie ma pliku VantixColor.exe obok vantix.exe."); return 1; }
            // Shell execute keeps the app from holding this console's output handles.
            Process.Start(new ProcessStartInfo(app, "--tray") { UseShellExecute = true });
            reply = Send(cmd, 15000);
        }
        if (reply == null) { Console.Error.WriteLine("VantixColor nie odpowiada."); return 1; }
        bool error = reply.StartsWith("!");
        (error ? Console.Error : Console.Out).WriteLine(error ? reply.Substring(1) : reply);
        return error ? 1 : 0;
    }

    static string Send(string cmd, int timeoutMs)
    {
        try
        {
            using (var pipe = new NamedPipeClientStream(".", "VantixColor-" + Process.GetCurrentProcess().SessionId, PipeDirection.InOut))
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
