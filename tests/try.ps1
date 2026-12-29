        $program = Join-Path $env:RUNNER_TEMP 'BigSale.exe'
        Add-Type -OutputAssembly $program -OutputType WindowsApplication -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System; using System.Drawing; using System.Windows.Forms;
class BigSale { [STAThread] static void Main() { Application.Run(new Form { Text = "Big sale", Size = new Size(360, 220),
    FormBorderStyle = FormBorderStyle.FixedDialog, MaximizeBox = false, StartPosition = FormStartPosition.CenterScreen }); } }
'@
        Add-Type -TypeDefinition @'
using System; using System.ComponentModel; using System.Runtime.InteropServices; using System.Security.AccessControl; using System.Security.Principal; using System.Text;
public static class Limited {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Startup { public int cb; public string a, desktop, title; public int x, y, w, h, cx, cy, fill, flags; public short show, more; public IntPtr b, i, o, e; }
    [StructLayout(LayoutKind.Sequential)] struct Made { public IntPtr process, thread; public int id, tid; }
    [StructLayout(LayoutKind.Sequential)] struct Rect { public int l, t, r, b; }
    [StructLayout(LayoutKind.Sequential)] struct Last { public int size; public uint time; }
    [DllImport("advapi32", SetLastError = true)] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
    [DllImport("advapi32", SetLastError = true)] static extern bool GetTokenInformation(IntPtr token, int kind, out int value, int size, out int needs);
    [DllImport("advapi32", SetLastError = true)] static extern bool SetTokenInformation(IntPtr token, int kind, IntPtr value, int size);
    [DllImport("advapi32", SetLastError = true)] static extern bool CreateRestrictedToken(IntPtr token, uint flags, int n1, IntPtr p1, int n2, IntPtr p2, int n3, IntPtr p3, out IntPtr made);
    [DllImport("advapi32", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool CreateProcessAsUserW(IntPtr token, string program, StringBuilder line, IntPtr a, IntPtr b, bool inherit, uint flags, IntPtr env, string folder, ref Startup startup, out Made made);
    [DllImport("user32")] static extern IntPtr GetForegroundWindow();
    [DllImport("user32")] static extern bool GetWindowRect(IntPtr window, out Rect place);
    [DllImport("user32", EntryPoint = "GetWindowLongW")] static extern int GetWindowLong(IntPtr window, int what);
    [DllImport("user32")] static extern bool GetLastInputInfo(ref Last last);
    public static bool IsElevated(IntPtr process) {
        IntPtr token; int value, needs;
        if (!OpenProcessToken(process, 8, out token) || !GetTokenInformation(token, 20, out value, 4, out needs)) throw new Win32Exception();
        return value != 0;
    }
    public static string About(IntPtr window) {
        Rect r; GetWindowRect(window, out r);
        var last = new Last { size = 8 }; GetLastInputInfo(ref last);
        return string.Format("window {0} of {1}x{2}, style {3:x}, in front {4}, idle {5} ms", window, r.r - r.l, r.b - r.t, GetWindowLong(window, -16), GetForegroundWindow(), (uint)Environment.TickCount - last.time);
    }
    // the rights that a person without administrator rights has
    [StructLayout(LayoutKind.Sequential)] struct Sid { public IntPtr sid; public int what; }
    public static string Start(string program, uint flags, bool deny, bool dacl, int integrity, bool here) {
        IntPtr mine, token;
        if (!OpenProcessToken(System.Diagnostics.Process.GetCurrentProcess().Handle, 0xF01FF, out mine)) throw new Win32Exception();
        var admin = new SecurityIdentifier("S-1-5-32-544"); var raw = new byte[admin.BinaryLength]; admin.GetBinaryForm(raw, 0);
        IntPtr admins = Marshal.AllocHGlobal(100); Marshal.WriteIntPtr(admins, IntPtr.Add(admins, 16)); Marshal.WriteInt32(admins, 8, 0); Marshal.Copy(raw, 0, IntPtr.Add(admins, 16), raw.Length);
        if (!CreateRestrictedToken(mine, flags, deny ? 1 : 0, deny ? admins : IntPtr.Zero, 0, IntPtr.Zero, 0, IntPtr.Zero, out token)) throw new Win32Exception();
        // it has to be able to open what it makes
        var who = new RawAcl(2, 3);
        foreach (var sid in new[] { WindowsIdentity.GetCurrent().User, new SecurityIdentifier("S-1-5-18"), new SecurityIdentifier("S-1-5-32-544") })
            who.InsertAce(who.Count, new CommonAce(AceFlags.None, AceQualifier.AccessAllowed, 0x10000000, sid, false, null));
        var bytes = new byte[who.BinaryLength]; who.GetBinaryForm(bytes, 0);
        IntPtr acl = Marshal.AllocHGlobal(bytes.Length + IntPtr.Size);
        Marshal.WriteIntPtr(acl, IntPtr.Add(acl, IntPtr.Size)); Marshal.Copy(bytes, 0, IntPtr.Add(acl, IntPtr.Size), bytes.Length);
        if (dacl && !SetTokenInformation(token, 6, acl, bytes.Length + IntPtr.Size)) throw new Win32Exception();
        // medium
        var sidOf = new SecurityIdentifier("S-1-16-" + (integrity == 0 ? 8192 : integrity)); var level = new byte[sidOf.BinaryLength]; sidOf.GetBinaryForm(level, 0);
        IntPtr label = Marshal.AllocHGlobal(level.Length + 2 * IntPtr.Size);
        Marshal.WriteIntPtr(label, IntPtr.Add(label, 2 * IntPtr.Size)); Marshal.WriteIntPtr(label, IntPtr.Size, (IntPtr)0x20); Marshal.Copy(level, 0, IntPtr.Add(label, 2 * IntPtr.Size), level.Length);
        if (integrity != 0 && !SetTokenInformation(token, 25, label, level.Length + 2 * IntPtr.Size)) throw new Win32Exception();
        var startup = new Startup(); if (here) startup.desktop = "winsta0\\default"; int value, needs; GetTokenInformation(token, 20, out value, 4, out needs); startup.cb = Marshal.SizeOf(startup); Made made;
        if (!CreateProcessAsUserW(token, program, null, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref startup, out made)) throw new Win32Exception();
        return made.id + " " + value;
    }
}
'@

"EnableLUA $((Get-ItemProperty HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System).EnableLUA), session $((Get-Process -Id $PID).SessionId)"
& "$env:windir\System32\whoami.exe" /groups | Select-String 'Label|S-1-5-32-544'
icacls $program
foreach ($flags in 4, 1, 5) { foreach ($deny in $false, $true) { foreach ($dacl in $true, $false) { foreach ($level in 8192, 0) {
    $what = "flags $flags deny $deny dacl $dacl level $level"
    try {
        $id, $elevated = [Limited]::Start($program, $flags, $deny, $dacl, $level, $true) -split ' '
        $p = Get-Process -Id $id -ErrorAction SilentlyContinue
        if ($p) { [void]$p.Handle }
        $clock = [Diagnostics.Stopwatch]::StartNew()
        while ($p -and -not $p.HasExited -and $clock.Elapsed.TotalSeconds -lt 4) { Start-Sleep -Milliseconds 200; $p.Refresh(); if ($p.MainWindowHandle.ToInt64()) { break } }
        $code = if (-not $p) { 'gone' } elseif ($p.HasExited) { 'exit {0:x}' -f $p.ExitCode } else { "window $($p.MainWindowHandle) after $($clock.ElapsedMilliseconds)" }
        "$what -> elevated $elevated, $code"
        if ($p -and -not $p.HasExited) { $p | Stop-Process }
    } catch { "$what -> $_" }
} } } }
Get-WinEvent -FilterHashtable @{ LogName = 'Application'; ProviderName = '.NET Runtime', 'Application Error' } -MaxEvents 2 -ErrorAction SilentlyContinue | ForEach-Object { $_.Message.Substring(0, [Math]::Min(600, $_.Message.Length)) }
exit 0
