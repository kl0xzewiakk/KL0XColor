using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

namespace VantixColor
{
    /// <summary>One complete set of colour values.</summary>
    public sealed class Look
    {
        public sealed class Param
        {
            public string Key, Label, Hint;
            public int Min, Max, Default;
            public Param(string key, string label, string hint, int min, int max, int def)
            { Key = key; Label = label; Hint = hint; Min = min; Max = max; Default = def; }
        }

        public static readonly Param[] Params =
        {
            new Param("zywosc",     "Żywość",      "mocniejsze kolory, naturalna skóra", 0, 100, 50),
            new Param("nasycenie",  "Nasycenie",   "podkręca wszystko naraz",            0, 300, 100),
            new Param("gamma",      "Gamma",       "rozjaśnia cienie",                   50, 250, 100),
            new Param("jasnosc",    "Jasność",     "cały obraz jaśniej lub ciemniej",    -50, 50, 0),
            new Param("kontrast",   "Kontrast",    "różnica między czernią a bielą",     50, 200, 100),
            new Param("temperatura","Temperatura", "zimne lub ciepłe barwy",             -50, 50, 0)
        };

        public readonly int[] Values = new int[Params.Length];

        public Look() { for (int i = 0; i < Values.Length; i++) Values[i] = Params[i].Default; }

        public Look(params int[] values) : this()
        { for (int i = 0; i < values.Length; i++) Set(i, values[i]); }

        public int Vibrance { get { return Values[0]; } }
        public int Saturation { get { return Values[1]; } }
        public double Gamma { get { return Values[2] / 100.0; } }
        public int Brightness { get { return Values[3]; } }
        public double Contrast { get { return Values[4] / 100.0; } }
        public int Warmth { get { return Values[5]; } }

        public void Set(int index, int value)
        { Values[index] = Math.Max(Params[index].Min, Math.Min(Params[index].Max, value)); }

        public static int IndexOf(string key)
        {
            string k = Text.Fold(key);
            for (int i = 0; i < Params.Length; i++) if (Params[i].Key == k) return i;
            return -1;
        }

        public Look Clone() { return new Look((int[])Values.Clone()); }

        public bool SameAs(Look o)
        {
            for (int i = 0; i < Values.Length; i++) if (Values[i] != o.Values[i]) return false;
            return true;
        }

        public string Serialize() { return string.Join(",", Array.ConvertAll(Values, v => v.ToString(CultureInfo.InvariantCulture))); }

        public static Look Parse(string s)
        {
            var look = new Look();
            string[] parts = (s ?? "").Split(',');
            for (int i = 0; i < parts.Length && i < Params.Length; i++)
            {
                int v;
                if (int.TryParse(parts[i], NumberStyles.Integer, CultureInfo.InvariantCulture, out v)) look.Set(i, v);
            }
            return look;
        }
    }

    public static class Text
    {
        /// <summary>Lower case without Polish diacritics, so "Żywy" and "zywy" match.</summary>
        public static string Fold(string s)
        {
            var sb = new StringBuilder();
            foreach (char c in (s ?? "").Trim().ToLowerInvariant().Replace('ł', 'l').Normalize(NormalizationForm.FormD))
                if (CharUnicodeInfo.GetUnicodeCategory(c) != UnicodeCategory.NonSpacingMark) sb.Append(c);
            return sb.ToString();
        }
    }

    /// <summary>
    /// Changes the picture Windows sends to the monitors: gamma ramp, NVIDIA digital vibrance
    /// and the full-screen colour matrix. Never touches any game process or file.
    /// All members must be called from one thread.
    /// </summary>
    public sealed class ColorEngine
    {
        readonly string _stateFile;
        // What the screens looked like before we changed them. Mirrored to disk so a crash can be undone.
        readonly Dictionary<string, ushort[]> _baseRamps = new Dictionary<string, ushort[]>();
        readonly Dictionary<string, int> _baseVibrance = new Dictionary<string, int>();
        readonly Dictionary<string, ushort[]> _appliedRamps = new Dictionary<string, ushort[]>();
        bool _magReady;

        public bool Active { get; private set; }
        public bool HasNvidia { get; private set; }
        /// <summary>Set when the last Apply could not do everything that was asked for.</summary>
        public string Warning { get; private set; }

        public ColorEngine(string stateFile)
        {
            _stateFile = stateFile;
            HasNvidia = NvApi.Displays().Count > 0;
            if (File.Exists(_stateFile))
            {
                // The previous run did not close cleanly: put the original picture back first.
                LoadState();
                Restore();
            }
        }

        public void Apply(Look look)
        {
            Warning = null;
            CaptureBaseline();
            Active = true;

            foreach (Screen s in Screen.AllScreens)
            {
                ushort[] baseline;
                if (!_baseRamps.TryGetValue(s.DeviceName, out baseline)) { Warning = "Ten ekran nie pozwala zmieniać krzywej kolorów."; continue; }
                ushort[] target = BuildRamp(look, baseline);
                double strength = SetRampSafely(s.DeviceName, baseline, target);
                if (strength < 0) Warning = "Windows odrzucił krzywą kolorów (sprawdź, czy HDR jest wyłączony).";
                else if (strength < 1) Warning = "Windows ograniczył to ustawienie do " + Math.Round(strength * 100) + "%.";
                ushort[] now = GetRamp(s.DeviceName);
                if (now != null) _appliedRamps[s.DeviceName] = now;
            }

            double saturation = look.Saturation / 100.0;
            if (HasNvidia)
            {
                foreach (NvApi.Display d in NvApi.Displays())
                    if (!NvApi.SetVibrance(d, look.Vibrance)) Warning = "Sterownik NVIDIA odrzucił żywość.";
            }
            else
            {
                // No NVIDIA driver: reproduce vibrance with the saturation matrix.
                saturation *= 1 + (look.Vibrance - 50) / 50.0 * (look.Vibrance > 50 ? 0.8 : 1.0);
            }
            if (!SetSaturation(saturation)) Warning = "Windows odrzucił nasycenie.";
        }

        /// <summary>Puts back the exact picture from before Apply.</summary>
        public void Restore()
        {
            foreach (var kv in _baseRamps) SetRamp(kv.Key, kv.Value);
            foreach (NvApi.Display d in NvApi.Displays())
            {
                int level;
                if (_baseVibrance.TryGetValue(d.Name, out level)) NvApi.SetVibrance(d, level);
            }
            SetSaturation(1);
            Forget();
        }

        /// <summary>Factory colours, for when another program left the screen in a bad state.</summary>
        public void ResetToFactory()
        {
            foreach (Screen s in Screen.AllScreens) SetRamp(s.DeviceName, LinearRamp());
            foreach (NvApi.Display d in NvApi.Displays()) NvApi.SetVibrance(d, 50);
            SetSaturation(1);
            Forget();
        }

        /// <summary>True when a game or a mode change wiped our gamma ramp.</summary>
        public bool WasOverwritten()
        {
            if (!Active) return false;
            foreach (Screen s in Screen.AllScreens)
            {
                ushort[] applied, now = GetRamp(s.DeviceName);
                if (now == null) continue;
                if (!_appliedRamps.TryGetValue(s.DeviceName, out applied)) return true;
                for (int i = 0; i < now.Length; i += 5) if (Math.Abs(now[i] - applied[i]) > 600) return true;
            }
            return false;
        }

        /// <summary>Reads the live values back from Windows and the driver.</summary>
        public string Diagnose()
        {
            var sb = new StringBuilder();
            foreach (Screen s in Screen.AllScreens)
            {
                ushort[] r = GetRamp(s.DeviceName);
                sb.AppendLine(s.DeviceName + "  środek krzywej R/G/B: " + (r == null ? "brak" : r[128] + "/" + r[384] + "/" + r[640]) + "  (normalnie ok. 32896)");
            }
            foreach (NvApi.Display d in NvApi.Displays()) sb.AppendLine(d.Name + "  żywość NVIDIA: " + NvApi.GetVibrance(d) + "  (normalnie 50)");
            var m = new float[25];
            if (_magReady && MagGetFullscreenColorEffect(m)) sb.AppendLine("Macierz nasycenia, czerwony: " + m[0].ToString("0.00", CultureInfo.InvariantCulture) + "  (normalnie 1.00)");
            else sb.AppendLine("Macierz nasycenia: wyłączona");
            return sb.ToString();
        }

        // ---- gamma ramp -------------------------------------------------------------------

        public static double Curve(Look look, double x)
        {
            double y = Math.Pow(x, 1 / look.Gamma);
            y = (y - 0.5) * look.Contrast + 0.5 + look.Brightness / 200.0;
            return Math.Max(0, Math.Min(1, y));
        }

        static ushort[] BuildRamp(Look look, ushort[] baseline)
        {
            double w = look.Warmth / 100.0;
            double[] scale = { w < 0 ? 1 + w * 0.8 : 1, 1 - Math.Abs(w) * 0.2, w > 0 ? 1 - w * 0.8 : 1 };
            var ramp = new ushort[768];
            for (int c = 0; c < 3; c++)
                for (int i = 0; i < 256; i++)
                {
                    // Look the result up in the original ramp so monitor calibration is kept.
                    double pos = Curve(look, i / 255.0) * scale[c] * 255;
                    int lo = (int)pos, hi = Math.Min(255, lo + 1);
                    double a = baseline[c * 256 + lo], b = baseline[c * 256 + hi];
                    ramp[c * 256 + i] = (ushort)Math.Round(a + (b - a) * (pos - lo));
                }
            return ramp;
        }

        static ushort[] LinearRamp()
        {
            var r = new ushort[768];
            for (int i = 0; i < 768; i++) r[i] = (ushort)((i % 256) * 257);
            return r;
        }

        /// <summary>Windows refuses extreme ramps, so find the strongest version it accepts. Returns -1 on failure.</summary>
        static double SetRampSafely(string device, ushort[] from, ushort[] to)
        {
            if (SetRamp(device, to)) return 1;
            double lo = 0, hi = 1;
            for (int n = 0; n < 6; n++)
            {
                double mid = (lo + hi) / 2;
                if (SetRamp(device, Blend(from, to, mid))) lo = mid; else hi = mid;
            }
            return SetRamp(device, Blend(from, to, lo)) ? lo : -1;
        }

        static ushort[] Blend(ushort[] a, ushort[] b, double t)
        {
            var r = new ushort[768];
            for (int i = 0; i < 768; i++) r[i] = (ushort)(a[i] + (b[i] - a[i]) * t);
            return r;
        }

        static ushort[] GetRamp(string device)
        {
            IntPtr dc = CreateDC(null, device, null, IntPtr.Zero);
            if (dc == IntPtr.Zero) return null;
            try { var r = new ushort[768]; return GetDeviceGammaRamp(dc, r) ? r : null; }
            finally { DeleteDC(dc); }
        }

        static bool SetRamp(string device, ushort[] ramp)
        {
            IntPtr dc = CreateDC(null, device, null, IntPtr.Zero);
            if (dc == IntPtr.Zero) return false;
            try { return SetDeviceGammaRamp(dc, ramp); }
            finally { DeleteDC(dc); }
        }

        // ---- saturation -------------------------------------------------------------------

        bool SetSaturation(double s)
        {
            bool neutral = Math.Abs(s - 1) < 0.005;
            if (neutral && !_magReady) return true;
            if (!_magReady && !(_magReady = MagInitialize())) return false;
            double[] lum = { 0.2126, 0.7152, 0.0722 };
            var m = new float[25];
            for (int row = 0; row < 3; row++)
                for (int col = 0; col < 3; col++)
                    m[row * 5 + col] = neutral ? (row == col ? 1f : 0f) : (float)(lum[row] * (1 - s) + (row == col ? s : 0));
            m[18] = m[24] = 1;
            bool ok = MagSetFullscreenColorEffect(m);
            // Release the magnifier when it is not needed, so it costs games nothing.
            if (neutral) { MagUninitialize(); _magReady = false; }
            return ok;
        }

        // ---- baseline ---------------------------------------------------------------------

        void CaptureBaseline()
        {
            bool changed = false;
            foreach (Screen s in Screen.AllScreens)
            {
                if (_baseRamps.ContainsKey(s.DeviceName)) continue;
                ushort[] r = GetRamp(s.DeviceName);
                if (r != null) { _baseRamps[s.DeviceName] = r; changed = true; }
            }
            foreach (NvApi.Display d in NvApi.Displays())
            {
                if (_baseVibrance.ContainsKey(d.Name)) continue;
                int v = NvApi.GetVibrance(d);
                if (v >= 0) { _baseVibrance[d.Name] = v; changed = true; }
            }
            if (changed) SaveState();
        }

        void Forget()
        {
            Active = false;
            Warning = null;
            _baseRamps.Clear(); _baseVibrance.Clear(); _appliedRamps.Clear();
            try { File.Delete(_stateFile); } catch (IOException) { } catch (UnauthorizedAccessException) { }
        }

        void SaveState()
        {
            var lines = new List<string>();
            foreach (var kv in _baseRamps) lines.Add("ramp|" + kv.Key + "|" + string.Join(",", kv.Value));
            foreach (var kv in _baseVibrance) lines.Add("vib|" + kv.Key + "|" + kv.Value);
            File.WriteAllLines(_stateFile, lines);
        }

        void LoadState()
        {
            foreach (string line in File.ReadAllLines(_stateFile))
            {
                string[] p = line.Split('|');
                if (p.Length != 3) continue;
                int v;
                if (p[0] == "vib" && int.TryParse(p[2], out v)) _baseVibrance[p[1]] = v;
                if (p[0] == "ramp")
                {
                    string[] n = p[2].Split(',');
                    var r = new ushort[768];
                    bool ok = n.Length == 768;
                    for (int i = 0; ok && i < 768; i++) ok = ushort.TryParse(n[i], out r[i]);
                    if (ok) _baseRamps[p[1]] = r;
                }
            }
        }

        [DllImport("gdi32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateDC(string driver, string device, string output, IntPtr mode);
        [DllImport("gdi32.dll")] static extern bool DeleteDC(IntPtr dc);
        [DllImport("gdi32.dll")] static extern bool GetDeviceGammaRamp(IntPtr dc, [Out] ushort[] ramp);
        [DllImport("gdi32.dll")] static extern bool SetDeviceGammaRamp(IntPtr dc, [In] ushort[] ramp);
        [DllImport("Magnification.dll")] static extern bool MagInitialize();
        [DllImport("Magnification.dll")] static extern bool MagUninitialize();
        [DllImport("Magnification.dll")] static extern bool MagSetFullscreenColorEffect([In] float[] effect);
        [DllImport("Magnification.dll")] static extern bool MagGetFullscreenColorEffect([Out] float[] effect);
    }

    /// <summary>Minimal NVAPI binding: digital vibrance only.</summary>
    static class NvApi
    {
        public struct Display { public IntPtr Handle; public string Name; }

        [StructLayout(LayoutKind.Sequential)]
        struct DvcInfoEx { public uint Version; public int Current, Min, Max, Default; }

        [DllImport("nvapi64.dll", EntryPoint = "nvapi_QueryInterface", CallingConvention = CallingConvention.Cdecl)]
        static extern IntPtr QueryInterface(uint id);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int InitFn();
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int EnumFn(int index, out IntPtr handle);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int NameFn(IntPtr handle, [Out] byte[] name);
        [UnmanagedFunctionPointer(CallingConvention.Cdecl)] delegate int DvcFn(IntPtr handle, uint output, ref DvcInfoEx info);

        static readonly bool Ready;
        static readonly EnumFn Enum;
        static readonly NameFn GetName;
        static readonly DvcFn GetDvc, SetDvc;

        static NvApi()
        {
            try
            {
                var init = Load<InitFn>(0x0150E828);
                Enum = Load<EnumFn>(0x9ABDD40D);
                GetName = Load<NameFn>(0x22A78B05);
                GetDvc = Load<DvcFn>(0x0E45002D);
                SetDvc = Load<DvcFn>(0x4A82C2B1);
                Ready = init != null && Enum != null && GetName != null && GetDvc != null && SetDvc != null && init() == 0;
            }
            catch (DllNotFoundException) { }
            catch (EntryPointNotFoundException) { }
            catch (BadImageFormatException) { }
        }

        static T Load<T>(uint id) where T : class
        {
            IntPtr p = QueryInterface(id);
            return p == IntPtr.Zero ? null : Marshal.GetDelegateForFunctionPointer(p, typeof(T)) as T;
        }

        static DvcInfoEx NewInfo()
        { return new DvcInfoEx { Version = (uint)Marshal.SizeOf(typeof(DvcInfoEx)) | (1u << 16) }; }

        public static List<Display> Displays()
        {
            var list = new List<Display>();
            if (!Ready) return list;
            IntPtr h;
            for (int i = 0; i < 16 && Enum(i, out h) == 0; i++)
            {
                var name = new byte[64];
                if (GetName(h, name) != 0) continue;
                var info = NewInfo();
                if (GetDvc(h, 0, ref info) != 0) continue;
                list.Add(new Display { Handle = h, Name = Encoding.ASCII.GetString(name).TrimEnd('\0') });
            }
            return list;
        }

        /// <summary>0..100 where 50 is the driver default, or -1.</summary>
        public static int GetVibrance(Display d)
        {
            var info = NewInfo();
            return GetDvc(d.Handle, 0, ref info) == 0 ? info.Current : -1;
        }

        public static bool SetVibrance(Display d, int level)
        {
            var info = NewInfo();
            if (GetDvc(d.Handle, 0, ref info) != 0) return false;
            if (info.Current == level) return true;
            info.Current = Math.Max(info.Min, Math.Min(info.Max, level));
            return SetDvc(d.Handle, 0, ref info) == 0;
        }
    }
}
