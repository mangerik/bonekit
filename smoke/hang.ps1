# hang.ps1 <v0.1.0-alpha.23|smoke-alpha25>: does the editor stand still when another program takes hold of its window in the moment it appears? Alone, or taken to the front and read again and again from its first moment, as the first try of the gate did.
param($from)
. smoke/windows.ps1
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -Name Win -Namespace Smoke -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);'
$f = 'bonekit-editor-windows-x64-setup.exe'; Fetch $from in $f; Install "in/$f" $(if ($from -eq 'smoke-alpha25') { '0.1.0-alpha.24' } else { $from.Substring(1) })
mkdir "$HOME\my game", $settings, pictures -Force | Out-Null; Copy-Item -Recurse characters\kirana "$HOME\my game\kirana"; Copy-Item -Recurse characters\oren "$HOME\my game\oren"
[IO.File]::WriteAllText("$settings\looked-for-updates.txt", "$([DateTimeOffset]::UtcNow.ToUnixTimeSeconds())")
function Front($p) { $null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); $null = [Smoke.Win]::SetForegroundWindow((Hwnd $p)) }
function Names($p) { try { [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p)).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition).Count } catch { "no: $($_.Exception.Message)" } }
foreach ($n in 1..12) { foreach ($way in 'calm', 'again') {
  [IO.File]::WriteAllText("$settings\tabs.txt", "open`t$HOME\my game\kirana`nopen`t$HOME\my game\oren`n"); [IO.File]::WriteAllText("$settings\welcome.txt", 'shown'); [IO.File]::WriteAllText("$settings\version.txt", '0.1.0-alpha.24')
  Start-Process $link; $p = $null; foreach ($i in 1..600) { Start-Sleep -Milliseconds 50; $p = Get-Process bonekit-editor -ErrorAction SilentlyContinue | Select-Object -First 1; if ($p -and (Hwnd $p) -ne 0) { break } }
  $c = ''; if ($way -eq 'again') { Front $p; $c = (1..14 | ForEach-Object { $p.Refresh(); Names $p; Start-Sleep -Milliseconds 300 }) -join ' ' } else { Start-Sleep 5 }
  $p.Refresh(); $answers = $p.Responding; $cpu = $p.TotalProcessorTime.TotalSeconds; if (!$answers -or $n -eq 1 -or $c -match ' 0$') { Shot "$way-$n" }; $null = (CloseReal $p); $closed = $p.WaitForExit(15000)
  "HANG $from $way ${n}: answers $answers, closed $closed, names $c, cpu $cpu"; if (!$closed) { $p.Kill(); $null = $p.WaitForExit(5000) } } }
