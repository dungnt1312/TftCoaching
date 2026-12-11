param([string]$Tab = 'player', [int]$Wait = 14, [string]$Name = 'offscreen', [string]$Size = '1400x1000', [int]$Ticks = 0, [int]$WheelX = 700)
# Off-screen, no-focus screenshot of the debug build (TFT_CAPTURE=1). A watchdog kills the app at
# once if its window ever overlaps a monitor. Scrolling uses posted WM_MOUSEWHEEL to that window
# only (the real cursor never moves).
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root "target\debug\TftCoaching.exe"
Add-Type -AssemblyName System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W4 {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] public static extern int GetSystemMetrics(int i);
  public delegate bool EnumProc(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr p);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  // Largest visible window of the process (GPUI also owns 0x0 helper windows).
  public static IntPtr Find(uint pid) { IntPtr found = IntPtr.Zero; long best = 0; EnumWindows((h, p) => { uint q; GetWindowThreadProcessId(h, out q); if (q == pid && IsWindowVisible(h)) { RECT r; GetWindowRect(h, out r); long a = (long)(r.R - r.L) * (r.B - r.T); if (a > best) { best = a; found = h; } } return true; }, IntPtr.Zero); return found; }
  // True when any visible, non-empty window of the process overlaps the virtual screen.
  public static bool AnyOnScreen(uint pid, int vx, int vy, int vw, int vh) { bool hit = false; EnumWindows((h, p) => { uint q; GetWindowThreadProcessId(h, out q); if (q == pid && IsWindowVisible(h)) { RECT r; GetWindowRect(h, out r); if (r.R - r.L > 1 && r.B - r.T > 1 && r.R > vx && r.L < vx + vw && r.B > vy && r.T < vy + vh) hit = true; } return true; }, IntPtr.Zero); return hit; }
}
"@
$vx = [W4]::GetSystemMetrics(76); $vy = [W4]::GetSystemMetrics(77); $vw = [W4]::GetSystemMetrics(78); $vh = [W4]::GetSystemMetrics(79)
$env:TFT_START_TAB = $Tab; $env:TFT_CAPTURE = '1'; $env:TFT_CAPTURE_SIZE = $Size
$p = Start-Process -FilePath $exe -WorkingDirectory $root -NoNewWindow -PassThru
Remove-Item Env:TFT_START_TAB, Env:TFT_CAPTURE, Env:TFT_CAPTURE_SIZE
$h = [IntPtr]::Zero
$deadline = (Get-Date).AddSeconds($Wait)
while ((Get-Date) -lt $deadline) {
  Start-Sleep -Milliseconds 100
  if ([W4]::AnyOnScreen([uint32]$p.Id, $vx, $vy, $vw, $vh)) {
    Stop-Process -Id $p.Id -Force; "ABORTED: a window became visible on a monitor"; return
  }
  $h = [W4]::Find([uint32]$p.Id)
}
if ($h -eq [IntPtr]::Zero) { Stop-Process -Id $p.Id -Force; "ABORTED: no window found"; return }
$r = New-Object W4+RECT; [W4]::GetWindowRect($h, [ref]$r) | Out-Null
if ($Ticks -gt 0) {
  $sx = $r.L + $WheelX; $sy = $r.T + 600
  $l = [IntPtr](($sy -shl 16) -bor ($sx -band 0xffff))
  for ($i = 0; $i -lt $Ticks; $i++) { [W4]::PostMessage($h, 0x020A, [IntPtr]([int](((-120) -shl 16) -band 0xffff0000)), $l) | Out-Null; Start-Sleep -Milliseconds 80 }
  Start-Sleep -Seconds 2
}
$bmp = New-Object System.Drawing.Bitmap ($r.R - $r.L), ($r.B - $r.T)
$g = [System.Drawing.Graphics]::FromImage($bmp); $hdc = $g.GetHdc()
[W4]::PrintWindow($h, $hdc, 2) | Out-Null
$g.ReleaseHdc($hdc); $g.Dispose()
$dir = if ($env:TFT_CAPTURE_OUT) { $env:TFT_CAPTURE_OUT } else { $env:TEMP }; $out = Join-Path $dir "$Name.png"; $bmp.Save($out, [System.Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
Stop-Process -Id $p.Id -Force
"rect $($r.L),$($r.T) $($r.R - $r.L)x$($r.B - $r.T); virtual screen $vx,$vy ${vw}x$vh"
$out
