using System;
using System.Diagnostics;
using System.Net;
using System.Reflection;
using System.Threading;

namespace KL0XColor
{
    /// <summary>Finds the latest GitHub release and runs the installer. Callbacks arrive on a worker thread.</summary>
    static class Updater
    {
        const string Repo = "kl0xzewiakk/KL0XColor";

        public static Version Current
        {
            get { Version v = Assembly.GetExecutingAssembly().GetName().Version; return new Version(v.Major, v.Minor, v.Build); }
        }

        /// <summary>Reports (version, null) or (null, error).</summary>
        public static void Check(Action<Version, string> done)
        {
            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    // /releases/latest redirects to /releases/tag/vX.Y.Z, which needs no API quota.
                    var request = (HttpWebRequest)WebRequest.Create("https://github.com/" + Repo + "/releases/latest");
                    request.Method = "HEAD";
                    request.UserAgent = "KL0XColor";
                    request.Timeout = 15000;
                    using (WebResponse response = request.GetResponse())
                    {
                        string path = response.ResponseUri.AbsolutePath;
                        Version latest;
                        if (Version.TryParse(path.Substring(path.LastIndexOf('/') + 1).TrimStart('v'), out latest)) done(latest, null);
                        else done(null, "brak wydania na GitHubie");
                    }
                }
                catch (WebException ex) { done(null, ex.Message); }
            });
        }

        /// <summary>The installer closes this app and opens the new one, so only failures are reported.</summary>
        public static void Install(Action<string> failed)
        {
            ThreadPool.QueueUserWorkItem(delegate
            {
                try
                {
                    var info = new ProcessStartInfo("powershell.exe", "-NoProfile -ExecutionPolicy Bypass -Command \"irm https://raw.githubusercontent.com/" + Repo + "/main/install.ps1 | iex\"")
                    { UseShellExecute = false, CreateNoWindow = true };
                    using (Process p = Process.Start(info))
                    {
                        p.WaitForExit();
                        failed(p.ExitCode == 0 ? "program nie uruchomił się ponownie" : "sprawdź internet i spróbuj jeszcze raz");
                    }
                }
                catch (System.ComponentModel.Win32Exception ex) { failed(ex.Message); }
            });
        }
    }
}
