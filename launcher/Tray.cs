// OptiEleven-Tray.exe - the icon next to the clock and its small window. It comes with the panel until the user removes it, and
// it starts with Windows only if the user asks for that.
// It has no administrator rights and changes nothing by itself. Boost opens OptiEleven.exe -QuickBoost, for which Windows asks
// permission; that process does the work with the same code as the panel and leaves the result in the folder that only
// administrators can write.
//   (no arguments)  the icon. It is only this: a menu and an icon, so it stays small while nothing is open
//   -window         the Boost window, in a process of its own that ends when it is closed
// An update of OptiEleven asks both to close (the "trayquit" event) before it swaps the folder; the panel starts the icon again.
// Built by build/Build.ps1 together with the $GpSource block of OptiEleven.ps1 (GP.Link).
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.Globalization;
using System.IO;
using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;
[assembly: System.Reflection.AssemblyTitle("OptiEleven Boost")]
[assembly: System.Reflection.AssemblyProduct("OptiEleven")]
[assembly: System.Reflection.AssemblyDescription("The OptiEleven icon next to the clock")]

public static class Tray {
    public static string App = Path.GetFullPath(AppDomain.CurrentDomain.BaseDirectory).TrimEnd('\\');
    public static string Data = Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA") ?? "", "OptiEleven");
    static string Common = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);
    public static string Secure = Path.Combine(Common, "OptiEleven.secure");
    public const string Title = "OptiEleven Boost";

    // the same names as Get-OEMutexName in Update.ps1: one set per app folder
    public static string ObjectName(string dir, string kind) {
        using (var sha = SHA256.Create()) {
            var h = sha.ComputeHash(Encoding.Unicode.GetBytes(Path.GetFullPath(dir).TrimEnd('\\').ToUpperInvariant()));
            var s = new StringBuilder("Local\\OptiEleven-" + kind + "-");
            for (int i = 0; i < 8; i++) s.Append(h[i].ToString("x2"));
            return s.ToString();
        }
    }

    // ---------- language and theme: the ones chosen in the panel, or those of Windows
    static string pref(string name) {
        foreach (var dir in new[] { Path.Combine(Common, "OptiEleven"), Path.Combine(Data, "data") }) {
            try { var f = Path.Combine(dir, name); if (File.Exists(f)) return File.ReadAllText(f).Trim(); } catch { }
        }
        return "";
    }
    static string words;
    public static string T(string es) {
        if (words == null) {
            var lang = pref("lang.txt"); if (lang.Length < 2) lang = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName;
            words = "";
            if (!lang.StartsWith("es")) try { words = File.ReadAllText(Path.Combine(App, "lang\\en.json"), Encoding.UTF8); } catch { }
        }
        return Translate(words, es);
    }
    // one text of en.json, without loading a JSON library for it
    public static string Translate(string json, string es) {
        if (json == "") return es;
        var m = Regex.Match(json, "^\\s*\"" + Regex.Escape(es.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\n", "\\n")) + "\": \"((?:[^\"\\\\]|\\\\.)*)\"", RegexOptions.Multiline);
        return m.Success ? m.Groups[1].Value.Replace("\\n", "\n").Replace("\\\"", "\"").Replace("\\\\", "\\") : es;
    }
    public static bool Dark() {
        var t = pref("theme.txt");
        if (t.StartsWith("Dark")) return true;
        if (t.StartsWith("Light")) return false;
        try { return (int)Microsoft.Win32.Registry.GetValue("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme", 1) == 0; } catch { return false; }
    }

    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string cls, string title);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);

    [STAThread]
    static int Main(string[] args) {
        bool window = args.Length > 0 && args[0] == "-window", first;
        Directory.SetCurrentDirectory(Environment.GetFolderPath(Environment.SpecialFolder.Windows));   // not the app's folder, which updates rename
        using (var one = new Mutex(false, ObjectName(App, window ? "traywin" : "tray"), out first))
        using (var quit = new EventWaitHandle(false, EventResetMode.ManualReset, ObjectName(App, "trayquit"))) {
            if (!first) {
                if (window) { var h = FindWindow(null, Title); if (h != IntPtr.Zero) SetForegroundWindow(h); }
                return 0;
            }
            if (quit.WaitOne(0)) return 0;   // an update is closing it right now
            if (window) RunWindow(quit); else RunIcon(quit);
            GC.KeepAlive(one);
        }
        return 0;
    }

    // ---------- the icon
    public static string StartupLink(string dir) { return Path.Combine(dir, "OptiEleven Boost.lnk"); }
    public static void SetStartup(string dir, bool on) {
        var f = StartupLink(dir);
        if (on) GP.Link.Save(f, Path.Combine(App, "OptiEleven-Tray.exe"), "OptiEleven Boost", null); else if (File.Exists(f)) File.Delete(f);
    }
    public static void Open(string exe, string args) {
        try { Process.Start(new ProcessStartInfo(Path.Combine(App, exe), args) { UseShellExecute = true, WorkingDirectory = Environment.SystemDirectory }); }
        catch (Win32Exception) { }   // the user said no to the administrator prompt
    }
    [MethodImpl(MethodImplOptions.NoInlining)]
    static void RunIcon(EventWaitHandle quit) {
        Application.EnableVisualStyles();
        string note = Path.Combine(Data, "tray.txt"), off = Path.Combine(Data, "trayoff.txt");   // off: the panel does not start the icon again
        bool first = !File.Exists(note);
        try { Directory.CreateDirectory(Data); File.WriteAllText(note, App); File.Delete(off); } catch { }
        var startup = Environment.GetFolderPath(Environment.SpecialFolder.Startup);
        using (var ni = new NotifyIcon()) {
            var menu = new ContextMenu();
            var boost = new MenuItem(T("Boost rápido"), delegate { Open("OptiEleven-Tray.exe", "-window"); }) { DefaultItem = true };
            var auto = new MenuItem(T("Abrir al iniciar Windows"));
            auto.Click += delegate {
                try { SetStartup(startup, !File.Exists(StartupLink(startup))); }
                catch (Exception e) { MessageBox.Show(T("No se pudo cambiar el inicio con Windows.") + "\n\n" + e.Message, Title, MessageBoxButtons.OK, MessageBoxIcon.Warning); }
            };
            menu.Popup += delegate { auto.Checked = File.Exists(StartupLink(startup)); };
            menu.MenuItems.AddRange(new[] { boost, new MenuItem(T("Abrir OptiEleven"), delegate { Open("OptiEleven.exe", ""); }), new MenuItem("-"), auto,
                new MenuItem(T("Quitar este icono"), delegate { try { File.WriteAllText(off, ""); File.Delete(note); SetStartup(startup, false); } catch { } Application.Exit(); }) });
            try { ni.Icon = new Icon(Path.Combine(App, "assets\\optieleven.ico"), SystemInformation.SmallIconSize); } catch { ni.Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); }
            ni.Text = "OptiEleven - " + T("Boost rápido"); ni.ContextMenu = menu;
            ni.MouseClick += delegate(object s, MouseEventArgs e) { if (e.Button == MouseButtons.Left) Open("OptiEleven-Tray.exe", "-window"); };
            ni.Visible = true;
            if (first) ni.ShowBalloonTip(10000, "OptiEleven", T("Haz clic en este icono para el Boost rápido. Si no lo ves, está dentro de la flecha junto al reloj: arrástralo fuera."), ToolTipIcon.None);
            var ui = SynchronizationContext.Current ?? new WindowsFormsSynchronizationContext();
            ThreadPool.RegisterWaitForSingleObject(quit, delegate { ui.Post(delegate { Application.Exit(); }, null); }, null, -1, true);
            Application.Run();
            ni.Visible = false;
        }
    }

    // ---------- the window
    [MethodImpl(MethodImplOptions.NoInlining)]
    static void RunWindow(EventWaitHandle quit) { new BoostWindow().Run(quit); }

    public class BoostApp { public string Name; public string[] Proc; public bool On; public string Desc; public double Memory; }
    // the table of the booster (tools\booster\engine.ps1), so there is only one list of what can be closed
    public static List<BoostApp> ReadApps(string engine) {
        var r = new List<BoostApp>();
        foreach (Match m in Regex.Matches(engine, @"@\{ Icon = '[^']*'; Name = '([^']+)';\s+Proc = @\(([^)]*)\);\s+On = \$(true|false);\s+Desc = '([^']*)'")) {
            var p = new List<string>(); foreach (Match q in Regex.Matches(m.Groups[2].Value, "'([^']+)'")) p.Add(q.Groups[1].Value);
            r.Add(new BoostApp { Name = m.Groups[1].Value, Proc = p.ToArray(), On = m.Groups[3].Value == "true", Desc = m.Groups[4].Value });
        }
        return r;
    }
    // what the user marked before, here or in the panel: Get-BoostChoice and Save-BoostChoice of tools\booster\tool.ps1 use the same lines
    static string ChoiceFile { get { return Path.Combine(Data, "boost.txt"); } }
    public static Dictionary<string, bool> ReadChoice() {
        var r = new Dictionary<string, bool>(StringComparer.OrdinalIgnoreCase);
        try { foreach (var l in File.ReadAllLines(ChoiceFile)) { var m = Regex.Match(l, @"\A([^=]+)=([01])\z"); if (m.Success) r[m.Groups[1].Value] = m.Groups[2].Value == "1"; } } catch { }
        return r;
    }
    public static void SaveChoice(string name, bool on) {
        var c = ReadChoice(); c[name] = on; var l = new List<string>(); foreach (var k in c) l.Add(k.Key + "=" + (k.Value ? "1" : "0"));
        l.Sort(StringComparer.Ordinal);
        try { Directory.CreateDirectory(Data); File.WriteAllLines(ChoiceFile, l.ToArray()); } catch { }
    }
    public static string Size(double b) {
        if (b >= 1 << 30) return (b / (1 << 30)).ToString("N1") + " GB";
        if (b >= 1 << 20) return (b / (1 << 20)).ToString("N0") + " MB";
        return b > 0 ? (b / 1024).ToString("N0") + " KB" : "0 MB";
    }
    [StructLayout(LayoutKind.Sequential)] public struct MemStatus { public uint Length, Load; public ulong Total, Free, F1, F2, F3, F4, F5; }
    [DllImport("kernel32.dll")] public static extern bool GlobalMemoryStatusEx(ref MemStatus m);
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern int SetCurrentProcessExplicitAppUserModelID(string id);
}
