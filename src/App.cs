using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Pipes;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Interop;
using System.Windows.Threading;
using Microsoft.Win32;
using Forms = System.Windows.Forms;

[assembly: AssemblyTitle("VantixColor")]
[assembly: AssemblyProduct("VantixColor")]
[assembly: System.Runtime.Versioning.TargetFramework(".NETFramework,Version=v4.8")]

namespace VantixColor
{
    public sealed class Preset
    {
        public string Name; public Look Look;
        public Preset(string name, params int[] v) { Name = name; Look = new Look(v); }

        // Order of values: vibrance, saturation, gamma, brightness, contrast, warmth.
        public static readonly Preset[] BuiltIn =
        {
            new Preset("Naturalny"),
            new Preset("Żywy",          72, 105, 100,  0, 104,   0),
            new Preset("Neon",          90, 125, 105,  0, 108,  -4),
            new Preset("Ultra",        100, 170, 105,  0, 110,   0),
            new Preset("Jasne cienie",  70, 110, 145,  4, 104,   0),
            new Preset("Mróz",          75, 110, 105,  0, 106, -18),
            new Preset("Zachód",        78, 112, 104,  0, 104,  18),
            new Preset("Noir",          50,   0, 100,  0, 118,   0)
        };
    }

    public sealed class Settings
    {
        public Look Look = Preset.BuiltIn[1].Look.Clone();
        public Look Mine;
        public bool On = true, GamesOnly;
        public List<string> Games = new List<string>();
        readonly string _file;

        public Settings(string file)
        {
            _file = file;
            if (!File.Exists(file)) return;
            foreach (string line in File.ReadAllLines(file))
            {
                int eq = line.IndexOf('=');
                if (eq < 0) continue;
                string v = line.Substring(eq + 1);
                switch (line.Substring(0, eq))
                {
                    case "look": Look = Look.Parse(v); break;
                    case "mine": Mine = Look.Parse(v); break;
                    case "on": On = v == "1"; break;
                    case "gamesOnly": GamesOnly = v == "1"; break;
                    case "game": Games.Add(v); break;
                }
            }
        }

        public void Save()
        {
            var l = new List<string> { "look=" + Look.Serialize(), "on=" + (On ? "1" : "0"), "gamesOnly=" + (GamesOnly ? "1" : "0") };
            if (Mine != null) l.Add("mine=" + Mine.Serialize());
            foreach (string g in Games) l.Add("game=" + g);
            try { File.WriteAllLines(_file, l); } catch (IOException) { } catch (UnauthorizedAccessException) { }
        }
    }

    /// <summary>Owns the settings and decides when the colours are on. Lives on the UI thread.</summary>
    public sealed class Controller
    {
        const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
        public readonly Settings Settings;
        public readonly ColorEngine Engine;
        public event Action Changed;
        /// <summary>True while our own window is in use, so sliders preview even in games-only mode.</summary>
        public Func<bool> Previewing = () => false;

        readonly DispatcherTimer _apply, _watch;
        bool _dirty = true;
        int _tick;

        public Controller(string dataDir)
        {
            Settings = new Settings(Path.Combine(dataDir, "settings.ini"));
            Engine = new ColorEngine(Path.Combine(dataDir, "restore.txt"));
            _apply = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(30) };
            _apply.Tick += delegate { _apply.Stop(); Sync(); Settings.Save(); };
            _watch = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(500) };
            _watch.Tick += delegate
            {
                // Games reset the gamma ramp when they start or change resolution.
                if (++_tick % 3 == 0 && Engine.WasOverwritten()) _dirty = true;
                Sync();
            };
            _watch.Start();
        }

        public void Touch()
        {
            _dirty = true;
            if (!_apply.IsEnabled) _apply.Start();
            if (Changed != null) Changed();
        }

        public void SetLook(Look look) { Settings.Look = look.Clone(); Settings.On = true; Touch(); }
        public void SetOn(bool on) { Settings.On = on; Touch(); }

        bool Wanted()
        {
            if (!Settings.On) return false;
            return !Settings.GamesOnly || Previewing() || Settings.Games.Contains(ForegroundExe());
        }

        public void Sync()
        {
            bool wanted = Wanted();
            if (wanted == Engine.Active && !(wanted && _dirty)) { _dirty = false; return; }
            if (wanted) Engine.Apply(Settings.Look); else Engine.Restore();
            _dirty = false;
            if (Changed != null) Changed();
        }

        public void FactoryReset()
        {
            Settings.On = false;
            Engine.ResetToFactory();
            Touch();
        }

        public void Shutdown()
        {
            _watch.Stop(); _apply.Stop();
            Settings.Save();
            if (Engine.Active) Engine.Restore();
        }

        public static string NormalizeExe(string s)
        {
            s = Path.GetFileName((s ?? "").Trim().Trim('"')).ToLowerInvariant();
            return s.Length == 0 || s.EndsWith(".exe") ? s : s + ".exe";
        }

        public void AddGame(string exe)
        {
            if (!Settings.Games.Contains(exe)) Settings.Games.Add(exe);
            Settings.GamesOnly = true;
            Touch();
        }

        public static bool Autostart
        {
            get { using (var k = Registry.CurrentUser.OpenSubKey(RunKey)) return k != null && k.GetValue("VantixColor") != null; }
            set
            {
                using (var k = Registry.CurrentUser.CreateSubKey(RunKey))
                    if (value) k.SetValue("VantixColor", "\"" + Assembly.GetExecutingAssembly().Location + "\" --tray");
                    else k.DeleteValue("VantixColor", false);
            }
        }

        public Preset FindPreset(string name)
        {
            string f = Text.Fold(name);
            if (f == "moje" && Settings.Mine != null) return new Preset("Moje", Settings.Mine.Values);
            foreach (Preset p in Preset.BuiltIn) if (Text.Fold(p.Name) == f) return p;
            return null;
        }

        /// <summary>Runs one CLI command. Replies starting with "!" are errors.</summary>
        public string Execute(string line)
        {
            string[] a = line.Trim().Split(new[] { ' ' }, StringSplitOptions.RemoveEmptyEntries);
            string cmd = a.Length == 0 ? "" : a[0].ToLowerInvariant();
            string rest = a.Length < 2 ? "" : string.Join(" ", a, 1, a.Length - 1);
            string sub = a.Length < 2 ? "" : a[1].ToLowerInvariant();
            switch (cmd)
            {
                case "on": SetOn(true); Sync(); return Status();
                case "off": SetOn(false); Sync(); return "Kolory wyłączone.";
                case "toggle": SetOn(!Settings.On); Sync(); return Settings.On ? "Kolory włączone." : "Kolory wyłączone.";
                case "status": return Status() + "\n\n" + Engine.Diagnose();
                case "presets":
                    var names = new List<string>();
                    foreach (Preset p in Preset.BuiltIn) names.Add(p.Name);
                    if (Settings.Mine != null) names.Add("Moje");
                    return string.Join("\n", names);
                case "preset":
                    Preset found = FindPreset(rest);
                    if (found == null) return "!Nie ma presetu \"" + rest + "\". Lista: vantix presets";
                    SetLook(found.Look); Sync();
                    return "Preset: " + found.Name;
                case "set":
                    int i = a.Length == 3 ? Look.IndexOf(a[1]) : -1, v;
                    if (i < 0 || !int.TryParse(a[2], out v)) return "!Użycie: vantix set zywosc 80";
                    Look look = Settings.Look.Clone();
                    look.Set(i, v); SetLook(look); Sync();
                    return Look.Params[i].Label + ": " + look.Values[i] + (Engine.Warning == null ? "" : "\n" + Engine.Warning);
                case "mode":
                    if (sub != "always" && sub != "games") return "!Użycie: vantix mode always albo vantix mode games";
                    Settings.GamesOnly = sub == "games"; Touch(); Sync();
                    return Settings.GamesOnly ? "Kolory tylko w grach z listy." : "Kolory zawsze włączone.";
                case "game":
                    string exe = a.Length < 3 ? "" : NormalizeExe(string.Join(" ", a, 2, a.Length - 2));
                    if (exe.Length == 0 || (sub != "add" && sub != "remove")) return "!Użycie: vantix game add cs2.exe";
                    if (sub == "add") { AddGame(exe); return "Dodano: " + exe; }
                    bool removed = Settings.Games.Remove(exe); Touch();
                    return removed ? "Usunięto: " + exe : "!Nie ma na liście: " + exe;
                case "autostart":
                    if (sub != "on" && sub != "off") return "!Użycie: vantix autostart on albo off";
                    Autostart = sub == "on"; Touch();
                    return sub == "on" ? "Uruchomi się razem z Windowsem." : "Autostart wyłączony.";
                case "reset": FactoryReset(); return "Przywrócono fabryczne kolory.";
                default: return "!Nie znam komendy \"" + cmd + "\". Wpisz: vantix help";
            }
        }

        string Status()
        {
            var sb = new StringBuilder("Kolory: " + (!Settings.On ? "wyłączone" : Engine.Active ? "włączone" : "czekają na grę"));
            for (int i = 0; i < Look.Params.Length; i++) sb.Append("\n  " + Look.Params[i].Label.PadRight(12) + Settings.Look.Values[i]);
            if (Settings.GamesOnly) sb.Append("\nTylko w grach: " + (Settings.Games.Count == 0 ? "(pusta lista)" : string.Join(", ", Settings.Games)));
            if (Engine.Warning != null) sb.Append("\nUwaga: " + Engine.Warning);
            return sb.ToString();
        }

        public static string ForegroundExe()
        {
            uint pid;
            GetWindowThreadProcessId(GetForegroundWindow(), out pid);
            IntPtr h = pid == 0 ? IntPtr.Zero : OpenProcess(0x1000 /* query limited information */, false, pid);
            if (h == IntPtr.Zero) return "";
            try
            {
                var sb = new StringBuilder(1024); int len = sb.Capacity;
                return QueryFullProcessImageName(h, 0, sb, ref len) ? Path.GetFileName(sb.ToString()).ToLowerInvariant() : "";
            }
            finally { CloseHandle(h); }
        }

        [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr w, out uint pid);
        [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
        [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr h, int flags, StringBuilder name, ref int size);
    }

    static class Program
    {
        static readonly string PipeName = "VantixColor-" + Process.GetCurrentProcess().SessionId;

        [STAThread]
        static void Main(string[] args)
        {
            bool first;
            using (new Mutex(true, @"Local\VantixColor", out first))
            {
                if (!first) { SendShow(); return; }
                Run(Array.IndexOf(args, "--tray") >= 0);
            }
        }

        static void SendShow()
        {
            try
            {
                using (var p = new NamedPipeClientStream(".", PipeName, PipeDirection.InOut))
                {
                    p.Connect(3000);
                    byte[] b = Encoding.UTF8.GetBytes("show\n");
                    p.Write(b, 0, b.Length);
                    p.ReadByte();
                }
            }
            catch (TimeoutException) { }
            catch (IOException) { }
        }

        static void Run(bool startHidden)
        {
            string data = Environment.GetEnvironmentVariable("VANTIXCOLOR_HOME");
            if (string.IsNullOrEmpty(data)) data = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "VantixColor");
            Directory.CreateDirectory(data);

            var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
            var ctl = new Controller(data);
            var win = new MainView(ctl);
            Action show = delegate { win.Window.Show(); win.Window.WindowState = WindowState.Normal; win.Window.Activate(); };

            var menu = new Forms.ContextMenuStrip();
            menu.Items.Add("Otwórz", null, delegate { show(); });
            menu.Items.Add("Włącz / wyłącz kolory", null, delegate { ctl.SetOn(!ctl.Settings.On); });
            menu.Items.Add("Zamknij", null, delegate { app.Shutdown(); });
            var tray = new Forms.NotifyIcon
            {
                Icon = System.Drawing.Icon.ExtractAssociatedIcon(Assembly.GetExecutingAssembly().Location),
                Text = "VantixColor", ContextMenuStrip = menu, Visible = true
            };
            tray.MouseClick += (s, e) => { if (e.Button == Forms.MouseButtons.Left) show(); };

            // Message-only window that receives the global shortcut.
            var hot = new HwndSource(new HwndSourceParameters("VantixColorHotkey") { ParentWindow = new IntPtr(-3) });
            hot.AddHook(delegate(IntPtr h, int msg, IntPtr w, IntPtr l, ref bool handled)
            {
                if (msg == 0x0312) { ctl.SetOn(!ctl.Settings.On); handled = true; }
                return IntPtr.Zero;
            });
            RegisterHotKey(hot.Handle, 1, 0x4000 | 0x2 | 0x1 /* no-repeat, ctrl, alt */, 0x78 /* F9 */);

            new Thread(() => ServePipe(app.Dispatcher, ctl, show)) { IsBackground = true }.Start();

            app.SessionEnding += delegate { ctl.Shutdown(); };
            app.Exit += delegate { tray.Dispose(); ctl.Shutdown(); };
            AppDomain.CurrentDomain.UnhandledException += (s, e) =>
            {
                try { File.WriteAllText(Path.Combine(data, "error.log"), DateTime.Now + "\r\n" + e.ExceptionObject); } catch (IOException) { }
                tray.Visible = false;
                if (app.Dispatcher.CheckAccess()) ctl.Shutdown();
            };

            ctl.Sync();
            if (!startHidden) show();
            app.Run();
        }

        static void ServePipe(Dispatcher ui, Controller ctl, Action show)
        {
            while (true)
            {
                try
                {
                    using (var pipe = new NamedPipeServerStream(PipeName, PipeDirection.InOut, 1))
                    {
                        pipe.WaitForConnection();
                        string line = new StreamReader(pipe, Encoding.UTF8).ReadLine() ?? "";
                        string cmd = line.Trim().ToLowerInvariant();
                        string reply = (string)ui.Invoke(new Func<string>(() =>
                        {
                            if (cmd == "show") { show(); return "VantixColor otwarty."; }
                            if (cmd == "quit") { ctl.Shutdown(); return "Zamknięto, kolory przywrócone."; }
                            try { return ctl.Execute(line); }
                            catch (Exception ex) { return "!Błąd: " + ex.Message; }
                        }));
                        byte[] b = Encoding.UTF8.GetBytes(reply + "\n");
                        pipe.Write(b, 0, b.Length);
                        pipe.WaitForPipeDrain();
                        if (cmd == "quit") { ui.BeginInvoke(new Action(() => Application.Current.Shutdown())); return; }
                    }
                }
                catch (IOException) { Thread.Sleep(100); }
                catch (OperationCanceledException) { return; }
            }
        }

        [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint key);
    }
}
