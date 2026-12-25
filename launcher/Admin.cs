// How OptiEleven.exe and OptiEleven-Tray.exe open the panel as administrator. The copy installed in Program Files has a task in Task Scheduler
// (OptiEleven\Admin.ps1 makes it with the first permission of the user), and Windows starts it without asking. Any other copy asks.
// The task starts OptiEleven-Admin.exe (admin.c), which opens OptiEleven.exe without the environment variables of the user.
using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Security.Principal;
using System.Text;
using System.Text.RegularExpressions;

static class Admin {
    public static readonly string App = Path.GetFullPath(AppDomain.CurrentDomain.BaseDirectory).TrimEnd('\\');
    // the copy of Program Files, the only one that opens without asking
    public static readonly bool Installed = App.Equals(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "OptiEleven\\app"), StringComparison.OrdinalIgnoreCase);
    [DllImport("user32.dll")] static extern bool AllowSetForegroundWindow(int pid);

    public static bool Is() { using (var me = WindowsIdentity.GetCurrent()) return new WindowsPrincipal(me).IsInRole(WindowsBuiltInRole.Administrator); }

    // All that the task lets through: a page of the panel, or what the window of the icon does (OptiEleven\Quick.ps1), with the names of apps and
    // the ids of what to clean (each engine looks them up in its own list).
    // Any program of the user can start the task, so nothing here may choose a file, a command or a setting.
    public static bool Allowed(string[] a) {
        if (a.Length % 2 != 0) return false;
        for (int i = 0; i < a.Length; i += 2) {
            string rule = a[i] == "-Page" ? "[A-Za-z0-9_-]{1,40}" : a[i] == "-QuickBoost" ? "run|undo|memory|game|sizes|clean|check|fps" : a[i] == "-BoostToken" ? "[0-9a-f]{32}" : a[i] == "-CleanIds" ? "[a-z,-]{1,200}" : a[i] == "-CloseApps" ? "[^\"\\\\/:*?<>|\\r\\n]{1,1000}" : null;
            if (rule == null || !Regex.IsMatch(a[i + 1], "\\A(?:" + rule + ")\\z")) return false;
        }
        return true;
    }
    // what the icon does by itself from time to time: nobody has clicked, so Windows must not ask for it
    public static bool Unasked(string[] a) { return a.Length > 1 && a[0] == "-QuickBoost" && a[1] == "memory"; }
    public static string Line(string[] a) {
        var s = new StringBuilder();
        foreach (var x in a) s.Append(s.Length > 0 ? " " : "").Append(x.Length > 0 && x.IndexOfAny(new[] { ' ', '\t', '"' }) < 0 ? x : "\"" + Regex.Replace(Regex.Replace(x, "(\\\\*)\"", "$1$1\\\""), "(\\\\+)\\z", "$1$1") + "\"");
        return s.ToString();
    }

    static object Get(object o, string name, BindingFlags how, params object[] a) { return o.GetType().InvokeMember(name, how, null, o, a); }
    // the task of this user, or null. Also null if it does not start OptiEleven-Admin.exe (those of 2.7 and 2.8): Windows asks, and the panel puts
    // the right one as administrator (OptiEleven\Admin.ps1)
    static object Task() {
        if (!Installed) return null;
        try {
            object s = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service"));
            Get(s, "Connect", BindingFlags.InvokeMethod);
            object f = Get(s, "GetFolder", BindingFlags.InvokeMethod, "\\OptiEleven");
            object t = Get(f, "GetTask", BindingFlags.InvokeMethod, "Panel " + WindowsIdentity.GetCurrent().User.Value);
            string exe = Path.Combine(App, "OptiEleven-Admin.exe");
            return File.Exists(exe) && exe.Equals(Starts(t), StringComparison.OrdinalIgnoreCase) ? t : null;
        }
        catch { return null; }
    }
    // the program that a task starts, or null if it does anything else
    public static string Starts(object task) {
        object a = Get(Get(task, "Definition", BindingFlags.GetProperty), "Actions", BindingFlags.GetProperty);
        if (Convert.ToInt32(Get(a, "Count", BindingFlags.GetProperty)) != 1) return null;
        object x = Get(a, "Item", BindingFlags.GetProperty, 1);
        return Convert.ToInt32(Get(x, "Type", BindingFlags.GetProperty)) == 0 ? (string)Get(x, "Path", BindingFlags.GetProperty) : null;
    }
    public static bool HasTask() { return Task() != null; }
    // starts it; null if this copy has none (or it was turned off), and then Windows has to ask
    public static object RunTask(string[] args) {
        object t = Allowed(args) ? Task() : null; if (t == null) return null;
        try {
            AllowSetForegroundWindow(-1);   // Windows would leave the new window behind the others: a task starts it, not the click
            return Get(t, "Run", BindingFlags.InvokeMethod, args.Length == 0 ? "-Page home" : Line(args));
        }
        catch { return null; }
    }
    // has what RunTask started ended?
    public static bool Ended(object running) {
        try { Get(running, "Refresh", BindingFlags.InvokeMethod); int s = Convert.ToInt32(Get(running, "State", BindingFlags.GetProperty)); return s != 2 && s != 4; } catch { return true; }
    }
    static string Under(string value, string root, string other) {
        try { var f = Path.GetFullPath(value).TrimEnd('\\'); if (f.StartsWith(root + "\\", StringComparison.OrdinalIgnoreCase)) return f; } catch { }
        return other;
    }
    // Any program of the user can change their environment variables (HKCU\Environment), and with them what "winget" is or where the temporary
    // files go. As administrator nothing may depend on that: the ones of Windows are worked out again, the folders of the user have to be in
    // their profile, PATH is the one of the computer, and the rest go.
    public static void CleanEnvironment() {
        Func<Environment.SpecialFolder, string> dir = Environment.GetFolderPath;
        string win = dir(Environment.SpecialFolder.Windows), me = dir(Environment.SpecialFolder.UserProfile), drive = win.Substring(0, 2), pf = dir(Environment.SpecialFolder.ProgramFiles), data = dir(Environment.SpecialFolder.CommonApplicationData);
        string local = Under(Environment.GetEnvironmentVariable("LOCALAPPDATA"), me, me + "\\AppData\\Local"), temp = Under(Environment.GetEnvironmentVariable("TEMP"), me, local + "\\Temp");
        var v = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase) {
            { "SystemRoot", win }, { "windir", win }, { "SystemDrive", drive }, { "ComSpec", win + "\\System32\\cmd.exe" }, { "ProgramData", data }, { "ALLUSERSPROFILE", data },
            { "ProgramFiles", pf }, { "ProgramW6432", pf }, { "ProgramFiles(x86)", dir(Environment.SpecialFolder.ProgramFilesX86) },
            { "CommonProgramFiles", dir(Environment.SpecialFolder.CommonProgramFiles) }, { "CommonProgramW6432", dir(Environment.SpecialFolder.CommonProgramFiles) }, { "CommonProgramFiles(x86)", dir(Environment.SpecialFolder.CommonProgramFilesX86) },
            { "PUBLIC", Path.GetDirectoryName(dir(Environment.SpecialFolder.CommonDocuments)) }, { "USERPROFILE", me }, { "HOMEDRIVE", me.Substring(0, 2) }, { "HOMEPATH", me.Substring(2) },
            { "LOCALAPPDATA", local }, { "APPDATA", Under(Environment.GetEnvironmentVariable("APPDATA"), me, me + "\\AppData\\Roaming") }, { "TEMP", temp }, { "TMP", temp } };
        v["COR_ENABLE_PROFILING"] = "0";   // for the PowerShell and the other .NET programs opened from here: without it they look in HKCU too (admin.c)
        v["PSModulePath"] = Modules(win, pf, Environment.GetEnvironmentVariable("PSModulePath", EnvironmentVariableTarget.Machine));
        foreach (var n in new[] { "USERNAME", "USERDOMAIN", "USERDOMAIN_ROAMINGPROFILE", "COMPUTERNAME", "LOGONSERVER", "SESSIONNAME" }) v[n] = Environment.GetEnvironmentVariable(n);
        if (Directory.Exists(drive + "\\Program Files (Arm)")) { v["ProgramFiles(Arm)"] = drive + "\\Program Files (Arm)"; v["CommonProgramFiles(Arm)"] = drive + "\\Program Files (Arm)\\Common Files"; }
        foreach (string n in new ArrayList(Environment.GetEnvironmentVariables().Keys)) if (!v.ContainsKey(n)) Environment.SetEnvironmentVariable(n, null);
        foreach (var x in v) Environment.SetEnvironmentVariable(x.Key, x.Value);
        // after the lines above, because these are written with %SystemRoot%
        foreach (DictionaryEntry x in Environment.GetEnvironmentVariables(EnvironmentVariableTarget.Machine)) if (!v.ContainsKey("" + x.Key)) Environment.SetEnvironmentVariable("" + x.Key, "" + x.Value);
        Environment.SetEnvironmentVariable("PATH", (Environment.GetEnvironmentVariable("PATH") ?? win + "\\System32;" + win) + Winget(pf));
    }
    // Where PowerShell finds its modules: only folders of administrators. When this is exactly the value of the computer, Windows PowerShell 5.1 puts
    // the Documents of the user in front, so then the two go the other way round. The consoles opened from here get it too
    public static string Modules(string win, string pf, string computer) {
        string a = win + "\\System32\\WindowsPowerShell\\v1.0\\Modules", b = pf + "\\WindowsPowerShell\\Modules";
        return (a + ";" + b).Equals(computer, StringComparison.OrdinalIgnoreCase) ? b + ";" + a : a + ";" + b;
    }
    // winget is only in the PATH of the user, through a link in a folder of theirs: here it is the program that link opens
    static string Winget(string pf) {
        string best = ""; Version top = null, n;
        try {
            foreach (var d in Directory.GetDirectories(Path.Combine(pf, "WindowsApps"), "Microsoft.DesktopAppInstaller_*__8wekyb3d8bbwe")) {
                var part = Path.GetFileName(d).Split('_');
                if (File.Exists(Path.Combine(d, "winget.exe")) && Version.TryParse(part[1], out n) && (top == null || n > top)) { top = n; best = ";" + d; }
            }
        }
        catch { }
        return best;
    }
    // with the question of Windows. Throws Win32Exception (1223) if the user says no
    public static Process Ask(string[] args) {
        var i = new ProcessStartInfo(Path.Combine(App, "OptiEleven.exe"), ("-Asked " + Line(args)).Trim()) { UseShellExecute = true, WorkingDirectory = Environment.SystemDirectory };
        if (!Is()) i.Verb = "runas";
        return Process.Start(i);
    }
}
