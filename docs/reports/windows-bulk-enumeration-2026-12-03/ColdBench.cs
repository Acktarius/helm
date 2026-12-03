using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Threading;

// ponytail: throwaway read-only benchmark for one question (does parallel prefix
// enumeration beat a serial scan on a cold NTFS directory index?). Not product code.
public static class ColdBench
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct WIN32_FIND_DATAW
    {
        public uint dwFileAttributes;
        public long ftCreationTime, ftLastAccessTime, ftLastWriteTime;
        public uint nFileSizeHigh, nFileSizeLow, dwReserved0, dwReserved1;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string cFileName;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 14)] public string cAlternateFileName;
    }

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr FindFirstFileExW(string name, int infoLevel, out WIN32_FIND_DATAW data, int searchOp, IntPtr filter, int flags);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool FindNextFileW(IntPtr h, out WIN32_FIND_DATAW data);
    [DllImport("kernel32.dll")] static extern bool FindClose(IntPtr h);

    [DllImport("ntdll.dll")] static extern int NtSetSystemInformation(int cls, ref int info, int len);
    [DllImport("ntdll.dll")] static extern int RtlAdjustPrivilege(int privilege, bool enable, bool currentThread, out bool wasEnabled);

    const int FindExInfoBasic = 1, LARGE_FETCH = 2;

    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr FindFirstFileW(string name, out WIN32_FIND_DATAW data);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateFileW(string name, uint access, uint share, IntPtr sa, uint disp, uint flags, IntPtr tmpl);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetFileInformationByHandleEx(IntPtr h, int cls, IntPtr buf, uint size);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);

    /// FindFirstFileExW with an explicit info level (0 Standard incl. 8.3, 1 Basic) and flags (0 or LARGE_FETCH).
    public static string Ex(string dir, int infoLevel, int flags)
    {
        var sw = Stopwatch.StartNew();
        WIN32_FIND_DATAW d;
        IntPtr h = FindFirstFileExW(dir + "\\*", infoLevel, out d, 0, IntPtr.Zero, flags);
        if (h == INVALID) throw new Win32Exception(Marshal.GetLastWin32Error());
        int n = 0;
        try { do { n++; } while (FindNextFileW(h, out d)); } finally { FindClose(h); }
        return n + "," + sw.ElapsedMilliseconds;
    }

    /// FindFirstFileW: Standard info level (8.3 names), no large fetch.
    public static string PlainFindFirst(string dir)
    {
        var sw = Stopwatch.StartNew();
        WIN32_FIND_DATAW d;
        IntPtr h = FindFirstFileW(dir + "\\*", out d);
        if (h == INVALID) throw new Win32Exception(Marshal.GetLastWin32Error());
        int n = 0;
        try { do { n++; } while (FindNextFileW(h, out d)); } finally { FindClose(h); }
        return n + "," + sw.ElapsedMilliseconds;
    }

    /// GetFileInformationByHandleEx(FileFullDirectoryInfo / restart) with a caller buffer.
    public static string ByHandle(string dir, int bufBytes)
    {
        var sw = Stopwatch.StartNew();
        IntPtr h = CreateFileW(dir, 0x0001 /*FILE_LIST_DIRECTORY*/, 7, IntPtr.Zero, 3, 0x02000000 /*BACKUP_SEMANTICS*/, IntPtr.Zero);
        if (h == INVALID) throw new Win32Exception(Marshal.GetLastWin32Error());
        IntPtr buf = Marshal.AllocHGlobal(bufBytes);
        int n = 0, calls = 0, cls = 14; // FileFullDirectoryRestartInfo, then FileFullDirectoryInfo (14)
        try
        {
            cls = 15; // FileFullDirectoryRestartInfo
            while (GetFileInformationByHandleEx(h, cls, buf, (uint)bufBytes))
            {
                calls++; cls = 14;
                int off = 0;
                while (true)
                {
                    int next = Marshal.ReadInt32(buf, off);
                    n++;
                    if (next == 0) break;
                    off += next;
                }
            }
            int err = Marshal.GetLastWin32Error();
            if (err != 18) throw new Win32Exception(err);
        }
        finally { Marshal.FreeHGlobal(buf); CloseHandle(h); }
        return n + "," + calls + "calls," + sw.ElapsedMilliseconds;
    }
    static readonly IntPtr INVALID = new IntPtr(-1);

    /// Flush modified pages, then purge the standby list (needs admin).
    public static string PurgeStandby()
    {
        bool was;
        int p = RtlAdjustPrivilege(13 /*SeProfileSingleProcessPrivilege*/, true, false, out was);
        // Empty all working sets (incl. the system file cache) so cached directory
        // index pages move to standby, then flush modified and purge standby.
        int empty = 2, flush = 3, purge = 4;
        int e = NtSetSystemInformation(80 /*SystemMemoryListInformation*/, ref empty, 4);
        int a = NtSetSystemInformation(80, ref flush, 4);
        int b = NtSetSystemInformation(80, ref purge, 4);
        return string.Format("priv=0x{0:X} empty=0x{1:X} flush=0x{2:X} purge=0x{3:X}", p, e, a, b);
    }

    static int Enumerate(string dir, string pattern, HashSet<string> seen)
    {
        WIN32_FIND_DATAW d;
        IntPtr h = FindFirstFileExW(dir + "\\" + pattern, FindExInfoBasic, out d, 0, IntPtr.Zero, LARGE_FETCH);
        if (h == INVALID)
        {
            int err = Marshal.GetLastWin32Error();
            if (err == 2 || err == 18) return 0; // no match
            throw new Win32Exception(err);
        }
        int n = 0;
        try
        {
            do
            {
                if (d.cFileName == "." || d.cFileName == "..") continue;
                n++;
                if (seen != null) lock (seen) seen.Add(d.cFileName);
            } while (FindNextFileW(h, out d));
        }
        finally { FindClose(h); }
        return n;
    }

    /// Returns "entries,firstEntryMs,totalMs".
    public static string Serial(string dir)
    {
        var sw = Stopwatch.StartNew();
        int n = Enumerate(dir, "*", null);
        return n + "," + sw.ElapsedMilliseconds;
    }

    /// Patterns are pulled largest-first by `workers` threads. Returns "entries,distinct,totalMs".
    public static string Parallel(string dir, string[] patterns, int workers)
    {
        var seen = new HashSet<string>(StringComparer.Ordinal);
        int next = -1, total = 0;
        Exception failure = null;
        var sw = Stopwatch.StartNew();
        var threads = new List<Thread>();
        for (int w = 0; w < workers; w++)
        {
            var t = new Thread(() =>
            {
                try
                {
                    int i;
                    while ((i = Interlocked.Increment(ref next)) < patterns.Length)
                        Interlocked.Add(ref total, Enumerate(dir, patterns[i], seen));
                }
                catch (Exception e) { failure = e; }
            });
            t.Start();
            threads.Add(t);
        }
        foreach (var t in threads) t.Join();
        if (failure != null) throw failure;
        return total + "," + seen.Count + "," + sw.ElapsedMilliseconds;
    }
}
