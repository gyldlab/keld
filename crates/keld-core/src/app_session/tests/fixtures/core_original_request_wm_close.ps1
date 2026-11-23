param(
  [Parameter(Mandatory = $true)][ValidateSet('Post', 'Verify')][string]$Action,
  [Parameter(Mandatory = $true)][int]$OwnerPid,
  [long]$Hwnd = 0
)
$ErrorActionPreference = 'Stop'
# A separate OS process posts the real WM_CLOSE. No Core/native hook constructs
# a CloseRequested fact and no application API invokes RequestClose.
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;
public static class KeldOriginalCloseProbe {
    private delegate bool Enumerate(IntPtr window, IntPtr context);
    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool EnumWindows(Enumerate callback, IntPtr context);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetWindowTextW(IntPtr window, StringBuilder buffer, int capacity);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr window, out uint process);
    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll", SetLastError = true, EntryPoint = "PostMessageW")]
    private static extern bool PostMessage(IntPtr window, uint message, IntPtr wp, IntPtr lp);
    private static uint ProcessOf(IntPtr window) {
        uint process;
        GetWindowThreadProcessId(window, out process);
        return process;
    }
    public static long Post(uint pid) {
        var matching = new List<IntPtr>();
        var observations = new List<string>();
        Enumerate callback = delegate(IntPtr window, IntPtr context) {
            if (ProcessOf(window) != pid) return true;
            var title = new StringBuilder(256);
            GetWindowTextW(window, title, title.Capacity);
            observations.Add(window.ToInt64().ToString() + ":" + title.ToString());
            if (title.ToString() == "Keld") matching.Add(window);
            return true;
        };
        if (!EnumWindows(callback, IntPtr.Zero))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "EnumWindows");
        if (matching.Count != 1)
            throw new InvalidOperationException("expected one Keld HWND for PID "
                + pid + ", got " + matching.Count + ": " + string.Join(";", observations));
        var hwnd = matching[0];
        if (!PostMessage(hwnd, 0x0010u, IntPtr.Zero, IntPtr.Zero))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "PostMessageW WM_CLOSE");
        return hwnd.ToInt64();
    }
    public static void Verify(uint pid, long raw) {
        var hwnd = new IntPtr(raw);
        if (!IsWindow(hwnd) || ProcessOf(hwnd) != pid)
            throw new InvalidOperationException("dirty Cancel did not retain exact native HWND");
        var title = new StringBuilder(256);
        GetWindowTextW(hwnd, title, title.Capacity);
        if (title.ToString() != "Keld")
            throw new InvalidOperationException("original native HWND title changed");
    }
}
'@
if ($OwnerPid -le 0) { throw 'invalid original Host PID' }
if ($Action -eq 'Post') {
  $actual = [KeldOriginalCloseProbe]::Post([uint32]$OwnerPid)
  Write-Output "KELD_WM_CLOSE_POSTED hwnd=$actual owner=$OwnerPid"
} else {
  if ($Hwnd -eq 0) { throw 'missing exact original HWND' }
  [KeldOriginalCloseProbe]::Verify([uint32]$OwnerPid, $Hwnd)
  Write-Output "KELD_WM_CLOSE_RETAINED hwnd=$Hwnd owner=$OwnerPid"
}
