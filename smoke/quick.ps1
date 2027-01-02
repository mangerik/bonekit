# The mouse on a slow machine, with the packed editor: quick.ps1 <exe> <name> <drags|doubles|look>. Pictures go to out\<name>-*.
# From the measuring of the pull request that made it quick.
param($exe, $name, $what)
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/hwnd.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Name Win -Namespace Smoke -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);'
mkdir out -Force | Out-Null
$settings = "$env:APPDATA\bonekit-editor"
$flags = "$pwd\out\flags.txt"; $env:BK_FLAGS = $flags; Set-Content $flags ''
function Now { [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds() }
function Mark($w) { Add-Content "out\$name-marks.txt" "$(Now) $w" }
function Shot($n) { $b = [System.Windows.Forms.SystemInformation]::VirtualScreen; $i = [System.Drawing.Bitmap]::new($b.Width, $b.Height); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $i.Save("$pwd\out\$name-$n.png"); $i.Dispose() }
function Mouse($w) { [Smoke.Win]::mouse_event($w, 0, 0, 0, [UIntPtr]::Zero) }
function Point($x, $y) { $null = [Smoke.Win]::SetCursorPos([int]$x, [int]$y) }
function Keys($k) { $null = [Smoke.Win]::SetForegroundWindow((Hwnd $script:p)); Start-Sleep -Milliseconds 300; [System.Windows.Forms.SendKeys]::SendWait($k) }
function Open_($path, $log, $size) {
  if (Test-Path $settings) { Remove-Item -Recurse -Force $settings }; mkdir $settings | Out-Null; [IO.File]::WriteAllText("$settings\welcome.txt", 'shown'); [IO.File]::WriteAllText("$settings\version.txt", '0.1.0-alpha.24'); if ($size) { [IO.File]::WriteAllText("$settings\size.txt", $size); [IO.File]::WriteAllText("$settings\motion.txt", 'less') }
  Set-Content $flags ''; $env:BK_LOG = "$pwd\out\$name-$log.log"; $more = @{}; if ($path) { $more.ArgumentList = "`"$path`"" }
  $script:p = Start-Process $exe -PassThru -RedirectStandardError "out\$name-$log-err.txt" @more; $null = $p.Handle
  foreach ($i in 1..60) { Start-Sleep 1; $p.Refresh(); if ($p.HasExited) { throw 'the editor has ended' }; if ((Hwnd $p) -ne 0) { break } }
  foreach ($i in 1..2) { Start-Sleep 4; $p.Refresh(); $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)) }; Start-Sleep 8
}
function Shut { $p.Kill(); $null = $p.WaitForExit(20000); Start-Sleep 1 }
# The place of the sheet of the stage by its colour, as soon as it lies still.
function Sheet {
  $last = ''
  foreach ($try in 1..20) {
    Shot 'sheet'; $i = [System.Drawing.Bitmap]::new("$pwd\out\$name-sheet.png"); $c = [System.Drawing.ColorTranslator]::FromHtml('#E9EEF2').ToArgb(); $x0 = 99999; $x1 = -1; $y0 = 99999; $y1 = -1
    for ($y = 90; $y -lt $i.Height; $y += 3) { for ($x = 0; $x -lt $i.Width; $x += 3) { if ($i.GetPixel($x, $y).ToArgb() -eq $c) { $x0 = [Math]::Min($x0, $x); $x1 = [Math]::Max($x1, $x); $y0 = [Math]::Min($y0, $y); $y1 = [Math]::Max($y1, $y) } } }; $i.Dispose()
    $box = "$x0 $x1 $y0 $y1"; if ($x1 -gt 0 -and $box -eq $last) { return @($x0, $x1, $y0, $y1) }; $last = $box; Start-Sleep 3
  }
  throw "no sheet: $last"
}
# The tip of the hair of Kirana, pt4.
function Tip { $s = Sheet; $high = $s[3] - $s[2]; @([int](($s[0] + $s[1]) / 2 - 0.2975 * $high), [int]($s[2] + 0.4437 * $high)) }
function For_($w, $flag, $seconds = 8) { Set-Content $flags $flag; Point 512 ($script:nudge = if ($script:nudge -eq 757) { 755 } else { 757 }); Start-Sleep 3; Mark "begin $w"; $c = $p.TotalProcessorTime.TotalSeconds; Start-Sleep $seconds; $p.Refresh(); Mark "end $w cpu $([math]::Round(($p.TotalProcessorTime.TotalSeconds - $c) / $seconds, 2))"; Shot $w }
function Kirana { Remove-Item -Recurse -Force work\kirana -ErrorAction SilentlyContinue; mkdir work -Force | Out-Null; Copy-Item -Recurse characters\kirana work\kirana; (Resolve-Path work\kirana).Path }

if ($what -eq 'drags') {
  # Quick drags: ten one way, ten back, 0.25 seconds each. Each is saved, and the file says whether the joint has moved.
  $f = Kirana; $toml = "$f\character.toml"; Open_ $f 'drags'; Keys '3'; Start-Sleep 12; $t = Tip; $d = 0; Shot 'before-drags'; "TIP $t"
  function Text { $s = [IO.File]::Open($toml, 'Open', 'Read', 'ReadWrite, Delete'); $r = [IO.StreamReader]::new($s); $x = $r.ReadToEnd(); $r.Dispose(); $x }
  $got = 0; $was = Text
  foreach ($n in 1..20) {
    $by = if ($n % 2) { 40 } else { -40 }; $x = $t[0] + $d; $y = $t[1]; Point ($x + 9) ($y - 70); Start-Sleep -Milliseconds 1500; Point $x $y; Start-Sleep -Milliseconds 120; Mark "drag $n"
    Mouse 2; foreach ($i in 1..8) { Start-Sleep -Milliseconds 30; Point ($x + $by * $i / 8) $y }; Mouse 4
    $now = $was; foreach ($k in 1..3) { Start-Sleep -Milliseconds 1500; Keys '^s'; foreach ($i in 1..8) { Start-Sleep -Milliseconds 250; $now = Text; if ($now -ne $was) { break } }; if ($now -ne $was) { break } }
    if ($now -ne $was) { $got++; $d += $by; "drag ${n}: counts" } else { "drag ${n}: LOST" }; $was = $now
  }
  Shot 'after-drags'; "RESULT $name drags $got of 20"; Shut
  if ($got -ne 20) { exit 1 }
}
if ($what -eq 'doubles') {
  # Double clicks on the stage beside a component: it goes back from larger to all of it.
  $c = Resolve-Path components\switch; Remove-Item -Recurse -Force work\switch -ErrorAction SilentlyContinue; Copy-Item -Recurse $c work\switch; Open_ (Resolve-Path work\switch).Path 'doubles'
  $root = [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p)); $below = [System.Windows.Automation.TreeScope]::Descendants
  function Element($w) { $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $w); foreach ($i in 1..60) { $e = $root.FindFirst($below, $is); if ($e) { return $e.Current.BoundingRectangle }; Start-Sleep 1 }; Shot 'failed'; throw "no $w" }
  function Wide { (Element 'The drawing, to try it').Width }
  $all = Wide; $got = 0; $done = 0
  foreach ($n in 1..20) {
    $l = Element 'Larger'; Point ($l.X + $l.Width / 2) ($l.Y + $l.Height / 2); Start-Sleep 1; Mouse 2; Start-Sleep -Milliseconds 120; Mouse 4
    foreach ($i in 1..30) { Start-Sleep -Milliseconds 500; if ((Wide) -gt $all) { break } }; $large = Wide; if ($large -le $all) { "double ${n}: Larger did nothing"; continue }
    $r = Element 'The drawing, to try it'; Point ($r.X + $r.Width / 2) ($r.Y + $r.Height + 30); Start-Sleep 1; Mark "double $n"; $done++
    foreach ($i in 1..2) { Mouse 2; Start-Sleep -Milliseconds 60; Mouse 4; Start-Sleep -Milliseconds 100 }
    $w = $large; foreach ($i in 1..16) { Start-Sleep -Milliseconds 500; $w = Wide; if ($w -eq $all) { break } }
    if ($w -eq $all) { $got++; "double ${n}: counts" } else { "double ${n}: LOST ($all, $large, $w)"; $l = Element 'All of it'; Point ($l.X + $l.Width / 2) ($l.Y + $l.Height / 2); Start-Sleep 1; Mouse 2; Start-Sleep -Milliseconds 120; Mouse 4; Start-Sleep 5 }
  }
  "RESULT $name doubles $got of $done"
  # Two slow single clicks, 0.9 seconds apart, are no double click.
  $wrong = 0; foreach ($n in 1..5) {
    $l = Element 'Larger'; Point ($l.X + $l.Width / 2) ($l.Y + $l.Height / 2); Start-Sleep 1; Mouse 2; Start-Sleep -Milliseconds 120; Mouse 4; Start-Sleep 5; $large = Wide
    $r = Element 'The drawing, to try it'; Point ($r.X + $r.Width / 2) ($r.Y + $r.Height + 30); Start-Sleep 1; Mark "two $n"; foreach ($i in 1..2) { Mouse 2; Start-Sleep -Milliseconds 60; Mouse 4; Start-Sleep -Milliseconds 840 }; Start-Sleep 5; if ((Wide) -lt $large) { $wrong++ }
    $l = Element 'All of it'; Point ($l.X + $l.Width / 2) ($l.Y + $l.Height / 2); Start-Sleep 1; Mouse 2; Start-Sleep -Milliseconds 120; Mouse 4; Start-Sleep 5 }
  "RESULT $name two single clicks taken for a double one: $wrong of 5"; Shut
  if ($got -ne 20 -or $done -ne 20 -or $wrong) { exit 1 }
}
# The same places of the editor, with little motion, once in the usual size and once larger. read as pairs by look.py.
if ($what -eq 'look') {
  foreach ($size in '1', '1.25') {
    foreach ($o in 'start', 'kirana', 'switch') {
      $path = switch ($o) { start { '' } kirana { Kirana } switch { mkdir work -Force | Out-Null; Remove-Item -Recurse -Force work\switch -ErrorAction SilentlyContinue; Copy-Item -Recurse components\switch work\switch; (Resolve-Path work\switch).Path } }
      Open_ $path "$o" $size; Point 5 757; Start-Sleep 2; Shot "$o-$size-1"
      if ($o -eq 'kirana') { foreach ($k in '1', '3', '4') { Keys $k; Start-Sleep $(if ($name -eq 'old') { 18 } else { 7 }); Shot "$o-$size-mode$k" } }
      if ($o -eq 'start') { Keys '^,'; Start-Sleep 5; Shot "$o-$size-settings" }
      Shut
    }
  }
}
