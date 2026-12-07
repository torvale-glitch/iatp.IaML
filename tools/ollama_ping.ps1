param(
  [string]$Model = "gemma4:12b",
  [string]$Prompt = "OK",
  [string]$KeepAlive = "30m"
)

$body = @{
  model = $Model
  prompt = $Prompt
  stream = $false
  keep_alive = $KeepAlive
}
if ($Model -like "gemma4*") {
  $body.think = $false
}

(Invoke-RestMethod -Uri "http://127.0.0.1:11434/api/generate" `
  -Method Post `
  -ContentType "application/json" `
  -Body ($body | ConvertTo-Json)).response