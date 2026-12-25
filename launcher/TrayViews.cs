// The views of the window of OptiEleven-Tray.exe (TrayWindow.cs) that do things without opening the panel: clean, play, check and what opens with
// Windows. What needs administrator is asked of OptiEleven.exe (Call), with the same engines as the panel.
using System;
using System.Collections;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;

public partial class BoostWindow {
    TextBlock stage;   // where a view says what is going on
    static readonly Guid Best = new Guid("ded574b5-45a0-4f42-8737-46345c09c238");

    StackPanel Clear() { var l = Find<StackPanel>("List"); l.Children.Clear(); stage = null; return l; }
    void Note(string text) { var n = Text(text, 13, "Ink2"); n.Margin = new Thickness(12, 4, 12, 4); Find<StackPanel>("List").Children.Add(n); }
    void Wait(string text) { Clear(); Note(text); stage = (TextBlock)Find<StackPanel>("List").Children[0]; AutomationProperties.SetLiveSetting(stage, AutomationLiveSetting.Polite); }
    Button Big(string text, Action click) {
        var b = new Button { Content = text, Style = (Style)w.Resources["Go"], Margin = new Thickness(12, 12, 12, 4) }; AutomationProperties.SetName(b, text);
        b.Click += delegate { click(); }; Find<StackPanel>("List").Children.Add(b); return b;
    }
    // without the task each question would bring the one of Windows: the panel makes it the first time it opens
    bool Can(string page) {
        if (Admin.HasTask()) return true;
        Clear(); Note(T("Necesita que OptiEleven se abra sin pedir permiso: abre el panel una vez.")); Big(T("Abrir panel"), delegate { OpenPage(page); }); return false;
    }
    void Trouble(string err, string page) { var s = Failed(err); Clear(); Title(s[0], s[1]); Item("app-window", T("Abrir panel"), "", delegate { OpenPage(page); }); }
    static string Error(Dictionary<string, object> r) { return r["Error"] as string ?? ""; }
    static List<Dictionary<string, object>> Items(Dictionary<string, object> r) { return ((IEnumerable)r["Items"]).Cast<Dictionary<string, object>>().ToList(); }

    // ---------- clean
    void ListClean() {
        if (!Can("cleanup")) return;
        Wait(T("Midiendo..."));
        Call(new List<string> { "-QuickBoost", "sizes" }, delegate(Dictionary<string, object> r, string err) {
            if (view != "clean") return;
            if (r == null || Error(r) != "") Trouble(r == null ? err : Error(r), "cleanup"); else ShowSizes(r);
        });
    }
    void ShowSizes(Dictionary<string, object> r) {
        Clear(); var all = Items(r).Where(i => Convert.ToDouble(i["Bytes"]) >= 1 << 20).OrderByDescending(i => Convert.ToDouble(i["Bytes"])).ToList();
        Title(all.Count == 0 ? T("No hay nada que limpiar") : T("Marca lo que quieras borrar"), all.Count == 0 ? "" : T("No toca tus archivos. Lo que se borra no se puede recuperar."));
        if (all.Count > 0) {
            var on = new HashSet<string>(all.Where(i => (bool)i["On"]).Select(i => (string)i["Id"])); Button go = null;
            Action say = delegate {
                double n = all.Where(i => on.Contains((string)i["Id"])).Sum(i => Convert.ToDouble(i["Bytes"]));
                var t = string.Format(T("Borrar {0}"), Tray.Size(n)); go.Content = t; go.IsEnabled = on.Count > 0; AutomationProperties.SetName(go, t);
            };
            foreach (var i in all) {
                var id = (string)i["Id"]; var size = Tray.Size(Convert.ToDouble(i["Bytes"]));
                Switch((string)i["Name"], id == "recycle" ? size + ". " + i["Text"] : size, on.Contains(id), true, delegate(bool v) { if (v) on.Add(id); else on.Remove(id); say(); }).ToolTip = i["Text"];
            }
            go = Big("", delegate { Clean(on); }); say();
        }
        Item("files", T("Archivos grandes y repetidos"), T("Lo que más ocupa, también en Descargas"), delegate { OpenPage("bigfiles"); });
    }
    void Clean(HashSet<string> ids) {
        Wait(T("Limpiando..."));
        Call(new List<string> { "-QuickBoost", "clean", "-CleanIds", string.Join(",", ids) }, delegate(Dictionary<string, object> r, string err) {
            ShowFacts(); if (view != "clean") return;
            if (r == null || Error(r) != "") { Trouble(r == null ? err : Error(r), "cleanup"); return; }
            Clear(); Title(string.Format(T("{0} de basura borrados."), Tray.Size(Convert.ToDouble(r["Disk"]))), string.Format(T("Ahora hay {0} libres en el disco de Windows. Lo que estaba en uso se queda."), DiskText()));
            Item("broom", T("Volver a medir"), "", delegate { ListClean(); });
        });
    }

    // ---------- play
    static Guid Power { get { Guid g; try { GP.PowerOverlay.PowerGetEffectiveOverlayScheme(out g); } catch { g = Guid.Empty; } return g; } }
    void ListPlay() { ShowApps(); Play("", ""); }
    void Play(string head, string text) {
        Clear(); bool open = File.Exists(BoostFile), can = Admin.HasTask();
        if (head != "") Title(head, text);
        Title(T("Sesión de juego"), open ? T("Está puesto. Al terminar se abre lo que se cerró y todo vuelve a como estaba.") : T("Cierra las apps que marcaste, pausa lo que Windows hace de fondo y pone la energía al máximo. Al terminar vuelve todo."));
        Big(open ? T("Terminar y restaurar") : T("Empezar a jugar"), delegate { Game(open ? "undo" : "game"); });
        Item("app-window", T("Qué se cierra al jugar"), close.Count == 0 ? T("Ahora mismo, nada") : string.Join(", ", close.Select(T)), delegate { Go("settings"); });
        if (!open) Switch(T("Energía al máximo"), T("El modo de energía de Windows. Gasta más batería."), Power == Best, true, delegate(bool v) {
            uint e = GP.PowerOverlay.PowerSetActiveOverlayScheme(v ? Best : Guid.Empty); if (e != 0) throw new System.ComponentModel.Win32Exception((int)e);
        });
        Title(T("Medir FPS"), T("Pulsa, vuelve al juego y juega un minuto. Suena un aviso al empezar y otro al acabar."));
        if (!Directory.Exists(Tray.Secure) || Directory.GetFiles(Tray.Secure, "PresentMon*.exe").Length == 0) Note(T("La primera vez descarga PresentMon, un programa gratuito de Intel (1 MB), de github.com."));
        Big(T("Medir ahora"), Measure).IsEnabled = can;
        var last = LastFps(Path.Combine(Tray.Secure, "fps.json"));
        if (last != null) Item("chart-line-up", string.Format(T("{0}: {1} FPS"), last["Game"], last["Fps"]), string.Format(T("{0} en los momentos más lentos. Ver todas las medidas."), last["Low"]), delegate { OpenPage("fps"); });
        if (!can) Note(T("Necesita que OptiEleven se abra sin pedir permiso: abre el panel una vez."));
    }
    // the newest measurement of the panel or of this window, or null
    public static Dictionary<string, object> LastFps(string file) {
        try {
            var o = new JavaScriptSerializer { MaxJsonLength = 4000000 }.DeserializeObject(File.ReadAllText(file, Encoding.UTF8)); var l = o as object[];
            var d = (l == null ? o : l.FirstOrDefault()) as Dictionary<string, object>; return d != null && d.ContainsKey("Game") && d.ContainsKey("Fps") && d.ContainsKey("Low") ? d : null;
        }
        catch { return null; }
    }
    void Game(string what) {
        ShowApps(); var args = new List<string> { "-QuickBoost", what }; if (what == "game" && close.Count > 0) { args.Add("-CloseApps"); args.Add(string.Join(",", close)); }
        Wait(what == "undo" ? T("Devolviendo todo...") : T("Preparando el PC para jugar..."));
        Call(args, delegate(Dictionary<string, object> r, string err) {
            var s = r == null ? Failed(err) : Summary(r, what); ShowApps(); Rest();
            if (view == "play") Play(s[0] == T("Ya estaba todo libre") ? T("Listo para jugar") : s[0], s[1]);
        });
    }
    void Measure() {
        Wait(T("Vuelve al juego: empieza en 10 segundos y suena un aviso. Esta ventana se quita sola."));
        Call(new List<string> { "-QuickBoost", "fps" }, delegate(Dictionary<string, object> r, string err) {
            if (view != "play") return;
            if (r == null) { var s = Failed(err); Play(s[0], s[1]); return; }
            if (Error(r) != "") { Play(T("No se ha podido medir"), Error(r)); return; }
            var m = Items(r)[0]; Play(string.Format(T("{0}: {1} FPS"), m["Name"], m["Fps"]), (string)m["Text"]);
        });
        var t = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromSeconds(4) }; t.Tick += delegate { t.Stop(); if (busy && view == "play") Hide(); }; t.Start();
    }

    // ---------- check
    void ListCheck() {
        if (!Can("check")) return;
        Wait(T("Revisando tu PC..."));
        Call(new List<string> { "-QuickBoost", "check" }, delegate(Dictionary<string, object> r, string err) {
            if (view != "check") return;
            if (r == null || Error(r) != "") Trouble(r == null ? err : Error(r), "check"); else ShowCheck(r);
        });
    }
    void ShowCheck(Dictionary<string, object> r) {
        Clear(); var all = Items(r); int bad = all.Count(i => (string)i["Level"] == "bad"), fix = all.Count(i => (string)i["Kind"] == "fix");
        Title(bad == 1 ? T("Hay una cosa importante") : bad > 0 ? string.Format(T("Hay {0} cosas importantes"), bad) : fix == 1 ? T("Tu PC está bien y se puede mejorar una cosa") : fix > 0 ? string.Format(T("Tu PC está bien y se puede mejorar en {0} cosas"), fix) : T("Tu PC está bien"), T("Solo mira: no cambia nada."));
        if (fix > 0) Big(T("Ver el plan y arreglarlo"), delegate { OpenPage("check"); });
        foreach (var i in all) {
            var key = (string)i["Key"]; var page = (string)i["Page"];
            Item((string)i["Icon"], (string)i["Name"], (string)i["Text"], delegate { if (key == "junk" || key == "no-junk") Go("clean"); else OpenPage(page != "" ? page : "check"); });
        }
    }

    // ---------- what opens with Windows
    void ListStartup() {
        var all = StartApps(); var mine = all.Where(a => a.User).OrderBy(a => a.Name).ToList(); var rest = all.Where(a => !a.User).OrderBy(a => a.Name).ToList();
        Title(T("Apaga lo que no uses nada más encender"), T("Es el mismo interruptor del Administrador de tareas: no se borra nada."));
        foreach (var x in mine) {
            var a = x; Switch(a.Name, "", a.On, true, delegate(bool v) {
                using (var k = Microsoft.Win32.Registry.CurrentUser.CreateSubKey(a.Approved)) k.SetValue(a.Value, ApprovedBytes(v), Microsoft.Win32.RegistryValueKind.Binary);
                facts["startup"].Text = CountStartup().ToString();
            });
        }
        if (mine.Count == 0) Note(T("Ninguna app tuya se abre con Windows."));
        if (rest.Count > 0) { Title(T("De todos los usuarios"), T("Se cambian en el panel: afectan a todas las cuentas.")); foreach (var a in rest) Switch(a.Name, "", a.On, false, delegate { }); }
        Item("sign-in", T("Ver más en el panel"), "", delegate { OpenPage("startup"); });
    }
}
