# The window of the editor that a person sees. .NET's MainWindowHandle is now and then a hidden one of the window library, "Winit Thread Event Target".
Add-Type -Name Real -Namespace Smoke -MemberDefinition @'
delegate bool Each(IntPtr h, IntPtr l);
[DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
[DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
[DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint how);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
public static IntPtr Of(int pid) {
  IntPtr found = IntPtr.Zero;
  EnumWindows(delegate(IntPtr h, IntPtr l) {
    int p; GetWindowThreadProcessId(h, out p); if (p != pid || !IsWindowVisible(h) || GetWindow(h, 4) != IntPtr.Zero) return true;
    System.Text.StringBuilder s = new System.Text.StringBuilder(200); GetClassName(h, s, 200); if (s.ToString().StartsWith("Winit")) return true;
    found = h; return false;
  }, IntPtr.Zero);
  return found;
}
public static bool Close(int pid) { IntPtr h = Of(pid); return h != IntPtr.Zero && PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero); }
'@
function Hwnd($p) { if ($p) { [Smoke.Real]::Of($p.Id) } else { [IntPtr]::Zero } }
function CloseReal($p) { [Smoke.Real]::Close($p.Id) }
