// The texts of the exe files: Spanish in the code, and the other languages in lang\<code>.json, the same files as the panel.
using System;
using System.Globalization;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;

static class Words {
    // where a language comes from: the folder of the app, or the zip inside OptiEleven-Setup.exe
    public static Func<string, string> Load = delegate(string code) { return File.ReadAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "lang\\" + code + ".json"), Encoding.UTF8); };
    // where the panel keeps what the user chose (lang.txt, theme.txt): with administrator rights, and without them
    public static string[] Dirs = { Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData), "OptiEleven"), Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA") ?? "", "OptiEleven\\data") };
    // the one written last, as Read-Pref in OptiEleven.ps1
    public static string Pref(string name) {
        string best = null;
        foreach (var dir in Dirs) { var f = Path.Combine(dir, name); if (File.Exists(f) && (best == null || File.GetLastWriteTimeUtc(f) > File.GetLastWriteTimeUtc(best))) best = f; }
        try { return best == null ? "" : File.ReadAllText(best).Trim(); } catch { return ""; }
    }
    public static string Chosen;   // for the tests: instead of lang.txt
    static string code, json;
    // the language chosen in the panel, or the one Windows is in; English if there is no file for it
    static void Read() {
        if (json != null) return;
        var chosen = Chosen ?? Pref("lang.txt"); if (!Regex.IsMatch(chosen, "\\A[a-z]{2}\\z")) chosen = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName;
        foreach (var c in new[] { chosen, "en" }) { try { json = Load(c); code = c; return; } catch { } }
        json = ""; code = "es";
    }
    public static string Code { get { Read(); return code; } }
    public static bool Rtl { get { return Code == "ar"; } }
    public static string T(string es) { Read(); return Translate(json, es); }
    // one text of the file, without loading a JSON library for it
    public static string Translate(string json, string es) {
        if (json == "") return es;
        var m = Regex.Match(json, "^\\s*\"" + Regex.Escape(es.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\n", "\\n")) + "\": \"((?:[^\"\\\\]|\\\\.)*)\"", RegexOptions.Multiline);
        return m.Success ? m.Groups[1].Value.Replace("\\n", "\n").Replace("\\\"", "\"").Replace("\\\\", "\\") : es;
    }
    public static bool Dark() {
        var t = Pref("theme.txt");
        if (t.StartsWith("Dark")) return true;
        if (t.StartsWith("Light")) return false;
        try { return (int)Microsoft.Win32.Registry.GetValue("HKEY_CURRENT_USER\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme", 1) == 0; } catch { return false; }
    }
}
