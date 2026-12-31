// Junta os textos de licença das bibliotecas que entram nos programas em LICENCAS-DE-TERCEIROS.txt.
// Rodar com node, na raiz do projeto, quando o Cargo.lock mudar. Com --linux, sai a lista do pacote do Linux (rodar no Arch).
import { execFileSync } from 'child_process';
import fs from 'fs';
import path from 'path';
const linux = process.argv.includes('--linux');
// O pacote do Linux leva também a overlay.dll, que é de Windows.
const m = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', ...(linux ? ['x86_64-unknown-linux-gnu', 'x86_64-pc-windows-gnu'] : ['x86_64-pc-windows-msvc']).flatMap(a => ['--filter-platform', a]), ...process.argv.slice(2).filter(a => a !== '--linux')], { maxBuffer: 1e9, stdio: ['ignore', 'pipe', 'ignore'] }));
const textos = new Map(), lista = [], nossos = new Set(m.workspace_members);
for (const p of m.packages.filter(p => !nossos.has(p.id)).sort((a, b) => a.name.localeCompare(b.name))) {
  const dir = path.dirname(p.manifest_path);
  lista.push(`${p.name} ${p.version}  ${p.license ?? 'MIT'}  ${p.repository ?? ''}`.trim());
  for (const f of fs.readdirSync(dir).filter(f => /^(licen[cs]e|copying|notice|unlicense)/i.test(f) && fs.statSync(path.join(dir, f)).isFile())) {
    const t = fs.readFileSync(path.join(dir, f), 'utf8').replace(/\r/g, '').trim();
    if (!textos.has(t)) textos.set(t, []);
    textos.get(t).push(`${p.name} (${f})`);
  }
}
const mh = 'vendor/hudhook/vendor/minhook/LICENSE.txt';
textos.set(fs.readFileSync(mh, 'utf8').replace(/\r/g, '').trim(), ['MinHook (vendor/hudhook/vendor/minhook)']);
if (linux) for (const [q, f] of [['Go, no ajudante.exe', '/usr/share/licenses/go/LICENSE'], ['libstdc++ e libgcc, na overlay.dll', '/usr/share/licenses/gcc/RUNTIME.LIBRARY.EXCEPTION'], ['MinGW-w64, na overlay.dll', '/usr/share/licenses/mingw-w64-crt/COPYING.MinGW-w64-runtime.txt']])
  textos.set(fs.readFileSync(f, 'utf8').replace(/\r/g, '').trim(), [q]);
fs.writeFileSync(linux ? 'LICENCAS-DE-TERCEIROS-LINUX.txt' : 'LICENCAS-DE-TERCEIROS.txt', `Bibliotecas usadas pelo Bittraker\n\n${lista.join('\n')}\n\n${[...textos].map(([t, q]) => `${'='.repeat(78)}\n${q.join(', ')}\n${'='.repeat(78)}\n${t}\n`).join('\n')}`);
console.log(lista.length, 'bibliotecas,', textos.size, 'textos');
