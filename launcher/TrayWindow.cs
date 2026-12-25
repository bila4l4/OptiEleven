// The window of OptiEleven-Tray.exe (see Tray.cs), by the clock: the logo as memory gauge and button (TrayCore.cs), three facts of this PC and a
// dock. What is done often is done in views inside it (TrayViews.cs); the rest opens the panel on its page.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Controls.Primitives;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

public partial class BoostWindow {
    // the accents of the panel ($Themes in OptiEleven.ps1) on a background of its own
    static readonly string[] Keys = { "Top", "Bottom", "Edge", "Card", "CardOver", "Ink", "Ink2", "Accent", "AccentInk", "Bright", "Track", "Hot", "Red" };
    static readonly string[] Light = { "#f3fbf9", "#ffffff", "#c9dcd8", "#eaf4f2", "#dcedea", "#13211f", "#50625f", "#0d7a72", "#ffffff", "#17a89c", "#dbe8e5", "#c2570c", "#b3261e" };
    static readonly string[] DarkC = { "#11302c", "#0b1513", "#24453f", "#152b28", "#1d3a35", "#f4fbf9", "#a3bab5", "#4cc3b6", "#00201d", "#a5f2e8", "#1e3834", "#f0a35c", "#ff99a4" };
    const string Xaml = @"
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
        Width='440' Height='652' WindowStyle='None' AllowsTransparency='True' Background='Transparent' ResizeMode='NoResize' ShowInTaskbar='False' Topmost='True' ShowActivated='True'
        WindowStartupLocation='Manual' FontFamily='Segoe UI Variable Text, Segoe UI' FontSize='14' Foreground='{DynamicResource Ink}' UseLayoutRounding='True'>
  <Window.Resources>
    <Style TargetType='Button'>
      <Setter Property='Foreground' Value='{DynamicResource Ink}'/><Setter Property='Background' Value='Transparent'/><Setter Property='Cursor' Value='Hand'/><Setter Property='FocusVisualStyle' Value='{x:Null}'/>
      <Setter Property='RenderTransformOrigin' Value='0.5,0.5'/><Setter Property='RenderTransform'><Setter.Value><ScaleTransform/></Setter.Value></Setter>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'>
        <Border x:Name='B' Background='{TemplateBinding Background}' BorderBrush='Transparent' BorderThickness='1.5' CornerRadius='12' Padding='{TemplateBinding Padding}'>
          <ContentPresenter HorizontalAlignment='{TemplateBinding HorizontalContentAlignment}' VerticalAlignment='Center'/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='B' Property='Background' Value='{DynamicResource CardOver}'/></Trigger>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='B' Property='BorderBrush' Value='{DynamicResource Bright}'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style x:Key='Go' TargetType='Button' BasedOn='{StaticResource {x:Type Button}}'>
      <Setter Property='Foreground' Value='{DynamicResource AccentInk}'/><Setter Property='FontWeight' Value='SemiBold'/><Setter Property='FontSize' Value='15'/><Setter Property='Height' Value='46'/><Setter Property='MinWidth' Value='210'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'>
        <Border x:Name='B' Background='{DynamicResource Accent}' BorderBrush='Transparent' BorderThickness='2' CornerRadius='23' Padding='28,0'><ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='B' Property='Opacity' Value='0.9'/></Trigger>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='B' Property='BorderBrush' Value='{DynamicResource Ink}'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter TargetName='B' Property='Opacity' Value='0.4'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style x:Key='Bare' TargetType='Button'><Setter Property='Cursor' Value='Hand'/><Setter Property='FocusVisualStyle' Value='{x:Null}'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'><ContentPresenter/></ControlTemplate></Setter.Value></Setter></Style>
    <Style TargetType='CheckBox'>
      <Setter Property='Foreground' Value='{DynamicResource Ink}'/><Setter Property='Cursor' Value='Hand'/><Setter Property='FocusVisualStyle' Value='{x:Null}'/><Setter Property='Padding' Value='12,9'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='CheckBox'>
        <Border x:Name='B' Background='Transparent' BorderBrush='Transparent' BorderThickness='1.5' CornerRadius='12' Padding='{TemplateBinding Padding}'><DockPanel>
          <Border x:Name='S' DockPanel.Dock='Right' Width='40' Height='22' CornerRadius='11' Background='{DynamicResource Track}' Margin='12,0,0,0' VerticalAlignment='Center'>
            <Ellipse x:Name='D' Width='14' Height='14' Fill='{DynamicResource Ink2}' HorizontalAlignment='Left' Margin='4,0,0,0'><Ellipse.RenderTransform><TranslateTransform x:Name='M'/></Ellipse.RenderTransform></Ellipse></Border>
          <ContentPresenter VerticalAlignment='Center'/></DockPanel></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsChecked' Value='True'><Setter TargetName='S' Property='Background' Value='{DynamicResource Accent}'/><Setter TargetName='D' Property='Fill' Value='{DynamicResource AccentInk}'/>
            <Trigger.EnterActions><BeginStoryboard><Storyboard><DoubleAnimation Storyboard.TargetName='M' Storyboard.TargetProperty='X' To='18' Duration='0:0:0.14'/></Storyboard></BeginStoryboard></Trigger.EnterActions>
            <Trigger.ExitActions><BeginStoryboard><Storyboard><DoubleAnimation Storyboard.TargetName='M' Storyboard.TargetProperty='X' To='0' Duration='0:0:0.14'/></Storyboard></BeginStoryboard></Trigger.ExitActions></Trigger>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='B' Property='Background' Value='{DynamicResource CardOver}'/></Trigger>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='B' Property='BorderBrush' Value='{DynamicResource Bright}'/></Trigger>
          <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='0.45'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
    <Style TargetType='ScrollBar'><Setter Property='Width' Value='6'/><Setter Property='MinWidth' Value='0'/><Setter Property='Template'><Setter.Value><ControlTemplate TargetType='ScrollBar'>
      <Track x:Name='PART_Track' IsDirectionReversed='True'><Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'><Border CornerRadius='3' Background='{DynamicResource Track}'/></ControlTemplate></Thumb.Template></Thumb></Track.Thumb></Track>
    </ControlTemplate></Setter.Value></Setter></Style>
  </Window.Resources>
  <Grid x:Name='Root'>
    <Border Margin='20' CornerRadius='20' Background='{DynamicResource Bottom}'><Border.CacheMode><BitmapCache/></Border.CacheMode><Border.Effect><DropShadowEffect BlurRadius='28' ShadowDepth='5' Direction='270' Opacity='0.38'/></Border.Effect></Border>
    <Border x:Name='Card' Margin='20' CornerRadius='20' BorderBrush='{DynamicResource Edge}' BorderThickness='1'>
      <Border.Background><LinearGradientBrush StartPoint='0,0' EndPoint='0,1'><GradientStop x:Name='G0' Offset='0'/><GradientStop x:Name='G1' Offset='0.62'/></LinearGradientBrush></Border.Background>
      <Grid x:Name='Inside'>
        <StackPanel x:Name='Home'>
          <Button x:Name='CoreButton' Style='{StaticResource Bare}' Focusable='False' Margin='0,20,0,0'/>
          <TextBlock x:Name='Head' FontFamily='Segoe UI Variable Display, Segoe UI' FontSize='21' FontWeight='SemiBold' TextAlignment='Center' Margin='24,2,24,0' TextTrimming='CharacterEllipsis' AutomationProperties.LiveSetting='Polite'/>
          <TextBlock x:Name='Say' Foreground='{DynamicResource Ink2}' FontSize='13' TextAlignment='Center' TextWrapping='Wrap' Height='36' Margin='28,4,28,0'/>
          <Grid Margin='0,10,0,0' Height='46'><Button x:Name='Go' Style='{StaticResource Go}' HorizontalAlignment='Center' IsDefault='True'/></Grid>
          <UniformGrid x:Name='Facts' Rows='1' Margin='14,18,14,0'/>
          <Border x:Name='DockBar' Margin='16,12,16,0' CornerRadius='18' Background='{DynamicResource Card}' Padding='4'><UniformGrid x:Name='Dock' Rows='1'/></Border>
        </StackPanel>
        <Grid x:Name='Sub' Margin='0,60,0,0' Visibility='Collapsed'>
          <ScrollViewer x:Name='Scroll' VerticalScrollBarVisibility='Auto' Focusable='False' Padding='16,0,10,0' Margin='0,0,4,14'><StackPanel x:Name='List' Margin='0,0,6,0'/></ScrollViewer>
        </Grid>
        <DockPanel Margin='12,12,12,0' VerticalAlignment='Top' LastChildFill='True'>
          <Button x:Name='Back' Width='38' Height='38' Visibility='Collapsed' Margin='0,0,6,0'/>
          <Button x:Name='Gear' DockPanel.Dock='Right' Width='38' Height='38'/>
          <Button x:Name='Panel' DockPanel.Dock='Right' Height='38' Padding='12,0' FontSize='13'/>
          <TextBlock x:Name='Where' FontSize='15' FontWeight='SemiBold' VerticalAlignment='Center' Margin='8,0,0,0'/>
        </DockPanel>
      </Grid>
    </Border>
  </Grid>
</Window>";

    Window w; Core core; List<Tray.BoostApp> apps; Dictionary<string, bool> choice; readonly List<string> close = new List<string>();
    object worker; string token; Action<Dictionary<string, object>, string> done; Action next; DispatcherTimer tick; int slow; bool busy, hiding, still, frames; string view = ""; DateTime hidden = DateTime.MinValue, quiet;
    [DllImport("user32.dll", EntryPoint = "GetWindowLongW")] static extern int GetWindowLong(IntPtr h, int i);
    [DllImport("user32.dll", EntryPoint = "SetWindowLongW")] static extern int SetWindowLong(IntPtr h, int i, int v);
    readonly Stopwatch clock = Stopwatch.StartNew(); double drawn; bool unseen;
    readonly Dictionary<string, TextBlock> facts = new Dictionary<string, TextBlock>();
    static string T(string s) { return Tray.T(s); }
    TE Find<TE>(string n) where TE : class { return (TE)w.FindName(n); }
    static string BoostFile { get { return Path.Combine(Tray.Secure, "boost.json"); } }
    static string ResultFile { get { return Path.Combine(Tray.Secure, "quickboost.json"); } }

    // it is made hidden and waits for "show": the icon starts it when the mouse gets near, so a click finds it ready. A while after it was
    // last seen the process ends, and with it the memory it uses
    public void Run(EventWaitHandle quit, EventWaitHandle show, bool now) {
        try { Tray.SetCurrentProcessExplicitAppUserModelID("OptiEleven.Boost"); } catch { }
        Build();
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        // not in the middle of a boost: the process that does it holds the panel's mutex, so no update runs then
        ThreadPool.RegisterWaitForSingleObject(quit, delegate { w.Dispatcher.BeginInvoke(new Action(app.Shutdown)); }, null, -1, true);
        ThreadPool.RegisterWaitForSingleObject(show, delegate { w.Dispatcher.BeginInvoke(new Action(Toggle)); }, null, -1, false);
        var end = new DispatcherTimer { Interval = TimeSpan.FromSeconds(5) }; quiet = DateTime.UtcNow;
        end.Tick += delegate { if (!w.IsVisible && !busy && (DateTime.UtcNow - quiet).TotalSeconds > (unseen ? 1800 : 45)) app.Shutdown(); }; end.Start();
        var h = new WindowInteropHelper(w).EnsureHandle(); SetWindowLong(h, -20, GetWindowLong(h, -20) | 0x80);   // WS_EX_TOOLWINDOW: not in Alt+Tab
        if (now) Show();
        app.Run();
    }
    // a second click on the icon puts it away. By then it is already going, because the click took the focus from it
    void Toggle() { if (w.IsVisible && !hiding) Hide(); else if (hiding || (DateTime.UtcNow - hidden).TotalMilliseconds < 350) hidden = DateTime.MinValue; else Show(); }
    void Show() {
        Paint(); Place();
        if (!busy && !unseen) { Go(""); core.SetLevel(0); slow = 0; ShowMemory(); ShowApps(); ShowFacts(); Rest(); }   // in the middle of something, or with an answer that nobody has read, it comes back as it was
        unseen = false;
        w.Show(); w.Activate(); Find<Button>("Go").Focus(); tick.Start(); Frames(true);
        Slide(0, 1, 0.24, null);
    }
    void Hide() {
        if (hiding || !w.IsVisible) return;
        hiding = true;
        Slide(28, 0, 0.13, delegate { w.Hide(); hiding = false; hidden = quiet = DateTime.UtcNow; if (!busy) tick.Stop(); Frames(false); });
    }
    void Slide(double y, double opacity, double seconds, Action done) {
        var root = Find<Grid>("Root"); var m = root.RenderTransform as TranslateTransform;
        if (m == null || m.IsFrozen) root.RenderTransform = m = new TranslateTransform(0, 44);
        if (still) { m.BeginAnimation(TranslateTransform.YProperty, null); m.Y = 0; root.Opacity = 1; if (done != null) done(); return; }
        if (opacity == 1) { m.Y = 44; root.Opacity = 0; }
        var ease = new CubicEase { EasingMode = opacity == 1 ? EasingMode.EaseOut : EasingMode.EaseIn };
        var a = new DoubleAnimation(y, TimeSpan.FromSeconds(seconds)) { EasingFunction = ease }; if (done != null) a.Completed += delegate { done(); };
        root.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(opacity, TimeSpan.FromSeconds(seconds)) { EasingFunction = ease });
        m.BeginAnimation(TranslateTransform.YProperty, a);
    }
    // by the clock (on the left if Windows is in Arabic), as big as the text size of Windows asks for and no bigger than the screen
    void Place() {
        var px = System.Windows.Forms.Screen.PrimaryScreen.WorkingArea; var d = VisualTreeHelper.GetDpi(w);   // the scale of now, not the one of when Windows started
        var a = new Rect(px.X / d.DpiScaleX, px.Y / d.DpiScaleY, px.Width / d.DpiScaleX, px.Height / d.DpiScaleY); double k = Math.Min(TextSize(), Math.Min(a.Height / 652, a.Width / 440));
        Find<Grid>("Root").LayoutTransform = new ScaleTransform(k, k); w.Width = 440 * k; w.Height = 652 * k;
        w.Left = System.Globalization.CultureInfo.CurrentUICulture.TextInfo.IsRightToLeft ? a.Left - 8 * k : a.Right - w.Width + 8 * k; w.Top = a.Bottom - w.Height + 8 * k;
    }
    static double TextSize() {
        try { var v = Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Accessibility", "TextScaleFactor", 100); return v is int ? Math.Max(100, Math.Min(225, (int)v)) / 100.0 : 1; }
        catch { return 1; }
    }
    // the colours that the user chose in Windows, in the order of Keys
    static string[] Contrast() {
        string back = SystemColors.WindowColor.ToString(), ink = SystemColors.WindowTextColor.ToString(), mark = SystemColors.HighlightColor.ToString(), on = SystemColors.HighlightTextColor.ToString(), gray = SystemColors.GrayTextColor.ToString();
        return new[] { back, back, ink, back, back, ink, ink, mark, on, ink, gray, ink, ink };
    }
    void Paint() {
        var c = SystemParameters.HighContrast ? Contrast() : Words.Dark() ? DarkC : Light;
        Func<int, Color> col = delegate(int i) { return (Color)ColorConverter.ConvertFromString(c[i]); };
        for (int i = 0; i < Keys.Length; i++) w.Resources[Keys[i]] = new SolidColorBrush(col(i));
        Find<GradientStop>("G0").Color = col(0); Find<GradientStop>("G1").Color = col(1);
        core.Ink = col(5); core.Ink2 = col(6); core.Accent = col(7); core.Bright = col(9); core.Track = col(10); core.Hot = col(11);
        still = core.Still = !SystemParameters.ClientAreaAnimation;
    }

    public Window Build() {
        w = (Window)XamlReader.Parse(Xaml); w.Title = Tray.Title;
        try { w.Icon = BitmapFrame.Create(new Uri(Path.Combine(Tray.App, "assets\\optieleven.ico"))); } catch { }
        core = new Core { Note = T("memoria en uso") };
        if (Words.Rtl) { w.FlowDirection = FlowDirection.RightToLeft; core.FlowDirection = FlowDirection.LeftToRight; }   // the logo is not mirrored
        var cb = Find<Button>("CoreButton"); cb.Content = core; AutomationProperties.SetName(cb, T("Liberar memoria"));
        cb.Click += delegate { if (Find<Button>("Go").IsEnabled) Start("run"); };
        cb.MouseEnter += delegate { core.Hover = Find<Button>("Go").IsEnabled; }; cb.MouseLeave += delegate { core.Hover = false; };
        Paint();
        var card = Find<Border>("Card"); card.SizeChanged += delegate { Find<Grid>("Inside").Clip = new RectangleGeometry(new Rect(0, 0, card.ActualWidth - 2, card.ActualHeight - 2), 19, 19); };   // the 11 leaves behind the edge
        w.PreviewKeyDown += delegate(object s, KeyEventArgs e) { if (e.Key != Key.Escape) return; if (view != "") Go(""); else Hide(); };
        w.Deactivated += delegate { if (!busy) Hide(); };
        w.Closing += delegate(object s, CancelEventArgs e) { e.Cancel = true; Hide(); };   // Alt+F4
        Find<Button>("Go").Click += delegate { Start(Find<Button>("Go").Tag as string ?? "run"); };
        var back = Find<Button>("Back"); back.Content = Arrow(); back.Click += delegate { Go(""); }; AutomationProperties.SetName(back, T("Volver"));
        var gear = Find<Button>("Gear"); gear.Content = Icon("gear-six", 18, "Ink2"); gear.ToolTip = T("Preferencias"); gear.Click += delegate { Go(view == "settings" ? "" : "settings"); }; AutomationProperties.SetName(gear, T("Preferencias"));
        var open = Find<Button>("Panel"); open.Content = Text(T("Abrir panel"), 13, "Ink2"); open.Click += delegate { OpenPage("home"); }; AutomationProperties.SetName(open, T("Abrir panel"));
        Fact("temp", "trash", T("Temporales"), delegate { Go("clean"); });
        Fact("disk", "hard-drive", T("Libres en disco"), delegate { Go("clean"); });
        Fact("startup", "sign-in", T("Al arrancar"), delegate { Go("startup"); });
        Dock("app-window", T("Apps"), delegate { Go("apps"); });
        Dock("stethoscope", T("Revisar"), delegate { Go("check"); });
        Dock("broom", T("Limpiar"), delegate { Go("clean"); });
        Dock("game-controller", T("Jugar"), delegate { Go("play"); });
        Dock("wrench", T("Más"), delegate { Go("tools"); });
        tick = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(300) }; tick.Tick += delegate { Tick(); };
        return w;
    }

    // ---------- drawing: 60 times a second while something flies, 30 while it only breathes, and none when it is hidden
    void Frames(bool on) { if (on == frames) return; frames = on; if (on) CompositionTarget.Rendering += Draw; else CompositionTarget.Rendering -= Draw; }
    bool moving;
    void Draw(object s, EventArgs e) {
        double t = clock.Elapsed.TotalSeconds; if (view != "" || (!moving && t - drawn < (still ? 0.25 : 0.032))) return;
        drawn = t; moving = core.Frame(t);
    }

    // ---------- pieces
    static Dictionary<string, object> icons;
    static UIElement Icon(string name, double size, string brush) {
        try {
            if (icons == null) icons = new JavaScriptSerializer { MaxJsonLength = 8000000 }.Deserialize<Dictionary<string, object>>(File.ReadAllText(Path.Combine(Tray.App, "assets\\icons.json"), Encoding.UTF8));
            var i = (Dictionary<string, object>)icons[name]; double vb = Convert.ToDouble(i["vb"]);
            var p = new System.Windows.Shapes.Path { Data = Geometry.Parse((string)i["d"]) }; p.SetResourceReference(System.Windows.Shapes.Shape.FillProperty, brush);
            var c = new Canvas { Width = vb, Height = vb }; c.Children.Add(p);
            return new Viewbox { Width = size, Height = size, Child = c, FlowDirection = FlowDirection.LeftToRight };
        }
        catch { return new Border { Width = size, Height = size }; }   // without the file the names are still there
    }
    static UIElement Arrow() {
        var p = new System.Windows.Shapes.Polyline { Points = new PointCollection { new Point(8, 1), new Point(1, 8), new Point(8, 15) }, StrokeThickness = 2, StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round };
        p.SetResourceReference(System.Windows.Shapes.Shape.StrokeProperty, "Ink"); return p;
    }
    static TextBlock Text(string text, double size, string brush) {
        var t = new TextBlock { Text = text, FontSize = size, TextWrapping = TextWrapping.Wrap }; t.SetResourceReference(TextBlock.ForegroundProperty, brush); return t;
    }
    void Fact(string key, string icon, string name, Action click) {
        var n = Text("...", 16, "Ink"); n.FontWeight = FontWeights.SemiBold; n.TextAlignment = TextAlignment.Center; facts[key] = n;
        var d = Text(name, 12, "Ink2"); d.TextAlignment = TextAlignment.Center;
        var s = new StackPanel(); s.Children.Add(n); s.Children.Add(d);
        var b = new Button { Content = s, Padding = new Thickness(2, 5, 2, 5) }; AutomationProperties.SetName(b, name); b.Click += delegate { click(); };
        Find<UniformGrid>("Facts").Children.Add(b);
    }
    void Dock(string icon, string name, Action click) {
        var s = new StackPanel(); s.Children.Add(Icon(icon, 22, "Accent"));
        var t = Text(name, 11.5, "Ink"); t.TextAlignment = TextAlignment.Center; t.Margin = new Thickness(0, 5, 0, 0); s.Children.Add(t);
        var b = new Button { Content = s, Padding = new Thickness(0, 8, 0, 7) }; AutomationProperties.SetName(b, name); b.Click += delegate { click(); };
        if (!still) {   // it comes up a little under the mouse
            b.MouseEnter += delegate { Grow(b, 1.08); }; b.MouseLeave += delegate { Grow(b, 1); };
        }
        Find<UniformGrid>("Dock").Children.Add(b);
    }
    static void Grow(Button b, double k) {
        var m = b.RenderTransform as ScaleTransform; if (m == null || m.IsFrozen) b.RenderTransform = m = new ScaleTransform(1, 1);
        var a = new DoubleAnimation(k, TimeSpan.FromSeconds(0.16)) { EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut } };
        m.BeginAnimation(ScaleTransform.ScaleXProperty, a); m.BeginAnimation(ScaleTransform.ScaleYProperty, a);
    }
    void OpenPage(string page) { Tray.OpenPanel(page); Hide(); }

    // ---------- the views
    void Go(string to) {
        view = to; var list = Find<StackPanel>("List"); list.Children.Clear();
        FrameworkElement home = Find<StackPanel>("Home"), sub = Find<Grid>("Sub"), on = to == "" ? home : sub;
        home.Visibility = to == "" ? Visibility.Visible : Visibility.Collapsed; sub.Visibility = to == "" ? Visibility.Collapsed : Visibility.Visible;
        Find<Button>("Back").Visibility = sub.Visibility; Find<Button>("Panel").Visibility = home.Visibility;
        Find<TextBlock>("Where").Text = to == "apps" ? T("Apps abiertas") : to == "tools" ? T("Más herramientas") : to == "settings" ? T("Preferencias") : to == "clean" ? T("Limpiar") : to == "play" ? T("Jugar") : to == "check" ? T("Revisar mi PC") : to == "startup" ? T("Se abren con Windows") : "OptiEleven";
        if (to == "apps") ListApps(); else if (to == "tools") ListTools(); else if (to == "settings") ListSettings(); else if (to == "clean") ListClean(); else if (to == "play") ListPlay(); else if (to == "check") ListCheck(); else if (to == "startup") ListStartup();
        Find<ScrollViewer>("Scroll").ScrollToTop();
        if (to != "") Find<Button>("Back").Focus();
        if (still || !w.IsVisible) return;
        var m = new TranslateTransform(to == "" ? -26 : 26, 0); on.RenderTransform = m; var ease = new CubicEase { EasingMode = EasingMode.EaseOut };
        m.BeginAnimation(TranslateTransform.XProperty, new DoubleAnimation(0, TimeSpan.FromSeconds(0.2)) { EasingFunction = ease });
        on.BeginAnimation(UIElement.OpacityProperty, new DoubleAnimation(0, 1, TimeSpan.FromSeconds(0.2)));
    }
    void Title(string text, string note) {
        var list = Find<StackPanel>("List");
        var t = Text(text, 13, "Ink"); t.FontWeight = FontWeights.SemiBold; t.Margin = new Thickness(12, list.Children.Count == 0 ? 4 : 20, 12, note == "" ? 4 : 0); list.Children.Add(t);
        if (note != "") { var n = Text(note, 12, "Ink2"); n.Margin = new Thickness(12, 1, 12, 4); list.Children.Add(n); }
    }
    static DockPanel Row(UIElement icon, string name, string note) {
        var d = new DockPanel(); if (icon != null) { var i = new Border { Width = 32, Child = icon, Margin = new Thickness(0, 0, 10, 0) }; DockPanel.SetDock(i, System.Windows.Controls.Dock.Left); d.Children.Add(i); }
        var s = new StackPanel { VerticalAlignment = VerticalAlignment.Center }; var n = Text(name, 14, "Ink"); n.TextWrapping = TextWrapping.NoWrap; n.TextTrimming = TextTrimming.CharacterEllipsis; s.Children.Add(n);
        if (note != "") s.Children.Add(Text(note, 12, "Ink2"));
        d.Children.Add(s); return d;
    }
    void Item(string icon, string name, string note, Action click) {
        var b = new Button { Content = Row(Icon(icon, 20, "Accent"), name, note), HorizontalContentAlignment = HorizontalAlignment.Stretch, Padding = new Thickness(6, 9, 12, 9) };
        AutomationProperties.SetName(b, name); b.Click += delegate { click(); }; Find<StackPanel>("List").Children.Add(b);
    }
    CheckBox Switch(string name, string note, bool on, bool can, Action<bool> set) {
        var b = new CheckBox { Content = Row(null, name, note), IsChecked = on, IsEnabled = can }; AutomationProperties.SetName(b, name);
        // not Click: a screen reader changes it without one
        bool undo = false; RoutedEventHandler change = delegate {
            if (undo) return;
            try { set(b.IsChecked == true); } catch (Exception e) { undo = true; b.IsChecked = !b.IsChecked; undo = false; MessageBox.Show(e.Message, Tray.Title, MessageBoxButton.OK, MessageBoxImage.Warning); }
        };
        b.Checked += change; b.Unchecked += change;
        Find<StackPanel>("List").Children.Add(b); return b;
    }

    void ListTools() {
        Title("OptiEleven", "");
        Item("pulse", T("Medir FPS"), T("Un minuto de juego y sabes qué lo frena"), delegate { Go("play"); });
        Item("files", T("Archivos grandes y repetidos"), T("Lo que más ocupa, también en Descargas"), delegate { OpenPage("bigfiles"); });
        Item("wrench", T("Windows va mal"), T("Sonido, red, iconos, actualizaciones..."), delegate { OpenPage("repair"); });
        Item("shield-check", T("¿Este archivo es seguro?"), T("Lo miran Defender y VirusTotal"), delegate { OpenPage("filecheck"); });
        Item("trash", T("Desinstalar del todo"), T("Con los restos que deja cada programa"), delegate { OpenPage("uninstall"); });
        Item("download-simple", T("Instalar apps"), T("Varias de una vez, sin asistentes"), delegate { OpenPage("install"); });
        Title("Windows", "");
        Item("scissors", T("Captura de pantalla"), "", delegate { Hide(); Shell("ms-screenclip:"); });
        Item("record", T("Grabar la pantalla"), "", delegate { Hide(); Shell("ms-screenclip:?type=recording"); });
        Item("chart-line-up", T("Administrador de tareas"), "", delegate { Hide(); Shell("taskmgr.exe"); });
        Item("speaker-high", T("Volumen de cada app"), "", delegate { Hide(); Shell("ms-settings:apps-volume"); });
        Item("moon", T("Luz nocturna"), "", delegate { Hide(); Shell("ms-settings:nightlight"); });
        Item("chat-teardrop-text", T("Subtítulos en directo"), "", delegate { Hide(); Shell("LiveCaptions.exe"); });
    }
    static void Shell(string what) {
        ThreadPool.QueueUserWorkItem(delegate { try { Process.Start(new ProcessStartInfo(what) { UseShellExecute = true, WorkingDirectory = Environment.SystemDirectory }); } catch (Win32Exception) { } });
    }

    void ListSettings() {
        bool can = Admin.HasTask();
        Title(T("Liberar memoria"), "");
        Switch(T("Hacerlo solo cuando haga falta"), can ? T("Cuando la memoria pasa del 85 %, como mucho cada media hora y nunca con un juego a pantalla completa. No cierra nada.") : T("Necesita que OptiEleven se abra sin pedir permiso: abre el panel una vez."), can && Tray.Auto, can, delegate(bool v) { Tray.Auto = v; });
        Title(T("Este icono"), "");
        var st = Environment.GetFolderPath(Environment.SpecialFolder.Startup);
        Switch(T("Abrir al iniciar Windows"), T("Solo el icono: el panel no se abre."), File.Exists(Tray.StartupLink(st)), true, delegate(bool v) { Tray.SetStartup(st, v); });
        Switch(T("Abrir con Ctrl + Alt + B"), T("Abre esta ventana desde cualquier sitio, también jugando en ventana sin bordes."), Tray.Keys, true, delegate(bool v) { Tray.Keys = v; });
        Title(T("Se cierran al liberar memoria"), T("Las que marques, si están abiertas. Se cierran sin preguntar: guarda antes lo que tengas a medias."));
        LoadApps();
        foreach (var a in apps) { var n = a.Name; Switch(T(n), T(a.Desc), Marked(a), true, delegate(bool v) { choice[n] = v; Tray.SaveChoice(n, v); }); }
    }
    void LoadApps() {
        if (choice == null) choice = Tray.ReadChoice();
        if (apps == null) { apps = new List<Tray.BoostApp>(); try { apps = Tray.ReadApps(File.ReadAllText(Path.Combine(Tray.App, "tools\\booster\\engine.ps1"), Encoding.UTF8)); } catch { } }
    }
    bool Marked(Tray.BoostApp a) { return choice.ContainsKey(a.Name) ? choice[a.Name] : a.On; }

    // ---------- the open apps: what has a window, with all its processes together. Close asks the app, as its X does: it is never ended
    class OpenApp { public string Name, Path; public double Memory; public List<int> Windows = new List<int>(); }
    static readonly HashSet<string> Never = new HashSet<string>(StringComparer.OrdinalIgnoreCase) { "explorer", "OptiEleven", "OptiEleven-Tray", "msedgewebview2", "TextInputHost", "ApplicationFrameHost", "ShellExperienceHost", "SearchHost", "StartMenuExperienceHost", "LockApp" };
    static List<OpenApp> OpenApps() {
        int session = Process.GetCurrentProcess().SessionId; var r = new List<OpenApp>();
        foreach (var g in Process.GetProcesses().Where(p => p.SessionId == session && !Never.Contains(p.ProcessName)).GroupBy(p => p.ProcessName, StringComparer.OrdinalIgnoreCase)) {
            var a = new OpenApp { Name = g.Key }; string title = "";
            foreach (var p in g) {
                try { a.Memory += p.WorkingSet64; if (p.MainWindowHandle != IntPtr.Zero && p.MainWindowTitle != "") { a.Windows.Add(p.Id); title = p.MainWindowTitle; if (a.Path == null) a.Path = p.MainModule.FileName; } } catch { }
                p.Dispose();
            }
            if (a.Windows.Count == 0 || a.Memory < 4 << 20) continue;   // that little: an app of the Store that Windows keeps asleep
            try { if (a.Path != null) { var d = FileVersionInfo.GetVersionInfo(a.Path).FileDescription; if (!string.IsNullOrWhiteSpace(d) && d.Length < 40) a.Name = d.Trim(); } } catch { }
            if (a.Name.StartsWith(g.Key, StringComparison.OrdinalIgnoreCase) && g.Key.Contains(".") && title.Length < 30) a.Name = title;   // "WhatsApp.Root"
            r.Add(a);
        }
        return r.OrderByDescending(a => a.Memory).ToList();
    }
    static UIElement Picture(string path) {
        try { using (var i = System.Drawing.Icon.ExtractAssociatedIcon(path)) { var b = Imaging.CreateBitmapSourceFromHIcon(i.Handle, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions()); b.Freeze(); return new Image { Source = b, Width = 24, Height = 24 }; } }
        catch { return Icon("app-window", 22, "Ink2"); }
    }
    void ListApps() {
        var list = Find<StackPanel>("List"); var wait = Text(T("Un momento..."), 13, "Ink2"); wait.Margin = new Thickness(12, 4, 12, 0); list.Children.Add(wait);
        ThreadPool.QueueUserWorkItem(delegate {
            var open = OpenApps();
            w.Dispatcher.BeginInvoke(new Action(delegate {
                if (view != "apps") return;
                list.Children.Clear();
                Title(open.Count == 0 ? T("No hay ninguna app abierta.") : T("La que más memoria usa, primero"), open.Count == 0 ? "" : T("Cerrar es como pulsar su X: si tiene algo sin guardar, te pregunta."));
                foreach (var a in open) AppRow(list, a);
            }));
        });
    }
    void AppRow(StackPanel list, OpenApp a) {
        var row = Row(Picture(a.Path), a.Name, Tray.Size(a.Memory)); row.Margin = new Thickness(6, 7, 6, 7);
        var b = new Button { Content = Text(T("Cerrar"), 13, "Accent"), Padding = new Thickness(12, 6, 12, 6) }; AutomationProperties.SetName(b, T("Cerrar") + " " + a.Name);
        DockPanel.SetDock(b, System.Windows.Controls.Dock.Right); row.Children.Insert(0, b); list.Children.Add(row);
        b.Click += delegate {
            b.IsEnabled = false;
            ThreadPool.QueueUserWorkItem(delegate {
                foreach (var id in a.Windows) try { using (var p = Process.GetProcessById(id)) p.CloseMainWindow(); } catch { }
                bool gone = false;
                for (int i = 0; i < 25 && !gone; i++) { Thread.Sleep(200); gone = !a.Windows.Any(Alive); }
                w.Dispatcher.BeginInvoke(new Action(delegate {
                    if (gone) { if (still) { list.Children.Remove(row); return; } var f = new DoubleAnimation(0, TimeSpan.FromSeconds(0.18)); f.Completed += delegate { list.Children.Remove(row); }; row.BeginAnimation(UIElement.OpacityProperty, f); }
                    else { b.IsEnabled = true; ((TextBlock)((StackPanel)row.Children[2]).Children[1]).Text = T("Sigue abierta: mira si te pregunta algo."); }
                }));
            });
        };
    }
    static bool Alive(int id) { try { using (var p = Process.GetProcessById(id)) return !p.HasExited && p.MainWindowHandle != IntPtr.Zero; } catch { return false; } }

    // ---------- the facts of this PC
    static string DiskText() { try { return Tray.Size(new DriveInfo(Path.GetPathRoot(Environment.SystemDirectory)).AvailableFreeSpace); } catch { return "-"; } }
    // what Task Manager shows as enabled: Windows notes a disabled one with an odd first byte in StartupApproved
    public class StartApp { public string Name, Value, Approved; public bool User, On; }
    public static List<StartApp> StartApps() {
        var all = new List<StartApp>(); const string run = @"Software\Microsoft\Windows\CurrentVersion\Run", ok = @"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\";
        Microsoft.Win32.RegistryKey me = Microsoft.Win32.Registry.CurrentUser, pc = Microsoft.Win32.Registry.LocalMachine;
        foreach (var k in new[] { new { Hive = me, Key = run, Ok = ok + "Run" }, new { Hive = pc, Key = run, Ok = ok + "Run" }, new { Hive = pc, Key = @"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run", Ok = ok + "Run32" } })
            try { using (var r = k.Hive.OpenSubKey(k.Key)) using (var a = k.Hive.OpenSubKey(k.Ok)) if (r != null) foreach (var v in r.GetValueNames()) if (v != "") all.Add(new StartApp { Name = Friendly(v, "" + r.GetValue(v)), Value = v, Approved = k.Ok, User = k.Hive == me, On = Enabled(a, v) }); } catch { }
        foreach (var f in new[] { new { Dir = Environment.SpecialFolder.Startup, Hive = me }, new { Dir = Environment.SpecialFolder.CommonStartup, Hive = pc } })
            try {
                using (var a = f.Hive.OpenSubKey(ok + "StartupFolder")) foreach (var x in Directory.GetFiles(Environment.GetFolderPath(f.Dir))) {
                    var n = Path.GetFileName(x); if (!n.Equals("desktop.ini", StringComparison.OrdinalIgnoreCase)) all.Add(new StartApp { Name = Path.GetFileNameWithoutExtension(n), Value = n, Approved = ok + "StartupFolder", User = f.Hive == me, On = Enabled(a, n) });
                }
            }
            catch { }
        return all;
    }
    // "com.company.app" is the name of the registry; the program says how it is called
    public static string Friendly(string name, string command) {
        try {
            var m = System.Text.RegularExpressions.Regex.Match(Environment.ExpandEnvironmentVariables(command), "\\A\\s*(?:\"([^\"]+)\"|(.+?\\.exe)(?=\\s|\\z))", System.Text.RegularExpressions.RegexOptions.IgnoreCase);
            var d = FileVersionInfo.GetVersionInfo(m.Groups[1].Success ? m.Groups[1].Value : m.Groups[2].Value).FileDescription; if (!string.IsNullOrWhiteSpace(d) && d.Trim().Length < 40) return d.Trim();
        }
        catch { }
        return name;
    }
    public static int CountStartup() { return StartApps().Count(a => a.On); }
    // the switch of Task Manager, for what is only of this user. The same bytes as Set-StartupApproved (tools\startup\engine.ps1)
    public static byte[] ApprovedBytes(bool on) { var b = new byte[12]; b[0] = (byte)(on ? 2 : 3); if (!on) BitConverter.GetBytes(DateTime.Now.ToFileTime()).CopyTo(b, 4); return b; }
    static bool Enabled(Microsoft.Win32.RegistryKey approved, string name) {
        var b = approved == null ? null : approved.GetValue(name) as byte[]; return b == null || b.Length == 0 || b[0] % 2 == 0;
    }
    // what Cleanup would delete in the temp folder of the user: the same rule as Get-CleanTree -Old (tools/cleanup/engine.ps1).
    // Each entry of dir counts whole or not at all: nothing if part of it is from the last 24 hours, cannot be read or is running
    public static long FolderSize(string dir) {
        long n = 0; var limit = DateTime.UtcNow.AddHours(-24); FileSystemInfo[] units;
        try {
            var root = new DirectoryInfo(dir); if (root.Parent == null || (root.Attributes & FileAttributes.ReparsePoint) != 0) return 0;
            units = root.GetFileSystemInfos();
        } catch { return 0; }
        foreach (var u in units) {
            long size = 0; var todo = new Stack<FileSystemInfo>(); todo.Push(u);
            try {
                while (todo.Count > 0) {
                    var e = todo.Pop();
                    if (e.LastWriteTimeUtc > limit || e.CreationTimeUtc > limit) { size = 0; break; }
                    if ((e.Attributes & FileAttributes.ReparsePoint) != 0) continue;
                    var d = e as DirectoryInfo;
                    if (d != null) { foreach (var x in d.GetFileSystemInfos()) todo.Push(x); continue; }
                    var ext = e.Extension.ToLowerInvariant();
                    if (ext == ".exe" || ext == ".dll") try { File.Open(e.FullName, FileMode.Open, FileAccess.ReadWrite, FileShare.ReadWrite | FileShare.Delete).Dispose(); } catch (UnauthorizedAccessException) { }
                    size += ((FileInfo)e).Length;
                }
            } catch { size = 0; }
            n += size;
        }
        return n;
    }
    void ShowFacts() {
        facts["disk"].Text = DiskText(); facts["startup"].Text = CountStartup().ToString();
        ThreadPool.QueueUserWorkItem(delegate { long n = FolderSize(Path.GetTempPath()); w.Dispatcher.BeginInvoke(new Action(delegate { facts["temp"].Text = Tray.Size(n); })); });
    }
    Tray.MemStatus memory;
    void ShowMemory() {
        var m = new Tray.MemStatus(); m.Length = (uint)Marshal.SizeOf(m);
        if (Tray.GlobalMemoryStatusEx(ref m)) { memory = m; core.SetLevel(1 - (double)m.Free / m.Total); }
    }
    // what is open now of the list of apps that Boost closes. A game session of the panel (or a boost before) is ended first, as in the panel
    void ShowApps() {
        LoadApps(); close.Clear();
        foreach (var a in apps) if (Marked(a) && a.Proc.Any(n => { var p = Process.GetProcessesByName(n); foreach (var x in p) x.Dispose(); return p.Length > 0; })) close.Add(a.Name);
    }
    // the sentence under the logo when nothing is going on
    void Rest() {
        bool open = File.Exists(BoostFile);   // never read: that could get in the way of the panel writing it
        double m = memory.Total == 0 ? 0 : 1 - (double)memory.Free / memory.Total;
        Find<TextBlock>("Head").Text = open ? T("Hay apps apartadas") : m >= 0.85 ? T("Tu PC va justo de memoria") : m >= 0.6 ? T("Tu PC va bien") : T("Tu PC va suelto");
        Find<TextBlock>("Say").Text = open ? T("Al terminar vuelven a abrirse las que cerró Boost.") : string.Format(T("{0} de {1} en uso."), Tray.Size(memory.Total - memory.Free), Tray.Size(memory.Total)) + (close.Count == 0 ? "" : " " + string.Format(close.Count == 1 ? T("Se cerrará {0}.") : T("Se cerrarán: {0}."), string.Join(", ", close.Select(T))));
        var go = Find<Button>("Go"); go.Content = open ? T("Terminar y restaurar") : T("Liberar memoria"); go.Tag = open ? "undo" : "run"; AutomationProperties.SetName(go, (string)go.Content);
    }

    // ---------- freeing it
    void Busy(bool on) { busy = on; Find<Button>("Go").IsEnabled = !on; Find<UniformGrid>("Facts").IsEnabled = !on; if (on) core.Hover = false; }
    void Say(string head, string text) { Find<TextBlock>("Head").Text = head; Find<TextBlock>("Say").Text = text; }
    void Start(string what) {
        ShowApps();
        var args = new List<string> { "-QuickBoost", what }; if (what == "run" && close.Count > 0 && !File.Exists(BoostFile)) { args.Add("-CloseApps"); args.Add(string.Join(",", close)); }
        Say(what == "undo" ? T("Devolviendo todo...") : T("Despegando..."), ""); core.Launch(); moving = true;
        Call(args, delegate(Dictionary<string, object> r, string err) { var s = r == null ? Failed(err) : Summary(r, what); End(s[0], s[1]); });
    }
    static string[] Failed(string err) { return err == null ? new[] { T("No se pudo completar"), T("Abre OptiEleven y mira Actividad.") } : new[] { T("No se ha hecho nada"), err }; }
    // asks the elevated process (OptiEleven\Quick.ps1) for something. One at a time: what is asked meanwhile waits
    void Call(List<string> args, Action<Dictionary<string, object>, string> then) {
        if (busy) { next = delegate { Call(args, then); }; return; }
        token = Guid.NewGuid().ToString("N"); worker = null; done = then; Busy(true); if (!tick.IsEnabled) tick.Start();
        var all = args.Concat(new[] { "-BoostToken", token }).ToArray();
        // on another thread: if Windows asks for administrator, this only comes back with the answer
        ThreadPool.QueueUserWorkItem(delegate {
            object p = null; string err = null;
            try { p = Admin.RunTask(all) ?? (object)Admin.Ask(all); }
            catch (Win32Exception e) { err = e.NativeErrorCode == 1223 ? T("No has dado permiso de administrador: no se ha cambiado nada.") : e.Message; }
            w.Dispatcher.BeginInvoke(new Action(delegate { if (p == null) Finish(null, err ?? T("No se pudo completar. Abre OptiEleven y mira Actividad.")); else worker = p; }));
        });
    }
    void Finish(Dictionary<string, object> r, string err) {
        worker = null; Busy(false); quiet = DateTime.UtcNow; unseen = !w.IsVisible; done(r, err);
        if (!w.IsVisible) tick.Stop();
        // the user went to another window meanwhile: it goes away by itself after a while
        else if (!w.IsActive) { var t = new DispatcherTimer { Interval = TimeSpan.FromSeconds(8) }; t.Tick += delegate { t.Stop(); if (!w.IsActive && !busy) Hide(); }; t.Start(); }
        var n = next; next = null; if (n != null) n();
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
    // a title and a sentence
    public static string[] Summary(Dictionary<string, object> r, string action) {
        if (r["Error"] is string && (string)r["Error"] != "") return new[] { T("No se pudo completar"), (string)r["Error"] };
        if (action == "undo") return Convert.ToBoolean(r["Left"]) ? new[] { T("No todo se pudo restaurar"), T("Vuelve a probar o reinicia el equipo.") } : new[] { T("Todo vuelve a como estaba"), "" };
        double ram = Convert.ToDouble(r["Ram"]), disk = Convert.ToDouble(r["Disk"]); int apps = Convert.ToInt32(r["Apps"]);
        return new[] { ram < 1 << 20 ? T("Ya estaba todo libre") : string.Format(T("{0} más de memoria libre"), Tray.Size(ram)),
            (disk < 1 << 20 ? "" : string.Format(T("{0} de basura borrados."), Tray.Size(disk)) + " ") + (apps == 0 ? "" : apps == 1 ? T("Una app cerrada.") : string.Format(T("{0} apps cerradas."), apps)) };
    }
    void End(string head, string text) {
        core.Land(); ShowMemory(); ShowApps(); ShowFacts(); Rest(); Say(head, text);
        if (view == "") Find<Button>("Go").Focus();
    }
    static bool Ended(object p) { var q = p as Process; if (q == null) return Admin.Ended(p); try { return q.HasExited; } catch { return true; } }
    void Tick() {
        if (worker == null) { if (!busy && ++slow % 4 == 0) ShowMemory(); return; }
        ShowMemory();
        bool ended = Ended(worker); var r = ReadResult(ResultFile, token); bool ok = r != null && Convert.ToBoolean(r["Done"]);
        if (r != null && !ok) { var line = view == "" ? Find<TextBlock>("Say") : stage; if (line != null && (string)r["Stage"] != "") line.Text = (string)r["Stage"]; }
        if (ok) Finish(r, null); else if (ended) Finish(null, null);
    }
}
