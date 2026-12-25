// OptiEleven.exe - opens OptiEleven.ps1 (next to this exe) inside this process, with Windows PowerShell 5.1.
// No hidden powershell.exe, no -EncodedCommand and nothing embedded: the scripts stay in plain text beside the exe,
// so anyone (and any antivirus) can read exactly what runs. The panel needs administrator: Admin.cs opens this exe again with it.
// Only one panel is open at a time (One.cs), and Splash.cs shows that it is on its way.
// Built by build/Build.ps1 with the C# compiler that ships with .NET Framework 4.8.
using System;
using System.ComponentModel;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Management.Automation;
using System.Management.Automation.Runspaces;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
using OptiEleven;
[assembly: System.Reflection.AssemblyTitle("OptiEleven")]
[assembly: System.Reflection.AssemblyProduct("OptiEleven")]
[assembly: System.Reflection.AssemblyDescription("Opens the OptiEleven panel (OptiEleven.ps1 in this folder)")]

static class Launcher {
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern int SetCurrentProcessExplicitAppUserModelID(string id);
    [STAThread]   // the panel is WPF, which needs a single-threaded apartment
    static int Main(string[] args) {
        string script = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "OptiEleven.ps1");
        if (!File.Exists(script)) {   // opened from inside the zip, or the antivirus moved it
            bool es = CultureInfo.CurrentUICulture.TwoLetterISOLanguageName == "es";
            MessageBox.Show(es
                ? "Falta OptiEleven.ps1 junto a OptiEleven.exe. Si lo has abierto desde dentro del zip, haz clic derecho en el zip > Extraer todo y abre OptiEleven.exe desde la carpeta extra\u00edda. Si ya estaba extra\u00eddo, puede que tu antivirus haya movido el archivo: mira su historial de protecci\u00f3n."
                : "OptiEleven.ps1 is missing next to OptiEleven.exe. If you opened it from inside the zip, right-click the zip > Extract All and open OptiEleven.exe from the extracted folder. If it was already extracted, your antivirus may have moved the file: check its protection history.",
                "OptiEleven", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
        // -FromTask: the task of Task Scheduler opened it, for any program of the user that asked, so only a few arguments go through.
        // -Asked: Windows has already asked. If it still isn't administrator, this account can't be
        bool task = args.Length > 0 && args[0] == "-FromTask", asked = args.Length > 0 && args[0] == "-Asked";
        if (task || asked) args = args.Skip(1).ToArray();
        if (task && !Admin.Allowed(args)) return 2;
        bool panel = args.Length == 0 || args.Length == 2 && args[0].Equals("-Page", StringComparison.OrdinalIgnoreCase);
        string page = args.Length == 2 ? args[1] : "home";
        if (Admin.Is()) Admin.CleanEnvironment();
        if (panel && OptiEleven.Panel.Updating(Admin.App)) return 0;   // the update opens the panel when it ends
        if (!Admin.Is() && !task && !asked && !args.Any(a => a.Equals("-Status", StringComparison.OrdinalIgnoreCase))) {
            if (panel && OptiEleven.Panel.Show(page, true) || Admin.RunTask(args) != null) return 0;
            try { Admin.Ask(args); return 0; }
            catch (Win32Exception) { if (args.Length > 0 && args[0] != "-Page") return 1; }   // the user said no: the panel opens, and only shows things
        }
        if (args.Length > 0 && args[0].Equals("-Uninstall", StringComparison.OrdinalIgnoreCase)) return Admin.Is() && Admin.Installed ? Remove(args.Length > 1) : 1;
        if (panel) {
            if (!OptiEleven.Panel.Enter(page, Admin.Is())) return 0;
            SetCurrentProcessExplicitAppUserModelID("OptiEleven.Panel");   // before the first window: the same button in the taskbar for all, and for the shortcut
            // WPF works as in .NET 4.0 for a program that doesn't say its version: blurry on a second screen with another scale, and without
            // what came later for screen readers and the keyboard (the name of a button shows when it gets the focus)
            foreach (var s in new[] { "System.Windows.DoNotScaleForDpiChanges", "System.Windows.DoNotUsePresentationDpiCapabilityTier2OrGreater", "UseLegacyAccessibilityFeatures", "UseLegacyAccessibilityFeatures.2", "UseLegacyAccessibilityFeatures.3", "UseLegacyAccessibilityFeatures.4", "UseLegacyToolTipDisplay" })
                AppContext.SetSwitch("Switch." + s, false);
            Splash.Open(Words.T("Abriendo..."), Words.Dark(), Words.Rtl);
        }
        try {
            var iss = InitialSessionState.CreateDefault();
            iss.ExecutionPolicy = Microsoft.PowerShell.ExecutionPolicy.Bypass;   // this process only, like -ExecutionPolicy Bypass
            iss.ApartmentState = ApartmentState.STA;
            iss.ThreadOptions = PSThreadOptions.UseCurrentThread;
            using (var rs = RunspaceFactory.CreateRunspace(iss)) {
                rs.Open();
                using (var ps = PowerShell.Create()) {
                    ps.Runspace = rs;
                    ps.AddCommand(script);
                    // "-Page cleanup -NoGui" -> named parameters and switches, anything else positional
                    for (int i = 0; i < args.Length; i++) {
                        string a = args[i];
                        if (a.Length > 1 && a[0] == '-') {
                            string name = a.Substring(1).TrimEnd(':');
                            if (i + 1 < args.Length && !(args[i + 1].Length > 1 && args[i + 1][0] == '-')) ps.AddParameter(name, args[++i]);
                            else ps.AddParameter(name);
                        }
                        else ps.AddArgument(a);
                    }
                    ps.Invoke();
                }
            }
            return 0;
        }
        catch (Exception e) {
            Splash.Close();
            var err = e as RuntimeException;
            string where = (err != null && err.ErrorRecord != null && err.ErrorRecord.InvocationInfo != null) ? "\n\n" + err.ErrorRecord.InvocationInfo.PositionMessage : "";
            MessageBox.Show("OptiEleven could not start.\n\n" + e.Message + where, "OptiEleven", MessageBoxButtons.OK, MessageBoxIcon.Error);
            return 1;
        }
    }

    // Settings > Apps. A running program can't be deleted, so a copy of the scripts does it (Setup.ps1) when this one ends. The copy goes
    // beside the app, in the folder that only administrators can write
    static int Remove(bool quiet) {
        if (!quiet && MessageBox.Show(Words.T("¿Quitar OptiEleven?") + "\n\n" + Words.T("Se quitan el programa y sus ajustes guardados. Los cambios que hizo en Windows se quedan: si quieres deshacerlos, cancela, abre OptiEleven y entra en Historial."),
                "OptiEleven", MessageBoxButtons.OKCancel, MessageBoxIcon.Question, MessageBoxDefaultButton.Button2, Words.Rtl ? MessageBoxOptions.RtlReading | MessageBoxOptions.RightAlign : 0) != DialogResult.OK) return 1;
        string dir = Directory.CreateDirectory(Path.Combine(Path.GetDirectoryName(Admin.App), "remove-" + Guid.NewGuid().ToString("N"))).FullName;
        foreach (var f in new[] { "Setup.ps1", "Update.ps1", "Desktop.ps1", "Admin.ps1", "native\\OptiEleven.Native.dll" }) File.Copy(Path.Combine(Admin.App, f), Path.Combine(dir, Path.GetFileName(f)));
        File.Copy(Path.Combine(Admin.App, "lang\\" + Words.Code + ".json"), Path.Combine(dir, "words.json"));
        Process.Start(new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, "WindowsPowerShell\\v1.0\\powershell.exe"),
            "-NoProfile -ExecutionPolicy Bypass -WindowStyle Hidden -File \"" + dir + "\\Setup.ps1\" -OERemove " + Process.GetCurrentProcess().Id + (quiet ? " -OEQuiet" : "")) { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = Environment.SystemDirectory });
        return 0;
    }
}
