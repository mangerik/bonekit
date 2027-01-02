# The first start on Windows, as somebody who has just installed it: no settings, no folder, no agent. With the mouse.
param($rehearsal)
. smoke/windows.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Name Win -Namespace Smoke -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);'
$home_ = "$env:USERPROFILE\Bonekit"; $name = 'windows'
if ((Test-Path $settings) -or (Test-Path $home_)) { throw 'somebody was here before' }
foreach ($a in 'claude', 'codex', 'opencode', 'agy') { if (Get-Command $a -ErrorAction SilentlyContinue) { throw "$a is here" } }
# Without the questions that Edge asks at its own first start.
$edge = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge'; New-Item $edge -Force | Out-Null; Set-ItemProperty $edge HideFirstRunExperience 1 -Type DWord
$every = [System.Windows.Automation.Condition]::TrueCondition; $below = [System.Windows.Automation.TreeScope]::Descendants
function Open_ {
  $script:p = Start-Process "$to\bonekit-editor.exe" -PassThru -RedirectStandardError err.txt -RedirectStandardOutput out.txt; $null = $p.Handle
  Start-Sleep 12; $p.Refresh(); if ($p.HasExited) { Get-Content err.txt; throw 'the editor did not stay open' }
  $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)); Start-Sleep 2
  $script:root = [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p))
}
function Names { $root.FindAll($below, $every) | ForEach-Object { $_.Current.Name } | Where-Object { $_ } }
function At($what) {
  $is = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $what)
  foreach ($i in 1..60) { $e = $root.FindFirst($below, $is); if ($e) { $r = $e.Current.BoundingRectangle; return @([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)) }; Start-Sleep 1 }
  Shot "$name-failed"; throw "nothing is called '$what': $((Names) -join ', ')"
}
function Point($xy) { $null = [Smoke.Win]::SetCursorPos($xy[0], $xy[1]); Start-Sleep 1 }
# The start screen may be longer than the window: what lies outside is scrolled into it. The bar of Windows covers the last 48 points.
function Seen($what) { if ($what -cnotmatch '^(Take .*|All 19|Make your own)$') { return At $what }; $high = [System.Windows.Forms.SystemInformation]::VirtualScreen.Height; foreach ($i in 1..12) { $xy = At $what; if ($xy[1] -gt $high - 70) { $by = -240 } elseif ($xy[1] -lt 30) { $by = 240 } else { break }; Point @(600, 450); [Smoke.Win]::mouse_event(0x800, 0, 0, [uint32]([BitConverter]::ToUInt32([BitConverter]::GetBytes([int]$by), 0)), [UIntPtr]::Zero); Start-Sleep 3 }; $xy }
function All19 { Start-Sleep 5; if (@(Names) -ccontains 'All 19') { Click 'All 19'; Start-Sleep 3 } }
function Click($what) { $xy = Seen $what; Point $xy; [Smoke.Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150; [Smoke.Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 2; Write-Host "clicked: $what at $xy" }
function Keys($what) { $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait($what); Start-Sleep 1 }
function Element($what) { $null = At $what; $root.FindFirst($below, [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $what)) }
function Rect($what) { $r = (Element $what).Current.BoundingRectangle; [int]$r.X, [int]$r.Y, [int]$r.Width, [int]$r.Height }
function Value($what) { (Element $what).GetCurrentPattern([System.Windows.Automation.RangeValuePattern]::Pattern).Current.Value }
function On($what) { $e = $root.FindAll($below, $every) | Where-Object { $_.Current.Name -cmatch "^($what)$" } | Select-Object -First 1; $is = $e.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState; if ("$is" -ne 'On') { Shot "$name-failed"; throw "$what is $is" } }
function Mouse($what) { [Smoke.Win]::mouse_event($what, 0, 0, 0, [UIntPtr]::Zero) }
function Drag($x, $y, $tox, $toy, $wait = 100) { Point @($x, $y); Mouse 2; foreach ($i in 1..8) { Start-Sleep -Milliseconds $wait; $null = [Smoke.Win]::SetCursorPos([int]($x + ($tox - $x) * $i / 8), [int]($y + ($toy - $y) * $i / 8)) }; Start-Sleep -Milliseconds (3 * $wait); Mouse 4; Start-Sleep 3; Write-Host "dragged: $x $y to $tox $toy" }
# The welcome from its first step to its last, with fresh settings: with an agent that is there, or without any.
function Welcome($how) {
  $bin = "$env:USERPROFILE\.local\bin"; if ($how -eq 'with') { mkdir $bin -Force | Out-Null; Copy-Item claude-agent-acp.exe $bin }
  Open_; $null = At 'Get started'; Start-Sleep 4; Shot "$name-0-$how-1"; Click 'Get started'; Start-Sleep 2; Shot "$name-0-$how-2"; Click 'Continue'; Start-Sleep 2; Shot "$name-0-$how-3"; Click 'Continue'; $null = At $conf.CARD; Start-Sleep 2; Shot "$name-0-$how-4"; (Names) -join ', '; Click $conf.CARD; Start-Sleep 2; Shot "$name-0-$how-5"
  if ($how -eq 'with') { Click $conf.LAST } else {
    Click 'Choose a component'; $null = At 'Take switch'; $null = At 'Connect an agent'; Start-Sleep 2; Shot "$name-0-$how-7"
  }
  if ($how -eq 'with') { $null = At 'What should it be?'; Start-Sleep 2; Shot "$name-0-$how-7"; On $conf.KIND }
  $null = (CloseReal $p); if (!$p.WaitForExit(60000)) { $p.Kill(); throw 'still there after 60 seconds' }
  # As new again for the next start.
  Remove-Item -Recurse -Force $settings; if (Test-Path $bin) { Remove-Item -Recurse -Force $bin }; if (Test-Path $home_) { Remove-Item -Recurse -Force $home_ }
  if ($how -eq 'with') { "ok    through the welcome with an agent: the card leads to Make it, and $($conf.KIND) is chosen" } else { 'ok    through the welcome without an agent: the card leads to the finished components, and above them stands Connect an agent' }
}
# An example is opened by the welcome, and one of its joints is dragged.
function Joint_ {
  Open_; Click 'Get started'; Click 'Continue'; Click 'Continue'; Click 'Kirana'; Click 'Open Kirana'; Click 'Joints'; Start-Sleep 15; $last = ''
  $toml = "$home_\kirana\character.toml"; $before = Get-Content $toml
  # The tip of her hair, pt4, lies 0.2975 of the height of the sheet left of its middle and 0.4437 below its top, and the sheet is found by its colour.
  # A slow machine paints seconds after the click: a picture is taken until the sheet lies twice at the same place. A card of the welcome has its colour too.
  foreach ($try in 1..12) {
    Shot "$name-0-joints"
    $i = [System.Drawing.Bitmap]::new("$pwd\pictures\$name-0-joints.png"); $sheet = [System.Drawing.ColorTranslator]::FromHtml('#E9EEF2').ToArgb(); $xs = [Collections.Generic.List[int]]::new(); $ys = [Collections.Generic.List[int]]::new()
    for ($y = 100; $y -lt $i.Height; $y += 2) { for ($x = 0; $x -lt $i.Width; $x += 2) { if ($i.GetPixel($x, $y).ToArgb() -eq $sheet) { $xs.Add($x); $ys.Add($y) } } }; $i.Dispose()
    $box = if ($xs.Count) { "$(($xs | Measure-Object -Minimum).Minimum) $(($xs | Measure-Object -Maximum).Maximum) $(($ys | Measure-Object -Minimum).Minimum) $(($ys | Measure-Object -Maximum).Maximum)" } else { "" }; "look ${try}: $box"; if ($box -and $box -eq $last) { break }; $last = $box; Start-Sleep 5
  }
  if (!$xs.Count) { throw 'the sheet is not in the picture' }; $x = $xs | Measure-Object -Minimum -Maximum; $y = $ys | Measure-Object -Minimum -Maximum; $high = $y.Maximum - $y.Minimum
  $c = @([int](($x.Minimum + $x.Maximum) / 2 - 0.2975 * $high), [int]($y.Minimum + 0.4437 * $high)); Drag $c[0] $c[1] ($c[0] + 40) ($c[1] - 24); Start-Sleep 5
  # Where one picture takes longer than the whole drag, the joint is only chosen. That is said, and it is dragged again, slowly.
  if (@(Names) -cnotcontains 'Save') { "NOTE  the drag of one second only chose the joint"; Shot "$name-0-joint-only-chosen"; Drag $c[0] $c[1] ($c[0] + 40) ($c[1] - 24) 1000; Start-Sleep 5 }
  Shot "$name-0-joint-dragged"; Click 'Save'; 
  # Get-Content would keep the editor from putting its new file there. So it is read in a way that lets others replace it.
  function Now { $f = [IO.File]::Open($toml, 'Open', 'Read', 'ReadWrite, Delete'); $r = [IO.StreamReader]::new($f); $t = $r.ReadToEnd(); $r.Dispose(); $t.TrimEnd() -split "`r?`n" }
  Start-Sleep 5; foreach ($i in 1..30) { if (Compare-Object $before (Now)) { break }; if ($i -eq 30) { Shot "$name-0-not-saved"; "NOTE  not saved: $(@(Names | Select-Object -Last 60) -join ', ')" }; Start-Sleep 1 }
  $new = @(Compare-Object $before (Get-Content $toml) | Where-Object SideIndicator -eq '=>' | ForEach-Object InputObject); $new; if ($new.Count -ne 1) { throw 'not one joint has changed' }
  $null = (CloseReal $p); if (!$p.WaitForExit(60000)) { $p.Kill(); throw 'still there after 60 seconds' }
  Remove-Item -Recurse -Force $settings, $home_; 'ok    the welcome opens Kirana, and a joint is dragged with the mouse and saved'
}
# Sixteen shapes one after the other, each as quick as a hand: how many of them arrive on a slow machine.
function Draw_ {
  Open_; Click 'Get started'; Click 'Continue'; Click 'Continue'; Click 'Blank canvas'; Start-Sleep 3; Click 'Start drawing'; $null = At 'The drawing'; Start-Sleep 5; $lost = 0; $there = 0
  foreach ($n in 1..16) { $tool = @('Rectangle', 'Ellipse', 'Polygon', 'Line')[$n % 4]; Click $tool; Shot 'last-picked'; $x = 14 + 9 * ($n % 8); Frame $x 20 ($x + 12) 60; $now = 0
    foreach ($i in 1..15) { $now = @(Names | Where-Object { $_ -cmatch '^(rectangle|ellipse|polygon|line)-\d+$' } | Sort-Object -Unique).Count; if ($now -gt $there) { break }; Start-Sleep 1 }
    if ($now -le $there) { $lost++; "NOTE  LOST number $n, $tool"; Copy-Item pictures\last-picked.png "pictures\lost-$n-picked.png"; Shot "lost-$n-after" } else { "ok    number $n, $tool, $now there" }; $there = $now }
  "ok    lost: $lost of 16"; $p.Kill()
}
# The blank canvas: see canvas() in first.sh.
function Front { $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)); Start-Sleep 1 }
function Frame($a, $b, $c, $d) { $r = Rect 'The drawing'; Drag ([int]($r[0] + $r[2] * $a / 100)) ([int]($r[1] + $r[3] * $b / 100)) ([int]($r[0] + $r[2] * $c / 100)) ([int]($r[1] + $r[3] * $d / 100)) 400 }
# A slow machine paints seconds after the click: two pictures in a row have to be the same.
function Still($name) { $last = ''; foreach ($i in 1..12) { Shot $name; $h = (Get-FileHash "pictures\$name.png").Hash; if ($h -eq $last) { return }; $last = $h; Start-Sleep 3 } }
function Until($what, $test) { foreach ($i in 1..60) { if (& $test) { return }; Start-Sleep 1 }; Shot "$name-failed"; throw $what }
function Same($a, $b, $what) { if ((Get-FileHash $a).Hash -ne (Get-FileHash $b).Hash) { Shot "$name-failed"; throw $what } }
function Canvas {
  $bin = "$env:USERPROFILE\.local\bin"; mkdir $bin -Force | Out-Null; Copy-Item claude-agent-acp.exe $bin; $f = "$home_\nubi"; $c = "$name-c"
  Open_; Click 'Get started'; Click 'Continue'; Click 'Continue'; Click 'Blank canvas'; Still "$c-1-welcome"; Click 'Start drawing'; $null = At 'The drawing'; Still "$c-2-blank"
  Click 'Ellipse'; Frame 40 35 60 65; Until 'no ellipse' { (Names) -ccontains 'ellipse-1' }; Click 'Rectangle'; Frame 47 22 53 42; Until 'no rectangle' { (Names) -ccontains 'rectangle-1' }; Still "$c-3-two-shapes"
  Click 'Save'; $null = At 'Name of the drawing'; Start-Sleep 2; Keys 'nubi'; Still "$c-4-name"; Keys '{ENTER}'; Until 'nothing is saved' { Test-Path "$f\drawing.svg" }; $text = Get-Content "$f\drawing.svg" -Raw; $text
  if ($text -notlike '*id="ellipse-1"*' -or $text -notlike '*id="rectangle-1"*') { throw 'the two shapes are not in the file' }; 'ok    from the welcome to a blank canvas, two shapes with the mouse, saved'
  Copy-Item "$f\drawing.svg" saved.svg; Click 'Polygon'; Frame 42 66 48 76; Until 'the third shape is not put aside' { (Test-Path "$f\drawing.unsaved.svg") -and (Select-String -Path "$f\drawing.unsaved.svg" -SimpleMatch 'polygon-1' -Quiet) }; Start-Sleep 5; Still "$c-5-third"; Same saved.svg "$f\drawing.svg" 'saved without being asked'
  Copy-Item "$f\drawing.unsaved.svg" aside.svg; $q = $p; $second = Start-Process "$to\bonekit-editor.exe" -ArgumentList "`"$f`"" -PassThru; $null = $second.Handle; Start-Sleep 30; Shot "$c-6-second-editor"; if ($second.HasExited) { throw 'the second editor has ended' }; $second.Kill(); $null = $second.WaitForExit(20000)
  Same aside.svg "$f\drawing.unsaved.svg" 'the second editor took what the first one has not saved'; $q.Refresh(); if ($q.HasExited) { throw 'the first editor has ended' }; 'ok    a second editor leaves it to the first one'
  $q.Kill(); $null = $q.WaitForExit(20000); Start-Sleep 2; Open_; $null = At 'The drawing'; Until 'the third shape did not come back' { (Names) -ccontains 'polygon-1' }; Still "$c-7-back"
  Click 'Save'; Until 'what came back is not saved' { Select-String -Path "$f\drawing.svg" -SimpleMatch 'polygon-1' -Quiet }; Until 'it is still put aside' { !(Test-Path "$f\drawing.unsaved.svg") }; 'ok    a hard end, a new start, and what was not saved is there again'
  mkdir made, "$home_\go" -Force | Out-Null; Copy-Item "$f\drawing.svg" saved.svg; Copy-Item saved.svg made\drawing.svg; Copy-Item smoke\nubi.toml made\character.toml; [IO.File]::WriteAllText("$home_\go\1", "write $pwd\made`n"); [IO.File]::WriteAllText("$home_\go\2", "end`n")
  Click 'Make it move'; $null = At 'What should change here'; Start-Sleep 2; Keys '^a'; Keys 'Grow and make it move'; Still "$c-8-asks"; Keys '{ENTER}'; Start-Sleep 8; if ((Names) -ccontains 'Go on') { Click 'Go on' }
  $null = At 'Keep'; Start-Sleep 5; Shot "$c-9-moves"; Start-Sleep 1; Shot "$c-9-moves-on"; Start-Sleep 1; Shot "$c-9-moves-on-2"; if (@('', '-on', '-on-2' | ForEach-Object { (Get-FileHash "pictures\$c-9-moves$_.png").Hash } | Sort-Object -Unique).Count -lt 2) { throw 'nothing moves' }
  Click 'Keep'; Start-Sleep 5; Shot "$c-10-kept"; Same smoke\nubi.toml "$f\character.toml" 'another character.toml'; Same saved.svg "$f\drawing.svg" 'another drawing'; if (Test-Path "$f\drawing.before.svg") { throw 'the drawing before is still there' }
  & "$to\bonekit.exe" check $f; if ($LASTEXITCODE) { throw 'it does not build' }; & "$to\bonekit.exe" build $f -o out; if (!(Test-Path out\nubi.bonekit)) { throw 'nothing is built' }
  $p.Kill(); $null = $p.WaitForExit(20000); Start-Sleep 2; Open_; Until 'the moving thing did not come back' { (Names) -ccontains 'idle' -or (Names) -ccontains 'hat' }; Shot "$c-11-again"; Get-ChildItem $f | Format-Table Name, Length
  if (Test-Path "$settings\*crash*") { throw 'it wrote down a crash' }; "closed by its window: $((CloseReal $p))"; if (!$p.WaitForExit(60000)) { $p.Kill(); throw 'still there after 60 seconds' }; 'ok    Make it move, Keep, and it is there after a hard end'
  python -m pip install -q pillow; python smoke/joints.py keep "$to\bonekit-editor.exe" $f; if ($LASTEXITCODE) { throw 'the joints' }
}
# What's new after an older version, Try it, not a second time; then a mascot from words, from the empty stage to the finished one, with the stand-in agent.
function Made {
  $bin = "$env:USERPROFILE\.local\bin"; $go = "$home_\go"; $f = "$home_\lamp"; $m = "$name-m"; mkdir $bin, $settings, $go -Force | Out-Null; Copy-Item claude-agent-acp.exe $bin; [IO.File]::WriteAllText("$settings\welcome.txt", 'shown'); [IO.File]::WriteAllText("$settings\folders.txt", "$home_`n")
  Open_; $null = At 'Got it'; Start-Sleep 3; Shot "$m-1-new"; $all = @(Names); foreach ($w in "Now $($conf.VERSION).", $conf.WORDS) { if ($all -cnotcontains $w) { throw "the card does not say: $w" } }; if ((Get-Content "$settings\version.txt" -Raw).Trim() -ne $conf.VERSION) { throw 'version.txt' }
  Click 'Try it'; $null = At 'Say what should change'; Start-Sleep 8; Shot "$m-2-try"; if (@(Names) -ccontains 'Got it') { throw 'the card stays' }; 'ok    Try it opens the chat of a character with a wish for one clip'
  $p.Kill(); $null = $p.WaitForExit(20000); Start-Sleep 2; Open_; $null = At 'Home'; Start-Sleep 8; if (@(Names) -ccontains 'Got it') { throw "What's new comes a second time" }; "ok    What's new comes once"
  Click 'Home'; All19; Click 'Make your own'; Start-Sleep 6; $null = At 'What should it be?'; Click 'Mascot'; Click 'What should it be?'; Keys 'Grow a green lamp'; Click 'Its name'; Keys 'lamp'; Start-Sleep 3; Shot "$m-4-asked"; Click 'Make it'; Start-Sleep 5; if (@(Names) -ccontains 'Go on') { Click 'Go on' }; Start-Sleep 8; Shot "$m-5-empty"
  if (!(Test-Path "$f\character.toml")) { throw 'no folder' }; $all = @(Names); foreach ($w in 'wave', 'head', 'leaf_right') { if ($all -ccontains $w) { throw "the sample is seen: $w" } }; 'ok    nothing of the sample while it is being made'
  function Order($n, $what) { [IO.File]::WriteAllText("$go\n", "$what`n"); Move-Item "$go\n" "$go\$n" }
  Order 1 "draw $pwd\smoke\lamp.svg"; Start-Sleep 9; Shot "$m-6-drawing"; Same_ "$m-5-empty" "$m-6-drawing" 'the drawing is not shown'; if (@(Names) -ccontains 'nod') { throw 'a move before there is one' }
  mkdir lampmade -Force | Out-Null; Copy-Item smoke\lamp.svg lampmade\drawing.svg; Copy-Item smoke\lamp.toml lampmade\character.toml; Order 2 "write $pwd\lampmade"; $null = At 'nod'; Start-Sleep 3; Shot "$m-7-bones"; Order 3 'end'; Click 'Keep'; Start-Sleep 4; Shot "$m-8-kept"
  Same smoke\lamp.svg "$f\drawing.svg" 'another drawing'; Same smoke\lamp.toml "$f\character.toml" 'another character.toml'; if (Test-Path "$settings\*crash*") { throw 'it wrote down a crash' }; $p.Kill(); 'ok    a mascot from the empty stage over its drawing to its first move'
}
function Same_($a, $b, $why) { if ((Get-FileHash "pictures\$a.png").Hash -eq (Get-FileHash "pictures\$b.png").Hash) { throw $why } }
if ($env:WHAT -eq 'made') { Made; exit 0 }; if ($env:WHAT -eq 'cause') { mkdir pictures -Force | Out-Null; pwsh -NoProfile -File smoke/save.ps1 "$to\bonekit-editor.exe" -rounds 40 -only; exit $LASTEXITCODE }; if ($env:WHAT -in 'hand', 'words', 'save', 'kept') { mkdir pictures -Force | Out-Null; pwsh -NoProfile -File "smoke/$env:WHAT.ps1" "$to\bonekit-editor.exe"; exit $LASTEXITCODE }
if ($env:WHAT -eq 'text') { & 'C:\Program Files\Git\bin\bash.exe' smoke/text.sh "$to\bonekit.exe".Replace('\', '/') worded-out; exit $LASTEXITCODE }
if ($env:WHAT -eq 'canvas') { Canvas; exit 0 }; if ($env:WHAT -eq 'joint') { Joint_; exit 0 }; if ($env:WHAT -eq 'draw') { Draw_; exit 0 }
if (!$rehearsal) { Welcome 'with'; Welcome 'without'; Joint_ }
Open_
$null = At 'Skip for now'; Shot "$name-1-first-start"; Click 'Skip for now'; Start-Sleep 5
# Once the first click was not taken. Is that so again, it is said and counted, and clicked again as a person would.
foreach ($i in 1..3) { if (@(Names) -cnotcontains 'Skip for now') { break }; "NOTE  click $i on Skip for now was not taken"; Shot "$name-1-click-lost-$i"; Click 'Skip for now'; Start-Sleep 5 }
if ($rehearsal) { Names; Shot "$name-2-start"; $null = (CloseReal $p); exit 0 }
$null = At 'Take switch'; Start-Sleep 5; Shot "$name-2-first-look"; All19; $all = @(Names | Where-Object { $_ -like 'Take *' -and $_ -ne 'Take one, make it your own' } | Sort-Object -Unique); $all -join ', '
if ($all.Count -ne 19) { throw "$($all.Count) components" }; if (@(Names) -ccontains 'Got it') { throw "What's new in a fresh installation" }
'ok    the first start shows nineteen components'; if (Test-Path $home_) { throw 'there is a folder already' }
Shot "$name-2-start"; Point (Seen 'Take switch'); Shot "$name-3-under-the-pointer"
Click 'Take switch'; $null = At 'The drawing, to try it'
foreach ($f in 'drawing.svg', 'character.toml', 'use.html', 'drawn.css') { if (!(Test-Path "$home_\switch\$f")) { throw "no $f" } }
Get-ChildItem "$home_\switch" | Format-Table Name, Length; 'ok    a click on the switch makes a folder and opens it'
Point @(5, 500); Start-Sleep 3; Shot "$name-4-opened"
Click 'The drawing, to try it'; Point @(5, 500); Start-Sleep 3; Shot "$name-5-tried"
$on = $root.FindFirst($below, [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, 'On'))
$is = $on.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern).Current.ToggleState; "On: $is"; if ("$is" -ne 'On') { throw 'a click on the drawing does not switch it on' }
'ok    a click on the drawing switches it on'
if ((Get-FileHash "pictures\$name-4-opened.png").Hash -eq (Get-FileHash "pictures\$name-5-tried.png").Hash) { throw 'nothing changed' }
Click 'Colour on'; Shot "$name-5-colours"; Click "Take $($conf.COLOUR)"; Click 'Save'
Until 'the colour is not in the drawing' { Select-String -Path "$home_\switch\drawing.svg" -SimpleMatch $conf.COLOUR -Quiet }
'ok    a colour is changed and saved'; Keys '{ESC}'; Shot "$name-5-coloured"; $env:COLOUR = $conf.COLOUR
Click 'Put it in a web page'; Start-Sleep 12; Shot "$name-6-in-the-browser"
$null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)); Start-Sleep 2; $null = At 'Copy the lines'; Shot "$name-6-in-a-page"
# The folder opens in Explorer. What stands in the card is read too.
Names | Where-Object { $_ -like '*holds everything*' }
Click 'Show the folder'; Start-Sleep 6; Shot "$name-6-show-the-folder"
$shown = @((New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.LocationURL }); "Explorer shows: $($shown -join ', ')"
$folderOk = [bool]($shown | Where-Object { $_ -like '*Bonekit/switch/web' }); if (!$folderOk) { 'FAIL  Show the folder does not show it' } else { 'ok    Show the folder shows it' }
$web = "$home_\switch\web"; Get-ChildItem $web | Format-Table Name, Length
foreach ($f in 'NOTICES.txt', 'bonekit.js', 'bonekit.wasm', 'drawn.css', 'index.html', 'switch.bonekit') { if (!(Test-Path "$web\$f")) { throw "no web\$f" } }
if ((Get-Content "$web\bonekit.js" -TotalCount 1) -ne "// Bonekit $($conf.VERSION)") { throw 'another player' }
$port = (Get-NetTCPConnection -State Listen -OwningProcess $p.Id | Where-Object LocalAddress -eq '127.0.0.1' | Select-Object -First 1).LocalPort
if (!$port) { throw 'no address' }
mkdir modules -Force | Out-Null; Copy-Item tests/view/package.json, tests/view/package-lock.json modules
Push-Location modules; npm ci --ignore-scripts --no-audit --no-fund; Pop-Location
'== the page at the address of the editor'
node smoke/page.mjs "http://127.0.0.1:$port/" "pictures/$name-7-editor" modules msedge chrome; if ($LASTEXITCODE) { throw 'the page' }
'== the same folder on another server'
$s = Start-Process python '-m', 'http.server', '8123' -WorkingDirectory $web -PassThru -RedirectStandardError served.txt; foreach ($try in 1..30) { Start-Sleep 1; if (Get-NetTCPConnection -State Listen -LocalPort 8123 -ErrorAction SilentlyContinue) { break } }
node smoke/page.mjs http://127.0.0.1:8123/ "pictures/$name-8-server" modules msedge; $x = $LASTEXITCODE; $s.Kill(); if ($x) { throw 'the page on a server' }
'== a component of one''s own, with the stand-in agent in the place of a real one'
# The folder that was shown lies over the editor: it is closed, and a click on the title brings the editor to the front.
(New-Object -ComObject Shell.Application).Windows() | ForEach-Object { $_.Quit() }; Start-Sleep 2
Point @(400, 12); [Smoke.Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); [Smoke.Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 2; Shot "$name-8-in-front"
Click 'Close'
Click 'Start screen'
if (!$conf.EARLY) { All19; Click 'Make your own'; Start-Sleep 8; Shot "$name-9-without-an-agent"; if (@(Names) -cnotcontains 'Agents') { throw 'without an agent it does not lead to the settings' }; Keys '{ESC}' }
mkdir "$env:USERPROFILE\.local\bin" -Force | Out-Null; Copy-Item claude-agent-acp.exe "$env:USERPROFILE\.local\bin"; $null = At 'Agent: Claude Code'; Start-Sleep 8; Shot "$name-9-start"
if ($conf.EARLY) { Click $conf.EARLY } else { All19; Click 'Make your own' }; Start-Sleep 8; Shot "$name-9-make-your-own"; $null = At 'What should it be?'; $all = @(Names | Sort-Object -Unique); $all -join ', '; if (!$conf.EARLY -and !($all -cmatch '^UI( component)?$')) { throw 'Make it has no UI component' }
'ok    Make your own leads to Make it, and UI component is there'
Click 'What should it be?'; Keys 'hello, a switch with a snail'; Click 'Its name'; Keys 'snail'; Start-Sleep 8; Shot "$name-9-asked"
Click 'Make it'; Click 'Go on'; $heard = "$home_\heard.jsonl"; foreach ($i in 1..60) { if ((Test-Path $heard) -and (Select-String -Path $heard -SimpleMatch 'session/prompt' -Quiet)) { break }; Start-Sleep 1 }; Start-Sleep 25; Shot "$name-9-chat"
if (!(Select-String -Path "$home_\snail\character.toml" -SimpleMatch 'kind = "ui"' -Quiet)) { throw 'it is no UI component' }; $null = At 'Try again'; if (@(Names) -ccontains 'The drawing, to try it') { throw 'the sample stands in for what is not drawn yet' }
node smoke/heard.mjs $heard snail; if ($LASTEXITCODE) { throw 'the chat' }; if (!(Names | Where-Object { $_ -like '*Yes.*' })) { throw 'the answer is not in the chat' }
'== the words on a button'
Click 'Start screen'; All19; Click 'Take button'; Click 'Words on the button'; Keys '^a'; Keys 'Buy now'; Start-Sleep 8; Shot "$name-10-words"
if (!(Select-String -Path "$home_\button\use.html" -SimpleMatch '</bonekit-view>Buy now</button>' -Quiet)) { throw 'the words are not in the line' }
Click 'Put it in a web page'; Start-Sleep 10; if (!(Select-String -Path "$home_\button\web\index.html" -SimpleMatch 'Buy now</button>' -Quiet)) { throw 'the words are not in the page' }; 'ok    the words on the button are in the page'
'== a slider, a double click, a slow press and a quick one'
$null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)); Start-Sleep 1; Point @(400, 12); Mouse 2; Mouse 4; Start-Sleep 2
Click 'Close'; Click 'Start screen'; All19; Click 'Take slider'; $d = 'The drawing, to try it'; Start-Sleep 4; $r = Rect $d; Shot "$name-11-slider"
$y = [int]($r[1] + $r[3] / 2); Drag ([int]($r[0] + $r[2] / 2)) $y ($r[0] + $r[2] - 2) $y; $a = Value 'Position'; Shot "$name-11-slider-right"
$q = At 'Position'; Drag $q[0] $q[1] $r[0] $q[1]; $b = Value 'Position'; "Position: $a, then $b"; if ($a -lt 0.95 -or $b -gt 0.05) { throw 'the slider did not go along' }
'ok    the slider is dragged, on the drawing and in the bar'
Click 'Larger'; Click 'Larger'; $l = Rect $d; if ($l[2] -le $r[2]) { throw 'Larger does nothing' }
Point @([int]($l[0] + $l[2] / 2), ($l[1] + $l[3] + 30)); foreach ($i in 1..2) { Mouse 2; Start-Sleep -Milliseconds 40; Mouse 4; Start-Sleep -Milliseconds 60 }; Start-Sleep 4; $w = (Rect $d)[2]; Shot "$name-11-double"
"width: $($r[2]), larger $($l[2]), after the double click $w"; if ($w -ne $r[2]) { throw 'a double click does not bring all of it back' }; 'ok    a double click on the stage'
Point (At 'Dark'); Mouse 2; Start-Sleep -Milliseconds 1500; Mouse 4; Start-Sleep 3; On 'Dark'
Point (At 'Light'); Mouse 2; Mouse 4; $null = [Smoke.Win]::SetCursorPos(5, 500); Start-Sleep 3; On 'Light'; 'ok    a press of 1.5 seconds counts, and one after which the pointer is away at once'
$p.Refresh(); if ($p.HasExited) { Get-Content err.txt; throw 'the editor has ended' }
"closed by its window: $((CloseReal $p))"; if (!$p.WaitForExit(60000)) { $p.Kill(); throw 'still there after 60 seconds' }
Get-ChildItem $settings | Format-Table Name, Length; if (Test-Path "$settings\*crash*") { throw 'it wrote down a crash' }
if (!$folderOk) { throw 'Show the folder' }
exit 0
