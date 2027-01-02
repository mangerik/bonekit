# Types words and saves in the same moment, many times: save.ps1 <exe> <rounds>. On the stage and in the field of the panel, first alone and then with every core at work.
param($exe, [int]$rounds = 15, [switch]$only, [switch]$together)
# -together: just the click under load, and Esc and T in one moment, so that both fall into one picture.
if ($together) { $only = $true }
# -only: just the click and the button, just under load, three seconds after Esc, so that Esc and T cannot fall into one picture; and a double click of this script that took too long is made again.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Name Win -Namespace Smoke -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e); [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
. smoke/hwnd.ps1; mkdir pictures -Force | Out-Null
$settings = "$env:APPDATA\bonekit-editor"
if (Test-Path $settings) { Remove-Item -Recurse -Force $settings }; mkdir $settings | Out-Null; [IO.File]::WriteAllText("$settings\welcome.txt", 'shown'); [IO.File]::WriteAllText("$settings\version.txt", '0.1.0-alpha.24')
function Screen_ { $b = [System.Windows.Forms.SystemInformation]::VirtualScreen; $i = [System.Drawing.Bitmap]::new($b.Width, $b.Height); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $i }
function Shot($n) { $i = Screen_; $i.Save("$pwd\pictures\$n.png"); $i.Dispose() }
function Mouse($w) { [Smoke.Win]::mouse_event($w, 0, 0, 0, [UIntPtr]::Zero) }
function Point($x, $y) { $null = [Smoke.Win]::SetCursorPos([int]$x, [int]$y) }
function Keys($k) { [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds 700 }
function Click_($x, $y) { Point $x $y; Start-Sleep -Milliseconds 400; Mouse 2; Start-Sleep -Milliseconds 80; Mouse 4; Start-Sleep -Milliseconds 900 }
function Drag($x, $y, $dx, $dy, $shot) { Point $x $y; Start-Sleep -Milliseconds 600; Mouse 2; foreach ($i in 1..10) { Start-Sleep -Milliseconds 30; Point ($x + $dx * $i / 10) ($y + $dy * $i / 10) }; if ($shot) { Start-Sleep -Milliseconds 500; Shot $shot }; Mouse 4; Start-Sleep -Milliseconds 900 }
function Element($w) { $root = [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p)); $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $w); foreach ($i in 1..20) { $e = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $is); if ($e) { return $e.Current.BoundingRectangle }; Start-Sleep 1 }; Shot 'failed'; throw "no $w" }
function Press($w) { $r = Element $w; Click_ ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2) }
function Type_($w, $says) { Press $w; Keys '^a'; Keys $says; Keys '{ENTER}' }
# Where a colour is on the canvas: left, top, right, bottom.
function Place($hex) {
  $c = [System.Drawing.ColorTranslator]::FromHtml($hex); $i = Screen_; $l = 9999; $t = 9999; $r = 0; $b = 0
  for ($y = 130; $y -lt $i.Height - 60; $y += 2) { for ($x = 300; $x -lt $i.Width - 370; $x += 2) { $q = $i.GetPixel($x, $y); if ([Math]::Abs($q.R - $c.R) + [Math]::Abs($q.G - $c.G) + [Math]::Abs($q.B - $c.B) -lt 6) { if ($x -lt $l) { $l = $x }; if ($x -gt $r) { $r = $x }; if ($y -lt $t) { $t = $y }; if ($y -gt $b) { $b = $y } } } }
  $i.Dispose(); if ($r -eq 0) { Shot 'failed'; throw "no $hex on the canvas" }; $l, $t, $r, $b
}
# Under load a line about a slow window comes and moves everything down. It is closed, and the places are right again.
function Quiet_ { $root = [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p)); $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, 'Dismiss'); $e = $root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $is); if ($e) { 'the line about a slow window is closed'; $r = $e.Current.BoundingRectangle; Click_ ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2); Start-Sleep 1; $script:moved = $true } }
function Twice_ { foreach ($t in 1..8) { Point ($left + 20 * $unit) $y; Start-Sleep 1; $w = [System.Diagnostics.Stopwatch]::StartNew(); Mouse 2; Start-Sleep -Milliseconds 40; Mouse 4; Start-Sleep -Milliseconds 60; Mouse 2; $script:took = $w.ElapsedMilliseconds; Start-Sleep -Milliseconds 40; Mouse 4; Start-Sleep 1; if (!$only -or $took -lt 220) { break }; "a double click of this script took $took ms: made again"; Keys '{ESC}'; Start-Sleep 2; Click_ 900 ($a[3] + 60); Start-Sleep 1 } }
function Said { Keys '^s'; Start-Sleep 2; $all = Get-Content "$folder\drawing.svg" -Encoding utf8 -Raw; [regex]::Match($all, '<g[^>]*data-text[^>]*>').Value }
Add-Type -Name Send -Namespace Smoke -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct K { public uint type; public uint pad; public ushort vk; public ushort scan; public uint flags; public uint time; public IntPtr extra; public uint a; public uint b; } [DllImport("user32.dll")] public static extern uint SendInput(uint n, K[] k, int size); public static uint One(char c, bool up) { var k = new K[1]; k[0].type = 1; k[0].scan = c; k[0].flags = up ? 6u : 4u; return SendInput(1, k, 40); }'
function Sign($c) { $null = [Smoke.Send]::One($c, $false); $null = [Smoke.Send]::One($c, $true); Start-Sleep -Milliseconds 700 }
$wrong = 0

$folder = "$pwd\work\button"; mkdir $folder -Force | Out-Null; Copy-Item smoke\words.svg "$folder\drawing.svg"
$opened = [System.Diagnostics.Stopwatch]::StartNew()
function Begin_ {
  $script:p = Start-Process $exe -PassThru -ArgumentList "`"$folder`"" -RedirectStandardError pictures\err.txt; $null = $p.Handle
  foreach ($i in 1..600) { Start-Sleep -Milliseconds 100; $p.Refresh(); if ($p.HasExited) { throw 'the editor has ended' }; if ((Hwnd $p) -ne 0) { $script:opened.Stop(); break } }
  foreach ($i in 1..2) { Start-Sleep 3; $p.Refresh(); $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)) }; Start-Sleep 5
}
Begin_
Shot '0-open'


"open after $($opened.ElapsedMilliseconds) ms"
# 320 x 100 units.
$a = Place '#12AB34'; $unit = ($a[2] - $a[0]) / 320; "one unit is $unit px"
$left = $a[0] + 40 * $unit; $y = $a[1] + 55 * $unit
Point 900 300; Keys 't'; Click_ $left $y; Keys 'First'; Start-Sleep 1; $r = Element 'Save'; $save = ($r.X + $r.Width / 2), ($r.Y + $r.Height / 2); "Save is at $save"; $n = 0; $words = 'Buy now', 'Sold out', 'Ready', 'Come in', 'Try it', 'Next one'
foreach ($busy in $(if ($only) { , $true } else { $false, $true })) {
  $cores = @(); if ($busy) { $cores = 1..([Environment]::ProcessorCount * 2) | ForEach-Object { Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-NoProfile', '-Command', 'while (1) {}' }; $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)); Start-Sleep 3 }
  # The line about a slow window comes soon after the load begins and moves everything, so it is waited for and closed first.
  if ($together) { $script:moved = $false; foreach ($i in 1..25) { Point (700 + $i) 400; Quiet_; if ($script:moved) { break }; Start-Sleep 1 } }
  try { foreach ($where in $(if ($together) { , 'click' } elseif ($only) { 'button', 'click' } else { 'stage', 'button', 'click', 'panel' })) {
    if ($where -eq 'panel') { Press 'What the words say' }
    $good = 0
    foreach ($i in 1..$rounds) {
      $n++; $says = "$($words[$n % 6]) $n"; $got = ''
      if ($where -in 'button', 'click') { Quiet_ } else { $script:moved = $false; Quiet_; if ($script:moved) { Keys '{ESC}'; Click_ 900 ($a[3] + 60); Point ($left + 20 * $unit) $y; Start-Sleep 1; foreach ($m in 1..2) { Mouse 2; Start-Sleep -Milliseconds 40; Mouse 4; Start-Sleep -Milliseconds 120 }; Start-Sleep 1; if ($where -eq 'panel') { Press 'What the words say' } } }
      if ($where -eq 'click') { if ($together) { [System.Windows.Forms.SendKeys]::SendWait('{ESC}t') } else { Keys '{ESC}'; if ($only) { Start-Sleep 3 }; [System.Windows.Forms.SendKeys]::SendWait('t') }; Point ($left + 20 * $unit) $y; Mouse 2; Mouse 4; [System.Windows.Forms.SendKeys]::SendWait("^a"); [System.Windows.Forms.SendKeys]::SendWait("$says^s") }
      elseif ($where -eq 'button') { Keys '{ESC}'; if ($only) { Start-Sleep 2 }; Click_ 900 ($a[3] + 60); Twice_; Keys '^a'; [System.Windows.Forms.SendKeys]::SendWait($says); Point $save[0] $save[1]; Mouse 2; Mouse 4 }
      else { Keys '^a'; [System.Windows.Forms.SendKeys]::SendWait("$says^s") }
      foreach ($j in 1..60) { Start-Sleep -Milliseconds 100; try { $got = [regex]::Match([IO.File]::ReadAllText("$folder\drawing.svg"), 'data-text="([^"]*)"').Groups[1].Value } catch { }; if ($got -ceq $says) { break } }
      if ($got -ceq $says) { $good++ } else { $wrong++; "WRONG $where ${n}: typed '$says', the file has '$got'; the double click took $took ms"; Shot "wrong-$n"; Keys '^s'; Start-Sleep 2; "after saving once more: $([regex]::Matches([IO.File]::ReadAllText("$folder\drawing.svg"), 'data-text="([^"]*)"') | ForEach-Object { $_.Groups[1].Value })"; Shot "wrong-$n-after" }
    }
    "$where, $(if ($busy) { 'every core at work' } else { 'alone' }): $good of $rounds saved whole"
    if ($where -eq 'panel') { Keys '{ESC}'; Start-Sleep 1; Click_ 900 ($a[3] + 60); $x = $left + 20 * $unit; Point $x $y; Start-Sleep 1; foreach ($m in 1..2) { Mouse 2; Start-Sleep -Milliseconds 40; Mouse 4; Start-Sleep -Milliseconds 120 }; Start-Sleep 1 }
  } } finally { $cores | ForEach-Object { $_.Kill() } }
}
Shot 'quick'; $p.Kill(); if ($wrong) { throw "$wrong of $n saved without the last letters" }; 'ok    ALL SAVED WHOLE'
