param([int]$Editor, [string]$Picture)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class Desk {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int x, y, right, bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct Cursor { public int size, flags; public IntPtr handle; public int x, y; }
    [StructLayout(LayoutKind.Sequential)] public struct Icon { public int icon, x, y; public IntPtr mask, color; }
    [DllImport("user32")] public static extern bool GetClientRect(IntPtr window, out Rect bounds);
    [DllImport("user32")] public static extern bool ClientToScreen(IntPtr window, ref Rect origin);
    [DllImport("user32")] public static extern bool GetCursorInfo(ref Cursor cursor);
    [DllImport("user32")] static extern IntPtr GetCursor();
    [DllImport("kernel32")] static extern uint GetCurrentThreadId();
    [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, IntPtr process);
    [DllImport("user32")] static extern bool AttachThreadInput(uint from, uint to, bool join);
    public static IntPtr WindowCursor(IntPtr window) {
        uint from = GetCurrentThreadId(), to = GetWindowThreadProcessId(window, IntPtr.Zero);
        if (!AttachThreadInput(from, to, true)) return IntPtr.Zero;
        try { return GetCursor(); }
        finally { AttachThreadInput(from, to, false); }
    }
    [DllImport("user32")] public static extern bool GetIconInfo(IntPtr handle, out Icon icon);
    [DllImport("user32")] public static extern bool DrawIconEx(IntPtr dc, int x, int y, IntPtr handle, int width, int height, int frame, IntPtr brush, int flags);
    [DllImport("gdi32")] public static extern bool DeleteObject(IntPtr handle);
    [DllImport("user32")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32")] public static extern void mouse_event(int flags, int x, int y, int data, IntPtr extra);
}
'@
$until = (Get-Date).AddSeconds(60)
do {
    Start-Sleep -Milliseconds 300
    $window = (Get-Process -Id $Editor).MainWindowHandle
    $box = [Desk+Rect]::new()
    if ((Get-Date) -gt $until) { throw "No editor window" }
} until ([Desk]::GetClientRect($window, [ref]$box) -and $box.right -ge 800)
[void][Desk]::SetForegroundWindow($window)
Start-Sleep -Milliseconds 400
if (![Desk]::ClientToScreen($window, [ref]$box)) { throw "No client area" }
function Read-Pointer {
    $pointer = [Desk+Cursor]::new()
    $pointer.size = [Runtime.InteropServices.Marshal]::SizeOf($pointer)
    if (![Desk]::GetCursorInfo([ref]$pointer)) { throw "Cannot locate the pointer" }
    if ($pointer.handle -eq [IntPtr]::Zero) { $pointer.handle = [Desk]::WindowCursor($window) }
    return $pointer
}
function Save-Window($name) {
    $shot = [Drawing.Bitmap]::new($box.right, $box.bottom)
    $canvas = [Drawing.Graphics]::FromImage($shot)
    $canvas.CopyFromScreen($box.x, $box.y, 0, 0, $shot.Size)
    $file = "$PWD/target/report/$name.png"
    $shot.Save($file, [Drawing.Imaging.ImageFormat]::Png)
    $cursor = Read-Pointer
    $icon = [Desk+Icon]::new()
    Write-Host "$name at $($cursor.x),$($cursor.y) flags $($cursor.flags) handle $($cursor.handle)"
    if (![Desk]::GetIconInfo($cursor.handle, [ref]$icon)) {
        $canvas.Dispose()
        $shot.Dispose()
        return
    }
    $dc = $canvas.GetHdc()
    $drawn = [Desk]::DrawIconEx($dc, $cursor.x-$box.x-$icon.x, $cursor.y-$box.y-$icon.y, $cursor.handle, 0, 0, 0, 0, 3)
    $canvas.ReleaseHdc($dc)
    [void][Desk]::DeleteObject($icon.mask)
    [void][Desk]::DeleteObject($icon.color)
    $shot.Save($file, [Drawing.Imaging.ImageFormat]::Png)
    $canvas.Dispose()
    $shot.Dispose()
    Write-Host "$name at $($cursor.x),$($cursor.y) hotspot $($icon.x),$($icon.y)"
    if (!$drawn) { throw "Cannot draw the pointer" }
    if ($name -eq "knob") { $script:glove = ($icon.x -eq 12 -and $icon.y -eq 24) }
}
function Move-Pointer($x, $y) {
    [Desk]::mouse_event(1, 1, 0, 0, 0)
    if (![Desk]::SetCursorPos($x, $y)) { throw "Cannot move pointer" }
    Start-Sleep -Milliseconds 600
}
if ($Picture -eq "start") {
    Move-Pointer ($box.x+140) ($box.y+180)
    Save-Window start
    [Desk]::mouse_event(2, 0, 0, 0, 0)
    [Desk]::mouse_event(4, 0, 0, 0, 0)
} elseif ($Picture -eq "knob") {
    $x = $box.x + [int]($box.right/2) - 65
    $y = $box.y + [int]($box.bottom/2)
    Move-Pointer $x $y
    Save-Window knob
    $before = Read-Pointer
    [Desk]::mouse_event(2, 0, 0, 0, 0)
    try {
        Start-Sleep -Milliseconds 500
        for ($i = 0; $i -lt 12; $i++) {
            [Desk]::mouse_event(1, 6, -5, 0, 0)
            Start-Sleep -Milliseconds 50
        }
        Save-Window held
        $held = Read-Pointer
    } finally {
        [Desk]::mouse_event(4, 0, 0, 0, 0)
    }
    Start-Sleep -Milliseconds 500
    [Desk]::mouse_event(1, -70, 0, 0, 0)
    Start-Sleep -Milliseconds 500
    Save-Window released
    if ($held.x -ne $x -or $held.y -ne $y) { throw "The knob let the pointer move" }
    if (!$glove -or $held.handle -eq [IntPtr]::Zero -or $before.handle -eq $held.handle) { throw "Missing glove or no change when pressed" }
    if ((Read-Pointer).x -eq $x) { throw "The knob kept the pointer after release" }
} else {
    Save-Window $Picture
}
