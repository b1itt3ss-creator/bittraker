# Compila e monta duas pastas:
#   app\     a que se usa aqui. Mantem estado.json, dados\ e backups\; so atualiza os jogos ja instalados.
#   pacote\  o conteudo do lancamento v<versao> no GitHub: Bittraker.zip (sem nenhum jogo) e um zip por jogo.
$ErrorActionPreference = 'Stop'
$aqui = Split-Path -Parent $MyInvocation.MyCommand.Path
Push-Location $aqui
try {
  # Os programas nao levam o caminho da pasta de quem compilou.
  $cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$env:USERPROFILE\.cargo" }
  $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$cargo=cargo", "--remap-path-prefix=$aqui=bittraker" -join [char]31
  cargo build --release
  if ($LASTEXITCODE) { throw 'A compilacao falhou.' }
  $versao = [regex]::Match((Get-Content launcher\Cargo.toml -Raw), 'version = "([^"]+)"').Groups[1].Value
  $extrator = @{ eldenring = 'extrator.exe'; baldursgate3 = 'extrator-bg3.exe' }
  $tar = "$env:SystemRoot\System32\tar.exe"
  if (Test-Path pacote) { Remove-Item pacote -Recurse -Force }
  [void](New-Item -ItemType Directory -Force pacote, app\jogos, app\modulos)
  foreach ($id in $extrator.Keys) {
    $m = "target\modulos\$id"
    [void](New-Item -ItemType Directory -Force $m)
    Copy-Item "jogos\$id\jogo.json", "jogos\$id\en.json", LICENSE $m -Force
    Copy-Item "target\release\$($extrator[$id])" "$m\extrator.exe" -Force
    [IO.File]::WriteAllText("$aqui\$m\versao.txt", $versao)
    & $tar -a -cf "pacote\$id.zip" -C $m jogo.json en.json extrator.exe versao.txt LICENSE
    if ($LASTEXITCODE) { throw "Nao consegui empacotar $id." }
    Copy-Item "pacote\$id.zip" app\modulos -Force
    if (Test-Path "app\jogos\$id") { Copy-Item "$m\*" "app\jogos\$id" -Force }
  }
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
