param([int]$Runs = 4)
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Drawing @'
using System; using System.Collections.Generic; using System.Diagnostics; using System.Drawing; using System.Runtime.InteropServices; using System.Threading;
public static class M {
 delegate bool P(IntPtr h, IntPtr l); [DllImport("user32")] static extern bool EnumWindows(P p, IntPtr l);
 [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p); [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("user32")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f);
 [DllImport("user32")] static extern bool SetProcessDPIAware();
 [StructLayout(LayoutKind.Sequential)] public struct R { public int L,T,Rr,B; }
 public static IntPtr Find(int pid) { IntPtr f = IntPtr.Zero; EnumWindows((h,l)=>{ uint p; GetWindowThreadProcessId(h,out p); R r; if (p==pid && IsWindowVisible(h) && GetWindowRect(h,out r) && r.Rr-r.L>400) { f=h; return false; } return true; }, IntPtr.Zero); return f; }
 public static Bitmap Shot(IntPtr h) { R r; GetWindowRect(h,out r); var b=new Bitmap(r.Rr-r.L,r.B-r.T); using(var g=Graphics.FromImage(b)){ var dc=g.GetHdc(); PrintWindow(h,dc,2); g.ReleaseHdc(dc);} return b; }
 // painted = the right part has text: enough different brightness along the first rows of the list
 public static bool Painted(IntPtr h) { using(var b=Shot(h)) { int n=0; for(int y=b.Height/3;y<b.Height*2/3;y+=3) for(int x=b.Width/3;x<b.Width*2/3;x+=2) { var a=b.GetPixel(x,y); var c=b.GetPixel(x+1,y); if(Math.Abs(a.G-c.G)>60) n++; } return n>40; } }
 public static double[] Start(string exe, string args, out int pid, out IntPtr h) { SetProcessDPIAware(); var w=Stopwatch.StartNew(); var p=Process.Start(new ProcessStartInfo(exe,args){UseShellExecute=false}); pid=p.Id; h=IntPtr.Zero;
  while(h==IntPtr.Zero && w.ElapsedMilliseconds<15000 && !p.HasExited){ h=Find(pid); if(h==IntPtr.Zero) Thread.Sleep(4);} double a=w.Elapsed.TotalMilliseconds; if(h==IntPtr.Zero) return new[]{-1.0,-1.0}; while(w.ElapsedMilliseconds<15000 && !Painted(h)) Thread.Sleep(2); return new[]{a,w.Elapsed.TotalMilliseconds}; }
}
'@
$T = $PSScriptRoot
$apps = [ordered]@{ 'WinUI' = "$T\reactor\target\release\reactor.exe"; 'Slint GPU' = "$T\slintui\target\release\slintui.exe"; 'Slint CPU' = "$T\slintui\target\release\slintui.exe" }
$out = foreach ($n in $apps.Keys) { for ($i = 0; $i -le $Runs; $i++) {
  $env:SLINT_BACKEND = if ($n -eq 'Slint CPU') { 'winit-software' } elseif ($n -eq 'Slint GPU') { 'winit-femtovg' } else { $null }
  $id = 0; $h = [IntPtr]::Zero; $ms = [M]::Start($apps[$n], '', [ref]$id, [ref]$h); Start-Sleep -Milliseconds 2500
  $c = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter "IDProcess=$id"; $p = Get-Process -Id $id
  $g = (Get-CimInstance Win32_PerfRawData_GPUPerformanceCounters_GPUProcessMemory -ErrorAction SilentlyContinue | Where-Object Name -like "pid_${id}_*" | Measure-Object -Property LocalUsage -Sum).Sum
  if ($i -eq 1) { $b = [M]::Shot($h); $b.Save("$T\$($n -replace ' ','-').png"); $b.Dispose() }
  [pscustomobject]@{ App = $n; Run = $i; Window = [int]$ms[0]; Painted = [int]$ms[1]; PrivateWS = [math]::Round($c.WorkingSetPrivate / 1MB, 1); WS = [math]::Round($c.WorkingSet / 1MB, 1); Commit = [math]::Round($p.PrivateMemorySize64 / 1MB, 1); GPU = [math]::Round($g / 1MB, 1) }
  $p.Kill(); $p.WaitForExit()
} }
$out | Format-Table -AutoSize | Out-String -Width 140
