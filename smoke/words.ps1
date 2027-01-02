# Types words with the real mouse and keyboard: words.ps1 <exe>. Pictures go to out\.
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
# Ms from each key until the picture of the words is another one.
function Paced($says, $l, $t, $w, $h) {
  $i = [System.Drawing.Bitmap]::new($w, $h); $g = [System.Drawing.Graphics]::FromImage($i); $from = [System.Drawing.Point]::new($l, $t)
  $look = { $g.CopyFromScreen($from, [System.Drawing.Point]::Empty, $i.Size); $d = $i.LockBits([System.Drawing.Rectangle]::new(0, 0, $w, $h), 'ReadOnly', 'Format32bppArgb'); $n = [byte[]]::new($d.Stride * $h); [System.Runtime.InteropServices.Marshal]::Copy($d.Scan0, $n, 0, $n.Length); $i.UnlockBits($d); [System.BitConverter]::ToString([System.Security.Cryptography.SHA1]::HashData($n)) }
  foreach ($c in $says.ToCharArray()) { Start-Sleep -Milliseconds 350; $was = & $look; $watch = [System.Diagnostics.Stopwatch]::StartNew(); $null = [Smoke.Send]::One($c, $false); $null = [Smoke.Send]::One($c, $true); while ((& $look) -eq $was -and $watch.ElapsedMilliseconds -lt 2000) {}; $watch.ElapsedMilliseconds }
}
function Holds($what, $line, $has) { if ($line -match $has) { "OK $what" } else { "WRONG $what"; $script:wrong = 1 }; "   $line" }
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
Point 900 300; Keys 't'; Click_ $left $y; Shot '1-empty'
Keys 'Click Hare'; Keys '{LEFT}{LEFT}{BACKSPACE}e'; Holds 'typed, with the arrow keys' (Said) 'data-text="Click Here"'; Shot '2-typing'
Keys '^a'; Keys '^c'; Keys '{END}'; Keys '^v'; Holds 'copied and put in' (Said) 'data-text="Click HereClick Here"'
Keys '^z'; Holds 'one step back while typing' (Said) 'data-text="Click Here"'; Keys '{ESC}'; Shot '3-typed'
Click_ 900 ($a[3] + 60); $x = $left + 20 * $unit; Click_ $x $y; Point $x $y; Start-Sleep 1; foreach ($n in 1..2) { Mouse 2; Start-Sleep -Milliseconds 40; Mouse 4; Start-Sleep -Milliseconds 120 }; Start-Sleep 1
Keys '^a'; Keys 'Buy '; Sign ([char]0xE9); Holds 'written again, with an accent' (Said) 'data-text="Buy \u00e9"'; Shot '4-again'
Sign ([char]0x65E5); Shot '5-no-letter'; Holds 'a sign that no font has' (Said) 'data-text="Buy \u00e9\u65e5"'
Keys '^a'; Keys '{BACKSPACE}'
$ms = Paced 'The quick brown fox jumps' ([int]$a[0]) ([int]$a[1]) ([int]($a[2] - $a[0])) ([int]($a[3] - $a[1])); $sorted = $ms | Sort-Object
"a letter shows after $($sorted[[int]($sorted.Count / 2)]) ms in the middle, $($sorted[-1]) ms at most: $($ms -join ' ')"
Keys '{ESC}'; Shot '6-paced'; Holds 'all of it is there' (Said) 'data-text="The quick brown fox jumps"'
Press 'What the words say'; Keys '^a'; Keys 'Sell'; Holds 'typed in the panel' (Said) 'data-text="Sell"'; Keys '{ESC}'
Press 'Font: Inter'; Start-Sleep 1; Shot '7-fonts'; Press 'Caveat'; Holds 'another font' (Said) 'data-font="Caveat"'
Press 'Straight'; Start-Sleep 1; Shot '8-gradient'; Holds 'still words' (Said) 'data-text="Sell"'
$x = $left + 12 * $unit; Drag $x ($y - 4 * $unit) (60 * $unit) 0 '9-pulled'; Holds 'pulled by the mouse' (Said) 'transform="translate'

Keys '{ESC}'; Keys '^s'; Start-Sleep 2; $full = (Get-FileHash "$folder\drawing.svg").Hash
foreach ($i in 1..70) { [System.Windows.Forms.SendKeys]::SendWait('^z'); Start-Sleep -Milliseconds 150 }; Start-Sleep 3; Keys '^s'; Start-Sleep 3; Shot '90-undone'
if ((Get-FileHash "$folder\drawing.svg").Hash -eq (Get-FileHash "smoke\words.svg").Hash) { 'OK all of it undone: byte for byte the drawing from before' } else { 'WRONG all undone, and the file is not what it was'; Get-Content "$folder\drawing.svg" -Encoding utf8; $wrong = 1 }
foreach ($i in 1..70) { [System.Windows.Forms.SendKeys]::SendWait('^+z'); Start-Sleep -Milliseconds 150 }; Start-Sleep 3; Keys '^s'; Start-Sleep 3
if ((Get-FileHash "$folder\drawing.svg").Hash -eq $full) { 'OK done again: the same drawing' } else { 'WRONG done again, and it is another drawing'; $wrong = 1 }
"closed by its window: $(CloseReal $p)"; if (!$p.WaitForExit(30000)) { $p.Kill(); throw 'it does not close' }
Begin_; Shot '91-open-again'; if ((Get-FileHash "$folder\drawing.svg").Hash -ne $full) { throw 'opening it changed the file' }
$x = $left + 72 * $unit; Click_ $x ($y - 4 * $unit); Start-Sleep 1; foreach ($n in 1..2) { Mouse 2; Start-Sleep -Milliseconds 40; Mouse 4; Start-Sleep -Milliseconds 120 }; Start-Sleep 1; Keys '^a'; Keys 'Ready'; Holds 'closed, opened, and written once more' (Said) 'data-text="Ready"'; Shot '92-ready'
$p.Kill(); if ($wrong) { throw 'something is wrong' }; 'ALL OF WORDS OK'
