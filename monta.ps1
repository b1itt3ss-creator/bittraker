# Compila e monta duas pastas:
#   app\     a que se usa aqui. Mantem estado.json, dados\ e backups\; so atualiza os jogos ja instalados.
#   pacote\  o que vai para o GitHub: Bittraker.zip (sem nenhum jogo), do lancamento v<versao>, e jogos\, do lancamento `jogos`.
# A versao de cada jogo esta em jogos\catalogo.json.
$ErrorActionPreference = 'Stop'
$aqui = Split-Path -Parent $MyInvocation.MyCommand.Path
Push-Location $aqui
try {
  # Os programas nao levam o caminho da pasta de quem compilou.
  $cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
  $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$aqui=bittraker" -join [char]31
  # A janela a parte: junto, as bibliotecas dela ligam recursos a mais na DLL que vai dentro do jogo.
  cargo build --release --workspace --exclude janela
  if ($LASTEXITCODE) { throw 'A compilacao falhou.' }
  cargo build --release -p janela
  if ($LASTEXITCODE) { throw 'A compilacao falhou.' }
  $versao = [regex]::Match((Get-Content janela\Cargo.toml -Raw), 'version = "([^"]+)"').Groups[1].Value
  # O programa que le cada jogo e as pastas de onde ele sai.
  $extrator = @{ eldenring = 'extrator', 'extrator'; baldursgate3 = 'extrator-bg3', 'extrator-bg3', 'larian'; abioticfactor = 'extrator-abf', 'extrator-abf', 'unreal'; cyberpunk2077 = 'extrator-cp', 'extrator-cp', 'red'; darksouls3 = 'extrator-ds3', 'extrator-ds3', 'souls'; darksouls2 = 'extrator-ds2', 'extrator-ds2', 'souls'; darksouls1 = 'extrator-ds1', 'extrator-ds1', 'souls' }
  $catalogo = [IO.File]::ReadAllText("$aqui\jogos\catalogo.json") | ConvertFrom-Json
  $sha = [Security.Cryptography.SHA256]::Create()
  $indice = [ordered]@{}
  $tar = "$env:SystemRoot\System32\tar.exe"
  if (Test-Path pacote) { Remove-Item pacote -Recurse -Force }
  [void](New-Item -ItemType Directory -Force pacote\jogos, app\jogos, app\modulos)
  if (Test-Path target\modulos) { Remove-Item target\modulos -Recurse -Force }
  foreach ($j in $catalogo) {
    $id = $j.id; $exe, $pastas = $extrator[$id]
    $m = "target\modulos\$id"
    [void](New-Item -ItemType Directory -Force $m)
    Copy-Item "jogos\$id\jogo.json", "jogos\$id\en.json", LICENSE $m -Force
    Copy-Item "target\release\$exe.exe" "$m\extrator.exe" -Force
    # `fonte` resume o que faz este jogo: o publica.ps1 percebe quando ele mudou e a versao nao.
    $partes = @("jogos\$id\jogo.json", "jogos\$id\en.json") + @($pastas | ForEach-Object { Get-ChildItem "$_\src" -Recurse -File -Filter *.rs | Sort-Object FullName | ForEach-Object { $_.FullName } })
    $tudo = ($partes | ForEach-Object { [IO.File]::ReadAllText((Resolve-Path $_)).Replace("`r", '') }) -join [char]0
    $fonte = [BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($tudo))).Replace('-', '').Substring(0, 16).ToLower()
    $modulo = [ordered]@{ versao = $j.versao; programa = $j.programa; dados = $j.dados; fonte = $fonte }
    $indice[$id] = $modulo
    [IO.File]::WriteAllText("$aqui\$m\modulo.json", ($modulo | ConvertTo-Json -Compress))
    $zip = "pacote\jogos\$id-$($j.versao).zip"
    & $tar -a -cf $zip -C $m jogo.json en.json extrator.exe modulo.json LICENSE
    if ($LASTEXITCODE) { throw "Nao consegui empacotar $id." }
    Copy-Item $zip "app\modulos\$id.zip" -Force
    if (Test-Path "app\jogos\$id") { Copy-Item "$m\*" "app\jogos\$id" -Force }
  }
  [IO.File]::WriteAllText("$aqui\pacote\jogos\jogos.json", ($indice | ConvertTo-Json))
  $base = 'target\base'
  if (Test-Path $base) { Remove-Item $base -Recurse -Force }
  [void](New-Item -ItemType Directory -Force "$base\Bittraker")
  Copy-Item target\release\bittraker.exe "$base\Bittraker\Bittraker.exe"
  Copy-Item target\release\overlay.dll, LICENSE, LICENCAS-DE-TERCEIROS.txt "$base\Bittraker"
  [IO.File]::WriteAllText("$aqui\$base\Bittraker\versao.txt", $versao)
  & $tar -a -cf pacote\Bittraker.zip -C $base Bittraker
  if ($LASTEXITCODE) { throw 'Nao consegui empacotar o Bittraker.' }
  Copy-Item "$base\Bittraker\*" app -Force
} finally { Pop-Location; $env:CARGO_ENCODED_RUSTFLAGS = $null }
