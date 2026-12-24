// The Boost window of OptiEleven-Tray.exe (see Tray.cs): what is open and will be closed, the free memory, and the result.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Threading;

public class BoostWindow {
    // the colors of the panel ($Themes in OptiEleven.ps1)
    static readonly string[] Keys = { "Paper", "Card", "CardEdge", "Ink", "Ink2", "Accent", "AccentInk", "Track", "Red" };
    static readonly string[] Light = { "#f3f3f3", "#ffffff", "#e5e5e5", "#1a1a1a", "#5c5c5c", "#0d7a72", "#ffffff", "#d1d1d1", "#c42b1c" };
    static readonly string[] DarkC = { "#202020", "#2d2d2d", "#383838", "#ffffff", "#cfcfcf", "#4cc3b6", "#00201d", "#4a4a4a", "#ff99a4" };
    const string Xaml = @"
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
        Width='400' SizeToContent='Height' ResizeMode='CanMinimize' WindowStartupLocation='Manual' FontFamily='Segoe UI Variable Text, Segoe UI' FontSize='14'
        Background='{DynamicResource Paper}' Foreground='{DynamicResource Ink}' UseLayoutRounding='True'>
  <Window.Resources>
    <Style TargetType='Button'>
      <Setter Property='Foreground' Value='{DynamicResource Ink}'/><Setter Property='Background' Value='{DynamicResource Card}'/><Setter Property='BorderBrush' Value='{DynamicResource CardEdge}'/>
      <Setter Property='MinHeight' Value='36'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'>
        <Border x:Name='B' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='1' CornerRadius='4' Padding='16,0'>
          <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='B' Property='Opacity' Value='0.88'/></Trigger>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='B' Property='BorderBrush' Value='{DynamicResource Ink}'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter TargetName='B' Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style TargetType='CheckBox'>
      <Setter Property='Foreground' Value='{DynamicResource Ink}'/><Setter Property='Margin' Value='0,6'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='CheckBox'>
        <DockPanel Background='Transparent'>
          <Border x:Name='S' DockPanel.Dock='Right' Width='40' Height='20' CornerRadius='10' BorderThickness='1' BorderBrush='{DynamicResource Ink2}' Background='Transparent' Margin='12,0,0,0'>
            <Ellipse x:Name='K' Width='12' Height='12' HorizontalAlignment='Left' Margin='3,0' Fill='{DynamicResource Ink2}'/></Border>
          <ContentPresenter VerticalAlignment='Center'/></DockPanel>
        <ControlTemplate.Triggers>
          <Trigger Property='IsChecked' Value='True'><Setter TargetName='S' Property='Background' Value='{DynamicResource Accent}'/><Setter TargetName='S' Property='BorderBrush' Value='{DynamicResource Accent}'/>
            <Setter TargetName='K' Property='Fill' Value='{DynamicResource AccentInk}'/><Setter TargetName='K' Property='HorizontalAlignment' Value='Right'/></Trigger>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='S' Property='BorderBrush' Value='{DynamicResource Ink}'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style TargetType='ProgressBar'>
      <Setter Property='Height' Value='6'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='ProgressBar'>
        <Grid><Border x:Name='PART_Track' CornerRadius='3' Background='{DynamicResource Track}'/><Border x:Name='PART_Indicator' HorizontalAlignment='Left' CornerRadius='3' Background='{DynamicResource Accent}'/></Grid>
      </ControlTemplate></Setter.Value></Setter>
    </Style>
  </Window.Resources>
  <StackPanel Margin='20,16,20,20'>
    <TextBlock x:Name='Head' FontSize='20' FontWeight='SemiBold'/>
    <Border Margin='0,12,0,0' Padding='14,12' CornerRadius='8' Background='{DynamicResource Card}' BorderBrush='{DynamicResource CardEdge}' BorderThickness='1'>
      <StackPanel>
        <DockPanel><TextBlock x:Name='RamValue' DockPanel.Dock='Right' FontWeight='SemiBold'/><TextBlock x:Name='RamLabel' Foreground='{DynamicResource Ink2}'/></DockPanel>
        <ProgressBar x:Name='RamBar' Margin='0,8,0,0' Maximum='100'/>
      </StackPanel>
    </Border>
    <TextBlock x:Name='AppsHead' FontWeight='SemiBold' Margin='0,16,0,0'/>
    <TextBlock x:Name='AppsNote' Foreground='{DynamicResource Ink2}' FontSize='12.5' TextWrapping='Wrap' Margin='0,2,0,4'/>
    <ScrollViewer x:Name='AppsScroll' MaxHeight='260' VerticalScrollBarVisibility='Auto'><StackPanel x:Name='Apps'/></ScrollViewer>
    <TextBlock x:Name='CleanNote' Foreground='{DynamicResource Ink2}' FontSize='12.5' TextWrapping='Wrap' Margin='0,8,0,0'/>
    <Button x:Name='Go' Margin='0,16,0,0' IsDefault='True' FontWeight='SemiBold' Background='{DynamicResource Accent}' BorderBrush='{DynamicResource Accent}' Foreground='{DynamicResource AccentInk}'/>
    <ProgressBar x:Name='Work' Margin='0,12,0,0' Maximum='1' Visibility='Collapsed'/>
    <TextBlock x:Name='Result' TextWrapping='Wrap' Margin='0,12,0,0' Visibility='Collapsed' AutomationProperties.LiveSetting='Assertive'/>
    <Button x:Name='Undo' Margin='0,12,0,0' Visibility='Collapsed'/>
  </StackPanel>
</Window>";

    Window w; List<Tray.BoostApp> apps; Dictionary<string, bool> choice; readonly List<CheckBox> boxes = new List<CheckBox>();
    Process worker; string token, action; DispatcherTimer tick; int slow;
    static string T(string s) { return Tray.T(s); }
    TE Find<TE>(string n) where TE : class { return (TE)w.FindName(n); }
    static string BoostFile { get { return Path.Combine(Tray.Secure, "boost.json"); } }
    static string ResultFile { get { return Path.Combine(Tray.Secure, "quickboost.json"); } }

    public void Run(EventWaitHandle quit) {
        try { Tray.SetCurrentProcessExplicitAppUserModelID("OptiEleven.Boost"); } catch { }
        Build();
        // not in the middle of a boost: the process that does it holds the panel's mutex, so no update runs then
        ThreadPool.RegisterWaitForSingleObject(quit, delegate { w.Dispatcher.BeginInvoke(new Action(w.Close)); }, null, -1, true);
        new Application().Run(w);
    }

    public Window Build() {
        w = (Window)XamlReader.Parse(Xaml);
        w.Title = Tray.Title;
        bool dark = Tray.Dark(); var c = dark ? DarkC : Light;
        for (int i = 0; i < Keys.Length; i++) w.Resources[Keys[i]] = new SolidColorBrush((Color)ColorConverter.ConvertFromString(c[i]));
        try { w.Icon = System.Windows.Media.Imaging.BitmapFrame.Create(new Uri(Path.Combine(Tray.App, "assets\\optieleven.ico"))); } catch { }
        w.SourceInitialized += delegate { int v = dark ? 1 : 0; try { GP.Dwm.DwmSetWindowAttribute(new WindowInteropHelper(w).Handle, 20, ref v, 4); } catch { } };
        w.ContentRendered += delegate { w.Activate(); };
        w.SizeChanged += delegate { var a = SystemParameters.WorkArea; w.Left = a.Right - w.ActualWidth - 12; w.Top = Math.Max(a.Top, a.Bottom - w.ActualHeight - 12); };   // by the clock
        w.PreviewKeyDown += delegate(object s, System.Windows.Input.KeyEventArgs e) { if (e.Key == System.Windows.Input.Key.Escape) w.Close(); };
        Find<TextBlock>("Head").Text = T("Boost rápido");
        Find<TextBlock>("RamLabel").Text = T("Memoria RAM libre");
        Find<TextBlock>("CleanNote").Text = T("También libera memoria y borra temporales, descargas de Windows Update, registros e informes de errores. La papelera no se toca.");
        Find<Button>("Go").Content = "Boost";
        Find<Button>("Go").Click += delegate { Start("run"); };
        Find<Button>("Undo").Click += delegate { Start("undo"); };
        ShowMemory(); ShowApps();
        tick = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(300) };
        tick.Tick += delegate { Tick(); };
        tick.Start();
        w.Closed += delegate { tick.Stop(); };
        return w;
    }

    void ShowMemory() {
        var m = new Tray.MemStatus(); m.Length = (uint)Marshal.SizeOf(m);
        if (!Tray.GlobalMemoryStatusEx(ref m)) return;
        Find<TextBlock>("RamValue").Text = string.Format(T("{0} de {1}"), Tray.Size(m.Free), Tray.Size(m.Total));
        Find<ProgressBar>("RamBar").Value = 100.0 * m.Free / m.Total;
    }

    // what is open now, with the memory it uses; the marks of the user are kept, also for the next time
    void ShowApps() {
        if (choice == null) choice = Tray.ReadChoice();
        if (apps == null) { apps = new List<Tray.BoostApp>(); try { apps = Tray.ReadApps(File.ReadAllText(Path.Combine(Tray.App, "tools\\booster\\engine.ps1"), Encoding.UTF8)); } catch { } }
        // a game session of the panel (or a boost before) is on: it is ended first, as in the panel
        bool open = File.Exists(BoostFile);   // never read: that could get in the way of the panel writing it
        var list = Find<StackPanel>("Apps"); list.Children.Clear(); boxes.Clear();
        foreach (var a in apps) {
            a.Memory = 0; bool on = false;
            foreach (var n in a.Proc) foreach (var p in Process.GetProcessesByName(n)) { on = true; try { a.Memory += p.WorkingSet64; } catch { } p.Dispose(); }
            if (!on) continue;
            var t = new TextBlock { TextTrimming = TextTrimming.CharacterEllipsis };
            t.Inlines.Add(T(a.Name));
            var r = new System.Windows.Documents.Run("  " + Tray.Size(a.Memory)) { FontSize = 12.5 }; r.SetResourceReference(System.Windows.Documents.TextElement.ForegroundProperty, "Ink2"); t.Inlines.Add(r);
            var b = new CheckBox { Content = t, Tag = a, IsChecked = choice.ContainsKey(a.Name) ? choice[a.Name] : a.On, IsEnabled = !open, ToolTip = T(a.Desc) };
            System.Windows.Automation.AutomationProperties.SetName(b, T(a.Name));
            RoutedEventHandler mark = delegate(object s, RoutedEventArgs e) { var x = (CheckBox)s; var n = ((Tray.BoostApp)x.Tag).Name; choice[n] = x.IsChecked == true; Tray.SaveChoice(n, choice[n]); };
            b.Checked += mark; b.Unchecked += mark;
            list.Children.Add(b); boxes.Add(b);
        }
        Find<TextBlock>("AppsHead").Text = T("Apps que se cierran");
        Find<TextBlock>("AppsNote").Text = open ? T("Ya hay apps apartadas: esta vez solo se libera memoria y disco.")
            : boxes.Count == 0 ? T("No hay abierta ninguna de las apps que se pueden cerrar.") : T("Se cierran sin preguntar: guarda antes lo que tengas a medias.");
        var undo = Find<Button>("Undo");
        undo.Visibility = open ? Visibility.Visible : Visibility.Collapsed;
        undo.Content = T("Terminar y restaurar");
    }

    void Busy(bool on) {
        Find<Button>("Go").IsEnabled = !on; Find<Button>("Undo").IsEnabled = !on; Find<StackPanel>("Apps").IsEnabled = !on;
        Find<ProgressBar>("Work").Visibility = on ? Visibility.Visible : Visibility.Collapsed; Find<ProgressBar>("Work").Value = 0;
    }
    void Say(string text, bool bad) {
        var r = Find<TextBlock>("Result"); r.Text = text; r.Visibility = Visibility.Visible;
        r.SetResourceReference(TextBlock.ForegroundProperty, bad ? "Red" : "Ink");
    }

    void Start(string what) {
        var names = new List<string>(); foreach (var b in boxes) if (b.IsChecked == true && b.IsEnabled) names.Add(((Tray.BoostApp)b.Tag).Name);
        token = Guid.NewGuid().ToString("N"); action = what; worker = null;
        var args = "-QuickBoost " + what + " -BoostToken " + token + (what == "run" && names.Count > 0 ? " -CloseApps \"" + string.Join(",", names) + "\"" : "");
        Busy(true); Say(T("Windows te pedirá permiso de administrador."), false);
        // on another thread: this call only comes back when the user answers the administrator prompt
        ThreadPool.QueueUserWorkItem(delegate {
            Process p = null; string err = null;
            try { p = Process.Start(new ProcessStartInfo(Path.Combine(Tray.App, "OptiEleven.exe"), args) { UseShellExecute = true, WorkingDirectory = Environment.SystemDirectory }); }
            catch (Win32Exception e) { err = e.NativeErrorCode == 1223 ? T("No has dado permiso de administrador: no se ha cambiado nada.") : e.Message; }
            w.Dispatcher.BeginInvoke(new Action(delegate { if (p == null) { Busy(false); Say(err ?? T("No se pudo completar. Abre OptiEleven y mira Actividad."), true); } else worker = p; }));
        });
    }

    // the last thing the elevated process wrote about this boost (its token), or null
    public static Dictionary<string, object> ReadResult(string file, string token) {
        try {
            // shared, so the process that writes it is never stopped by this one
            using (var s = new StreamReader(new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete), Encoding.UTF8)) {
                var d = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(s.ReadToEnd()); return (string)d["Token"] == token ? d : null;
            }
        }
        catch { return null; }   // not there yet, or being written
    }
    public static string Summary(Dictionary<string, object> r, string action) {
        if (r["Error"] is string && (string)r["Error"] != "") return (string)r["Error"];
        if (action == "undo") return Convert.ToBoolean(r["Left"]) ? T("No todo se pudo restaurar. Vuelve a probar o reinicia el equipo.") : T("Todo vuelve a como estaba.");
        return string.Format(T("Listo: {0} más de RAM libre y {1} de disco limpiados. Apps cerradas: {2}."), Tray.Size(Convert.ToDouble(r["Ram"])), Tray.Size(Convert.ToDouble(r["Disk"])), r["Apps"]);
    }
    void Tick() {
        ShowMemory();
        if (worker == null) { if (++slow >= 10 && Find<Button>("Go").IsEnabled) { slow = 0; ShowApps(); } return; }   // every 3 s, not while Windows asks
        bool ended = true; try { ended = worker.HasExited; } catch { }
        var r = ReadResult(ResultFile, token);
        bool done = r != null && Convert.ToBoolean(r["Done"]);
        if (r != null && !done) { Say((string)r["Stage"], false); Find<ProgressBar>("Work").Value = Convert.ToDouble(r["Fraction"]); }
        if (!done && !ended) return;
        worker = null; Busy(false); ShowApps();
        if (done) Say(Summary(r, action), (r["Error"] is string && (string)r["Error"] != "") || Convert.ToBoolean(r["Left"]));
        else Say(T("No se pudo completar. Abre OptiEleven y mira Actividad."), true);
    }
}
