// OptiEleven-Setup.exe - installs OptiEleven for this user with one click and opens it. It carries the OptiEleven.zip of its release, so
// it downloads nothing, and it needs no administrator rights. What it does is in OptiEleven\Setup.ps1, readable text inside that zip.
// The panel asks for administrator once, when it opens the first time: then it goes to Program Files and doesn't ask again (OptiEleven\Admin.ps1).
//   -Quiet       no window: installs and does not open (for winget and scripts). Exit code 0 if it went well.
//   -Uninstall   takes OptiEleven out; Settings > Apps runs it (a copy stays in %LOCALAPPDATA%\OptiEleven\Uninstall.exe).
// Built by build/Build.ps1 with the C# compiler that ships with .NET Framework 4.8.
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Management.Automation;
using System.Management.Automation.Runspaces;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
[assembly: AssemblyTitle("OptiEleven Setup")]
[assembly: AssemblyProduct("OptiEleven")]
[assembly: AssemblyCompany("OptiEleven")]
[assembly: AssemblyDescription("Installs OptiEleven for this user")]

static class Setup {
    static readonly string Me = Assembly.GetExecutingAssembly().Location;
    static readonly string Home = Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA") ?? Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "OptiEleven");
    static readonly string Final = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "OptiEleven\\app");
    static string App = Path.Combine(Home, "app");
    static readonly bool Es = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "es";
    static string T(string es, string en) { return Es ? es : en; }

    [STAThread]
    static int Main(string[] args) {
        bool quiet = args.Any(a => a.Equals("-Quiet", StringComparison.OrdinalIgnoreCase)), remove = args.Any(a => a.Equals("-Uninstall", StringComparison.OrdinalIgnoreCase));
        bool first;
        using (var one = new Mutex(true, @"Local\OptiEleven-Setup", out first)) {
            if (!first) return 3;   // a second click while the first one works
            if (remove && File.Exists(Path.Combine(Final, "OptiEleven.exe")))   // it takes itself out
                try { Process.Start(new ProcessStartInfo(Path.Combine(Final, "OptiEleven.exe"), "-Uninstall" + (quiet ? " -Quiet" : "")) { UseShellExecute = true }); return 0; } catch (Win32Exception) { return 1; }
            if (quiet) try { string r = Work(remove); return r == "open" ? 2 : 0; } catch (Exception e) { Console.Error.WriteLine(e.Message); return 1; }
            return new SetupWindow(remove).Run();
        }
    }

    // 'installed', 'newer', 'open' or 'removed'; throws with the reason if it could not
    public static string Work(bool remove) {
        // beside the app, so that putting it in place is a rename on the same disk
        string work = Path.Combine(remove ? Path.GetTempPath() : Home, "optieleven-setup-" + Guid.NewGuid().ToString("N"));
        try {
            Unpack(work);
            if (remove && Me.StartsWith(Home + "\\", StringComparison.OrdinalIgnoreCase))   // Windows lets a running program be moved, not deleted
                try { File.Move(Me, Path.Combine(Path.GetTempPath(), "optieleven-uninstall-" + Guid.NewGuid().ToString("N") + ".exe")); } catch (IOException) { }
            var iss = InitialSessionState.CreateDefault();
            iss.ExecutionPolicy = Microsoft.PowerShell.ExecutionPolicy.Bypass;   // this process only
            using (var rs = RunspaceFactory.CreateRunspace(iss)) {
                rs.Open();
                using (var ps = PowerShell.Create()) {
                    ps.Runspace = rs;
                    ps.AddScript(@"param($From, $App, $Setup, $Remove, $Final)
$ErrorActionPreference = 'Stop'
foreach ($f in 'Update.ps1', 'Desktop.ps1', 'Admin.ps1', 'Setup.ps1') { . (Join-Path $From $f) }
[void][Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Join-Path $From 'native\OptiEleven.Native.dll')))
if ($Remove) { return Uninstall-OECopy $App }
$there = Get-OEVersionAt $Final
if ($there -and -not (Test-OENewer (Get-OEVersionAt $From) $there)) { return 'there' }   # already in Program Files: only to open it
$r = Install-OECopy $From $App
if ($r -eq 'installed') { Register-OEUninstall $App $Setup; [void](Set-OEStartMenu $App) }
$r").AddArgument(Path.Combine(work, "OptiEleven")).AddArgument(App).AddArgument(Me).AddArgument(remove).AddArgument(Final);
                    string r = ps.Invoke().Select(o => "" + o).LastOrDefault() ?? "";
                    if (r == "there") { App = Final; r = "installed"; }
                    return r;
                }
            }
        }
        finally { try { Directory.Delete(work, true); } catch (IOException) { } catch (UnauthorizedAccessException) { } }
    }

    static void Unpack(string dir) {
        string root = Directory.CreateDirectory(dir).FullName + "\\";
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("OptiEleven.zip"))
        using (var zip = new ZipArchive(s, ZipArchiveMode.Read))
            foreach (var e in zip.Entries) {
                string f = Path.GetFullPath(Path.Combine(root, e.FullName.Replace('/', '\\')));
                if (!f.StartsWith(root, StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException(e.FullName);
                if (e.Name == "") { Directory.CreateDirectory(f); continue; }
                Directory.CreateDirectory(Path.GetDirectoryName(f));
                e.ExtractToFile(f);
            }
    }

    class SetupWindow {
        [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int val, int size);
        // the colors of the panel ($Themes in OptiEleven.ps1)
        static readonly string[] Keys = { "Paper", "Card", "CardEdge", "Ink", "Ink2", "Accent", "AccentInk", "Track" };
        static readonly string[] Light = { "#f3f3f3", "#ffffff", "#d5d5d5", "#1a1a1a", "#5c5c5c", "#0d7a72", "#ffffff", "#d9e2e0" };
        static readonly string[] Dark = { "#202020", "#2d2d2d", "#4a4a4a", "#ffffff", "#cfcfcf", "#4cc3b6", "#00201d", "#3a4442" };
        const string Xaml = @"
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'
        Title='OptiEleven' Width='440' SizeToContent='Height' ResizeMode='CanMinimize' WindowStartupLocation='CenterScreen'
        FontFamily='Segoe UI Variable Text, Segoe UI' FontSize='14' Background='{DynamicResource Paper}' Foreground='{DynamicResource Ink}' UseLayoutRounding='True'>
  <Window.Resources>
    <Style TargetType='Button'>
      <Setter Property='Foreground' Value='{DynamicResource Ink}'/><Setter Property='Background' Value='{DynamicResource Card}'/><Setter Property='BorderBrush' Value='{DynamicResource CardEdge}'/>
      <Setter Property='MinHeight' Value='36'/><Setter Property='Margin' Value='0,0,8,0'/><Setter Property='Visibility' Value='Collapsed'/>
      <Setter Property='Template'><Setter.Value><ControlTemplate TargetType='Button'>
        <Border x:Name='B' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='1' CornerRadius='4' Padding='18,0'>
          <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/></Border>
        <ControlTemplate.Triggers>
          <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='B' Property='Opacity' Value='0.88'/></Trigger>
          <Trigger Property='IsKeyboardFocused' Value='True'><Setter TargetName='B' Property='BorderBrush' Value='{DynamicResource Ink}'/></Trigger>
        </ControlTemplate.Triggers></ControlTemplate></Setter.Value></Setter>
    </Style>
  </Window.Resources>
  <StackPanel Margin='28,26,28,28'>
    <DockPanel>
      <Image x:Name='Logo' Width='52' Height='52' Margin='0,0,18,0' VerticalAlignment='Top'/>
      <StackPanel>
        <TextBlock x:Name='Head' FontFamily='Segoe UI Variable Display, Segoe UI' FontSize='20' FontWeight='SemiBold' TextWrapping='Wrap'/>
        <TextBlock x:Name='Say' Foreground='{DynamicResource Ink2}' TextWrapping='Wrap' Margin='0,4,0,0' LineHeight='20'/>
      </StackPanel>
    </DockPanel>
    <ProgressBar x:Name='Bar' Height='4' Margin='0,24,0,0' IsIndeterminate='True' BorderThickness='0' Background='{DynamicResource Track}' Foreground='{DynamicResource Accent}'/>
    <StackPanel x:Name='Row' Orientation='Horizontal' Margin='0,24,0,0' Visibility='Collapsed'>
      <Button x:Name='Yes' IsDefault='True' FontWeight='SemiBold' Background='{DynamicResource Accent}' BorderBrush='{DynamicResource Accent}' Foreground='{DynamicResource AccentInk}'/>
      <Button x:Name='No' IsCancel='True'/>
    </StackPanel>
  </StackPanel>
</Window>";
        readonly Window w; readonly bool remove; Action yes; int code = 1; bool busy;
        E Get<E>(string n) where E : class { return w.FindName(n) as E; }

        public SetupWindow(bool remove) {
            this.remove = remove;
            w = (Window)XamlReader.Parse(Xaml);
            object light = Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 1);
            bool dark = light is int && (int)light == 0;
            for (int i = 0; i < Keys.Length; i++) w.Resources[Keys[i]] = new SolidColorBrush((Color)ColorConverter.ConvertFromString((dark ? Dark : Light)[i]));
            using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("icon.png")) w.Icon = Get<Image>("Logo").Source = BitmapFrame.Create(s, BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
            w.SourceInitialized += delegate { int on = dark ? 1 : 0; DwmSetWindowAttribute(new WindowInteropHelper(w).Handle, 20, ref on, 4); };
            w.Closing += (s, e) => { if (busy) e.Cancel = true; };   // a moment later it is done; half an install would be worse
            Get<Button>("Yes").Click += delegate { if (yes != null) yes(); };
            Get<Button>("No").Click += delegate { w.Close(); };
        }

        public int Run() {
            if (remove) Ask(T("¿Quitar OptiEleven?", "Remove OptiEleven?"),
                T("Se quitan el programa y sus ajustes guardados. Los cambios que hizo en Windows se quedan: si quieres deshacerlos, cancela, abre OptiEleven y entra en Historial.",
                  "The program and its saved settings go. The changes it made in Windows stay: to undo them, cancel, open OptiEleven and go to History."), T("Quitar", "Remove"), Start, T("Cancelar", "Cancel"));
            else w.Loaded += delegate { Start(); };
            w.ShowDialog();
            return code;
        }

        // one screen: a title, a sentence, and up to two buttons (none while it works)
        void Ask(string head, string say, string yesText, Action onYes, string noText) {
            Get<TextBlock>("Head").Text = head; Get<TextBlock>("Say").Text = say; yes = onYes;
            Button y = Get<Button>("Yes"), n = Get<Button>("No");
            y.Content = yesText; y.Visibility = yesText == null ? Visibility.Collapsed : Visibility.Visible;
            n.Content = noText; n.Visibility = noText == null ? Visibility.Collapsed : Visibility.Visible;
            bool working = yesText == null && noText == null;
            Get<StackPanel>("Row").Visibility = working ? Visibility.Collapsed : Visibility.Visible;
            Get<ProgressBar>("Bar").Visibility = working ? Visibility.Visible : Visibility.Collapsed;
            if (yesText != null) y.Focus(); else if (noText != null) n.Focus();
        }

        void Start() {
            Ask(remove ? T("Quitando OptiEleven", "Removing OptiEleven") : T("Instalando OptiEleven", "Installing OptiEleven"),
                remove ? T("Un momento.", "One moment.") : T("Se abre solo al terminar. Windows te pedirá permiso una sola vez.", "It opens when it finishes. Windows will ask for permission only once."), null, null, null);
            busy = true;
            var bw = new BackgroundWorker();
            bw.DoWork += (s, e) => e.Result = Work(remove);
            bw.RunWorkerCompleted += (s, e) => {
                busy = false;
                string r = e.Error == null ? (string)e.Result : "";
                if (r == "open") Ask(T("OptiEleven está abierto", "OptiEleven is open"), T("Ciérralo y pulsa Reintentar.", "Close it and press Try again."), T("Reintentar", "Try again"), Start, T("Cancelar", "Cancel"));
                else if (r == "removed") { code = 0; Ask(T("OptiEleven ya no está en este PC", "OptiEleven is no longer on this PC"), T("Si lo echas de menos: optieleven.app", "If you miss it: optieleven.app"), null, null, T("Cerrar", "Close")); }
                else if (r == "installed" || r == "newer") { code = 0; Open(); }
                else Ask(remove ? T("No se pudo quitar", "It could not be removed") : T("No se pudo instalar", "It could not be installed"),
                    (e.Error != null ? e.Error.Message : r) + "\n\n" + T("Si vuelve a pasar, cuéntalo en github.com/bila4l4/OptiEleven/issues.", "If it happens again, report it at github.com/bila4l4/OptiEleven/issues."),
                    T("Reintentar", "Try again"), Start, T("Cerrar", "Close"));
            };
            bw.RunWorkerAsync();
        }

        void Open() {
            try { Process.Start(new ProcessStartInfo(Path.Combine(App, "OptiEleven.exe")) { UseShellExecute = true, WorkingDirectory = Environment.SystemDirectory }); w.Close(); }
            catch (Win32Exception) {   // the administrator prompt was declined
                Ask(T("OptiEleven está instalado", "OptiEleven is installed"), T("Lo tienes en el menú Inicio. La primera vez que lo abras, Windows te pedirá permiso.", "It is in the Start menu. The first time you open it, Windows asks for permission."),
                    T("Abrir", "Open"), Open, T("Cerrar", "Close"));
            }
        }
    }
}
