// The window of OptiEleven-Tray.exe (see Tray.cs): Boost with the memory and temp files of now, the apps it closes, and tiles that
// open the panel on each page (Windows asks for administrator then, as it does for the panel itself).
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
    static readonly string[] Keys = { "Paper", "Card", "CardEdge", "Ink", "Ink2", "Accent", "AccentInk", "Track", "Red", "Rail", "Soft" };
    static readonly string[] Light = { "#f3f3f3", "#ffffff", "#e5e5e5", "#1a1a1a", "#5c5c5c", "#0d7a72", "#ffffff", "#d1d1d1", "#c42b1c", "#e9eeec", "#e2f0ee" };
    static readonly string[] DarkC = { "#202020", "#2d2d2d", "#383838", "#ffffff", "#cfcfcf", "#4cc3b6", "#00201d", "#4a4a4a", "#ff99a4", "#181b1a", "#1d3633" };
    const string Xaml = @"
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
        Width='468' SizeToContent='Height' ResizeMode='CanMinimize' WindowStartupLocation='Manual' FontFamily='Segoe UI Variable Text, Segoe UI' FontSize='14'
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
    <Style x:Key='Plain' TargetType='Button'>
      <Setter Property='Foreground' Value='{DynamicResource Ink}'/><Setter Property='Background' Value='Transparent'/><Setter Property='BorderBrush' Value='Transparent'/><Setter Property='HorizontalContentAlignment' Value='Stretch'/><Setter Property='VerticalContentAlignment' Value='Center'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'>
        <Border x:Name='B' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='1' CornerRadius='8' Padding='{TemplateBinding Padding}'>
          <ContentPresenter HorizontalAlignment='{TemplateBinding HorizontalContentAlignment}' VerticalAlignment='{TemplateBinding VerticalContentAlignment}'/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='B' Property='Background' Value='{DynamicResource Soft}'/></Trigger>
          <Trigger Property='IsPressed' Value='True'><Setter TargetName='B' Property='Opacity' Value='0.75'/></Trigger>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='B' Property='BorderBrush' Value='{DynamicResource Ink}'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style x:Key='Tile' TargetType='Button' BasedOn='{StaticResource Plain}'>
      <Setter Property='Background' Value='{DynamicResource Card}'/><Setter Property='BorderBrush' Value='{DynamicResource CardEdge}'/><Setter Property='Padding' Value='14,12'/><Setter Property='MinHeight' Value='84'/><Setter Property='VerticalContentAlignment' Value='Top'/>
    </Style>
    <Style x:Key='Panel' TargetType='Border'>
      <Setter Property='Background' Value='{DynamicResource Card}'/><Setter Property='BorderBrush' Value='{DynamicResource CardEdge}'/><Setter Property='BorderThickness' Value='1'/>
      <Setter Property='CornerRadius' Value='8'/><Setter Property='Padding' Value='16,14'/>
    </Style>
  </Window.Resources>
  <DockPanel>
    <Border DockPanel.Dock='Left' Width='84' Background='{DynamicResource Rail}'>
      <DockPanel Margin='6,8' LastChildFill='False'><StackPanel x:Name='RailTop' DockPanel.Dock='Top'/><StackPanel x:Name='RailEnd' DockPanel.Dock='Bottom'/></DockPanel>
    </Border>
    <ScrollViewer x:Name='Scroll' VerticalScrollBarVisibility='Auto' Focusable='False'>
      <StackPanel Margin='16,14,16,16'>
        <StackPanel x:Name='HomeTop'>
          <Border Style='{StaticResource Panel}' Background='{DynamicResource Soft}'>
            <DockPanel>
              <Button x:Name='Check' DockPanel.Dock='Right' VerticalAlignment='Center' Margin='12,0,0,0'/>
              <StackPanel><TextBlock x:Name='CheckHead' FontWeight='SemiBold'/><TextBlock x:Name='CheckNote' Foreground='{DynamicResource Ink2}' FontSize='12.5' TextWrapping='Wrap' Margin='0,3,0,0'/></StackPanel>
            </DockPanel>
          </Border>
        </StackPanel>
        <StackPanel x:Name='AppsView' Visibility='Collapsed'>
          <TextBlock x:Name='AppsHead' FontSize='18' FontWeight='SemiBold'/>
          <TextBlock x:Name='AppsNote' Foreground='{DynamicResource Ink2}' FontSize='12.5' TextWrapping='Wrap' Margin='0,4,0,6'/>
          <ScrollViewer x:Name='AppsScroll' MaxHeight='250' VerticalScrollBarVisibility='Auto'><StackPanel x:Name='Apps'/></ScrollViewer>
          <TextBlock x:Name='CleanNote' Foreground='{DynamicResource Ink2}' FontSize='12.5' TextWrapping='Wrap' Margin='0,8,0,0'/>
        </StackPanel>
        <Border Style='{StaticResource Panel}' Margin='0,10,0,0'>
          <StackPanel>
            <DockPanel><Button x:Name='Choose' DockPanel.Dock='Right' Style='{StaticResource Plain}' Padding='8,2' MinHeight='28' Foreground='{DynamicResource Accent}' FontSize='12.5'/><TextBlock x:Name='Head' FontSize='16' FontWeight='SemiBold' VerticalAlignment='Center'/></DockPanel>
            <Grid Margin='0,10,0,0'><Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition/></Grid.ColumnDefinitions>
              <StackPanel Margin='0,0,10,0'>
                <TextBlock x:Name='RamValue' FontSize='20' FontWeight='SemiBold'/><TextBlock x:Name='RamLabel' Foreground='{DynamicResource Ink2}' FontSize='12.5'/>
                <ProgressBar x:Name='RamBar' Margin='0,8,0,0' Maximum='100'/>
              </StackPanel>
              <StackPanel Grid.Column='1' Margin='10,0,0,0'>
                <TextBlock x:Name='TempValue' FontSize='20' FontWeight='SemiBold'/><TextBlock x:Name='TempLabel' Foreground='{DynamicResource Ink2}' FontSize='12.5'/>
              </StackPanel>
            </Grid>
            <Button x:Name='Go' Margin='0,14,0,0' MinHeight='40' IsDefault='True' FontWeight='SemiBold' Background='{DynamicResource Accent}' BorderBrush='{DynamicResource Accent}' Foreground='{DynamicResource AccentInk}'/>
            <ProgressBar x:Name='Work' Margin='0,12,0,0' Maximum='1' Visibility='Collapsed'/>
            <TextBlock x:Name='Result' TextWrapping='Wrap' Margin='0,12,0,0' Visibility='Collapsed' AutomationProperties.LiveSetting='Assertive'/>
            <Button x:Name='Undo' Margin='0,12,0,0' Visibility='Collapsed'/>
          </StackPanel>
        </Border>
        <UniformGrid x:Name='Tiles' Columns='2' Margin='-5,5,-5,-5'/>
      </StackPanel>
    </ScrollViewer>
  </DockPanel>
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
        w.MaxHeight = Math.Max(320, SystemParameters.WorkArea.Height - 24);   // a small screen scrolls
        w.SizeChanged += delegate { var a = SystemParameters.WorkArea; w.Left = a.Right - w.ActualWidth - 12; w.Top = Math.Max(a.Top, a.Bottom - w.ActualHeight - 12); };   // by the clock
        w.PreviewKeyDown += delegate(object s, System.Windows.Input.KeyEventArgs e) { if (e.Key == System.Windows.Input.Key.Escape) w.Close(); };
        Find<TextBlock>("Head").Text = T("Boost rápido");
        Find<TextBlock>("RamLabel").Text = T("Memoria en uso");
        Find<TextBlock>("TempLabel").Text = T("Archivos temporales");
        Find<TextBlock>("TempValue").Text = "...";
        Find<TextBlock>("CheckHead").Text = T("Revisar mi PC");
        Find<TextBlock>("CheckNote").Text = T("Virus, basura, arranque, fallos y archivos raros. Ves el plan antes de cambiar nada.");
        Find<Button>("Check").Content = T("Revisar ahora");
        Find<Button>("Check").Click += delegate { OpenPage("check"); };
        Find<Button>("Choose").Content = T("Elegir apps");
        Find<Button>("Choose").Click += delegate { ShowView(true); };
        Find<TextBlock>("CleanNote").Text = T("También libera memoria y borra temporales, descargas de Windows Update, registros e informes de errores. La papelera no se toca.");
        Find<Button>("Go").Content = "Boost";
        Find<Button>("Go").Click += delegate { Start("run"); };
        Find<Button>("Undo").Click += delegate { Start("undo"); };
        BuildRail(); BuildTiles(); ShowView(false);
        ShowMemory(); ShowApps(); Measure();
        tick = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(300) };
        tick.Tick += delegate { Tick(); };
        tick.Start();
        w.Closed += delegate { tick.Stop(); };
        return w;
    }

    // ---------- the rail and the tiles. Home and the apps are here; the rest are pages of the panel
    static Dictionary<string, object> icons;
    static UIElement Icon(string name, double size, string brush) {
        try {
            if (icons == null) icons = new JavaScriptSerializer { MaxJsonLength = 8000000 }.Deserialize<Dictionary<string, object>>(File.ReadAllText(Path.Combine(Tray.App, "assets\\icons.json"), Encoding.UTF8));
            var i = (Dictionary<string, object>)icons[name]; double vb = Convert.ToDouble(i["vb"]);
            var p = new System.Windows.Shapes.Path { Data = Geometry.Parse((string)i["d"]) }; p.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, brush);
            var c = new Canvas { Width = vb, Height = vb }; c.Children.Add(p);
            return new Viewbox { Width = size, Height = size, Child = c };
        }
        catch { return new Border { Width = size, Height = size }; }   // without the file the names are still there
    }
    static TextBlock Text(string text, double size, string brush) {
        var t = new TextBlock { Text = text, FontSize = size, TextWrapping = TextWrapping.Wrap }; t.SetResourceReference(TextBlock.ForegroundProperty, brush); return t;
    }
    Button railHome, railApps;
    Button Rail(string where, string icon, string text, Action click) {
        var s = new StackPanel(); s.Children.Add(Icon(icon, 20, "Ink"));
        var t = Text(text, 11.5, "Ink"); t.TextAlignment = TextAlignment.Center; t.Margin = new Thickness(0, 4, 0, 0); s.Children.Add(t);
        var b = new Button { Style = (Style)w.Resources["Plain"], Content = s, Padding = new Thickness(2, 8, 2, 8), Margin = new Thickness(0, 0, 0, 2) };
        System.Windows.Automation.AutomationProperties.SetName(b, text);
        b.Click += delegate { click(); }; Find<StackPanel>(where).Children.Add(b); return b;
    }
    void BuildRail() {
        railHome = Rail("RailTop", "house-line", T("Inicio"), delegate { ShowView(false); });
        railApps = Rail("RailTop", "app-window", T("Apps"), delegate { ShowView(true); });
        Rail("RailTop", "stethoscope", T("Revisión"), delegate { OpenPage("check"); });
        Rail("RailTop", "broom", T("Limpieza"), delegate { OpenPage("cleanup"); });
        Rail("RailTop", "pulse", "FPS", delegate { OpenPage("fps"); });
        Rail("RailTop", "wrench", T("Reparar"), delegate { OpenPage("repair"); });
        Rail("RailEnd", "sliders-horizontal", T("Abrir panel"), delegate { OpenPage("home"); });
    }
    readonly Dictionary<string, TextBlock> facts = new Dictionary<string, TextBlock>();
    void Tile(string key, string icon, string head, string fact, Action click) {
        var d = new DockPanel(); var i = Icon(icon, 20, "Accent"); DockPanel.SetDock(i, Dock.Right); d.Children.Add(i);
        d.Children.Add(new TextBlock { Text = head, FontWeight = FontWeights.SemiBold });
        var f = Text(fact, 12.5, "Ink2"); f.Margin = new Thickness(0, 8, 0, 0); facts[key] = f;
        var s = new StackPanel(); s.Children.Add(d); s.Children.Add(f);
        var b = new Button { Style = (Style)w.Resources["Tile"], Content = s, Margin = new Thickness(5) };
        System.Windows.Automation.AutomationProperties.SetName(b, head);
        b.Click += delegate { click(); }; Find<System.Windows.Controls.Primitives.UniformGrid>("Tiles").Children.Add(b);
    }
    void BuildTiles() {
        Tile("disk", "hard-drives", T("Limpieza"), DiskText(), delegate { OpenPage("cleanup"); });
        Tile("apps", "app-window", T("Apps abiertas"), "", delegate { ShowView(true); });
        Tile("startup", "sign-in", T("Arranque"), string.Format(T("{0} programas se abren con Windows"), CountStartup()), delegate { OpenPage("startup"); });
        Tile("fps", "pulse", T("Medir FPS"), T("Un minuto de juego y sabes qué lo frena"), delegate { OpenPage("fps"); });
    }
    void ShowView(bool list) {
        Find<StackPanel>("AppsView").Visibility = list ? Visibility.Visible : Visibility.Collapsed;
        Find<StackPanel>("HomeTop").Visibility = Find<UIElement>("Tiles").Visibility = Find<Button>("Choose").Visibility = list ? Visibility.Collapsed : Visibility.Visible;
        foreach (var b in new[] { railHome, railApps }) if ((b == railApps) == list) b.SetResourceReference(Control.BackgroundProperty, "Soft"); else b.Background = Brushes.Transparent;
        Find<ScrollViewer>("Scroll").ScrollToTop();
    }
    // on another thread: it only comes back when the user answers the administrator prompt of Windows
    static void OpenPage(string page) { ThreadPool.QueueUserWorkItem(delegate { Tray.Open("OptiEleven.exe", "-Page " + page); }); }

    static string DiskText() {
        try { var d = new DriveInfo(Path.GetPathRoot(Environment.SystemDirectory)); return string.Format(T("Disco {0} {1} de {2}"), d.Name.TrimEnd('\\'), Tray.Size(d.TotalSize - d.TotalFreeSpace), Tray.Size(d.TotalSize)); }
        catch { return ""; }
    }
    // what Task Manager shows as enabled: Windows notes a disabled one with an odd first byte in StartupApproved
    public static int CountStartup() {
        int n = 0; const string run = @"Software\Microsoft\Windows\CurrentVersion\Run", ok = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\";
        foreach (var k in new[] { new { Hive = Microsoft.Win32.Registry.CurrentUser, Key = run, Ok = ok + "Run" }, new { Hive = Microsoft.Win32.Registry.LocalMachine, Key = run, Ok = ok + "Run" },
                                  new { Hive = Microsoft.Win32.Registry.LocalMachine, Key = @"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run", Ok = ok + "Run32" } })
            try { using (var r = k.Hive.OpenSubKey(k.Key)) using (var a = k.Hive.OpenSubKey(k.Ok)) if (r != null) foreach (var v in r.GetValueNames()) if (v != "" && Enabled(a, v)) n++; } catch { }
        foreach (var f in new[] { new { Dir = Environment.SpecialFolder.Startup, Hive = Microsoft.Win32.Registry.CurrentUser }, new { Dir = Environment.SpecialFolder.CommonStartup, Hive = Microsoft.Win32.Registry.LocalMachine } })
            try { using (var a = f.Hive.OpenSubKey(ok + "StartupFolder")) foreach (var x in Directory.GetFiles(Environment.GetFolderPath(f.Dir))) if (!x.EndsWith("desktop.ini", StringComparison.OrdinalIgnoreCase) && Enabled(a, Path.GetFileName(x))) n++; } catch { }
        return n;
    }
    static bool Enabled(Microsoft.Win32.RegistryKey approved, string name) {
        var b = approved == null ? null : approved.GetValue(name) as byte[]; return b == null || b.Length == 0 || b[0] % 2 == 0;
    }
    // the temp folder of the user, on another thread and without following links out of it
    public static long FolderSize(string dir) {
        long n = 0; var todo = new Stack<string>(); todo.Push(dir);
        while (todo.Count > 0) {
            var d = todo.Pop();
            try { foreach (var f in new DirectoryInfo(d).EnumerateFiles()) try { n += f.Length; } catch { } } catch { }
            try { foreach (var x in new DirectoryInfo(d).EnumerateDirectories()) if ((x.Attributes & FileAttributes.ReparsePoint) == 0) todo.Push(x.FullName); } catch { }
        }
        return n;
    }
    void Measure() {
        ThreadPool.QueueUserWorkItem(delegate {
            long n = FolderSize(Path.GetTempPath());
            w.Dispatcher.BeginInvoke(new Action(delegate { Find<TextBlock>("TempValue").Text = Tray.Size(n); facts["disk"].Text = DiskText(); }));
        });
    }

    void ShowMemory() {
        var m = new Tray.MemStatus(); m.Length = (uint)Marshal.SizeOf(m);
        if (!Tray.GlobalMemoryStatusEx(ref m)) return;
        Find<TextBlock>("RamValue").Text = m.Load + " %";
        Find<TextBlock>("RamValue").ToolTip = string.Format(T("{0} de {1}"), Tray.Size(m.Total - m.Free), Tray.Size(m.Total));
        Find<ProgressBar>("RamBar").Value = m.Load;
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
        facts["apps"].Text = boxes.Count == 0 ? T("Ninguna que Boost pueda cerrar") : string.Format(T("{0} que Boost puede cerrar"), boxes.Count);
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
        worker = null; Busy(false); ShowApps(); Measure();
        if (done) Say(Summary(r, action), (r["Error"] is string && (string)r["Error"] != "") || Convert.ToBoolean(r["Left"]));
        else Say(T("No se pudo completar. Abre OptiEleven y mira Actividad."), true);
    }
}
