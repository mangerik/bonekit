# agents.ps1 <npm|app|agy>: the installed editor is open while an agent is installed. Windows itself writes down every
# program that the editor starts, so this shows what the released file finds. Nobody is signed in and no model gets a message.
param($what)
. smoke/windows.ps1
Add-Type -Name Win -Namespace Smoke -MemberDefinition '[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int n); [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);'
Install in/bonekit-editor-windows-x64-setup.exe $conf.VERSION
# "Process Creation", with the whole line.
auditpol /set '/subcategory:{0CCE922B-69AE-11D9-BED3-505054503030}' /success:enable; if ($LASTEXITCODE) { throw 'auditpol' }
$policy = 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Policies\System\Audit'
New-Item $policy -Force | Out-Null; Set-ItemProperty $policy ProcessCreationIncludeCmdLine_Enabled 1 -Type DWord
$from = Get-Date
function Started {
  Get-WinEvent -FilterHashtable @{ LogName = 'Security'; Id = 4688; StartTime = $from } -ErrorAction SilentlyContinue |
    Where-Object { $_.Properties[13].Value -like '*\bonekit-editor.exe' } | Sort-Object RecordId |
    ForEach-Object { [pscustomobject]@{ At = $_.TimeCreated.ToString('HH:mm:ss'); Program = $_.Properties[5].Value; Line = $_.Properties[8].Value } }
}
if ($what -eq 'app') {
  # As tests/agents-on-windows.ps1 gets it.
  curl.exe -fsSL --retry 3 -o "$env:RUNNER_TEMP\ChatGPT.msix" https://persistent.oaistatic.com/codex-app-prod/releases/26.1218.6710.0/ChatGPT-x64.msix
  if ($LASTEXITCODE) { throw 'the package cannot be read' }
}
$p = Start-Process "$to\bonekit-editor.exe" -PassThru -ArgumentList 'characters\kirana' -RedirectStandardError err.txt -RedirectStandardOutput out.txt
$null = $p.Handle; Start-Sleep 12; $p.Refresh()
if ($p.HasExited) { Get-Content err.txt; throw 'the editor did not stay open' }
$null = [Smoke.Win]::ShowWindow((Hwnd $p), 3); Start-Sleep 2; Shot "agents-$what-before"
$early = @(Started | Where-Object { "$($_.Program) $($_.Line)" -match 'codex|agy' })
if ($early) { $early | Format-List | Out-Host; throw 'an agent was there already, so this would show nothing' }
'the editor is open and has found neither Codex nor agy'
switch ($what) {
  npm {
    $tools = "$env:RUNNER_TEMP\my é tools"
    npm install -g --prefix $tools --no-audit --no-fund '@openai/codex@0.180.0'; if ($LASTEXITCODE) { throw 'npm failed' }
    [Environment]::SetEnvironmentVariable('Path', "$tools;$([Environment]::GetEnvironmentVariable('Path', 'User'))", 'User')
    $wanted = '*my é tools\codex.cmd*login*status*'
  }
  app { Add-AppxPackage "$env:RUNNER_TEMP\ChatGPT.msix"; (Get-AppxPackage OpenAI.Codex).InstallLocation; $wanted = '*\WindowsApps\OpenAI.Codex_*\app\resources\codex.exe*login*status*' }
  agy { powershell -c 'irm https://antigravity.google/cli/install.ps1 | iex'; $wanted = '*\agy\bin\agy.exe*login*--status*' }
}
"$(Get-Date -Format HH:mm:ss) installed, the editor has been open all the time"
$hit = $null
foreach ($i in 1..30) { $hit = Started | Where-Object { "$($_.Program) $($_.Line)" -like $wanted } | Select-Object -First 1; if ($hit) { break }; Start-Sleep 2 }
'what the editor has started since:'; Started | Group-Object Line | ForEach-Object { "$($_.Count) x, first $($_.Group[0].At): $($_.Name)" }
if (!$hit) { Shot "agents-$what-missing"; throw "the installed editor has not asked $wanted" }
"FOUND by the installed editor $($conf.VERSION): $($hit.Line)"
# The first look at a large program takes Windows a while.
Start-Sleep 15; Shot "agents-$what-panel"
$null = [Smoke.Win]::SetForegroundWindow((Hwnd $p))
[System.Windows.Forms.SendKeys]::SendWait('^,'); Start-Sleep 3; Shot "agents-$what-settings"
$p.Refresh(); if ($p.HasExited) { Get-Content err.txt; throw 'the editor ended' }
"closed by its window: $((CloseReal $p))"; if (!$p.WaitForExit(15000)) { $p.Kill(); throw 'still there after 15 seconds' }
'stderr:'; Get-Content err.txt
if (Test-Path "$settings\*crash*") { throw 'it wrote down a crash' }
