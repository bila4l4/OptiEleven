// OptiEleven-Admin.exe - what the task in Task Scheduler starts (OptiEleven\Admin.ps1). It opens the OptiEleven.exe beside it with the same
// arguments, waits for it and returns its exit code.
// It is not .NET like the rest because any program of the user can write in HKCU\Environment, the task starts as administrator with those
// variables, and .NET loads the DLL that COR_PROFILER names before the first line of Main. Nothing here is read from the variables it is given:
// all of them go, and OptiEleven.exe gets new ones made from what Windows says. COR_ENABLE_PROFILING is one of those: without it .NET would look
// for the same names in HKCU\Software\Microsoft\.NETFramework. What the task may ask for is decided there (Admin.cs, Allowed).
// Built by build/Native.ps1 with MSVC.
#define WIN32_LEAN_AND_MEAN
#define SECURITY_WIN32
#include <windows.h>
#include <security.h>
#include <shlobj.h>
#include <strsafe.h>
#include <userenv.h>

#define LEN 32768   // the longest path, command line or variable that Windows takes

static WCHAR exe[LEN], line[LEN], win[MAX_PATH], sys[MAX_PATH], me[LEN], local[LEN], text[LEN];

static int Failed(void) { DWORD e = GetLastError(); return e ? (int)e : 1; }

static BOOL Set(PCWSTR name, PCWSTR folder, PCWSTR rest) {
    return SUCCEEDED(StringCchPrintfW(text, LEN, L"%s%s", folder, rest)) && SetEnvironmentVariableW(name, text);
}

// the "name=value" texts of a block, one after another: into the variables of this process, or out of them
static BOOL Each(PWSTR p, BOOL keep) {
    BOOL ok = TRUE;
    while (*p) {
        PWSTR next = p + lstrlenW(p) + 1, eq = p + 1;   // from the second letter: Windows keeps some with a name like "=C:"
        while (*eq && *eq != L'=') eq++;
        if (*eq) { *eq = 0; if (!SetEnvironmentVariableW(p, keep ? eq + 1 : NULL)) ok = FALSE; }
        p = next;
    }
    return ok;
}

static BOOL Forget(void) {
    PWSTR all = GetEnvironmentStringsW(); BOOL none;
    if (!all) return FALSE;
    Each(all, FALSE); FreeEnvironmentStringsW(all);
    all = GetEnvironmentStringsW(); if (!all) return FALSE;
    none = !*all; FreeEnvironmentStringsW(all);
    if (!none) SetLastError(ERROR_BAD_ENVIRONMENT);
    return none;
}

static BOOL SetWindows(void) {
    WCHAR drive[3] = { win[0], win[1], 0 };
    return Set(L"SystemRoot", win, L"") && Set(L"windir", win, L"") && Set(L"SystemDrive", drive, L"") && Set(L"ComSpec", sys, L"\\cmd.exe");
}

// A folder of the user, which they may have moved. It has to be inside their profile, like in Admin.CleanEnvironment; if not, the usual one
static BOOL UserFolder(REFKNOWNFOLDERID id, PCWSTR usual, PWSTR out) {
    PWSTR p = NULL; int n = lstrlenW(me); BOOL ok = FALSE; DWORD got;
    if (SUCCEEDED(SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, NULL, &p))) {
        got = GetFullPathNameW(p, LEN, out, NULL);   // without the ".." that could take it somewhere else
        ok = got > (DWORD)n && got < LEN && out[n] == L'\\' && CompareStringOrdinal(out, n, me, n, TRUE) == CSTR_EQUAL;
    }
    CoTaskMemFree(p);
    return ok || SUCCEEDED(StringCchPrintfW(out, LEN, L"%s%s", me, usual));
}

static BOOL SetUser(void) {
    static WCHAR roaming[LEN], name[LEN];
    HANDLE token; DWORD n = LEN; BOOL ok; PWSTR user;
    if (!OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &token)) return FALSE;
    ok = GetUserProfileDirectoryW(token, me, &n); CloseHandle(token);   // from the registry of the PC, by the SID of the user
    if (!ok || !Set(L"USERPROFILE", me, L"")) return FALSE;             // before the folders: the registry has them as %USERPROFILE%\AppData...
    if (me[0] && me[1] == L':') {
        WCHAR drive[3] = { me[0], L':', 0 };
        if (!Set(L"HOMEDRIVE", drive, L"") || !Set(L"HOMEPATH", me + 2, L"")) return FALSE;
    }
    if (!UserFolder(&FOLDERID_LocalAppData, L"\\AppData\\Local", local) || !UserFolder(&FOLDERID_RoamingAppData, L"\\AppData\\Roaming", roaming)) return FALSE;
    if (!Set(L"LOCALAPPDATA", local, L"") || !Set(L"APPDATA", roaming, L"") || !Set(L"TEMP", local, L"\\Temp") || !Set(L"TMP", local, L"\\Temp")) return FALSE;
    // "DOMAIN\user", or only the user if Windows doesn't say the domain
    n = LEN;
    if (GetUserNameExW(NameSamCompatible, name, &n)) {
        for (user = name; *user && *user != L'\\'; user++) { }
        if (*user) { *user++ = 0; return Set(L"USERDOMAIN", name, L"") && Set(L"USERDOMAIN_ROAMINGPROFILE", name, L"") && Set(L"USERNAME", user, L""); }
    }
    n = LEN;
    return GetUserNameW(name, &n) && Set(L"USERNAME", name, L"");
}

static BOOL NewEnvironment(void) {
    void *machine; BOOL ok;
    // the folders of Windows first: the variables of the PC are written with %SystemRoot%. One written with others of them may stay with its %:
    // Admin.CleanEnvironment, the second defence, reads them all again
    if (!Forget() || !SetWindows() || !CreateEnvironmentBlock(&machine, NULL, FALSE)) return FALSE;   // NULL: only those of the PC
    ok = Each(machine, TRUE); DestroyEnvironmentBlock(machine);
    return ok && SetWindows() && SetUser() && Set(L"COR_ENABLE_PROFILING", L"0", L"");   // the environment wins over the registry
}

int WINAPI wWinMain(HINSTANCE a, HINSTANCE b, PWSTR c, int d) {
    STARTUPINFOW si = { sizeof si }; PROCESS_INFORMATION pi; DWORD n, code; PWSTR name, args; BOOL quoted = FALSE;
    (void)a; (void)b; (void)c; (void)d;
    if (!SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32)) return Failed();
    n = GetSystemWindowsDirectoryW(win, MAX_PATH); if (!n || n >= MAX_PATH) return Failed();
    n = GetSystemDirectoryW(sys, MAX_PATH); if (!n || n >= MAX_PATH) return Failed();

    n = GetModuleFileNameW(NULL, exe, LEN); if (!n || n >= LEN) return Failed();
    for (name = exe + n; name > exe && name[-1] != L'\\'; name--) { }
    if (FAILED(StringCchCopyW(name, LEN - (name - exe), L"OptiEleven.exe"))) return 1;

    // all that comes after the name of this program, letter by letter
    for (args = GetCommandLineW(); *args && (quoted || *args > L' '); args++) if (*args == L'"') quoted = !quoted;
    while (*args && *args <= L' ') args++;
    if (FAILED(StringCchPrintfW(line, LEN, L"\"%s\" %s", exe, args))) return 1;

    if (!NewEnvironment()) return Failed();
    if (!CreateProcessW(exe, line, NULL, NULL, FALSE, 0, NULL, sys, &si, &pi)) return Failed();
    CloseHandle(pi.hThread);
    // the task is running while the panel is (Admin.Ended)
    if (WaitForSingleObject(pi.hProcess, INFINITE) != WAIT_OBJECT_0 || !GetExitCodeProcess(pi.hProcess, &code)) code = (DWORD)Failed();
    CloseHandle(pi.hProcess);
    return (int)code;
}
