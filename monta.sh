#!/usr/bin/env bash
# O monta.ps1 do Linux: compila e atualiza app/, a pasta que se usa aqui. Mantem estado.json, dados/ e backups/.
# O overlay sai do monta-overlay.sh, porque demora e quase nunca muda.
# Com --pacote, app/ fica como esta e sai em pacote-linux/ o que vai para o GitHub. Rodar antes o monta-overlay.sh --so-compila.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
# Os programas nao levam o caminho da pasta de quem compilou.
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo"$'\x1f'"--remap-path-prefix=$PWD=bittraker"
cargo build --locked --release --workspace --exclude janela --exclude overlay
cargo build --locked --release -p janela
# O lado Windows de abrir um jogo no Proton. Em Go porque ele compila para Windows em qualquer Linux.
(cd ajudante && GOOS=windows GOARCH=amd64 CGO_ENABLED=0 go build -trimpath -ldflags '-s -w -H=windowsgui' -o ../target/ajudante.exe .)
declare -A extrator=([eldenring]=extrator [baldursgate3]=extrator-bg3 [abioticfactor]=extrator-abf [cyberpunk2077]=extrator-cp [darksouls3]=extrator-ds3 [darksouls2]=extrator-ds2 [darksouls1]=extrator-ds1)
so=${1:-}
P=pacote-linux
if [ "$so" = --pacote ]; then rm -rf $P target/modulos; mkdir -p $P/jogos target/modulos; else mkdir -p app/jogos app/modulos target/modulos; fi
while IFS=$'\t' read -r id versao modulo; do
  m=target/modulos/$id
  mkdir -p "$m"
  cp "jogos/$id/jogo.json" "jogos/$id/en.json" LICENSE "$m/"
  cp "target/release/${extrator[$id]}" "$m/extrator"
  printf '%s' "$modulo" > "$m/modulo.json"
  bsdtar -a -cf "target/modulos/$id.zip" -C "$m" jogo.json en.json extrator modulo.json LICENSE
  if [ "$so" = --pacote ]; then cp "target/modulos/$id.zip" "$P/jogos/$id-$versao-linux.zip"; continue; fi
  cp "target/modulos/$id.zip" "app/modulos/$id.zip"
  if [ -d "app/jogos/$id" ]; then cp "$m"/* "app/jogos/$id/"; rm -f "app/jogos/$id/extrator.exe"; fi
done < <(python3 -I -c 'import json
for j in json.load(open("jogos/catalogo.json", encoding="utf8")): print(j["id"], j["versao"], json.dumps({k: j[k] for k in ("versao", "programa", "dados")}), sep="\t")')
if [ "$so" = --pacote ]; then
  v=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' janela/Cargo.toml | head -1)
  python3 -I -c 'import json
print(json.dumps({j["id"]: {k: j[k] for k in ("versao", "programa", "dados")} for j in json.load(open("jogos/catalogo.json", encoding="utf8"))}, indent=2))' > $P/jogos/jogos-linux.json
  printf '%s' "$v" > $P/jogos/versao-linux.txt
  b=target/base-linux/Bittraker
  rm -rf target/base-linux; mkdir -p $b
  cp target/release/bittraker target/ajudante.exe target/dll/x86_64-pc-windows-gnu/release/overlay.dll LICENSE $b/
  cp LICENCAS-DE-TERCEIROS-LINUX.txt $b/LICENCAS-DE-TERCEIROS.txt
  cp docs/LEIA-ME-LINUX.txt $b/LEIA-ME.txt
  printf '%s' "$v" > $b/versao.txt
  # O dono e o grupo de quem montou nao vao no zip.
  bsdtar -a --uid 0 --gid 0 --uname "" --gname "" -cf $P/Bittraker-linux.zip -C target/base-linux Bittraker
  echo "Pronto: $PWD/$P"; exit
fi
# Trocar um programa aberto: o antigo sai do lugar e o novo entra com outro arquivo.
cp target/release/bittraker app/bittraker.novo && mv -f app/bittraker.novo app/bittraker
cp target/ajudante.exe app/ajudante.novo && mv -f app/ajudante.novo app/ajudante.exe
cp LICENSE LICENCAS-DE-TERCEIROS.txt app/
sed -n 's/^version = "\([^"]*\)".*/\1/p' janela/Cargo.toml | head -1 | tr -d '\n' > app/versao.txt
echo "Pronto: $PWD/app/bittraker"
