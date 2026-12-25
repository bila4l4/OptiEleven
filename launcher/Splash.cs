// The small window that OptiEleven.exe shows from the click until the panel is ready: loading takes some seconds, and with nothing on the screen
// people click again. It is not one more window for Windows: no button in the taskbar and no place in Alt+Tab. On a thread of its own, because the panel loads on the main one. The scripts of the panel change its text and close it.
using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Markup;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace OptiEleven {
    public static class Splash {
        [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int attr, ref int val, int size);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongW")] static extern int GetWindowLong(IntPtr h, int i);
        [DllImport("user32.dll", EntryPoint = "SetWindowLongW")] static extern int SetWindowLong(IntPtr h, int i, int v);
        const string Xaml = @"
<Window xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' Title='OptiEleven'
        Width='340' SizeToContent='Height' WindowStyle='None' ResizeMode='NoResize' WindowStartupLocation='CenterScreen' ShowInTaskbar='False' ShowActivated='True'
        FontFamily='Segoe UI Variable Text, Segoe UI' UseLayoutRounding='True'>
  <StackPanel Margin='28,26,28,28'>
    <DockPanel>
      <Image x:Name='Logo' Width='44' Height='44' Margin='0,0,16,0' FlowDirection='LeftToRight'/>
      <StackPanel VerticalAlignment='Center'>
        <TextBlock Text='OptiEleven' FontFamily='Segoe UI Variable Display, Segoe UI' FontSize='20' FontWeight='SemiBold'/>
        <TextBlock x:Name='Say' FontSize='13' Opacity='0.75' TextWrapping='Wrap' Margin='0,1,0,0'/>
      </StackPanel>
    </DockPanel>
    <ProgressBar x:Name='Bar' Height='3' Margin='0,22,0,0' IsIndeterminate='True' BorderThickness='0'/>
  </StackPanel>
</Window>";
        static Window w; static string text; static bool closed; static readonly object gate = new object();
        static Brush Fill(string hex) { return new SolidColorBrush((Color)ColorConverter.ConvertFromString(hex)); }

        public static void Open(string say, bool dark, bool rtl) {
            text = say;
            var t = new Thread(delegate() {
                try {
                    var x = (Window)XamlReader.Parse(Xaml);
                    x.Background = Fill(dark ? "#202020" : "#f3f3f3"); x.Foreground = Fill(dark ? "#ffffff" : "#1a1a1a"); x.FlowDirection = rtl ? FlowDirection.RightToLeft : FlowDirection.LeftToRight;
                    var bar = (ProgressBar)x.FindName("Bar"); bar.Background = Fill(dark ? "#3a4442" : "#d9e2e0"); bar.Foreground = Fill(dark ? "#4cc3b6" : "#0d7a72");
                    ((Image)x.FindName("Logo")).Source = x.Icon = BitmapFrame.Create(new Uri(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "assets\\icon-256.png")), BitmapCreateOptions.None, BitmapCacheOption.OnLoad);
                    x.SourceInitialized += delegate {
                        var h = new WindowInteropHelper(x).Handle; int round = 2; DwmSetWindowAttribute(h, 33, ref round, 4);
                        SetWindowLong(h, -20, GetWindowLong(h, -20) | 0x80);   // WS_EX_TOOLWINDOW: not in Alt+Tab
                    };
                    x.ContentRendered += delegate { x.Topmost = true; x.Topmost = false; x.Activate(); };   // in front when it opens (a task may have started this), not always on top
                    lock (gate) { if (closed) return; w = x; ((TextBlock)x.FindName("Say")).Text = text; }
                    x.ShowDialog();
                }
                catch { }   // only a notice: the panel opens without it
            });
            t.SetApartmentState(ApartmentState.STA); t.IsBackground = true; t.Start();
        }
        public static void Say(string say) { lock (gate) { text = say; if (w != null) w.Dispatcher.BeginInvoke(new Action(delegate { ((TextBlock)w.FindName("Say")).Text = say; })); } }
        // it is gone when this returns, so the panel never shows beside it
        public static void Close() {
            Window x; lock (gate) { closed = true; x = w; w = null; }
            if (x != null) try { x.Dispatcher.Invoke(new Action(x.Close), DispatcherPriority.Normal, CancellationToken.None, TimeSpan.FromSeconds(1)); } catch (TimeoutException) { } catch (OperationCanceledException) { }
        }
    }
}
