# gate.ps1 <placed|published|live>: the public alpha.23, installed as a person does, updates itself with the mouse. The three ways: see gate-mac.sh.
param($mode, $grab)
. smoke/windows.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Name Win -Namespace Smoke -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h); [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, System.Text.StringBuilder s, int n); [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, uint d, UIntPtr e);'
$O = if ($env:FROM) { $env:FROM } else { '0.1.0-alpha.23' }; $N = '0.1.0-alpha.24'; $f = 'bonekit-editor-windows-x64-setup.exe'; $R = 'https://github.com/mangerik/bonekit/releases/download'; $exe = "$to\bonekit-editor.exe"; $u = "$env:LOCALAPPDATA\bonekit-ai\update"
$below = [System.Windows.Automation.TreeScope]::Descendants
function Front { $p.Refresh(); $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)) }
function All { $p.Refresh(); if ((Hwnd $p) -eq 0) { return }; try { [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p)).FindAll($below, [System.Windows.Automation.Condition]::TrueCondition) } catch { } }
function Names { All | ForEach-Object { try { $_.Current.Name } catch { } } | Where-Object { $_ } }
function Bad($why) { Shot 'failed'; "NAMES $((Names) -join ' | ')"; Get-ChildItem $u -ErrorAction SilentlyContinue | Out-Host; throw $why }
function Until($like, $seconds = 90) { foreach ($i in 1..($seconds * 2)) { foreach ($e in All) { try { $c = $e.Current; if ($c.Name -clike $like -and $c.BoundingRectangle.Width -gt 0) { return $c } } catch { } }; Start-Sleep -Milliseconds 500 }; Bad "never: $like" }
function Click($what) { $r = (Until $what).BoundingRectangle; $null = [Smoke.Win]::SetCursorPos([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2)); Start-Sleep 1; [Smoke.Win]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 150; [Smoke.Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1; Write-Host "clicked: $what" }
function Version { Start-Process $exe --version -Wait -RedirectStandardOutput version.txt; (Get-Content version.txt).Trim() }
mkdir old, new | Out-Null
foreach ($x in $f, 'SHA256SUMS') { curl.exe -fsSL --retry 3 -o "old/$x" "$R/v$O/$x"; if ($LASTEXITCODE) { throw $x } }
$sum = ((Get-Content old/SHA256SUMS | Select-String "  $f$") -split '\s+')[0]; if ((Get-FileHash "old/$f").Hash -ne $sum) { throw 'another old file' }; "the public file of ${O}: $sum"
if ($mode -eq 'live') { curl.exe -fsS -o new/update.txt https://bonekit.com/update.txt } else { Fetch smoke-alpha25 new 'update.txt'; if ($mode -eq 'placed') { Fetch smoke-alpha25 new $f } }
if ($mode -ne 'placed') { curl.exe -fsSL --retry 3 -o "new/$f" "$R/v$N/$f"; if ($LASTEXITCODE) { throw 'the new file' } }
$said = ((Get-Content new/update.txt -Raw) -split "`n", 3)[2] | ConvertFrom-Json; $hash = (Get-FileHash "new/$f").Hash.ToLower(); if ($said.files.$f.sha256 -ne $hash -or $said.version -ne $N) { throw 'the description names another file' }; "the new file: $hash"
Install "old/$f" $O
$c = "$HOME\my game\kirana"; mkdir "$HOME\my game", $settings -Force | Out-Null; Copy-Item -Recurse characters\kirana $c; Copy-Item -Recurse characters\oren "$HOME\my game\oren"
[IO.File]::WriteAllText("$c\character.unsaved.toml", [IO.File]::ReadAllText("$c\character.toml").Replace('[character]', "[character]`n# never saved")); $kept = (Get-FileHash "$c\character.unsaved.toml").Hash
[IO.File]::WriteAllText("$settings\tabs.txt", "open`t$c`nopen`t$HOME\my game\oren`nview`t$c`n"); foreach ($w in ('size', '1.1'), ('welcome', 'shown'), ('version', $O), ('motion', 'less')) { [IO.File]::WriteAllText("$settings\$($w[0]).txt", $w[1]) }
if ($mode -ne 'live') { mkdir $u -Force | Out-Null; Copy-Item new\update.txt "$u\description.txt"; if ($mode -eq 'placed') { Copy-Item "new\$f" "$u\$N-$f" }; [IO.File]::WriteAllText("$settings\looked-for-updates.txt", "$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())") }
# From the Start menu, as a person does.
Start-Process $link; foreach ($i in 1..60) { Start-Sleep 1; $p = Get-Process bonekit-editor -ErrorAction SilentlyContinue | Select-Object -First 1; if ($p -and (Hwnd $p) -ne 0) { break } }; $first = $p.Id; Start-Sleep 5; Front; Start-Sleep 5; Shot '1-old'
if ($mode -eq 'placed') { Click 'Install update' } else { Click 'Update to Bonekit alpha.24' }
$null = Until 'Install now' 240; Shot '2-ready'; Click 'Install now'; $p = $null
foreach ($i in 1..240) { Start-Sleep -Milliseconds 500; $p = Get-Process bonekit-editor -ErrorAction SilentlyContinue | Where-Object Id -ne $first | Select-Object -First 1; if ($p -and (Hwnd $p) -ne 0) { break }; if ($i % 20 -eq 0) { Shot "3-wait-$i" } }
# The new window is left alone for its first seconds, as a person leaves it: see hang.ps1.
if (!$p) { Shot 'failed'; throw 'no new editor' }; if ($grab) { Front } else { Start-Sleep 4; Shot '4-new-alone' }
Front; $null = Until 'Got it' 90; Start-Sleep 2; Shot '4-new'; $all = @(Names); foreach ($w in "Now $N.", $conf.WORDS) { if (!($all -clike "$w*")) { Bad "the card does not say: $w" } }
if ((Get-Content "$settings\version.txt" -Raw).Trim() -ne $N) { throw 'version.txt' }; Click 'Got it'; Start-Sleep 3; if (@(Names) -ccontains 'Got it') { Bad 'a press does not end the card' }; "ok    What's new came with $N and went with a press"
$v = Version; $v; if ($v -ne "bonekit-editor $N") { throw "it is $v" }; $said = (Get-ItemProperty $key).DisplayVersion; "the list of programs says $said"; if ($said -ne $N) { throw 'the list of programs' }
if ((Get-FileHash "$c\character.unsaved.toml").Hash -ne $kept) { throw 'the work that was not saved' }; Get-Content "$settings\tabs.txt"; if (@(Select-String '^open' "$settings\tabs.txt").Count -ne 2) { throw 'the tabs' }
if ((Get-Content "$settings\size.txt" -Raw).Trim() -ne '1.1' -or (Get-Content "$settings\motion.txt" -Raw).Trim() -ne 'less') { throw 'the settings' }
if (Get-ChildItem $u -Filter '*setup.exe' -ErrorAction SilentlyContinue) { throw 'the download is still there' }; if (Get-ChildItem $to -Filter 'bonekit-old*') { throw 'something old is left' }
Front; Start-Sleep 3; Shot '4-new-front'; $p.Refresh(); "it answers: $($p.Responding)"; $null = (CloseReal $p); $l = Until 'Throw away' 30; Shot '4-asks'; "with work that is not saved it asks before it closes: $($l.Name)"; $p.Kill(); $null = $p.WaitForExit(20000)
Start-Process $link; foreach ($i in 1..60) { Start-Sleep 1; $p = Get-Process bonekit-editor -ErrorAction SilentlyContinue | Select-Object -First 1; if ($p -and (Hwnd $p) -ne 0) { break } }; Start-Sleep 5; Front; $null = Until 'kirana*'; Start-Sleep 6; Shot '5-again'; if (@(Names) -ccontains 'Got it') { Bad "What's new comes a second time" }; 'ok    not again after the next start'; $p.Kill()
if (Test-Path "$settings\*crash*") { throw 'it wrote down a crash' }
"ok    windows, ${mode}: the public $O became $N with the mouse, tabs, settings and unsaved work kept"
# And one look at the live gallery in the editor that has just updated itself.
if ($mode -eq 'live') { python -m pip install -q pillow; python smoke/gallery.py (Join-Path $to 'bonekit-editor.exe') look; if ($LASTEXITCODE) { exit 1 } }
