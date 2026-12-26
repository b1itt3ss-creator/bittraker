// Regiões com andares e diário também servem aos outros jogos com `adapta`.
// Baldur's Gate 3 no mapa e na lista de itens: o que muda em relação ao perfil padrão de mundo.js.
// O mapa do jogo vem em 124 regiões separadas, várias com andares. 10 pixels = 1 metro.
PERFIS.baldursgate3={escala:10,noMapa:true,missoes:true,viagem:'viagem',nomeViagem:'⟦Ponto de viagem⟧',faltaViagem:'⟦ainda não encontrado⟧',papel:'#0b0c11',itensDe:5,CAM:[],LOCAIS:{},
 TXT:{pego:'⟦Já pego⟧',outro:'⟦Falta aqui, mas o grupo já tem um⟧',ja:'⟦Já pego nesta campanha⟧',sem:'⟦Os arquivos do jogo não ligam este item a um lugar.⟧',total:'⟦nesta região⟧'},
 GRUPOS:[
  ['⟦Viagem⟧','#e8c35a',[['viagem','⟦Pontos de viagem⟧','⟦Ponto de viagem⟧',0,'M12 3l7 7-7 11-7-11zM5 10h14M12 3v18']]],
  ['⟦Missões⟧','#f2a65a',[['missao','⟦Missões⟧','⟦Missão⟧',0,'M12 4v10M12 19.500v.01M12 4l-1 10h2z']]],
  ['⟦Combate⟧','#ff7d5c',[['chefe','⟦Chefes⟧','⟦Chefe⟧',0,'M5 10a7 7 0 0 1 14 0v4l-2 2v4H7v-4l-2-2zM9 11v2M15 11v2M12 16v4'],['armadilha','⟦Armadilhas⟧','⟦Armadilha⟧',1,'M3 18h18M5 18l2.500-8 2.500 8M10 18l2.500-8 2.500 8M15 18l2-8 2 8']]],
  ['⟦Pessoas⟧','#7fd6a2',[['companheiro','⟦Companheiros⟧','⟦Companheiro⟧',0,'M12 20C6 16 3 12.500 3 9a4.500 4.500 0 0 1 9-1 4.500 4.500 0 0 1 9 1c0 3.500-3 7-9 11z'],['loja','⟦Lojas⟧','⟦Loja⟧',0,'M5 8h14l-1 13H6zM9 8V6a3 3 0 0 1 6 0v2'],['npc','⟦Personagens⟧','⟦Personagem⟧',1,'M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21a8 8 0 0 1 16 0']]],
  ['⟦Recipientes⟧','#cdb692',[['bau','⟦Baús⟧','⟦Baú⟧',0,'M4 10a4 4 0 0 1 4-4h8a4 4 0 0 1 4 4v9H4zM4 12h16M12 11v4'],['trancado','⟦Trancados⟧','⟦Trancado⟧',1,'M6 11h12v9H6zM8.500 11V8a3.500 3.500 0 0 1 7 0v3'],['enterrado','⟦Enterrados⟧','⟦Enterrado⟧',0,'M12 3v11M9 3h6M8 14h8v3a4 4 0 0 1-8 0z'],['recipiente','⟦Outros recipientes⟧','⟦Recipiente⟧',1,'M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8']]],
  ['⟦Equipamento⟧','#c79bff',[['lendario','⟦Lendários⟧'],['muito_raro','⟦Muito raros⟧'],['raro','⟦Raros⟧'],['incomum','⟦Incomuns⟧']]],
  ['⟦Melhorias e chaves⟧','#f0ead8',[['especial','⟦Itens especiais⟧'],['moeda_alma','⟦Moedas de alma⟧'],['ferro','⟦Ferro infernal⟧'],['larva','⟦Parasitas⟧'],['chave','⟦Chaves⟧']]],
  ['⟦Leitura e visual⟧','#8fc7ff',[['livro','⟦Livros e cartas⟧','',1],['traje','⟦Trajes⟧'],['tinta','⟦Tintas⟧']]],
  ['⟦Consumo⟧','#a9aebb',[['pergaminho','⟦Pergaminhos⟧','',1],['pocao','⟦Poções⟧','',1],['flecha','⟦Flechas⟧','',1],['granada','⟦Arremessáveis⟧','',1],['ingrediente','⟦Ingredientes⟧','',1],['comum','⟦Outros⟧','',1]]]],
 COMO:{bau:q=>q?`⟦Dentro de: ${q}⟧`:'⟦Dentro de um recipiente⟧',chao:()=>'⟦Solto no cenário⟧',corpo:q=>q?`⟦No corpo de ${q}⟧`:'⟦Num corpo⟧',inimigo:q=>q?`⟦Com ${q}⟧`:'⟦Com um personagem⟧'},
 SOBRE:{viagem:(m,f)=>f?'⟦Já liberado.⟧':'⟦Ainda não encontrado.⟧',chefe:(m,f)=>f?'⟦Já vencido.⟧':'⟦Ainda não vencido.⟧',missao:(m,f)=>f?'⟦Missão encerrada.⟧':'⟦Missão em aberto.⟧',armadilha:(m,f)=>f?'⟦Já desarmada ou destruída.⟧':'⟦Desarme, contorne ou destrua de longe.⟧',companheiro:(m,f)=>f?'⟦Já entrou para o grupo.⟧':'⟦Dá para chamar para o grupo.⟧',bau:(m,f)=>f?'⟦Já aberto.⟧':'⟦Ainda fechado.⟧',enterrado:(m,f)=>f?'⟦Já desenterrado.⟧':'⟦Precisa de uma pá.⟧',recipiente:(m,f)=>f?'⟦Já aberto.⟧':'⟦Ainda fechado.⟧'},
 sinal:(W,s)=>W.chaves.indexOf(s)+1,
 adapta(M){const W=M.W;this.CAM=W.camadas.map((c,i)=>[''+i,c.n,[0,0,Math.ceil(c.w/256)-1,Math.ceil(c.h/256)-1]]);
  for(const k in W.itens){const i=W.itens[k];i.ids=[k,i.m].filter(Boolean);i.o=-(i.r??0)*1e4;i.s=0;i.r='';i.pm=[]}
  for(const o in W.objetos)W.itens[W.objetos[o]]?.ids.push(o);
  Object.values(W.itens).sort((a,b)=>a.n.localeCompare(b.n,'pt')).forEach((i,k)=>i.o+=k);
  W.missoes.forEach((q,k)=>{q.k=k;q.p=[];q.subs=[];for(const [i,c] of q.premios)W.itens[i]?.pm.push([k,c])});for(const q of W.missoes)if(q.pai)W.missoes.find(x=>x.id===q.pai)?.subs.push(q.k);
  W.marcas.forEach((m,k)=>{m.t=m.g[0]??'';m.r=m.l;m.l=m.p?W.camadas[m.p[2]].n:'';if(!m.p){m.l=m.r;m.r=''}if(m.r===m.l)m.r='';
   if(m.i){for(const i of m.i)i[2]??=m.f[0];if(!m.f.length)m.f=[...new Set(m.i.map(i=>i[2]).filter(Boolean))];if(m.como==='bau')m.q=m.n}else if(m.t==='bau'||m.t==='chefe'||m.t==='enterrado'||m.t==='recipiente')delete m.como;
   m.g=[...new Set([...m.g,...(m.i??[]).map(i=>W.itens[i[0]].g)])];
   m.d=[m.d?.replace(/\n/g,' '),m.nota,m.g.includes('trancado')?(W.fechos[m.key]?`⟦Trancado. Abre com:⟧ ${W.fechos[m.key].filter(Boolean).join('⟦, que fica em ⟧')}.`:'⟦Trancado: arrombe ou quebre.⟧'):'',m.g.includes('armadilha')&&m.t!=='armadilha'?'⟦Tem armadilha.⟧':''].filter(Boolean).join(' ');if(m.mi!==undefined)W.missoes[m.mi].p.push(k)})},
 /// Nome de cada lugar no meio dos pontos dele, só nas regiões grandes.
 rotulos(M){const h=new Map;for(const m of M.W.marcas)if(m.p&&m.r){const k=m.p[2]+'|'+m.r,a=h.get(k)??[m.r,0,0,m.p[2],0];a[1]+=m.p[0];a[2]+=m.p[1];a[4]++;h.set(k,a)}return [...h.values()].filter(a=>a[4]>5).map(a=>[a[0],a[1]/a[4],a[2]/a[4],a[3],a[4]])},
 /// Região em que uma posição do mundo cai: a menor que a contém.
 onde(M,nivel,p){let r=null,d=1e12;M.W.camadas.forEach((c,i)=>{const x=(p[0]-c.x)*10,y=(c.z-p[2])*10;if(c.nivel!==nivel||x<0||y<0||x>c.w||y>c.h)return;
   // Regiões se sobrepõem na vertical: conta também a altura dos pontos em volta.
   let e=1e9;for(const m of M.W.marcas)if(m.p?.[2]===i&&m.p[3]!=null){const q=Math.hypot(m.p[0]-x,m.p[1]-y)/10+Math.abs(m.p[3]-p[1])*3;if(q<e)e=q}if(e<d){d=e;r={x,y,c:i}}});return r},
 /// Entrega ao overlay o lugar de cada passo, as categorias e todos os pontos: ele marca no mapa do próprio jogo.
 passos(M){if(v?.id!==M.id||!M.W)return;const W=M.W,out={},marcas={},mundo=m=>{const c=W.camadas[m.p[2]];return [+(c.x+m.p[0]/10).toFixed(1),m.p[3]??0,+(c.z-m.p[1]/10).toFixed(1)]};
  for(const p of passosTodos()){if(p.feito||p.perdido)continue;const m=marcaDe(p);if(!m)continue;const c=m.p[2],d=q=>Math.hypot(q.p[0]-m.p[0],q.p[1]-m.p[1]),vi=W.marcas.filter(q=>q.w&&q.p?.[2]===c&&q!==m).sort((a,b)=>d(a)-d(b)),w=vi.find(q=>feita(M,q))??vi[0];
   out[p.id]={nv:W.camadas[c].nivel,p:mundo(m),n:[m.l,m.r].filter(Boolean).join(', '),v:w?`${w.n}, ⟦a ${mil(Math.round(d(w)/10))} m do objetivo⟧${feita(M,w)?'':'⟦ (ainda não liberado)⟧'}`:null}}
  const {n,L,grupos,cats}=paraJogo(),curto=t=>t.length>220?t.slice(0,220).replace(/\s\S*$/,'')+'…':t;
  for(const m of W.marcas){if(!m.p)continue;const f=feita(M,m),i=(m.i??[]).map(i=>W.itens[i[0]].n+(i[1]>1?` ×${i[1]}`:'')),nome=m.n||i[0]||CAT[m.g[0]].um||CAT[m.g[0]].n;
   (marcas[W.camadas[m.p[2]].nivel]??=[]).push([...mundo(m),m.g.map(g=>n.get(g)).filter(g=>g!==undefined),f?1:0,nome,[curto(m.d??''),textoPonto(m,f),i.length>1||i[0]&&i[0]!==nome?'⟦Tem: ⟧'+i.slice(0,5).join(', ')+(i.length>5?`⟦ e mais ${i.length-5}⟧`:'')+'.':'',m.r].filter(Boolean).join('\n')])}
  const j={lados:W.lados??{},passos:out,cats,grupos,linhas:L,marcas},s=JSON.stringify(j);if(s!==M.passosJa){M.passosJa=s;pede('passos',{jogo:M.id,dados:j})}}};

// ---- regiões e andares
const andarNome=a=>a===0?'⟦Térreo⟧':a>0?`⟦${a}º andar⟧`:`⟦Subsolo⟧${a<-1?' '+-a:''}`,andarCurto=a=>a===0?'⟦Térreo⟧':a>0?'+'+a:'−'+-a;
function regioesBg3(M){const W=M.W,n=M.porCamada??=W.camadas.map((_,i)=>W.marcas.filter(m=>m.p?.[2]===i).length),as=Object.keys(M.andares?.[M.camada]??{}).map(Number).sort((a,b)=>a-b);
 return `<select id="qual-camada" aria-label="⟦Região do mapa⟧">${[...new Set(W.camadas.map(c=>c.ato))].map(a=>`<optgroup label="${esc(a)}">${W.camadas.map((c,i)=>[c,i]).filter(x=>x[0].ato===a).sort((a,b)=>(a[0].o??99)-(b[0].o??99)||n[b[1]]-n[a[1]]).map(([c,i])=>`<option value="${i}" ${i===M.camada?'selected':''}>${esc(c.n)}</option>`).join('')}</optgroup>`).join('')}</select>${as.length>1?[null,...as].map(a=>`<button data-andar="${a??''}" aria-pressed="${(M.andar??null)===a}" aria-selected="${(M.andar??null)===a}" ${a?`aria-label="${andarNome(a)}" title="${andarNome(a)}"`:''}>${a===null?'⟦Todos⟧':andarCurto(a)}</button>`).join(''):''}`}
/// Azulejos do andar escolhido, por cima do térreo. Só existem onde há construção.
function temAndar(M,z,x,y,n=M.andar){const l=M.andares?.[M.camada]?.[n];if(!l)return false;const c=(M.cacheAndar??={}),k=`${M.camada}|${n}|${z}`;return (c[k]??=new Set(l.map(([a,b])=>(a>>z)+'_'+(b>>z)))).has(x+'_'+y)}

// ---- missões
const missaoFeita=(M,q)=>flag(M,q.f)||!!P.cumprida?.(q),missoesVisiveis=M=>P.inteiro?M.W.missoes:M.W.missoes.toSorted((a,b)=>(b.cid==='MainQuest')-(a.cid==='MainQuest')||(b.cid==='Companions')-(a.cid==='Companions')).filter(q=>!/^HIDDEN|\|/.test(q.id+q.n)&&(!/^ORI_Avatar_/.test(q.id)||missaoFeita(M,q)));
const linhaMissao=(M,q)=>`<li class="linha ${missaoFeita(M,q)?'feito':''}">${ok()}${q.img!==undefined?`<img class="fig" alt="" loading="lazy" src="/${M.id}/icones/item/${q.img}.png">`:''}<button class="nome" data-missao="${q.k}"><b>${esc(q.n)}</b>${q.s?`<small>${esc(q.s)}</small>`:q.premios.length?`<small>${q.premios.length} ${q.premios.length>1?'⟦recompensas⟧':'⟦recompensa⟧'}</small>`:''}</button></li>`;
function verMissao(k){const M=mundos[v?.id],W=M?.W,q=W?.missoes[k],d=$('#item');if(!q)return;M.missaoAberta=k;M.itemAberto=null;const topo=d.open?d.scrollTop:0,ps=q.p.map(k=>W.marcas[k]).filter(m=>m.p),pai=q.pai&&W.missoes.find(x=>x.id===q.pai),f=missaoFeita(M,q);
 d.innerHTML=`<header><div><h2>${esc(q.n)}</h2><p>${esc(q.c)}</p></div><button data-fecha-item aria-label="⟦Fechar⟧">${ic('M6 6l12 12M18 6 6 18')}</button></header>
  <p class="selo ${f?'sim':''}">${f?P.TXT.fechada??'⟦Encerrada nesta campanha⟧':P.TXT.aberta??'⟦Ainda não encerrada⟧'}</p>
  ${P.extraMissao?.(M,q)??''}${pai?`<p>⟦Parte de⟧ <button class="ir" data-missao="${pai.k}">${esc(pai.n)}</button></p>`:''}
  ${q.subs.length?`<h3>⟦Partes⟧</h3><ul>${q.subs.map(s=>linhaMissao(M,W.missoes[s])).join('')}</ul>`:''}
  ${ps.length?`<h3>⟦Onde⟧</h3><ul>${ps.map(m=>`<li class="linha"><span class="nome"><b>${esc([m.l,m.r].filter(Boolean).join(', '))}</b><small>${esc(m.i||!P.inteiro?m.d??'':m.n)}</small></span><button class="ir" data-foca="${m.k}">⟦Ver no mapa⟧</button></li>`).join('')}</ul>`:''}
  ${q.premios.length?`<h3>⟦Recompensas⟧</h3><ul>${q.premios.map(([i,c])=>{const x=W.itens[i];return `<li><button class="res ${pego(M,x)?'pego':''}" data-item="${esc(i)}"><img alt="" src="/${M.id}/icones/item/${x.i}.png"><span><b>${esc(x.n)}</b><small>${pego(M,x)?'⟦Você já tem⟧':c?'⟦Garantida⟧':'⟦Depende da escolha ou do sorteio⟧'}</small></span></button></li>`}).join('')}</ul>`:''}
  ${q.passos.length?`<details class="historia"><summary>⟦Diário completo (conta a história)⟧</summary>${q.passos.map(p=>`<p>${esc(p[1])}</p>`).join('')}</details>`:''}`;
 if(!d.open)d.showModal();d.scrollTop=topo}
document.addEventListener('click',e=>{const b=e.target.closest('button'),M=mundos[v?.id];if(!b||!M?.W)return;const d=b.dataset;if(d.missao)verMissao(+d.missao);else if(d.andar!==undefined){M.andar=d.andar===''?null:+d.andar;M.vis=null;painel();suja()}});
document.addEventListener('change',e=>{if(e.target.id!=='qual-camada')return;const M=mundos[v?.id];trocaCamada(M,+e.target.value)});
