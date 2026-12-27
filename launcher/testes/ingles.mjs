// Confere se o código da página continua válido depois de traduzido para o inglês. Uso: node launcher/testes/ingles.mjs
import fs from 'node:fs';
import vm from 'node:vm';
const en = JSON.parse(fs.readFileSync('idioma/en.json', 'utf8'));
// O mesmo que `curvo`, em idioma/src/lib.rs: fora de ${…}, o apóstrofo vira ’.
const curvo = t => { let r = '', fundo = 0, antes = ''; for (const c of t) { if (c === '{' && (fundo || antes === '$')) fundo++; else if (c === '}' && fundo) fundo--; r += c === "'" && !fundo ? '’' : c; antes = c; } return r; };
let ruins = 0;
for (const f of fs.readdirSync('launcher/src').filter(f => /\.(js|html)$/.test(f))) {
  const t = fs.readFileSync('launcher/src/' + f, 'utf8').replace(/⟦([^⟧]*)⟧/g, (_, k) => curvo(en[k] ?? k));
  for (const s of f.endsWith('.html') ? [...t.matchAll(/<script>([\s\S]*?)<\/script>/g)].map(m => m[1]) : [t]) try { new vm.Script(s, { filename: f }); } catch (e) { ruins++; console.log('RUIM', f, e.message); }
}
console.log(ruins ? 'há arquivos quebrados' : 'tudo certo');
process.exitCode = ruins ? 1 : 0;
