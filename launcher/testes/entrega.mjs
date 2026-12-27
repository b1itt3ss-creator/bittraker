// Confere se o que é marcado como feito chega ao overlay, em todos os jogos, sem abrir a janela nem o jogo.
// Uso: node launcher/testes/entrega.mjs <pasta com Bittraker.exe, estado.json, jogos\ e dados\> [pasta das páginas]
// A pasta deve ser uma CÓPIA de app\: o programa roda com --estado e --mapa, que só leem os saves de verdade.
import fs from 'node:fs';
import path from 'node:path';
import vm from 'node:vm';
import { execFileSync } from 'node:child_process';
const [base, src = 'launcher/src'] = process.argv.slice(2);
const roda = a => execFileSync(path.resolve(base, 'Bittraker.exe'), [a], { cwd: base, encoding: 'utf8', maxBuffer: 1 << 28 });
const app0 = JSON.parse(roda('--estado')), prog = {};
for (const l of roda('--mapa').split('\n')) { const m = /^progresso\("([^"]+)", (.*)\)\s*$/.exec(l); if (m) prog[m[1]] = JSON.parse(m[2]); }
const espera = async (f, ms = 15000) => { const t = Date.now(); while (!f()) { if (Date.now() - t > ms) return false; await new Promise(r => setTimeout(r, 10)); } return true; };

/// Uma página nova, com um documento de mentira.
function pagina() {
  const nada = () => new Proxy(function () {}, { get: (a, k) => k === Symbol.toPrimitive ? () => '' : k === Symbol.iterator ? function* () {} : k === 'then' ? undefined : k === 'toDataURL' ? () => 'data:image/png;base64,AA' : k in a ? a[k] : a[k] = k === 'length' ? 0 : nada(), set: (a, k, x) => (a[k] = x, true), apply: () => nada(), construct: () => nada() });
  const pedidos = [], doc = nada();
  const g = { console, setTimeout, clearTimeout, setInterval: () => 0, performance, structuredClone, document: doc, location: {}, navigator: {}, matchMedia: () => ({ matches: false, addEventListener() {} }), addEventListener() {}, removeEventListener() {}, requestAnimationFrame: () => 0, cancelAnimationFrame() {}, devicePixelRatio: 1, ResizeObserver: nada(), IntersectionObserver: nada(), MutationObserver: nada(), Path2D: nada(), getComputedStyle: () => nada(), CSS: nada(),
    localStorage: { getItem: () => null, setItem() {}, removeItem() {} }, Image: class { set src(_) { setTimeout(() => this.onerror?.()); } decode() { return Promise.resolve(); } },
    ipc: { postMessage: t => pedidos.push(JSON.parse(t)) }, fetch: async u => { const f = path.join(base, 'dados', u); return { ok: fs.existsSync(f), json: async () => JSON.parse(fs.readFileSync(f, 'utf8')) }; } };
  g.window = g.self = g; vm.createContext(g);
  const limpa = t => t.replace(/[⟦⟧]/g, ''), html = fs.readFileSync(path.join(src, 'ui.html'), 'utf8');
  for (const [, f] of html.matchAll(/<script src="\/([^"]+)"/g)) vm.runInContext(limpa(fs.readFileSync(path.join(src, f), 'utf8')), g, { filename: f });
  vm.runInContext(limpa(/<script>([\s\S]*?)<\/script>/.exec(html)[1]), g, { filename: 'ui.html' });
  // Só interessa o que é entregue: a tela não é montada.
  vm.runInContext('render=mostraBiblioteca=adianta=usaVisual=atualizar=()=>{}', g);
  const js = t => vm.runInContext(t, g);
  return { js, pedidos, passos: id => pedidos.filter(p => p.c === 'passos' && p.jogo === id).at(-1)?.dados, receber: d => { g.__d = structuredClone(d); js('receber(__d)'); }, progresso: (id, d) => { g.__p = structuredClone(d); js(`progresso(${JSON.stringify(id)},__p)`); } };
}
const conta = d => Object.values(d.marcas).flat().filter(m => m[4]).length;
let falhas = 0;
for (const id of Object.keys(prog)) {
  const diz = (n, ok, mais = '') => { if (!ok) falhas++; console.log(`${ok ? 'ok   ' : 'FALHA'} ${id}: ${n}${mais && ' (' + mais + ')'}`); };
  const outro = Object.keys(prog).find(x => x !== id), app = { ...app0, mundos: Object.fromEntries(Object.keys(prog).map(k => [k, { estado: 'pronto', notas: [] }])), rodando: null }, p = pagina(), P = prog[id];
  // O jogo está aberto e a página mostra outro desde o começo.
  p.receber(app); p.js(`atual=${JSON.stringify(outro)}`); p.receber(app);
  p.receber({ ...app, rodando: { jogo: id, estado: 'aberto', texto: '' } });
  const abriu = await espera(() => p.js(`!!mundos[${JSON.stringify(id)}]?.W`), 4000);
  diz('abre os dados do jogo que está rodando, com outra página na tela', abriu);
  if (!abriu) { p.js(`ir(${JSON.stringify(id)});carregar(${JSON.stringify(id)})`); await espera(() => p.js(`!!mundos[${JSON.stringify(id)}]?.W`)); }
  p.progresso(id, P); p.js(`ir(${JSON.stringify(outro)})`);
  // A pesquisa do mapa acha categorias pelo nome, pelo grupo e por um ponto delas, sem ligar nem desligar nada.
  {
    p.js(`ir(${JSON.stringify(id)})`);
    const r = p.js(`(()=>{const M=mundos[${JSON.stringify(id)}],antes=[...M.ligados].join(),{c}=contar(M),q=t=>norm(t).split(/\\s+/).filter(Boolean),acha=t=>[...catsDaBusca(M,q(t)).matchAll(/data-cat="([^"]+)"/g)].map(x=>x[1]);
      const cats=GRUPOS.flatMap(g=>g[2].filter(x=>c[x[0]]).map(x=>[x[0],x[1],g[0]])),nome=cats.filter(x=>!acha(x[1].toUpperCase()).includes(x[0])),grupo=cats.filter(x=>!acha(x[2]).includes(x[0]));
      const m=M.W.marcas.find(m=>m.p&&m.p[2]===M.camada&&existe(M,m)&&!m.i&&c[m.g[0]]&&m.n&&!q(m.n).every(x=>norm(CAT[m.g[0]].n).includes(x))),ponto=!m||acha(m.n).includes(m.g[0]);
      M.q='zzzzq';const vazio=achados(M).includes('class="vazio"');M.q=cats[0][1];const tela=achados(M).includes('data-cat="'+cats[0][0]+'"');M.q='';
      return {n:cats.length,nome:nome.length,grupo:grupo.length,ponto,m:m?.n,vazio,tela,igual:antes===[...M.ligados].join()}})()`);
    diz('a pesquisa do mapa acha as categorias', r.n > 0 && !r.nome && !r.grupo && r.ponto && r.vazio && r.tela && r.igual, `${r.n} categorias, ponto "${r.m}"`);
    p.js(`ir(${JSON.stringify(outro)})`);
  }
  if (id === 'eldenring') {
    // O overlay lê as marcas do jogo na memória e as feitas à mão no arquivo do overlay: a página só entrega os pontos.
    diz('os pontos chegam ao overlay', await espera(() => p.pedidos.some(q => q.c === 'nomapa' && q.jogo === id && q.dados.marcas?.length)), `${p.pedidos.findLast(q => q.c === 'nomapa')?.dados.marcas?.length} pontos`);
    continue;
  }
  const M = `mundos[${JSON.stringify(id)}]`, tela = p.js('P===PERFIS[v.id]');
  if (!p.passos(id)) { p.js(`ir(${JSON.stringify(id)})`); p.progresso(id, P); p.js(`ir(${JSON.stringify(outro)})`); }
  const n = conta(p.passos(id));
  // Um ponto que falta e só depende de uma marca, que nenhum outro usa.
  const [mao, bit] = p.js(`(()=>{const M=${M},usos={};for(const m of M.W.marcas)for(const f of new Set([...m.f,...(m.i??[]).map(i=>i[2])]))usos[f]=(usos[f]??0)+1;const m=M.W.marcas.find(m=>m.p&&!m.so&&!m.ap&&!m.i&&m.f.length===1&&m.f[0]>0&&usos[m.f[0]]===1&&!feita(M,m));return [''+chaveMao(M,m.f[0]),M.ordem.get(m.f[0])]})()`);
  diz('o que o save já marca aparece como feito', n > 0, `${n} de ${Object.values(p.passos(id).marcas).flat().length} pontos`);
  // O item marcado no mapa é de um personagem: o overlay precisa saber de quem é este progresso.
  if (id === 'cyberpunk2077') { const c = app0.jogos.find(j => j.id === id).personagem.chave; diz('diz de quem é o progresso', !!c && p.passos(id).quem === c); }
  p.progresso(id, { ...P, manual: [...P.manual, mao] }); diz('marcado à mão no programa', conta(p.passos(id)) === n + 1);
  p.progresso(id, P); diz('desmarcado', conta(p.passos(id)) === n);
  p.progresso(id, { ...P, flags: P.flags.slice(0, bit) + '1' + P.flags.slice(bit + 1) }); diz('o jogo salvou com mais um feito', conta(p.passos(id)) === n + 1);
  p.progresso(id, P);
  // Um passo marcado à mão não mexe no mapa: a entrega precisa acontecer mesmo assim.
  const alvo = Object.keys(p.passos(id).passos)[0];
  if (alvo) {
    const com = structuredClone(app); for (const f of com.jogos.find(j => j.id === id).fases) for (const x of f.passos) if (x.id === alvo) x.feito = true;
    p.receber(com); const saiu = !(alvo in p.passos(id).passos); p.receber(app); diz('passo marcado e desmarcado', saiu && alvo in p.passos(id).passos, alvo);
  } else console.log(`--    ${id}: nenhum passo em aberto com lugar no mapa`);
  diz('a página continua no outro jogo', tela && p.js(`v.id===${JSON.stringify(outro)}&&P===PERFIS[v.id]`));
}
console.log(falhas ? `${falhas} falhas` : 'tudo certo'); process.exit(falhas ? 1 : 0);
