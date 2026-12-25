// One OptiEleven at a time, like any other program of Windows. The first process keeps an event until its window closes; the ones opened after it
// leave there the page they were asked for and end, and the open window comes to the front. Two events: the panel as administrator, and the one
// that only shows things because the user said no to Windows (the first closes the second).
// Shared by OptiEleven.exe, OptiEleven-Tray.exe and, through its public class, the scripts of the panel.
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.AccessControl;
using System.Security.Cryptography;
using System.Security.Principal;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace OptiEleven {
    public static class Panel {
        [DllImport("user32.dll")] static extern bool AllowSetForegroundWindow(int pid);
        public const string Exit = "exit";   // instead of a page: close
        // WPF works as in .NET 4.0 for a program that doesn't say its version: blurry on a second screen with another scale, and without
        // what came later for screen readers and the keyboard (the name of a button shows when it gets the focus). Before the first window
        internal static void ModernWpf() {
            foreach (var s in new[] { "System.Windows.DoNotScaleForDpiChanges", "System.Windows.DoNotUsePresentationDpiCapabilityTier2OrGreater", "UseLegacyAccessibilityFeatures", "UseLegacyAccessibilityFeatures.2", "UseLegacyAccessibilityFeatures.3", "UseLegacyAccessibilityFeatures.4", "UseLegacyToolTipDisplay" })
                AppContext.SetSwitch("Switch." + s, false);
        }
        // for the tests, which must not reach the real panel of the PC
        public static string Names = "Local\\OptiEleven-";
        public static string Dir = Path.Combine(Environment.GetEnvironmentVariable("LOCALAPPDATA") ?? "", "OptiEleven");
        // any program can make an event with this name, but only an elevated one is owned by Administrators
        public static readonly List<string> Owners = new List<string> { "S-1-5-32-544", "S-1-5-18" };
        static EventWaitHandle mine; static string kind;

        static string Kind(bool admin) { return admin ? "window" : "viewer"; }
        static string Note(string k) { return Path.Combine(Dir, k + ".page.txt"); }

        // The one to open its window? If not, the open one already has the page and this process has nothing else to do
        public static bool Enter(string page, bool admin) { return Enter(page, admin, true); }
        static bool Enter(string page, bool admin, bool again) {
            string k = Kind(admin); bool made = true; EventWaitHandle ev = null;
            try {
                if (admin) {
                    // the programs of the user at this screen may ask for a page (the task lets them already), and nothing else
                    var s = new EventWaitHandleSecurity(); s.SetSecurityDescriptorSddlForm("D:(A;;0x1f0003;;;BA)(A;;0x1f0003;;;SY)(A;;0x120002;;;IU)");
                    ev = new EventWaitHandle(false, EventResetMode.AutoReset, Names + k, out made, s);
                }
                else ev = new EventWaitHandle(false, EventResetMode.AutoReset, Names + k, out made);
            }
            catch (UnauthorizedAccessException) { return !Show(page, admin) && !Show(page, true); }   // it is open, or the event is of another program and it opens anyway
            catch (WaitHandleCannotBeOpenedException) { return true; }   // another program has something else with that name
            // if the first one closed just now, once more: a window without its event could not be found by the next click
            if (!made) { ev.Dispose(); return !Show(page, admin) && (!again || Enter(page, admin, false)); }
            mine = ev; kind = k;
            if (admin) Show(Exit, false);
            return true;
        }
        static EventWaitHandle Find(bool admin) {
            EventWaitHandle ev = null;
            try {
                if (!EventWaitHandle.TryOpenExisting(Names + Kind(admin), EventWaitHandleRights.Modify | EventWaitHandleRights.Synchronize | EventWaitHandleRights.ReadPermissions, out ev)) return null;
                if (!admin || Owners.Contains(ev.GetAccessControl().GetOwner(typeof(SecurityIdentifier)).Value)) return ev;
            }
            catch (UnauthorizedAccessException) { }
            if (ev != null) ev.Dispose();
            return null;
        }
        public static bool IsOpen(bool admin) { using (var ev = Find(admin)) return ev != null; }
        // false if there is no panel to show
        public static bool Show(string page, bool admin) {
            using (var ev = Find(admin)) {
                if (ev == null) return false;
                try { Directory.CreateDirectory(Dir); File.WriteAllText(Note(Kind(admin)), page); } catch (IOException) { } catch (UnauthorizedAccessException) { }
                AllowSetForegroundWindow(-1);   // the click was here, so Windows would not let the other process come to the front
                return ev.Set();
            }
        }
        // For the timer of the window: null if nobody has asked, or the page ("" if what they left is not one)
        public static string Asked() {
            if (mine == null || !mine.WaitOne(0)) return null;
            // read once: an old "exit" must not close the panel if a later note can't be written
            string p = "";
            try { p = File.ReadAllText(Note(kind)); File.Delete(Note(kind)); } catch (IOException) { } catch (UnauthorizedAccessException) { }
            return Regex.IsMatch(p, "\\A[A-Za-z0-9_-]{1,40}\\z") ? p : "";
        }
        // the window has closed, and this process may open another one (a new language, an update)
        public static void Leave() { if (mine != null) { mine.Dispose(); mine = null; } }

        // the same names as Get-OEMutexName in Update.ps1: one set per app folder
        public static string ObjectName(string dir, string what) {
            using (var sha = SHA256.Create()) {
                var h = sha.ComputeHash(Encoding.Unicode.GetBytes(Path.GetFullPath(dir).TrimEnd('\\').ToUpperInvariant()));
                var s = new StringBuilder("Local\\OptiEleven-" + what + "-");
                for (int i = 0; i < 8; i++) s.Append(h[i].ToString("x2"));
                return s.ToString();
            }
        }
        // Is an update putting the new version in this folder right now? It opens the panel when it ends. With its note of the last minutes too: any
        // program can hold a mutex of that name, and it must not keep the panel from opening
        public static bool Updating(string app) {
            Mutex m;
            try { if (!Mutex.TryOpenExisting(ObjectName(app, "helper"), out m)) return false; m.Dispose(); } catch (UnauthorizedAccessException) { }
            try { return (DateTime.UtcNow - File.GetLastWriteTimeUtc(Path.Combine(app, ".update-helper"))).TotalMinutes < 5; } catch (IOException) { return true; }
        }
    }
}
