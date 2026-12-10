// OptiEleven - app installer (Ninite style). Template: OptiEleven fills in the app list and the texts
// (the double-underscore markers below), then compiles it with the C# compiler that ships with Windows.
using System;
using System.Diagnostics;
using System.Drawing;
using System.Threading;
using System.Windows.Forms;
[assembly: System.Reflection.AssemblyTitle("OptiEleven app installer")]
[assembly: System.Reflection.AssemblyProduct("OptiEleven")]
[assembly: System.Reflection.AssemblyVersion("1.0.0.0")]

static class Program {
    public static string[][] Apps = new string[][] {
__APPS__
    };
    public static string TTitle = "__TITLE__", TIntro = "__INTRO__", TCheck = "__CHECK__", TInstalling = "__INSTALLING__", TDone = "__DONE__",
        TAlready = "__ALREADY__", TFail = "__FAIL__", TWait = "__WAIT__", TSummary = "__SUMMARY__", TReady = "__READY__", TClose = "__CLOSE__", TNoWinget = "__NOWINGET__",
        TRetry = "__RETRY__", TReboot = "__REBOOT__", TCloseIn = "__CLOSEIN__", TWhyInUse = "__WHY_INUSE__", TWhyBusy = "__WHY_BUSY__", TWhyDisk = "__WHY_DISK__",
        TWhyNet = "__WHY_NET__", TWhyNotFound = "__WHY_NOTFOUND__", TWhyNoInst = "__WHY_NOINST__", TWhyPolicy = "__WHY_POLICY__", TWhyHash = "__WHY_HASH__";

    // Prebuilt copy (native\OptiEleven-Apps.exe, made by build/Build.ps1): the panel appends the list and the texts
    // to the end of the exe instead of compiling it on the user's PC. Layout: UTF-8 text, Int32 length, Magic.
    // Text: one "T" line with the 23 texts in the order above, then one "A<tab>id<tab>name<tab>args" line per app.
    const string Magic = "OPTIELEVEN-APPS1";
    static void LoadAppended() {
        byte[] all;
        try { all = System.IO.File.ReadAllBytes(Application.ExecutablePath); } catch { return; }
        byte[] magic = System.Text.Encoding.ASCII.GetBytes(Magic);
        int n = all.Length - magic.Length;
        if (n < 4) return;
        for (int i = 0; i < magic.Length; i++) if (all[n + i] != magic[i]) return;
        int len = BitConverter.ToInt32(all, n - 4);
        if (len <= 0 || len > n - 4) return;
        string text = System.Text.Encoding.UTF8.GetString(all, n - 4 - len, len);
        var apps = new System.Collections.Generic.List<string[]>();
        foreach (string line in text.Split('\n')) {
            string[] f = line.Split('\t');
            if (f[0] == "A" && f.Length == 4) apps.Add(new string[] { f[1], f[2], f[3] });
            else if (f[0] == "T" && f.Length == 24) {
                TTitle = f[1]; TIntro = f[2]; TCheck = f[3]; TInstalling = f[4]; TDone = f[5]; TAlready = f[6];
                TFail = f[7]; TWait = f[8]; TSummary = f[9]; TReady = f[10]; TClose = f[11]; TNoWinget = f[12];
                TRetry = f[13]; TReboot = f[14]; TCloseIn = f[15]; TWhyInUse = f[16]; TWhyBusy = f[17]; TWhyDisk = f[18];
                TWhyNet = f[19]; TWhyNotFound = f[20]; TWhyNoInst = f[21]; TWhyPolicy = f[22]; TWhyHash = f[23];
            }
        }
        Apps = apps.ToArray();
    }

    [STAThread]
    static void Main(string[] args) {
        LoadAppended();
        Application.EnableVisualStyles();
        Application.SetCompatibleTextRenderingDefault(false);
        bool quit = args.Length > 0 && args[0] == "-quit-when-done";
        Application.Run(new InstallerForm(quit));
    }
}

class InstallerForm : Form {
    static readonly Color Bg = Color.FromArgb(9, 9, 13), Card = Color.FromArgb(17, 17, 23), Ink = Color.FromArgb(237, 237, 242),
        Muted = Color.FromArgb(138, 138, 156), Accent = Color.FromArgb(124, 92, 255), Good = Color.FromArgb(74, 222, 128), Bad = Color.FromArgb(248, 113, 113);
    Label header, sub;
    ProgressBar bar;
    Button close;
    Label[] states;
    bool quitWhenDone;

    public InstallerForm(bool quitWhenDone) {
        this.quitWhenDone = quitWhenDone;
        Text = Program.TTitle; BackColor = Bg; ForeColor = Ink; Font = new Font("Segoe UI", 10f);
        FormBorderStyle = FormBorderStyle.FixedSingle; MaximizeBox = false; StartPosition = FormStartPosition.CenterScreen;
        AutoScaleMode = AutoScaleMode.Dpi;
        try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }
        int w = 620;
        header = new Label { Text = Program.TTitle, Font = new Font("Segoe UI Semibold", 14f), AutoSize = false, AutoEllipsis = true, Bounds = new Rectangle(24, 16, w - 48, 34) };
        sub = new Label { Text = string.Format(Program.TIntro, Program.Apps.Length), ForeColor = Muted, AutoSize = false, AutoEllipsis = true, Bounds = new Rectangle(24, 54, w - 48, 26) };
        bar = new ProgressBar { Bounds = new Rectangle(24, 88, w - 48, 8), Maximum = Program.Apps.Length, Style = ProgressBarStyle.Continuous };
        Controls.Add(header); Controls.Add(sub); Controls.Add(bar);
        var list = new Panel { Bounds = new Rectangle(24, 110, w - 48, Math.Min(Program.Apps.Length, 12) * 34 + 8), AutoScroll = true, BackColor = Card };
        states = new Label[Program.Apps.Length];
        for (int i = 0; i < Program.Apps.Length; i++) {
            var name = new Label { Text = Program.Apps[i][1], AutoSize = false, Bounds = new Rectangle(14, 8 + i * 34, 250, 28), TextAlign = ContentAlignment.MiddleLeft, AutoEllipsis = true };
            states[i] = new Label { Text = Program.TWait, ForeColor = Muted, AutoSize = false, Bounds = new Rectangle(270, 8 + i * 34, w - 48 - 290, 28), TextAlign = ContentAlignment.MiddleRight, AutoEllipsis = true };
            list.Controls.Add(name); list.Controls.Add(states[i]);
        }
        Controls.Add(list);
        close = new Button { Text = Program.TClose, Enabled = false, FlatStyle = FlatStyle.Flat, BackColor = Accent, ForeColor = Color.White,
            Font = new Font("Segoe UI Semibold", 10f), Bounds = new Rectangle(w - 24 - 140, list.Bottom + 16, 140, 38) };
        close.FlatAppearance.BorderSize = 0;
        close.Click += delegate { Close(); };
        Controls.Add(close);
        ClientSize = new Size(w, close.Bottom + 20);
        Shown += delegate { new Thread(Work) { IsBackground = true }.Start(); };
    }

    void Ui(Action a) { if (IsHandleCreated) BeginInvoke(a); }
    void SetState(int i, string text, Color c) { Ui(delegate { states[i].Text = text; states[i].ForeColor = c; }); }

    static int Winget(string args) {
        var psi = new ProcessStartInfo("winget", args) { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true, RedirectStandardError = true };
        using (var p = Process.Start(psi)) {
            p.OutputDataReceived += delegate { };
            p.ErrorDataReceived += delegate { };
            p.BeginOutputReadLine(); p.BeginErrorReadLine();
            p.WaitForExit();
            return p.ExitCode;
        }
    }

    void Work() {
        try { Winget("--version"); }
        catch { Ui(delegate { sub.Text = Program.TNoWinget; sub.ForeColor = Bad; close.Enabled = true; }); return; }
        int ok = 0, had = 0, bad = 0, boot = 0;
        for (int i = 0; i < Program.Apps.Length; i++) {
            string id = Program.Apps[i][0], extra = Program.Apps[i][2];
            SetState(i, Program.TCheck, Muted);
            int code = Winget("list --id \"" + id + "\" -e --accept-source-agreements --disable-interactivity");
            string kind = "already";
            if (code != 0) {
                SetState(i, Program.TInstalling, Accent);
                string a = "install --id \"" + id + "\" -e --silent --source winget --accept-package-agreements --accept-source-agreements --disable-interactivity " + extra;
                code = Winget(a); kind = Kind(code);
                if (kind == "retry") {
                    SetState(i, Program.TRetry, Accent);
                    try { code = WingetLimited(a); } catch { }   // if the task can't be made, the row keeps the first code
                    kind = Kind(code);
                }
            }
            if (kind == "ok") { SetState(i, Program.TDone, Good); ok++; }
            else if (kind == "reboot") { SetState(i, Program.TReboot, Good); ok++; boot++; }
            else if (kind == "already") { SetState(i, Program.TAlready, Muted); had++; }
            else { SetState(i, Why(code), Bad); bad++; }
            int done = i + 1;
            Ui(delegate { bar.Value = done; });
        }
        Ui(delegate {
            header.Text = Program.TReady;
            sub.Text = string.Format(Program.TSummary, ok, had, bad); sub.ForeColor = bad > 0 ? Bad : Good;
            close.Enabled = true; close.Focus();
            if (quitWhenDone) Close();
            else if (bad == 0 && boot == 0) CloseIn(5);   // all fine: it closes itself; a failure or a pending restart keeps it open
        });
    }

    void CloseIn(int s) {
        var t = new System.Windows.Forms.Timer { Interval = 1000 };
        close.Text = string.Format(Program.TCloseIn, s);
        t.Tick += delegate { s--; if (s <= 0) { t.Stop(); Close(); } else close.Text = string.Format(Program.TCloseIn, s); };
        t.Start();
    }

    // Same table as Get-WingetResult in tools\install\engine.ps1: keep both the same.
    // winget exit codes: https://github.com/microsoft/winget-cli/blob/master/doc/windows/package-manager/winget/returnCodes.md
    static string Kind(int code) {
        switch (code) {
            case 0: return "ok";
            case -1978335135: case -1978334963: case -1978335189: return "already";
            case -1978334967: case -1978334965: return "reboot";
            case -1978335146: case -1978335107: return "retry";   // the installer refuses an elevated winget
            default: return "fail";
        }
    }
    static string Why(int code) {
        switch (code) {
            case -1978334975: case -1978334973: case -1978334959: return Program.TWhyInUse;
            case -1978334974: return Program.TWhyBusy;
            case -1978334971: return Program.TWhyDisk;
            case -1978334969: case -1978335224: return Program.TWhyNet;
            case -1978335212: return Program.TWhyNotFound;
            case -1978335216: return Program.TWhyNoInst;
            case -1978334961: case -1978335174: return Program.TWhyPolicy;
            case -1978335215: return Program.TWhyHash;
            default: return string.Format(Program.TFail, "0x" + code.ToString("X8"));
        }
    }

    // Runs winget through a task WITHOUT administrator rights (Task Scheduler COM, as engine.ps1 does), waits and returns its code.
    static int WingetLimited(string args) {
        dynamic svc = Activator.CreateInstance(Type.GetTypeFromProgID("Schedule.Service"));
        svc.Connect();
        dynamic folder = svc.GetFolder("\\");
        dynamic def = svc.NewTask(0);
        string user = Environment.UserDomainName + "\\" + Environment.UserName;
        def.Principal.UserId = user;
        def.Principal.LogonType = 3;   // TASK_LOGON_INTERACTIVE_TOKEN
        def.Principal.RunLevel = 0;    // TASK_RUNLEVEL_LUA
        def.Settings.DisallowStartIfOnBatteries = false; def.Settings.StopIfGoingOnBatteries = false;
        dynamic act = def.Actions.Create(0);   // TASK_ACTION_EXEC
        act.Path = "powershell.exe";
        // encoded: an app's args (Battle.net's --location "...") need no quoting rules
        act.Arguments = "-NoProfile -WindowStyle Hidden -EncodedCommand " +
            Convert.ToBase64String(System.Text.Encoding.Unicode.GetBytes("winget " + args + " *> $null; exit $LASTEXITCODE"));
        string name = "OptiEleven-Winget-" + Guid.NewGuid().ToString("N");
        folder.RegisterTaskDefinition(name, def, 6, user, null, 3);   // TASK_CREATE_OR_UPDATE, TASK_LOGON_INTERACTIVE_TOKEN
        try {
            folder.GetTask(name).Run(null);
            DateTime t0 = DateTime.Now;
            while (true) {
                Thread.Sleep(700);
                dynamic cur = folder.GetTask(name);
                int state = (int)cur.State;   // 2 = queued, 4 = running
                object raw = cur.LastTaskResult;
                int res = unchecked((int)(uint)Convert.ToInt64(raw));
                // 0x41301 = running, 0x41303 = not run yet: keep waiting, up to 30 minutes (the second one only a minute, in case the task never starts)
                bool run = state == 2 || state == 4 || res == 0x41301;
                double sec = (DateTime.Now - t0).TotalSeconds;
                if ((run && sec < 1800) || (res == 0x41303 && sec < 60)) continue;
                if (run) { try { cur.Stop(0); } catch { } return 0x41301; }   // too long: it counts as a failure
                return res;
            }
        }
        finally { try { folder.DeleteTask(name, 0); } catch { } }
    }
}
