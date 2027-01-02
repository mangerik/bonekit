# What the jobs for Windows share.
$ErrorActionPreference = 'Stop'
. "$PSScriptRoot/hwnd.ps1"
$conf = @{}; Get-Content smoke/config | ForEach-Object { $k, $v = $_ -split '=', 2; $conf[$k] = "$v".Trim('"') }
$to = "$env:LOCALAPPDATA\Programs\Bonekit Editor"
$link = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Bonekit Editor.lnk"
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Bonekit Editor'
$settings = "$env:APPDATA\bonekit-editor"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
function Fetch($tag, $dir, $pattern) {
  gh release download $tag --repo $env:GITHUB_REPOSITORY --dir $dir --pattern $pattern; if ($LASTEXITCODE) { throw 'gh' }
}
function Install($file, $version) {
  $p = Start-Process $file /S -Wait -PassThru
  if ($p.ExitCode) { throw "the installer failed, exit $($p.ExitCode)" }
  if (!(Test-Path $link)) { throw 'not in the Start menu' }
  $entry = Get-ItemProperty $key
  $entry | Format-List DisplayName, DisplayVersion, InstallLocation, UninstallString | Out-Host
  if ($entry.DisplayVersion -ne $version) { throw "the list of programs says $($entry.DisplayVersion)" }
  Get-ChildItem $to | Format-Table Name, Length | Out-Host
  Start-Process "$to\bonekit-editor.exe" --version -Wait -RedirectStandardOutput version.txt
  $said = @((Get-Content version.txt), (& "$to\bonekit.exe" --version), (& "$to\bonekit-ai.exe" --version))
  $said | Out-Host
  foreach ($line in $said) { if ("$line" -notlike "* $version") { throw "another version: $line" } }
}
function Shot($name) {
  mkdir pictures -Force | Out-Null
  $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $i = [System.Drawing.Bitmap]::new($b.Width, $b.Height)
  [System.Drawing.Graphics]::FromImage($i).CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
  $i.Save("$pwd\pictures\$name.png")
}
# Opens the editor for so many seconds and closes it by its window.
function Editor($name, $seconds, $path) {
  $more = @{}; if ($path) { $more.ArgumentList = "`"$path`"" }
  $p = Start-Process "$to\bonekit-editor.exe" -PassThru -RedirectStandardError err.txt -RedirectStandardOutput out.txt @more
  $null = $p.Handle
  foreach ($s in 1..$seconds) {
    Start-Sleep 1; $p.Refresh()
    if ($p.HasExited) { "ended after $s seconds, exit $($p.ExitCode)"; break }
    if ($s % 5 -eq 0) { "$s s: alive, window '$($p.MainWindowTitle)' $((Hwnd $p)), answers $($p.Responding), $([int]($p.WorkingSet64/1MB)) MB, $([int]$p.CPU) s of CPU" }
    if ($s -eq $seconds - 2) { try { Shot $name } catch { "no picture: $_" } }
  }
  'stderr:'; Get-Content err.txt; 'stdout:'; Get-Content out.txt
  if ($p.HasExited) { throw 'the editor did not stay open' }
  if (!(Hwnd $p)) { throw 'it runs, but no window was found' }
  $t = [Diagnostics.Stopwatch]::StartNew(); "closed by its window: $((CloseReal $p))"
  # Without a graphics card a slow machine first paints what waits, in alpha.15 as well: see close.txt.
  if (!$p.WaitForExit(60000)) { $p.Kill(); throw 'still there after 60 seconds, ended by force' }
  "ended after $([math]::Round($t.Elapsed.TotalSeconds, 1)) s, $([int]($p.PeakWorkingSet64/1MB)) MB at most"
  "exit $($p.ExitCode)"; if ($p.ExitCode) { throw 'it did not end well' }
}
function Uninstall {
  Start-Process "$to\uninstall.exe" /S -Wait
  foreach ($s in 1..30) { if (!(Test-Path $to)) { break }; Start-Sleep 1 }
  $left = @($to, $link, $key) | Where-Object { Test-Path $_ }
  if ($left) { throw "left: $left" }
  'the folder, the entry in the Start menu and the entry in the list of programs are gone'
}
function Settings { Get-ChildItem $settings -File | Where-Object Name -ne tabs.lock | Sort-Object Name | ForEach-Object { "$($_.Name) $((Get-FileHash $_.FullName).Hash.Substring(0, 16))" } }
