# Uses Draw with the real mouse and keyboard: draw.ps1 <exe>. Pictures go to out\.
param($exe)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Name Win -Namespace Smoke -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e); [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);'
. smoke/hwnd.ps1; mkdir pictures -Force | Out-Null
$settings = "$env:APPDATA\bonekit-editor"
if (Test-Path $settings) { Remove-Item -Recurse -Force $settings }; mkdir $settings | Out-Null; [IO.File]::WriteAllText("$settings\welcome.txt", 'shown'); [IO.File]::WriteAllText("$settings\version.txt", '0.1.0-alpha.25')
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
function Said($id) { Keys '^s'; Start-Sleep 2; (Get-Content "$folder\drawing.svg" | Where-Object { $_ -match "id=`"$id`"" }).Trim() }
function Holds($what, $line, $has) { if ($line -match $has) { "OK $what" } else { "WRONG $what"; $script:wrong = 1 }; "   $line" }
$wrong = 0

$folder = "$pwd\work\card"; mkdir $folder -Force | Out-Null; Copy-Item smoke\card.svg "$folder\drawing.svg"
function Begin_ {
  $script:p = Start-Process $exe -PassThru -ArgumentList "`"$folder`"" -RedirectStandardError pictures\err.txt; $null = $p.Handle
  foreach ($i in 1..60) { Start-Sleep 1; $p.Refresh(); if ($p.HasExited) { throw 'the editor has ended' }; if ((Hwnd $p) -ne 0) { break } }
  foreach ($i in 1..2) { Start-Sleep 3; $p.Refresh(); $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)) }; Start-Sleep 5
}
Begin_
Shot '0-open'

# 160 x 64 units, a radius of 12.
$a = Place '#12AB34'; $unit = ($a[2] - $a[0]) / 160; "one unit is $unit px"
Click_ (($a[0] + $a[2]) / 2) (($a[1] + $a[3]) / 2)
$far = [Math]::Max(12 * $unit, 14)
Point (($a[0] + $a[2]) / 2) (($a[1] + $a[3]) / 2 + 4); Start-Sleep 1; Shot '1-handles'
Drag ($a[0] + $far) ($a[1] + $far) (10 * $unit) (10 * $unit) '2-pulled'
Holds 'a corner pulled by the mouse' (Said 'button') 'rx="2[0-4]'
Keys '^z'; Holds 'one step back' (Said 'button') 'rx="12"'
Type_ 'How round the corners are' '30'; Holds 'a number typed' (Said 'button') 'rx="30"'
Press 'badge'; Type_ 'Opacity' '50'; Holds 'a group faded' (Said 'badge') 'opacity="0.5"'; Shot '3-faded'
Press 'tick'; Press 'Round ends'; Holds 'round ends' (Said 'tick') 'stroke-linecap="round"'
Press 'button'; [Smoke.Win]::keybd_event(16, 0, 0, [UIntPtr]::Zero); Press 'second'; [Smoke.Win]::keybd_event(16, 0, 2, [UIntPtr]::Zero); Start-Sleep 1
Press 'Align at the top'; Holds 'in one line' (Said 'second') 'y="300"'; Shot '4-aligned'
Press 'button'; Press 'Straight'; Start-Sleep 1; Holds 'a gradient' (Said 'gradient-1') '<stop offset="0" stop-color="#12AB34"/>'
$x = $a[2] - 60; $y = ($a[1] + $a[3]) / 2; Drag $x $y (-30 * $unit) (20 * $unit) '5-gradient-pulled'
Holds 'its end pulled by the mouse' (Said 'gradient-1') 'x2="0\.[78]'
Keys '^z'; Holds 'one step back' (Said 'gradient-1') 'y2="0.5"'
Press 'Add a colour'; Holds 'a third colour' (Said 'gradient-1') '<stop.*<stop.*<stop'; Shot '6-gradient'
Press 'Round'; Holds 'a round one' (Said 'gradient-1') '<radialGradient'; Press 'Flat'; Holds 'flat again' (Said 'button') 'fill="#12AB34"'
Press 'Open badge'; Press 'plate'; [Smoke.Win]::keybd_event(16, 0, 0, [UIntPtr]::Zero); Press 'dot'; [Smoke.Win]::keybd_event(16, 0, 2, [UIntPtr]::Zero); Start-Sleep 1
Press 'Join'; Holds 'two joined' (Said 'dot') '<path.* d="M.*C.*Z"'; Shot '7-joined'; Keys '^z'; Holds 'and apart again' (Said 'dot') '<circle'
Press 'plate'; [Smoke.Win]::keybd_event(16, 0, 0, [UIntPtr]::Zero); Press 'dot'; [Smoke.Win]::keybd_event(16, 0, 2, [UIntPtr]::Zero); Start-Sleep 1
Press 'Subtract'; Holds 'one cut out' (Said 'plate') '<path.*#635BFF'; Shot '8-subtracted'
Keys '^z'; Press 'button'
$a = Place '#12AB34'; $far = 30 * $unit; Point (($a[0] + $a[2]) / 2) (($a[1] + $a[3]) / 2 + 4); Start-Sleep 1
[Smoke.Win]::keybd_event(18, 0, 0, [UIntPtr]::Zero); Drag ($a[0] + $far) ($a[1] + $far) (10 * $unit) (10 * $unit) '9-one-corner'; [Smoke.Win]::keybd_event(18, 0, 2, [UIntPtr]::Zero); Start-Sleep 1
Holds 'one corner pulled with Alt' (Said 'button') '<path.* d="M11[0-4]'
Type_ 'Corner at the bottom right' '20'; Holds 'another one typed' (Said 'button') 'L240 344'; Shot '10-corners'
Keys '^z'; Keys '^z'; Holds 'a rectangle again' (Said 'button') '<rect.*rx="30"'
Press 'tick'; $r = Element 'Opacity'; Point ($r.X + 20) ($r.Y + 5); Start-Sleep 1; [Smoke.Win]::mouse_event(0x0800, 0, 0, [uint32]4294964896, [UIntPtr]::Zero); Start-Sleep 2; Shot '11-scrolled'
Type_ 'Length of the dashes' '14'; Type_ 'Gap between the dashes' '9'; Holds 'dashes' (Said 'tick') 'stroke-dasharray="14 9"'; Shot '12-dashes'

Keys '{ESC}'; Keys '^s'; Start-Sleep 2; $full = (Get-FileHash "$folder\drawing.svg").Hash
foreach ($i in 1..70) { [System.Windows.Forms.SendKeys]::SendWait('^z'); Start-Sleep -Milliseconds 150 }; Start-Sleep 3; Keys '^s'; Start-Sleep 3; Shot '90-undone'
if ((Get-FileHash "$folder\drawing.svg").Hash -eq (Get-FileHash "smoke\card.svg").Hash) { 'OK all of it undone: byte for byte the drawing from before' } else { 'WRONG all undone, and the file is not what it was'; Get-Content "$folder\drawing.svg" -Encoding utf8; $wrong = 1 }
foreach ($i in 1..70) { [System.Windows.Forms.SendKeys]::SendWait('^+z'); Start-Sleep -Milliseconds 150 }; Start-Sleep 3; Keys '^s'; Start-Sleep 3
if ((Get-FileHash "$folder\drawing.svg").Hash -eq $full) { 'OK done again: the same drawing' } else { 'WRONG done again, and it is another drawing'; $wrong = 1 }
"closed by its window: $(CloseReal $p)"; if (!$p.WaitForExit(30000)) { $p.Kill(); throw 'it does not close' }
Begin_; Shot '91-open-again'; if ((Get-FileHash "$folder\drawing.svg").Hash -ne $full) { throw 'opening it changed the file' }
Press 'badge'; Type_ 'Opacity' '70'; Holds 'closed, opened, and changed once more' (Said 'badge') 'opacity="0.7"'
$p.Kill(); if ($wrong) { throw 'something is wrong' }; 'ALL OF DRAW OK'
