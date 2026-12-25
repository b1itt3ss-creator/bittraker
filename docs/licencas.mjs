// Junta os textos de licença das bibliotecas que entram nos programas em LICENCAS-DE-TERCEIROS.txt.
// Rodar com node, na raiz do projeto, quando o Cargo.lock mudar.
import { execFileSync } from 'child_process';
import fs from 'fs';
import path from 'path';
const m = JSON.parse(execFileSync('cargo', ['metadata', '--format-version', '1', '--filter-platform', 'x86_64-pc-windows-msvc', ...process.argv.slice(2)], { maxBuffer: 1e9, stdio: ['ignore', 'pipe', 'ignore'] }));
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
fs.writeFileSync('LICENCAS-DE-TERCEIROS.txt', `Bibliotecas usadas pelo Bittraker\n\n${lista.join('\n')}\n\n${[...textos].map(([t, q]) => `${'='.repeat(78)}\n${q.join(', ')}\n${'='.repeat(78)}\n${t}\n`).join('\n')}`);
console.log(lista.length, 'bibliotecas,', textos.size, 'textos');
