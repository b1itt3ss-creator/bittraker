#!/usr/bin/env bash
# Compila a overlay.dll no Linux, para usar no Proton. Precisa de mingw-w64-gcc e rust-src. A do Windows continua saindo do monta.ps1.
# O Rust do Arch recusa a biblioteca pronta do site do Rust (marca de versao diferente), entao ela e compilada junto (build-std).
# Com --so-compila, app/ fica como esta.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"
export RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$PWD/target/dll CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
# A libstdc++ vai dentro da DLL: no prefixo do jogo ela nao existe.
export CXXSTDLIB_x86_64_pc_windows_gnu=static:-bundle=stdc++
s=$'\x1f'
export CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=${CARGO_HOME:-$HOME/.cargo}=cargo$s--remap-path-prefix=$PWD=bittraker$s-Ctarget-feature=+crt-static$s-Clink-arg=-static-libgcc$s-Lnative=$(dirname "$(x86_64-w64-mingw32-g++ -print-file-name=libstdc++.a)")"
cargo build --release -p overlay --target x86_64-pc-windows-gnu -Zbuild-std=std,panic_unwind
dll=target/dll/x86_64-pc-windows-gnu/release/overlay.dll
if x86_64-w64-mingw32-objdump -p "$dll" | grep -iE 'DLL Name: (lib|std-)'; then echo 'A DLL depende de arquivos do compilador; nao troquei.'; exit 1; fi
if [ "${1:-}" = --so-compila ]; then echo "Pronto: $PWD/$dll"; exit; fi
cp "$dll" app/overlay.novo && mv -f app/overlay.novo app/overlay.dll
echo "Pronto: $PWD/app/overlay.dll"
