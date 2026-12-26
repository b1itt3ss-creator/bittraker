# Confere e publica os jogos no lancamento `jogos` do GitHub, onde o Bittraker procura a ultima versao de cada um.
#   .\publica.ps1          so diz o que iria
#   .\publica.ps1 -Envia   publica
# Rodar o monta.ps1 antes. O programa se publica a parte: ver docs\DESENVOLVIMENTO.md.
param([switch]$Envia, [string]$Publicado)
$ErrorActionPreference = 'Stop'
$repo = 'b1itt3ss-creator/bittraker'
$dir = Join-Path (Split-Path -Parent $MyInvocation.MyCommand.Path) 'pacote\jogos'
$novo = [IO.File]::ReadAllText("$dir\jogos.json") | ConvertFrom-Json
$env:GH_TOKEN = gh auth token -h github.com -u b1itt3ss-creator
try {
  # -Publicado: um jogos.json do disco no lugar do que esta no GitHub, para testar.
  $existe = [bool]$Publicado
  if (-not $Publicado) {
    $l = @(gh api "repos/$repo/releases" --paginate --jq '.[].tag_name'); if ($LASTEXITCODE) { throw 'Nao consegui falar com o GitHub.' }
    $existe = $l -contains 'jogos'
    if ($existe) { $Publicado = Join-Path $env:TEMP 'bittraker-jogos.json'; gh release download jogos -R $repo -p jogos.json -O $Publicado --clobber; if ($LASTEXITCODE) { throw 'Nao consegui ler o jogos.json do GitHub.' } }
  }
  $velho = if ($Publicado) { [IO.File]::ReadAllText($Publicado) | ConvertFrom-Json } else { New-Object PSObject }
  $vao = @(); $erros = @()
  foreach ($p in $novo.PSObject.Properties) {
    $id = $p.Name; $n = $p.Value; $v = $velho.$id
    if (-not $v) { "$id $($n.versao): novo"; $vao += $id }
    elseif ([version]$n.versao -gt [version]$v.versao) { "$id $($v.versao) -> $($n.versao)"; $vao += $id }
    elseif ([version]$n.versao -lt [version]$v.versao) { $erros += "$id esta na $($n.versao), e a publicada e a $($v.versao)." }
    elseif ($n.fonte -ne $v.fonte -or $n.dados -ne $v.dados -or $n.programa -ne $v.programa) { $erros += "$id mudou, mas continua na $($n.versao). Aumente a versao dele em jogos\catalogo.json, senao a mudanca nao chega a ninguem." }
    else { "$id $($n.versao): igual" }
  }
  if ($erros) { throw ($erros -join "`n") }
  if (-not $vao) { 'Nada para publicar.'; return }
  if (-not $Envia) { 'Nada foi enviado. Para publicar: .\publica.ps1 -Envia'; return }
  if (-not $existe) { gh release create jogos -R $repo --latest=false --title 'Jogos' --notes 'Os jogos que o Bittraker instala e atualiza sozinho. Para baixar o programa, use a versao mais recente.'; if ($LASTEXITCODE) { throw 'Nao consegui criar o lancamento.' } }
  # Primeiro os jogos, depois o indice: quem procurar no meio do envio ainda ve a versao anterior, inteira.
  foreach ($id in $vao) { gh release upload jogos "$dir\$id-$($novo.$id.versao).zip" -R $repo --clobber; if ($LASTEXITCODE) { throw "Nao consegui enviar $id." } }
  gh release upload jogos "$dir\jogos.json" -R $repo --clobber; if ($LASTEXITCODE) { throw 'Nao consegui enviar o indice.' }
  'Publicado.'
} finally { $env:GH_TOKEN = $null }
