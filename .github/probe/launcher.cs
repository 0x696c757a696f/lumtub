using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

// Starts Windows PowerShell on a script the way Lumtub does: from a program
// with no console, detached, and ends while the script waits for it.
public static class Launcher {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct STARTUPINFO {
        public int cb; public string lpReserved, lpDesktop, lpTitle;
        public int dwX, dwY, dwXSize, dwYSize, dwXCountChars, dwYCountChars, dwFillAttribute, dwFlags;
        public short wShowWindow, cbReserved2;
        public IntPtr lpReserved2, hStdInput, hStdOutput, hStdError;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct PROCESS_INFORMATION { public IntPtr hProcess, hThread; public int dwProcessId, dwThreadId; }
    [StructLayout(LayoutKind.Sequential)]
    struct SECURITY_ATTRIBUTES { public int nLength; public IntPtr lpSecurityDescriptor; public bool bInheritHandle; }
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern bool CreateProcessW(string app, StringBuilder cmd, IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string cwd, ref STARTUPINFO si, out PROCESS_INFORMATION pi);
    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    static extern IntPtr CreateFileW(string name, uint access, uint share, ref SECURITY_ATTRIBUTES sa, uint disposition, uint flags, IntPtr template);
    [DllImport("kernel32.dll")] static extern IntPtr GetStdHandle(int which);

    [STAThread]
    public static int Main(string[] args) {
        string template = args[0], script = args[1], mode = args[2];
        int pid = System.Diagnostics.Process.GetCurrentProcess().Id;
        string text = File.ReadAllText(template).Replace("@PID@", pid.ToString());
        File.WriteAllText(script, text, new UTF8Encoding(true));
        uint flags = Convert.ToUInt32(args[3], 16);
        var cmd = new StringBuilder("\"C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe\" -NoProfile -ExecutionPolicy Bypass " + (args[4] == "shown" ? "" : "-WindowStyle Hidden ") + "-File \"" + script + "\"");
        var si = new STARTUPINFO();
        si.cb = Marshal.SizeOf(typeof(STARTUPINFO));
        string own = "stdin " + GetStdHandle(-10) + ", stdout " + GetStdHandle(-11) + ", stderr " + GetStdHandle(-12);
        if (mode == "nul") {
            var sa = new SECURITY_ATTRIBUTES();
            sa.nLength = Marshal.SizeOf(typeof(SECURITY_ATTRIBUTES));
            sa.bInheritHandle = true;
            IntPtr nul = CreateFileW("NUL", 0xC0000000, 3, ref sa, 3, 0, IntPtr.Zero);
            si.dwFlags = 0x100;
            si.hStdInput = nul; si.hStdOutput = nul; si.hStdError = nul;
        }
        PROCESS_INFORMATION pi;
        bool ok = CreateProcessW(null, cmd, IntPtr.Zero, IntPtr.Zero, true, flags | 0x400, IntPtr.Zero, null, ref si, out pi);
        File.WriteAllText(script + ".launched", "started " + ok + ", error " + Marshal.GetLastWin32Error() + ", PowerShell is process " + pi.dwProcessId + ", the launcher " + pid + " with " + own);
        System.Threading.Thread.Sleep(3000);
        return 0;
    }
}
