using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Markup;
using System.Windows.Media;

namespace KL0XColor
{
    /// <summary>The window. Layout and styles are in Main.xaml, embedded in the exe.</summary>
    public sealed class MainView
    {
        // Each track shows what its slider does.
        static readonly string[] Tracks =
        {
            "#6B6B6B,#A8776F,#C9A03A,#4FB35B,#2F9BE0,#D43BC0",
            "#808080,#E0483C,#F2C21A,#22C55E,#1E90FF,#E61EC8",
            "#0E0E0E,#5A5A5A,#D8D8D8",
            "#000000,#808080,#FFFFFF",
            "#7A7A7A,#7A7A7A,#000000,#FFFFFF",
            "#3E8BFF,#E8E8E8,#FF9A2E"
        };

        public readonly Window Window;
        readonly Controller _ctl;
        readonly Slider[] _sliders = new Slider[Look.Params.Length];
        readonly TextBlock[] _values = new TextBlock[Look.Params.Length];
        readonly List<KeyValuePair<ToggleButton, Func<Look>>> _presets = new List<KeyValuePair<ToggleButton, Func<Look>>>();
        readonly ToggleButton _power, _gamesOnly, _autostart;
        readonly TextBlock _status, _hint;
        readonly WrapPanel _games;
        bool _refreshing;

        T Find<T>(string name) where T : class { return (T)Window.FindName(name); }

        public MainView(Controller ctl)
        {
            _ctl = ctl;
            using (Stream s = Assembly.GetExecutingAssembly().GetManifestResourceStream("Main.xaml"))
                Window = (Window)XamlReader.Load(s);

            _power = Find<ToggleButton>("Power");
            _gamesOnly = Find<ToggleButton>("GamesOnly");
            _autostart = Find<ToggleButton>("Autostart");
            _status = Find<TextBlock>("Status");
            _hint = Find<TextBlock>("Hint");
            _games = Find<WrapPanel>("Games");

            for (int i = 0; i < Look.Params.Length; i++) BuildSlider(i);
            foreach (Preset p in Preset.BuiltIn) { Look look = p.Look; AddPreset(p.Name, () => look); }
            AddPreset("Moje", () => _ctl.Settings.Mine);

            _power.Click += delegate { _ctl.SetOn(_power.IsChecked == true); };
            _gamesOnly.Click += delegate { _ctl.Settings.GamesOnly = _gamesOnly.IsChecked == true; _ctl.Touch(); };
            _autostart.Click += delegate { Controller.Autostart = _autostart.IsChecked == true; };
            Find<Button>("SaveMine").Click += delegate { _ctl.Settings.Mine = _ctl.Settings.Look.Clone(); _ctl.Touch(); };
            Find<Button>("Repair").Click += delegate { _ctl.FactoryReset(); };
            Button add = Find<Button>("AddGame");
            add.Click += delegate { OpenGameMenu(add); };

            WireUpdates(Find<Button>("CheckUpdate"), Find<Button>("InstallUpdate"), Find<TextBlock>("UpdateStatus"));

            // Closing hides to the tray, because the colours need the app to keep running.
            Window.Closing += (s, e) => { e.Cancel = true; Window.Hide(); };
            _ctl.Previewing = () => Window.IsVisible && Window.IsActive;
            _ctl.Changed += Refresh;
            Refresh();
        }

        void WireUpdates(Button check, Button install, TextBlock status)
        {
            string current = "Wersja " + Updater.Current.ToString(3);
            status.Text = current;
            Action<Action> ui = a => Window.Dispatcher.BeginInvoke(a);

            check.Click += delegate
            {
                check.IsEnabled = install.IsEnabled = false;
                status.Text = "Sprawdzam...";
                Updater.Check((latest, error) => ui(() =>
                {
                    check.IsEnabled = true;
                    install.IsEnabled = latest != null && latest > Updater.Current;
                    status.Text = latest == null ? "Nie udało się sprawdzić: " + error
                        : install.IsEnabled ? "Jest nowa wersja " + latest.ToString(3) + " (masz " + Updater.Current.ToString(3) + ")"
                        : current + ", najnowsza";
                }));
            };
            install.Click += delegate
            {
                check.IsEnabled = install.IsEnabled = false;
                status.Text = "Aktualizuję, program zaraz otworzy się ponownie...";
                Updater.Install(error => ui(() =>
                {
                    check.IsEnabled = install.IsEnabled = true;
                    status.Text = "Aktualizacja się nie udała: " + error;
                }));
            };
        }

        void BuildSlider(int i)
        {
            Look.Param p = Look.Params[i];
            var row = new Grid { Margin = new Thickness(0, 0, 0, 20) };
            row.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });
            row.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

            var label = new TextBlock { Text = p.Label, FontSize = 15, FontWeight = FontWeights.SemiBold };
            var hint = new TextBlock { Text = p.Hint, Margin = new Thickness(10, 0, 0, 0), VerticalAlignment = VerticalAlignment.Bottom, Style = (Style)Window.FindResource("Muted") };
            var left = new StackPanel { Orientation = Orientation.Horizontal };
            left.Children.Add(label); left.Children.Add(hint);
            _values[i] = new TextBlock { FontSize = 15, FontWeight = FontWeights.SemiBold, HorizontalAlignment = HorizontalAlignment.Right };

            var stops = new GradientStopCollection();
            string[] colors = Tracks[i].Split(',');
            for (int n = 0; n < colors.Length; n++)
                stops.Add(new GradientStop((Color)ColorConverter.ConvertFromString(colors[n]), n / (double)(colors.Length - 1)));
            var slider = new Slider
            {
                Minimum = p.Min, Maximum = p.Max, SmallChange = 1, LargeChange = 5, IsMoveToPointEnabled = true,
                Background = new LinearGradientBrush(stops, 0), Margin = new Thickness(0, 6, 0, 0),
                ToolTip = "Kliknij dwa razy, aby wrócić do normalnej wartości"
            };
            System.Windows.Automation.AutomationProperties.SetName(slider, p.Label);
            slider.ValueChanged += (s, e) =>
            {
                if (_refreshing) return;
                Look look = _ctl.Settings.Look.Clone();
                look.Set(i, (int)Math.Round(e.NewValue));
                _ctl.SetLook(look);
            };
            slider.MouseDoubleClick += (s, e) => { slider.Value = p.Default; e.Handled = true; };
            _sliders[i] = slider;

            Grid.SetRow(slider, 1);
            row.Children.Add(left); row.Children.Add(_values[i]); row.Children.Add(slider);
            Find<StackPanel>("Sliders").Children.Add(row);
        }

        void AddPreset(string name, Func<Look> look)
        {
            var b = new ToggleButton { Content = name, Style = (Style)Window.FindResource("Preset"), Background = Swatch(look() ?? new Look()) };
            b.Click += delegate { Look l = look(); if (l != null) _ctl.SetLook(l); Refresh(); };
            _presets.Add(new KeyValuePair<ToggleButton, Func<Look>>(b, look));
            Find<UniformGrid>("Presets").Children.Add(b);
        }

        /// <summary>A small landscape-like colour strip run through the same maths as the screen.</summary>
        static Brush Swatch(Look look)
        {
            double[][] scene = { new[] { .16, .24, .42 }, new[] { .30, .52, .68 }, new[] { .80, .52, .36 }, new[] { .66, .26, .28 }, new[] { .24, .42, .27 } };
            double s = look.Saturation / 100.0 * (1 + (look.Vibrance - 50) / 50.0 * 0.8), w = look.Warmth / 100.0;
            double[] scale = { w < 0 ? 1 + w * .8 : 1, 1 - Math.Abs(w) * .2, w > 0 ? 1 - w * .8 : 1 };
            var stops = new GradientStopCollection();
            for (int i = 0; i < scene.Length; i++)
            {
                double lum = scene[i][0] * .2126 + scene[i][1] * .7152 + scene[i][2] * .0722;
                var c = new byte[3];
                for (int k = 0; k < 3; k++)
                    c[k] = (byte)(255 * ColorEngine.Curve(look, Math.Max(0, Math.Min(1, lum + (scene[i][k] - lum) * s))) * scale[k]);
                stops.Add(new GradientStop(Color.FromRgb(c[0], c[1], c[2]), i / (double)(scene.Length - 1)));
            }
            return new LinearGradientBrush(stops, 0);
        }

        void OpenGameMenu(Button anchor)
        {
            var menu = new ContextMenu { PlacementTarget = anchor, Placement = PlacementMode.Bottom };
            var seen = new HashSet<string>();
            foreach (Process p in Process.GetProcesses())
            {
                using (p)
                {
                    if (p.MainWindowHandle == IntPtr.Zero || string.IsNullOrEmpty(p.MainWindowTitle)) continue;
                    string exe = Controller.NormalizeExe(p.ProcessName);
                    if (exe == "kl0xcolor.exe" || _ctl.Settings.Games.Contains(exe) || !seen.Add(exe)) continue;
                    var item = new MenuItem { Header = new TextBlock { Text = p.MainWindowTitle + "  (" + exe + ")" } };
                    item.Click += delegate { _ctl.AddGame(exe); };
                    menu.Items.Add(item);
                }
            }
            if (menu.Items.Count > 0) menu.Items.Add(new Separator());
            var file = new MenuItem { Header = "Wybierz plik .exe" };
            file.Click += delegate
            {
                var d = new Microsoft.Win32.OpenFileDialog { Filter = "Programy (*.exe)|*.exe" };
                if (d.ShowDialog(Window) == true) _ctl.AddGame(Controller.NormalizeExe(d.FileName));
            };
            menu.Items.Add(file);
            menu.IsOpen = true;
        }

        void Refresh()
        {
            _refreshing = true;
            Settings s = _ctl.Settings;
            for (int i = 0; i < _sliders.Length; i++)
            {
                int v = s.Look.Values[i];
                _sliders[i].Value = v;
                _values[i].Text = i == 2 ? (v / 100.0).ToString("0.00") : i == 1 || i == 4 ? v + "%" : i == 0 ? v.ToString() : v.ToString("+0;-0;0");
            }
            foreach (var kv in _presets)
            {
                Look l = kv.Value();
                kv.Key.IsEnabled = l != null;
                kv.Key.IsChecked = l != null && l.SameAs(s.Look);
            }
            if (s.Mine != null) _presets[_presets.Count - 1].Key.Background = Swatch(s.Mine);

            _power.IsChecked = s.On;
            _gamesOnly.IsChecked = s.GamesOnly;
            _autostart.IsChecked = Controller.Autostart;
            _status.Text = !s.On ? "Wyłączone" : _ctl.Engine.Active ? "Włączone" : s.GamesOnly ? "Czeka na grę" : "Włączam";
            _hint.Text = _ctl.Engine.Warning ?? (_ctl.Engine.HasNvidia
                ? "Skrót w grze: Ctrl+Alt+F9. Zamknięcie okna chowa program obok zegara."
                : "Brak karty NVIDIA: żywość działa przez nasycenie. Skrót: Ctrl+Alt+F9.");

            _games.Children.Clear();
            foreach (string g in s.Games)
            {
                string exe = g;
                var chip = new Button { Content = g + "  ×", Style = (Style)Window.FindResource("Quiet"), Margin = new Thickness(0, 0, 8, 8), ToolTip = "Usuń z listy" };
                chip.Click += delegate { s.Games.Remove(exe); _ctl.Touch(); };
                _games.Children.Add(chip);
            }
            _refreshing = false;
        }
    }
}
