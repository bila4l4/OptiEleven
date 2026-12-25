// OptiEleven-Tray.exe - the icon next to the clock and its small window. It always comes with the panel and stays when its window closes, and
// it starts with Windows unless the user turns that off in its menu. "Exit OptiEleven" closes it all: the icon, its window and the panel.
// It has no administrator rights and changes nothing by itself, unless the user turns on freeing the memory when it runs low. Boost opens OptiEleven.exe -QuickBoost as administrator (Admin.cs: the
// installed copy without asking); that process does the work with the same code as the panel and leaves the result in the folder that
// only administrators can write.
//   (no arguments)  the icon. It is only this: a menu and an icon, so it stays small while nothing is open
//   -ready          the window (TrayWindow.cs, TrayCore.cs), hidden until the "trayshow" event, in a process of its own that ends a while
//                   after it was last seen. The icon starts it when the mouse gets near, so a click finds it ready
//   -window         the same, shown at once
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
    public static string Secure = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData), "OptiEleven.secure");
    public const string Title = "OptiEleven Boost";

    public static string ObjectName(string dir, string kind) { return OptiEleven.Panel.ObjectName(dir, kind); }
    public static string T(string es) { return Words.T(es); }

    [DllImport("user32.dll")] static extern bool AllowSetForegroundWindow(int pid);
    [DllImport("shell32.dll")] static extern int SHQueryUserNotificationState(out int state);

    [STAThread]
    static int Main(string[] args) {
        bool now = args.Length > 0 && args[0] == "-window", window = now || args.Length > 0 && args[0] == "-ready", first;
        Directory.SetCurrentDirectory(Environment.GetFolderPath(Environment.SpecialFolder.Windows));   // not the app's folder, which updates rename
        using (var one = new Mutex(false, ObjectName(App, window ? "traywin" : "tray"), out first))
        using (var quit = new EventWaitHandle(false, EventResetMode.ManualReset, ObjectName(App, "trayquit")))
        using (var show = new EventWaitHandle(false, EventResetMode.AutoReset, ObjectName(App, "trayshow"))) {
            if (!first) { if (now) { AllowSetForegroundWindow(-1); show.Set(); } return 0; }
            if (quit.WaitOne(0)) return 0;   // an update is closing it right now
            if (window) RunWindow(quit, show, now); else RunIcon(quit, show);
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
        try { Process.Start(new ProcessStartInfo(Path.Combine(App, exe), args) { UseShellExecute = true, WorkingDirectory = Environment.SystemDirectory }); } catch (Win32Exception) { }
    }
    // the panel, as administrator. On another thread: if Windows asks, this only comes back with the answer
    public static void OpenPanel(string page) {
        ThreadPool.QueueUserWorkItem(delegate {
            var args = new[] { "-Page", page };
            try { if (!OptiEleven.Panel.Show(page, true) && Admin.RunTask(args) == null) Admin.Ask(args); } catch (Win32Exception) { }   // the user said no
        });
    }
    // Everything: the panel first, which may have to say something before (a change halfway, a Boost to restore). If the user leaves it open, the icon stays too
    static void Leave(EventWaitHandle quit) {
        ThreadPool.QueueUserWorkItem(delegate {
            foreach (var admin in new[] { true, false }) {
                OptiEleven.Panel.Show(OptiEleven.Panel.Exit, admin);
                for (int i = 0; i < 1200 && OptiEleven.Panel.IsOpen(admin); i++) Thread.Sleep(100);
                if (OptiEleven.Panel.IsOpen(admin)) return;
            }
            quit.Set();   // the icon and its window
        });
    }
    static DateTime started;
    static void Ready() {
        Mutex m; if ((DateTime.UtcNow - started).TotalSeconds < 5) return;
        try { if (Mutex.TryOpenExisting(ObjectName(App, "traywin"), out m)) { m.Dispose(); return; } } catch (UnauthorizedAccessException) { return; }
        started = DateTime.UtcNow; Open("OptiEleven-Tray.exe", "-ready");
    }
    // the event waits for the window if it is still opening
    static void ShowWindow(EventWaitHandle show) { AllowSetForegroundWindow(-1); show.Set(); Ready(); }

    // ---------- freeing the memory by itself: off until the user turns it on in the window. Only the memory: no app is closed and no file goes
    static string AutoFile { get { return Path.Combine(Data, "auto.txt"); } }
    public static bool Auto {
        get { return File.Exists(AutoFile); }
        set { if (value) { Directory.CreateDirectory(Data); File.WriteAllText(AutoFile, ""); } else File.Delete(AutoFile); }
    }
    // ---------- the keys that open the window: off until the user turns them on
    static string KeysFile { get { return Path.Combine(Data, "keys.txt"); } }
    public static bool Keys {
        get { return File.Exists(KeysFile); }
        set { if (value) { Directory.CreateDirectory(Data); File.WriteAllText(KeysFile, ""); } else File.Delete(KeysFile); }
    }
    class HotKey : NativeWindow {
        [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint key);
        [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h, int id);
        readonly Action pressed;
        public HotKey(Action pressed) { this.pressed = pressed; CreateHandle(new CreateParams()); }
        public void Set(bool on) { UnregisterHotKey(Handle, 1); if (on) RegisterHotKey(Handle, 1, 0x4003, 0x42); }   // Ctrl + Alt, no repeats; B
        protected override void WndProc(ref Message m) { if (m.Msg == 0x312) pressed(); base.WndProc(ref m); }
    }

    // low twice in a row (a minute apart), half an hour after the last time, and never over a game, a video or a presentation in full screen
    public static bool Due(double used, bool before, double minutes, int state) { return used >= 0.85 && before && minutes >= 30 && state != 2 && state != 3 && state != 4; }
    static bool low; static DateTime freed = DateTime.MinValue;
    static void Watch() {
        if (!Auto) { low = false; return; }
        var m = new MemStatus(); m.Length = (uint)Marshal.SizeOf(m); if (!GlobalMemoryStatusEx(ref m)) return;
        int state; if (SHQueryUserNotificationState(out state) != 0) state = 0;
        double used = 1 - (double)m.Free / m.Total; bool due = Due(used, low, (DateTime.UtcNow - freed).TotalMinutes, state); low = used >= 0.85;
        if (due) { freed = DateTime.UtcNow; Admin.RunTask(new[] { "-QuickBoost", "memory", "-BoostToken", Guid.NewGuid().ToString("N") }); }
    }

    // the menu of the icon in the dark theme of Windows. These two have no name and no documentation; without them it is white, as before
    [DllImport("uxtheme.dll", EntryPoint = "#135")] static extern int SetPreferredAppMode(int mode);
    [DllImport("uxtheme.dll", EntryPoint = "#136")] static extern void FlushMenuThemes();
    static void DarkMenu() { try { SetPreferredAppMode(Words.Dark() ? 2 : 3); FlushMenuThemes(); } catch { } }

    [MethodImpl(MethodImplOptions.NoInlining)]
    static void RunIcon(EventWaitHandle quit, EventWaitHandle show) {
        Application.EnableVisualStyles();
        string note = Path.Combine(Data, "tray.txt");
        bool first = !File.Exists(note);
        try { Directory.CreateDirectory(Data); File.WriteAllText(note, App); File.Delete(Path.Combine(Data, "trayoff.txt")); } catch { }   // versions before 2.8 could hide the icon
        var startup = Environment.GetFolderPath(Environment.SpecialFolder.Startup);
        // the installed copy starts with Windows from its first time on; turned off once, it stays off
        string told = Path.Combine(Data, "startup.txt"); bool starts = false;
        if (Admin.Installed && !File.Exists(told)) try { File.WriteAllText(told, ""); starts = !File.Exists(StartupLink(startup)); if (starts) SetStartup(startup, true); } catch { starts = false; }
        using (var ni = new NotifyIcon()) {
            var menu = new ContextMenu { RightToLeft = Words.Rtl ? RightToLeft.Yes : RightToLeft.No };
            var boost = new MenuItem(T("Liberar memoria y más"), delegate { ShowWindow(show); }) { DefaultItem = true };
            var auto = new MenuItem(T("Abrir al iniciar Windows"));
            auto.Click += delegate {
                try { SetStartup(startup, !File.Exists(StartupLink(startup))); }
                catch (Exception e) { MessageBox.Show(T("No se pudo cambiar el inicio con Windows.") + "\n\n" + e.Message, Title, MessageBoxButtons.OK, MessageBoxIcon.Warning); }
            };
            DarkMenu(); ni.MouseDown += delegate { DarkMenu(); };
            menu.Popup += delegate { auto.Checked = File.Exists(StartupLink(startup)); };
            menu.MenuItems.AddRange(new[] { boost, new MenuItem(T("Abrir OptiEleven"), delegate { OpenPanel("home"); }), new MenuItem("-"), auto,
                new MenuItem("-"), new MenuItem(T("Salir de OptiEleven"), delegate { Leave(quit); }) });
            try { ni.Icon = new Icon(Path.Combine(App, "assets\\optieleven.ico"), SystemInformation.SmallIconSize); } catch { ni.Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); }
            ni.Text = "OptiEleven"; ni.ContextMenu = menu;
            ni.MouseMove += delegate { Ready(); };
            ni.MouseClick += delegate(object s, MouseEventArgs e) { if (e.Button == MouseButtons.Left) ShowWindow(show); };
            ni.Visible = true;
            if (first || starts) ni.ShowBalloonTip(10000, "OptiEleven", (first ? T("Haz clic en este icono para liberar memoria. Si no lo ves, está dentro de la flecha junto al reloj: arrástralo fuera.") : "")
                + (starts ? (first ? " " : "") + T("Se abre con Windows: puedes quitarlo con el botón derecho.") : ""), ToolTipIcon.None);
            var watch = new System.Windows.Forms.Timer { Interval = 60000 }; watch.Tick += delegate { ThreadPool.QueueUserWorkItem(delegate { Watch(); }); }; watch.Start();
            var ui = SynchronizationContext.Current ?? new WindowsFormsSynchronizationContext();
            ThreadPool.RegisterWaitForSingleObject(quit, delegate { ui.Post(delegate { Application.Exit(); }, null); }, null, -1, true);
            // the window is another process: the file tells
            var keys = new HotKey(delegate { ShowWindow(show); }); keys.Set(Keys); FileSystemWatcher see = null;
            try {
                see = new FileSystemWatcher(Data, "keys.txt"); FileSystemEventHandler change = delegate { ui.Post(delegate { keys.Set(Keys); }, null); };
                see.Created += change; see.Deleted += change; see.EnableRaisingEvents = true;
            }
            catch { }
            Application.Run();
            ni.Visible = false; if (see != null) see.Dispose(); keys.Set(false);
        }
    }

    // ---------- the window
    [MethodImpl(MethodImplOptions.NoInlining)]
    static void RunWindow(EventWaitHandle quit, EventWaitHandle show, bool now) { OptiEleven.Panel.ModernWpf(); new BoostWindow().Run(quit, show, now); }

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
        string u = Words.Code == "fr" ? "o" : "B";
        if (b >= 1 << 30) return (b / (1 << 30)).ToString("N1") + " G" + u;
        if (b >= 1 << 20) return (b / (1 << 20)).ToString("N0") + " M" + u;
        return b > 0 ? (b / 1024).ToString("N0") + " K" + u : "0 M" + u;
    }
    [StructLayout(LayoutKind.Sequential)] public struct MemStatus { public uint Length, Load; public ulong Total, Free, F1, F2, F3, F4, F5; }
    [DllImport("kernel32.dll")] public static extern bool GlobalMemoryStatusEx(ref MemStatus m);
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] public static extern int SetCurrentProcessExplicitAppUserModelID(string id);
}
