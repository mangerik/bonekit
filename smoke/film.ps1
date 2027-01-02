# Saves films with the installed editor and a real mouse: film.ps1 <exe>. Pictures, notes and films go to out\.
param($exe, $what, $prefix = '')
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/hwnd.ps1"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Name Win -Namespace Smoke -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow(); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);'
mkdir out -Force | Out-Null
$settings = "$env:APPDATA\bonekit-editor"
function Shot($n) { $b = [System.Windows.Forms.SystemInformation]::VirtualScreen; $i = [System.Drawing.Bitmap]::new($b.Width, $b.Height); [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size); $i.Save("$pwd\out\$n.png"); $i.Dispose() }
function Mouse($w) { [Smoke.Win]::mouse_event($w, 0, 0, 0, [UIntPtr]::Zero) }
function Point($x, $y) { $null = [Smoke.Win]::SetCursorPos([int]$x, [int]$y) }
function Open_($path) {
  if (Test-Path $settings) { Remove-Item -Recurse -Force $settings }; mkdir $settings | Out-Null; [IO.File]::WriteAllText("$settings\welcome.txt", 'shown'); [IO.File]::WriteAllText("$settings\version.txt", '0.1.0-alpha.25')
  $script:p = Start-Process $exe -PassThru -ArgumentList "`"$path`""; $null = $p.Handle
  foreach ($i in 1..60) { Start-Sleep 1; $p.Refresh(); if ($p.HasExited) { throw 'the editor has ended' }; if ((Hwnd $p) -ne 0) { break } }
  foreach ($i in 1..2) { Start-Sleep 4; $p.Refresh(); $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)) }; Start-Sleep 5
}
function Shut { $p.Kill(); $null = $p.WaitForExit(20000); Start-Sleep 1 }
$below = [System.Windows.Automation.TreeScope]::Descendants
function All { $root = [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p)); $root.FindAll($below, [System.Windows.Automation.Condition]::TrueCondition) }
function Find_($like) { foreach ($e in All) { try { $n = $e.Current.Name; $r = $e.Current.BoundingRectangle } catch { continue }; if ($n -clike $like -and $r.Width -gt 0) { return $e } } }
function Until($like, $seconds = 90) { $end = (Get-Date).AddSeconds($seconds); while ((Get-Date) -lt $end) { $e = Find_ $like; if ($e) { return $e.Current }; Start-Sleep -Milliseconds 500 }; Shot 'failed'; "responding: $($p.Responding), foreground $([Smoke.Win]::GetForegroundWindow()), editor $(Hwnd $p), files: $(Left)" | Out-Host; (All | ForEach-Object { $_.Current.Name }) -join ' | '; throw "never: $like" }
function Press($w) { $r = (Until $w).BoundingRectangle; Point ($r.X + $r.Width / 2) ($r.Y + $r.Height / 2); Start-Sleep -Milliseconds 700; Mouse 2; Start-Sleep -Milliseconds 120; Mouse 4; Start-Sleep 1 }
# The save window of Windows: the name is put in by the clipboard, because it has letters that no key here has.
function Save_($path, $picture) {
  Press 'Save the film'
  foreach ($i in 1..60) { Start-Sleep -Milliseconds 500; if ([Smoke.Win]::GetForegroundWindow() -ne (Hwnd $p)) { break } }; Start-Sleep 2
  Set-Clipboard $path; [System.Windows.Forms.SendKeys]::SendWait('^a'); Start-Sleep -Milliseconds 300; [System.Windows.Forms.SendKeys]::SendWait('^v'); Start-Sleep 1; if ($picture) { Shot $picture }
  [System.Windows.Forms.SendKeys]::SendWait('{ENTER}'); Start-Sleep 2
}
function Copy_($from, $to) { mkdir work -Force | Out-Null; Remove-Item -Recurse -Force "work\$to" -ErrorAction SilentlyContinue; Copy-Item -Recurse $from "work\$to"; (Resolve-Path "work\$to").Path }
function Left { (Get-ChildItem -Force $films | ForEach-Object Name) -join ', ' }
$films = "$pwd\out\my films ñ"; mkdir $films -Force | Out-Null

# A movement further down in the list: the wheel turns until it is in sight, between the title and the row of shapes.
function Choose($name) {
  foreach ($i in 1..40) {
    $s = (Until '9:16').BoundingRectangle; $y = $s.Y + $s.Height / 2; $e = Find_ $name; $d = -120
    if ($e) { $r = $e.Current.BoundingRectangle; $m = $r.Y + $r.Height / 2; if ($m -ge $y - 162 -and $m -le $y - 48) { break }; if ($m -lt $y - 162) { $d = 120 } }
    Point ($s.X + 60) ($y - 100); Start-Sleep -Milliseconds 200; [Smoke.Win]::mouse_event(0x0800, 0, 0, [BitConverter]::ToUInt32([BitConverter]::GetBytes([int]$d), 0), [UIntPtr]::Zero); Start-Sleep -Milliseconds 500
  }
  Press $name
}
# A window that stands still for 30 seconds is written down with all its threads.
function Stuck { foreach ($i in 1..30) { $p.Refresh(); if ($p.Responding) { return }; Start-Sleep 1 }; "STUCK after $($p.StartTime): $(Get-Date)"; $c = 'C:\Program Files (x86)\Windows Kits\10\Debuggers\x64\cdb.exe'; $env:_NT_SYMBOL_PATH = "$(Split-Path $exe);srv*C:\sym*https://msdl.microsoft.com/download/symbols"; if (Test-Path $c) { & $c -pv -p $p.Id -c '~*kc 40;q' *> out/stuck.txt; Get-Content out/stuck.txt | Select-Object -First 400 } else { 'no cdb' }; Get-Process | Where-Object MainWindowTitle | Format-Table Id, ProcessName, MainWindowTitle; throw 'the window stands still' }
# One film from the card: its movement, shape, way in and out.
function Film($name, $move, $shape, $size, $way) {
  Press 'Save as a film'; $null = Until '*no sound*'; if ($move) { Choose $move }; Press $shape; if ($way) { Press $way }; $line = (Until "*$size*").Name; Start-Sleep 2; Shot "card-$prefix$name"
  Save_ "$films\$prefix$name.mp4"; $t = Get-Date; Shot "going-$prefix$name"; Stuck; $null = Until "Saved $prefix$name*" 300; "SAVED $prefix$name in $([int]((Get-Date) - $t).TotalSeconds) s; the card said: $line"
}
if ($what -eq 'plain') { Open_ (Copy_ characters\kirana kirana); Film 'walk' 'Walk' '16:9' '1920 x 1080'; Shut; Open_ (Copy_ components\bell bell); Film 'bell' '' '1:1' '1080 x 1080'; Shut; "RESULT $prefix plain ok: $(Left)"; exit 0 }
if ($what -eq 'again') { Open_ (Copy_ characters\kirana kirana); Film 'old-none' 'Walk' '1:1' '1080 x 1080' 'None'; Film 'fade' 'Walk' '1:1' '1080 x 1080' 'Fade'; Film 'new-none' 'Walk' '1:1' '1080 x 1080' 'None'; Shut; "RESULT again ok: $(Left)"; exit 0 }
# lost: a colour is changed and not saved, a film is begun, and the editor is ended by force, whether it stands still or not. What is left on the disk, and what does it bring back?
if ($what -eq 'lost') { $stuck = 0; $wrong = 0; foreach ($n in 1..18) {
  $f = Copy_ components\bell bell; $was = (Get-FileHash "$f\drawing.svg").Hash; $toml = (Get-FileHash "$f\character.toml").Hash; Open_ $f
  Press 'Colour bell'; Press 'Take #635BFF'; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 1
  Press 'Save as a film'; $null = Until '*no sound*'; Press '1:1'; Press 'Blur'; $null = Until '*1080 x 1080*'; Start-Sleep 2; Save_ "$films\lost-$n.mp4"; Start-Sleep 2
  try { Stuck } catch { $stuck++; Shot "stuck-$n"; "round ${n}: $_" }
  Shut; $left = (Get-ChildItem -Force $f | ForEach-Object Name) -join ', '; $same = (Get-FileHash "$f\drawing.svg").Hash -eq $was -and (Get-FileHash "$f\character.toml").Hash -eq $toml
  $aside = Get-ChildItem -Force $f -Filter '*unsaved*svg' | Select-Object -First 1; $other = $aside -and (Get-FileHash $aside.FullName).Hash -ne $was; "round ${n}: saved files whole: $same; work put aside: $other; in the folder: $left; films: $(Left)"; if (!$same -or !$other) { $wrong++ }
  if ($n -le 2 -or $stuck) { Open_ $f; $back = Find_ '*not saved last time*'; Shot "back-$n"; "round ${n}: the next start says so: $([bool]$back)"; Shut; if ($stuck) { "RESULT lost: stood still in round $n, wrong $wrong"; if ($wrong) { exit 1 }; exit 0 } }
}; "RESULT lost: never stood still in 18, wrong $wrong"; if ($wrong) { exit 1 }; exit 0 }
if ($what -eq 'bells') { $cpu = (Get-CimInstance Win32_Processor | Select-Object -First 1).Name; "PROCESSOR $cpu | GRAPHICS $((Get-CimInstance Win32_VideoController).Name -join ', ')"; if ($cpu -notmatch 'AMD') { "RESULT bells: 0 films, this processor proves nothing here"; exit 0 } foreach ($n in 1..12) { Open_ (Copy_ components\bell bell); Film "blur-bell-$n" '' '1:1' '1080 x 1080' 'Blur'; Shut }; "RESULT bells ok: $(Left)"; exit 0 }
if ($what -eq 'soft') {
  Open_ (Copy_ characters\kirana kirana); Film 'fade-walk' 'Walk' '16:9' '1920 x 1080' 'Fade'; Film 'blur-walk' 'Walk' '9:16' '1080 x 1920' 'Blur'; Film 'blur-get-up' 'Get up' '1:1' '1080 x 1080' 'Blur'; Film 'none-again' 'Walk' '16:9' '1920 x 1080' 'None'; Shut
  Open_ (Copy_ components\bell bell); Film 'blur-bell' '' '1:1' '1080 x 1080' 'Blur'; Shut; "RESULT soft ok: $(Left)"; exit 0
}

Open_ (Copy_ characters\kirana kirana); Shot '1-editor'
Press 'Save as a film'; foreach ($i in 1..90) { if ((Find_ '*no sound*') -or (Find_ 'This Windows has no encoder*')) { break }; Start-Sleep 1 }; Start-Sleep 2; Shot '2-card'
if (Find_ 'This Windows has no encoder*') { "RESULT without media features: $((Find_ 'This Windows has no encoder*').Current.Name)"; Shot 'without'; Shut; exit 3 }
Press 'Walk'; Press '16:9'; $null = Until '*1920 x 1080*'; Start-Sleep 2; Shot '3-chosen'
Save_ "$films\Kirana läuft 影片" '4-save-window'
$t = Get-Date; Shot '5-saving'; $null = Until 'Saved *' 600; Shot '6-saved'; "SAVED walk in $(((Get-Date) - $t).TotalSeconds) s: $(Left)"
# An older film: Windows asks. No keeps it, yes replaces it.
$old = (Get-Item "$films\Kirana läuft 影片.mp4").LastWriteTimeUtc
Press 'Save as a film'; $null = Until '*no sound*'; Press '1:1'; $null = Until '*1080 x 1080*'
Save_ "$films\Kirana läuft 影片.mp4"; Shot '7-asks'; [System.Windows.Forms.SendKeys]::SendWait('%n'); Start-Sleep 1; [System.Windows.Forms.SendKeys]::SendWait('{ESC}'); Start-Sleep 2; Shot '8-not-replaced'
if ((Get-Item "$films\Kirana läuft 影片.mp4").LastWriteTimeUtc -ne $old) { throw 'replaced without a yes' }; 'RESULT nothing replaced without a yes'
# Stopped in the middle.
foreach ($i in 1..12) { Press 'One time more' }
Save_ "$films\stopped.mp4"; $null = Until 'Saving *' 20; Start-Sleep 4; "WHILE $(Left)"; Press 'Stop saving the film'; $null = Until 'Stopped*' 60; Shot '9-stopped'; "AFTER $(Left)"
if ((Left) -match 'stopped|part') { throw 'something is left' }; 'RESULT stopped, nothing left'
# A disk that is too small.
$disk = "$pwd\small.vhd"; "create vdisk file=`"$disk`" maximum=12 type=fixed`nselect vdisk file=`"$disk`"`nattach vdisk`ncreate partition primary`nformat fs=fat quick`nassign letter=V" | Set-Content d.txt; diskpart /s d.txt | Select-Object -Last 3
if (Test-Path V:\) {
  Press 'Save as a film'; $null = Until '*no sound*'; Press 'Run'; foreach ($i in 1..12) { Press 'One time more' }; Save_ 'V:\full.mp4'; $null = Until '*disk is full*' 600; Shot '10-full'; $l = (Get-ChildItem -Force V:\ -File | ForEach-Object Name) -join ', '; "FULL left: [$l]"; if ($l -match 'part|mp4') { throw 'something is left on the full disk' }; 'RESULT full disk said, nothing left'
} else { 'NOT TRIED: no small disk' }
Shut
# A component and a finished file.
Open_ (Copy_ components\bell bell); Press 'Save as a film'; $null = Until '*no sound*'; Press '1:1'; $null = Until '*1080 x 1080*'; Start-Sleep 2; Shot '11-component'; Save_ "$films\bell.mp4"; $null = Until 'Saved *' 600; Shot '12-component-saved'
# Closing the window while a film is saved.
Press 'Save as a film'; $null = Until '*no sound*'; foreach ($i in 1..6) { Press 'One time more' }; Save_ "$films\closed.mp4"; $null = Until 'Saving *' 20; $null = (CloseReal $p); Start-Sleep 3; Shot '13-closing'; Press 'Stop it and close'; if (-not $p.WaitForExit(20000)) { throw 'it did not close' }; if ((Left) -match 'closed|part') { throw "left after closing: $(Left)" }; 'RESULT closed while saving, nothing left'
"RESULT by hand ok: $(Left)"
