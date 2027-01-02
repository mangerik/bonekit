# ui.ps1 <pid>: answers each line on its input with every control of the editor that has a name: kind, name, place; then a line with a dot.
param([int]$id)
$ErrorActionPreference = 'Stop'; . "$PSScriptRoot/hwnd.ps1"; Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes; [Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$p = Get-Process -Id $id
while ($null -ne [Console]::ReadLine()) {
  try {
    foreach ($e in [System.Windows.Automation.AutomationElement]::FromHandle((Hwnd $p)).FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) {
      try { $c = $e.Current; if ($c.Name) { $r = $c.BoundingRectangle; $n = $c.Name -replace '\s+', ' '; if ($r.IsEmpty) { continue }; [Console]::WriteLine("$($c.ControlType.ProgrammaticName -replace 'ControlType.')`t$n`t$([int]$r.X)`t$([int]$r.Y)`t$([int]$r.Width)`t$([int]$r.Height)") } } catch { }
    }
  } catch { [Console]::WriteLine("Error`t$($_ -replace '\s+', ' ')`t0`t0`t0`t0") }
  [Console]::WriteLine('.')
}
