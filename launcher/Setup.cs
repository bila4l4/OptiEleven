// OptiEleven-Setup.exe - installs OptiEleven with one click and opens it. It carries the OptiEleven.zip of its release, so it downloads
// nothing. What it does is in OptiEleven\Setup.ps1, readable text inside that zip.
// Windows asks for administrator once: this program opens itself again with it (-Elevated, no window), unpacks its own zip in Program Files, where
// no other program of the user can change it, and makes the task that opens the panel without asking (OptiEleven\Admin.ps1). The rest is done
// without those rights. If the user says no, it goes to their own folder, unless there is an older one in Program Files: that one would stay in use.
//   -Quiet       no window: installs and does not open (for winget and scripts). Windows may still ask. Exit code 0 if it went well, 1 if not,
//                2 if OptiEleven is open and could not be closed, 4 if the user said no and nothing was installed.
//   -Uninstall   takes OptiEleven out of the user's folder (a copy stays in %LOCALAPPDATA%\OptiEleven\Uninstall.exe). The one in Program Files
//                takes itself out: OptiEleven.exe -Uninstall.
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
using System.Security.AccessControl;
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
[assembly: AssemblyDescription("Installs OptiEleven")]
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]   // never a DLL left beside this file, in Downloads

static class Setup {
    static readonly string Me = Assembly.GetExecutingAssembly().Location;
    static string Home { get { return Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA") ?? Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "OptiEleven"); } }
    static readonly string Final = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "OptiEleven\\app");
    static string App;   // where it is, once it is installed
    static bool quiet;
    static string T(string es) { return Words.T(es); }
    static string ReadWords(string code) {
        using (var s = Assembly.GetExecutingAssembly().GetManifestResourceStream("OptiEleven.zip"))
        using (var zip = new ZipArchive(s, ZipArchiveMode.Read))
        using (var r = new StreamReader(zip.Entries.First(e => e.FullName.Replace('\\', '/') == "OptiEleven/lang/" + code + ".json").Open())) return r.ReadToEnd();
    }

    [STAThread]
    static int Main(string[] args) {
        if (Admin.Is()) Admin.CleanEnvironment();   // before anything reads a variable: any program of the user can change them
        if (args.Length == 1 && args[0] == "-Elevated") return Elevated();
        quiet = args.Any(a => a.Equals("-Quiet", StringComparison.OrdinalIgnoreCase)); bool remove = args.Any(a => a.Equals("-Uninstall", StringComparison.OrdinalIgnoreCase));
        bool first; Words.Load = ReadWords;
        using (var one = new Mutex(true, @"Local\OptiEleven-Setup", out first)) {
            if (!first) return 3;   // a second click while the first one works
            if (remove && File.Exists(Path.Combine(Final, "OptiEleven.exe")))   // it takes itself out
                try { Process.Start(new ProcessStartInfo(Path.Combine(Final, "OptiEleven.exe"), "-Uninstall" + (quiet ? " -Quiet" : "")) { UseShellExecute = true }); return 0; } catch (Win32Exception) { return 1; }
            if (quiet) try { string r = Work(remove); return r == "open" ? 2 : r == "refused" ? 4 : 0; } catch (Exception e) { Console.Error.WriteLine(e.Message); return 1; }
            return new SetupWindow(remove).Run();
        }
    }

    // 'installed', 'newer', 'open', 'refused' or 'removed'; throws with the reason if it could not
    public static string Work(bool remove) {
        bool admin = Admin.Is(), icon = Process.GetProcessesByName("OptiEleven-Tray").Length > 0;
        // as administrator, only from a folder that the other programs of the user can't write
        return With(admin ? Protected() : remove ? Path.GetTempPath() : Home, run => {
            string mine = Path.Combine(Home, "app");
            if (remove) {
                if (Me.StartsWith(Home + "\\", StringComparison.OrdinalIgnoreCase))   // Windows lets a running program be moved, not deleted
                    try { File.Move(Me, Path.Combine(Path.GetTempPath(), "optieleven-uninstall-" + Guid.NewGuid().ToString("N") + ".exe")); } catch (IOException) { }
                return run("Uninstall-OECopy $a", mine);
            }
            if (run("Test-OEReady $From $a", Final) != "True") {
                string r = admin ? run("Install-OEForAll $From $a", Final) : AskAdmin();
                if (r == "refused" && !File.Exists(Path.Combine(Final, "OptiEleven.exe"))) {
                    App = mine;
                    return run("$r = Install-OECopy $From $a; if ($r -eq 'installed') { Register-OEUninstall $a $Setup; [void](Set-OEStartMenu $a) }; $r", mine);
                }
                if (r == "open" || r == "refused") return r;
            }
            App = Final; run("Complete-OEInstall $a", Final);
            if (quiet && icon) run("Start-OETray $a", Final);   // the panel does it when it opens
            return "installed";
        });
    }

    // Program Files\OptiEleven, written only by administrators: like Protect-OEInstallDir in Admin.ps1, which is still inside the zip
    static string Protected() {
        var d = new DirectoryInfo(Path.GetDirectoryName(Final)); var s = new DirectorySecurity();
        s.SetSecurityDescriptorSddlForm("O:BAG:BAD:PAI(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;0x1200a9;;;BU)(A;OICI;0x1200a9;;;OW)");
        if (!d.Exists) { d.Create(s); d.Refresh(); }
        if ((d.Attributes & FileAttributes.ReparsePoint) != 0) throw new IOException(d.FullName + " is a link to another place");
        d.SetAccessControl(s);
        return d.FullName;
    }

    // What needs administrator, in this same program opened again with the question of Windows
    static string AskAdmin() {
        try {
            using (new FileStream(Me, FileMode.Open, FileAccess.Read, FileShare.Read))   // no other file takes its place while Windows asks
            using (var p = Process.Start(new ProcessStartInfo(Me, "-Elevated") { UseShellExecute = true, Verb = "runas", WorkingDirectory = Environment.SystemDirectory })) {
                p.WaitForExit();
                if (p.ExitCode == 0) return "installed";
                if (p.ExitCode == 2) return "open";
                string why = null; try { why = File.ReadAllText(ErrorFile); } catch (IOException) { } catch (UnauthorizedAccessException) { }
                throw new InvalidOperationException(why ?? "Exit code " + p.ExitCode);
            }
        }
        catch (Win32Exception) { return "refused"; }   // the user said no, or this account can't be administrator
    }
    static string ErrorFile { get { return Path.Combine(Path.GetDirectoryName(Final), "setup-error.txt"); } }
    static int Elevated() {
        if (!Admin.Is()) return 1;
        try {
            string dir = Protected(); File.Delete(ErrorFile);
            return With(dir, run => run("Install-OEForAll $From $a", Final)) == "open" ? 2 : 0;
        }
        catch (Exception e) { try { File.WriteAllText(ErrorFile, e.Message); } catch (IOException) { } catch (UnauthorizedAccessException) { } return 1; }
    }

    // Unpacks the zip in a new folder of $dir and gives $what a way to run the functions of its scripts: a line, and what $a is in it
    static string With(string dir, Func<Func<string, string, string>, string> what) {
        string work = Path.Combine(dir, "optieleven-setup-" + Guid.NewGuid().ToString("N"));   // beside the app, so that putting it in place is a rename on the same disk
        try {
            Unpack(work);
            var iss = InitialSessionState.CreateDefault();
            iss.ExecutionPolicy = Microsoft.PowerShell.ExecutionPolicy.Bypass;   // this process only
            using (var rs = RunspaceFactory.CreateRunspace(iss)) {
                rs.Open();
                Func<string, string, string> run = (line, a) => {
                    using (var ps = PowerShell.Create()) {
                        ps.Runspace = rs;
                        ps.AddScript("param($From, $Setup, $a)\n" + line, true).AddArgument(Path.Combine(work, "OptiEleven")).AddArgument(Me).AddArgument(a);
                        return ps.Invoke().Select(o => "" + o).LastOrDefault() ?? "";
                    }
                };
                using (var ps = PowerShell.Create()) {
                    ps.Runspace = rs;
                    ps.AddScript(@"param($From)
$ErrorActionPreference = 'Stop'
foreach ($f in 'Update.ps1', 'Desktop.ps1', 'Admin.ps1', 'Setup.ps1') { . (Join-Path $From $f) }
[void][Reflection.Assembly]::Load([IO.File]::ReadAllBytes((Join-Path $From 'native\OptiEleven.Native.dll')))").AddArgument(Path.Combine(work, "OptiEleven"));
                    ps.Invoke();
                }
                return what(run);
            }
        }
        finally {
            // and the folder of OptiEleven, if nothing stayed in it (never the temporary one)
            foreach (var d in new[] { work, dir }) if (d == work || Path.GetFileName(d) == "OptiEleven") try { Directory.Delete(d, d == work); } catch (IOException) { } catch (UnauthorizedAccessException) { }
        }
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
            if (Words.Rtl) w.FlowDirection = FlowDirection.RightToLeft;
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
            if (remove) Ask(T("¿Quitar OptiEleven?"),
                T("Se quitan el programa y sus ajustes guardados. Los cambios que hizo en Windows se quedan: si quieres deshacerlos, cancela, abre OptiEleven y entra en Historial."), T("Quitar"), Start, T("Cancelar"));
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
            Ask(remove ? T("Quitando OptiEleven") : T("Instalando OptiEleven"),
                remove ? T("Un momento.") : T("Se abre solo al terminar. Windows te pedirá permiso una sola vez."), null, null, null);
            busy = true;
            var bw = new BackgroundWorker();
            bw.DoWork += (s, e) => e.Result = Work(remove);
            bw.RunWorkerCompleted += (s, e) => {
                busy = false;
                string r = e.Error == null ? (string)e.Result : "";
                if (r == "open") Ask(T("OptiEleven está abierto"), T("Ciérralo y pulsa Reintentar."), T("Reintentar"), Start, T("Cancelar"));
                else if (r == "removed") { code = 0; Ask(T("OptiEleven ya no está en este PC"), T("Si lo echas de menos: optieleven.app"), null, null, T("Cerrar")); }
                else if (r == "installed" || r == "newer") { code = 0; if (App == Final) Open(); else Later(); }   // who has just said no is not asked again at once
                else if (r == "refused") Ask(T("No se pudo instalar"), T("No has dado permiso de administrador: no se ha cambiado nada."), T("Reintentar"), Start, T("Cerrar"));
                else Ask(remove ? T("No se pudo quitar") : T("No se pudo instalar"),
                    (e.Error != null ? e.Error.Message : r) + "\n\n" + T("Si vuelve a pasar, cuéntalo en github.com/bila4l4/OptiEleven/issues."),
                    T("Reintentar"), Start, T("Cerrar"));
            };
            bw.RunWorkerAsync();
        }

        void Later() {
            Ask(T("OptiEleven está instalado"), T("Lo tienes en el menú Inicio. La primera vez que lo abras, Windows te pedirá permiso."), T("Abrir"), Open, T("Cerrar"));
        }
        void Open() {
            try { Process.Start(new ProcessStartInfo(Path.Combine(App, "OptiEleven.exe")) { UseShellExecute = true, WorkingDirectory = Environment.SystemDirectory }); w.Close(); }
            catch (Win32Exception) { Later(); }   // the administrator prompt was declined
        }
    }
}
