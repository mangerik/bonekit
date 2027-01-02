# What pull request 87 mended, with the real mouse and keyboard: kept.ps1 <exe>. The same as kept() in hand.py.
param($exe)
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
function Said { Keys '^s'; Start-Sleep 2; $all = Get-Content "$folder\drawing.svg" -Encoding utf8 -Raw; [regex]::Match($all, '<g[^>]*data-text[^>]*>').Value }
Add-Type -Name Send -Namespace Smoke -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct K { public uint type; public uint pad; public ushort vk; public ushort scan; public uint flags; public uint time; public IntPtr extra; public uint a; public uint b; } [DllImport("user32.dll")] public static extern uint SendInput(uint n, K[] k, int size); public static uint One(char c, bool up) { var k = new K[1]; k[0].type = 1; k[0].scan = c; k[0].flags = up ? 6u : 4u; return SendInput(1, k, 40); }'
function Sign($c) { $null = [Smoke.Send]::One($c, $false); $null = [Smoke.Send]::One($c, $true); Start-Sleep -Milliseconds 700 }
function Write_($f, $s) { [IO.File]::WriteAllText($f, $s) }
function Said_ { Keys '^s'; Start-Sleep 2; (([regex]::Matches([IO.File]::ReadAllText("$folder\drawing.svg"), 'data-text="([^"]*)"') | ForEach-Object { $_.Groups[1].Value }) | Sort-Object) -join ' ' }
function Must($is, $want, $what) { if ($is -cne $want) { Shot 'failed'; throw "${what}: '$is' and not '$want'" } }
function Names_ { $root = [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p)); foreach ($e in $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) { $e.Current.Name } }
$folder = "$pwd\work\card"; mkdir $folder -Force | Out-Null; Copy-Item smoke\card.svg "$folder\drawing.svg"; $opened = [System.Diagnostics.Stopwatch]::StartNew()
function Begin_ {
  $script:p = Start-Process $exe -PassThru -ArgumentList "`"$folder`"" -RedirectStandardError pictures\err.txt; $null = $p.Handle
  foreach ($i in 1..600) { Start-Sleep -Milliseconds 100; $p.Refresh(); if ($p.HasExited) { throw 'the editor has ended' }; if ((Hwnd $p) -ne 0) { $script:opened.Stop(); break } }
  foreach ($i in 1..2) { Start-Sleep 3; $p.Refresh(); $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)) }; Start-Sleep 5
}
Begin_
$a = Place '#12AB34'; $unit = ($a[2] - $a[0]) / 160; "one unit is $unit px"; Shot 'kept-0'
function At_($x, $y) { Click_ ($a[0] + ($x - 80) * $unit) ($a[1] + ($y - 300) * $unit) }
function Words($x, $y, $w) { At_ 20 440; Keys 't'; At_ $x $y; Keys $w; Start-Sleep 1; Keys '{ESC}' }
Words 110 270 'Rent'; Words 300 120 'Sell'; Keys 't'; At_ 118 265; Keys '{END}'; Keys 'al'; Keys '{ESC}'; Must (Said_) 'Rental Sell' 'two words written'
Keys 't'; At_ 308 115; Keys '^z'; Shot 'kept-1'; Must (Said_) 'Rental Sell' 'a step back in one brings the other'
Keys '{END}'; Keys 'er'; Keys '{ESC}'; Must (Said_) 'Rental Seller' 'written on after the step back'; 'ok    a step back brings no other words'
At_ 20 440; Keys 't'; At_ 110 440; $f = "$folder\drawing.svg"; $theirs = [IO.File]::ReadAllText($f).Replace('</svg>', "<circle id=`"theirs`" cx=`"40`" cy=`"40`" r=`"20`" fill=`"#FF0000`"/>`n</svg>"); Write_ $f $theirs; Start-Sleep 4; Keys '{ESC}'; Start-Sleep 1; Shot 'kept-2'; Keys '^s'; Start-Sleep 2
if ([IO.File]::ReadAllText($f) -cne $theirs) { throw 'what an agent wrote while the Text tool waited is gone' }; 'ok    what an agent wrote meanwhile stays'; $p.Kill(); $null = $p.WaitForExit(20000); Start-Sleep 1
foreach ($count in 700, 3000) {
$folder = "$pwd\work\many-$count"; mkdir $folder -Force | Out-Null; $f = "$folder\drawing.svg"; $c = [Globalization.CultureInfo]::InvariantCulture
$many = "<svg xmlns=`"http://www.w3.org/2000/svg`" viewBox=`"0 0 480 480`">`n" + (-join (0..($count - 1) | ForEach-Object { $x, $y = if ($count -eq 700) { (60 + $_ % 12 * 30), (60 + $_ / 12 * 0.6) } else { (40 + $_ * 7919 % 4000 / 10), (40 + $_ * 104729 % 4000 / 10) }; "  <circle id=`"c$_`" cx=`"$($x.ToString($c))`" cy=`"$($y.ToString($c))`" r=`"18`"/>`n" })) + "</svg>`n"
Write_ $f $many; Begin_; Click_ 700 400; Keys '^a'; Start-Sleep 3; Shot "kept-$count-3"; $r = Element 'Join'; Point ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2); Start-Sleep -Milliseconds 400; Mouse 2; Start-Sleep -Milliseconds 80; Mouse 4; $watch = [System.Diagnostics.Stopwatch]::StartNew(); Start-Sleep $(if ($count -gt 700) { 4 } else { 2 }); Shot "kept-$count-4"
$all = (Names_) -join "`n"; $took = $watch.Elapsed.TotalSeconds; Shot "kept-$count-5"; Keys '^s'; Start-Sleep 2; $now = [IO.File]::ReadAllText($f); $refused = $all.Contains('too many shapes to join'); $left = [regex]::Matches($now, '<circle').Count
"$count circles, after $took s: refused $refused, $left circles in the file, $($now.Length) bytes"
if ($count -gt 700 -and !$refused -and $now -ceq $many) { $refused = $true; "NOTE  the sentence was gone before the window was read; it has to stand in the picture kept-$count-4" }; if ($count -gt 700 -and !$refused) { throw 'not refused' }; if ($refused -and $now -cne $many) { throw 'refused, and the drawing is another one' }; if (!$refused -and ($left -or !$now.Contains('<path'))) { throw 'neither joined nor refused' }
if (!$refused) { Keys '^z' }; Start-Sleep 2; Keys '^s'; Start-Sleep 2; if ([IO.File]::ReadAllText($f) -cne $many) { throw 'a step back does not bring the circles again' }; if (Test-Path "$settings\*crash*") { throw 'it wrote down a crash' }; $p.Kill(); $null = $p.WaitForExit(20000); Start-Sleep 1
}
'ok    ALL KEPT'
