// O visual da página inicial: as estantes, as fichas, a busca em tudo e a escolha de modo e layout. O estilo está em visual.css.
const ESTANTES=[['rota','⟦Rota⟧'],['colecoes','⟦Coleções⟧'],['conquistas','⟦Conquistas⟧'],['historico','⟦Histórico⟧']];
const DES={visual:'M4 5h16v6H4zM4 15h7v4H4zM15 15h5v4h-5z',geral:'M4 11l8-7 8 7v9h-5v-6H9v6H4z',mapa:'M9 4 3 6.5v13.5l6-2.5 6 2.5 6-2.5V4l-6 2.5zM9 4v13.5M15 6.5V20',itens:'M4 8l8-4 8 4v8l-8 4-8-4zM4 8l8 4 8-4M12 12v8',missoes:'M6 4h12v16H6zM9 8h6M9 12h6M9 16h4',rota:'M6 19a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM18 9a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM8 17h7a3 3 0 0 0 0-6H9a3 3 0 0 1 0-6h7',colecoes:'M12 3l2.6 5.6 6 .8-4.4 4.2 1.1 6L12 16.7l-5.3 2.9 1.1-6L3.4 9.4l6-.8z',conquistas:'M7 4h10v5a5 5 0 0 1-10 0zM7 6H4v1a3 3 0 0 0 3 3M17 6h3v1a3 3 0 0 1-3 3M12 14v3M8 20h8M9.500 17h5',historico:'M12 7v5l3.500 2M4 12a8 8 0 1 0 2.500-5.800L4 8.500M4 4v4.500h4.500'};
const X='M6 6l12 12M18 6 6 18',VOLTA='M15 6l-6 6 6 6',FRENTE='M9 6l6 6-6 6',LUPA='M11 5a6 6 0 1 0 0 12 6 6 0 0 0 0-12zM15.500 15.500 20 20';

// ---- peças
const passosTodos=()=>(v?.fases??[]).flatMap(f=>f.passos),itensTodos=()=>(v?.lendarios??[]).flatMap(g=>g.itens);
const acha=k=>{const t=k[0],id=k.slice(2);return t==='p'?passosTodos().find(p=>''+p.id===id):t==='i'?itensTodos().find(i=>i.chave===id):v?.conquistas?.find(c=>c.id===id)};
/// Ponto do mapa ligado a um passo ou item: o primeiro que ainda falta.
function marcaDe(p){const a=alvoMapa(p),M=mundos[v?.id];if(!a)return null;const l=(a[0]==='m'?[M.W.marcas[a.slice(1)]]:M.W.itens[a.slice(1)].m.map(k=>M.W.marcas[k])).filter(m=>m.p);return l.find(m=>!feita(M,m))??l[0]??null}
/// Desenho do que se vai buscar: o item, ou o símbolo do lugar.
function figura(p){const a=alvoMapa(p),M=mundos[v?.id];if(!a)return '';return a[0]==='i'?`<img class="fig" alt="" loading="lazy" src="/${M.id}/icones/item/${M.W.itens[a.slice(1)].i}.png">`:M.W.marcas[a.slice(1)].i?`<img class="fig" alt="" loading="lazy" src="${icone(M,M.W.marcas[a.slice(1)])}">`:`<img class="fig pin" alt="" loading="lazy" src="${icone(M,M.W.marcas[a.slice(1)])}">`}
/// Pedaço do mapa do jogo em volta do ponto, montado com os mesmos azulejos da tela Mapa.
function chao(p,z=1,W=230,H=170){const m=marcaDe(p);if(!m)return '';const t=2**z,x=m.p[0]/t,y=m.p[1]/t,[base,,b]=CAM[m.p[2]],pasta=P.inteiro&&m.p[4]?base+'a'+m.p[4]:base,lim=i=>Math.floor(b[i]/t);let h='';
 for(let a=Math.max(lim(0),Math.floor((x-W)/256));a<=Math.min(lim(2),Math.floor((x+W)/256));a++)for(let c=Math.max(lim(1),Math.floor((y-H)/256));c<=Math.min(lim(3),Math.floor((y+H)/256));c++)h+=`<img alt="" loading="lazy" src="/${v.id}/mapa/${pasta}/${z}/${a}_${c}.jpg" style="left:calc(50% + ${Math.round(a*256-x)}px);top:calc(50% + ${Math.round(c*256-y)}px)">`;
 return `<span class="chao" aria-hidden="true">${h}<i></i></span>`}
const mapinha=p=>{const c=chao(p,0,430,170);return c?`<button class="mapinha" data-vai="${alvoMapa(p)}" aria-label="⟦Abrir este lugar no mapa⟧">${c}<span>${ic(DES.mapa)}⟦Abrir no mapa⟧</span></button>`:''};
/// Fase sem nada pela frente vai para o fim da estante.
const acabou=f=>f.passos.every(p=>p.feito||p.perdido);
const proximo=()=>passosTodos().find(p=>!p.feito&&!p.perdido);
/// Situação de uma conquista na campanha, quando o save conta o que a Steam não sabe.
const campanhaConq=c=>c.done?'':c.camp?'⟦Cumprida na campanha⟧':c.perdida?'⟦Perdida nesta campanha⟧':'';
const explicaConq=c=>c.done?'':c.camp?'⟦O save diz que você já cumpriu esta, mas a Steam não registrou. Isso costuma acontecer com mods ativos.⟧':c.perdida?'⟦A história já passou do ponto em que dava para fazer. Vai precisar de um save anterior ou de outra campanha.⟧':'';
/// Tudo sobre um passo, um item de coleção ou uma conquista.
function detalhe(k,fecha){const o=acha(k);if(!o)return '';const x=fecha?`<button class="x" data-relata="${esc(k)}" aria-label="⟦Reportar um problema aqui⟧" title="⟦Reportar um problema aqui⟧">${ic(BANDEIRA)}</button><button class="x" data-fecha-ficha aria-label="⟦Fechar⟧">${ic(X)}</button>`:'',topo=(f,n,s)=>`<header class="topo-ficha">${f}<div><p>${s}</p><h2>${esc(n)}</h2></div>${x}</header>`;
 if(k[0]==='p')return `${topo(figura(o),o.nome,esc(o.da))}<p class="onde">${esc(o.local)}${o.feito?'':leva(o)}</p>${situacao(o)}${mapinha(o)}<div class="como">${como(o)}</div>${aten(o)}<div class="pe">${o.auto?`<span>${o.feito?'⟦Feito, detectado no save⟧':'⟦Marca sozinho pelo save⟧'}</span>`:`<button class="bt ${o.feito?'':'forte'}" data-marcar="${esc(o.chave)}" data-v="${o.feito?'':1}">${o.feito?'⟦Desmarcar⟧':'⟦Já fiz⟧'}</button>${v.automatico?`<span>${esc(o.rotuloAuto??'⟦Marca sozinho pelo save⟧')}</span>`:''}`}${o.fonte?`<a href="${esc(o.fonte)}">⟦Abrir na wiki⟧</a>`:''}</div>`;
 if(k[0]==='i'){const a=alvoMapa(o);return `${topo(figura(o),o.nome,o.feito?'⟦Você já tem⟧':'⟦Ainda falta⟧')}<p class="onde">${esc(o.onde)}</p>${mapinha(o)}<div class="pe">${!o.feito&&o.passo?`<button class="bt forte" data-ir="${o.passo}">⟦Como pegar⟧</button>`:''}${a?.[0]==='i'?`<button class="bt" data-item="${a.slice(1)}">⟦Tudo sobre o item⟧</button>`:''}</div>`}
 const ir=o.passo??(o.prog?'@':null);return `${topo(`<span class="foto ${o.done?'':'falta'}">${fotoConq(o)}</span>`,o.pt,o.done?(o.when?dia(o.when):'⟦Feita⟧'):'⟦Ainda falta⟧')}<p class="onde">${esc(o.dica||'⟦A Steam não mostra a descrição desta.⟧')}</p>${explicaConq(o)?`<div class="aten">${ic(o.camp?VISTO:ALERTA)}<span>${explicaConq(o)}</span></div>`:''}${o.prog?`<p class="num">${o.prog[0]}⟦ de ⟧${o.prog[1]}</p>${barra(o.prog[0],o.prog[1])}`:''}${!o.done&&ir?`<div class="pe"><button class="bt forte" data-ir="${ir}">⟦Como conseguir⟧</button></div>`:''}`}
function abreFicha(k){const d=$('#passo');if(!acha(k))return d.close();d.dataset.k=k;const h=detalhe(k,1);troca(d,h);if(!d.open)d.showModal()}
/// Só mexe na página quando algo mudou, e devolve a rolagem de cada fileira.
function troca(e,h){if(!e||h==null||e._h===h)return;const r=[...e.querySelectorAll('[data-rolagem]')].map(x=>[x.dataset.rolagem,x.scrollLeft,x.scrollTop]);e.innerHTML=h;e._h=h;for(const [k,l,t] of r){const x=e.querySelector(`[data-rolagem="${k}"]`);if(x){x.scrollLeft=l;x.scrollTop=t}}}
const quieto=()=>document.hidden||matchMedia('(prefers-reduced-motion:reduce)').matches;
let animando=null;
function anima(f,classe){if(!document.startViewTransition||quieto())return Promise.resolve(f());if(classe)document.documentElement.classList.add(classe);const t=animando=document.startViewTransition(f);t.finished.finally(()=>{if(animando!==t)return;animando=null;if(classe)document.documentElement.classList.remove(classe)});return t.updateCallbackDone}

// ---- a página inicial
const agora=p=>p?`<button class="agora" data-ficha="p:${p.id}">${figura(p)}<span><small>⟦Próximo passo⟧</small><b>${esc(p.nome)}</b><small>${esc(p.local)}</small></span>${ic(FRENTE)}</button>`:'';
const historico=()=>`<section class="cartao"><ul>${v.historico.map(h=>`<li class="linha feito">${ok()}<span class="nome">${esc(h.nome)}</span><span class="tipo">${new Date(h.quando).toLocaleString('⟦pt-BR⟧',{dateStyle:'short',timeStyle:'short'})}</span></li>`).join('')}</ul></section>`;
const grade=()=>filtradas().map(c=>`<button class="trofeu ${c.done?'feita':''}" data-ficha="c:${esc(c.id)}"><span class="foto">${fotoConq(c)}</span><span><b>${esc(c.pt)}</b><small>${c.done?(c.when?dia(c.when):'⟦Feita⟧'):campanhaConq(c)?campanhaConq(c):c.prog?`${c.prog[0]}⟦ de ⟧${c.prog[1]}`:esc(c.dica)}</small></span></button>`).join('')||'<p class="vazio">⟦Nenhuma conquista aqui.⟧</p>';
function estantes(){const est=(id,t,extra,c)=>`<section class="estante" id="e-${id}"><header><h3>${t}</h3>${extra}<span class="espaco"></span><button class="seta" data-rola="-1" aria-label="⟦Voltar em ${t}⟧">${ic(VOLTA)}</button><button class="seta" data-rola="1" aria-label="⟦Avançar em ${t}⟧">${ic(FRENTE)}</button></header>${c}</section>`,
  poe=l=>[...l].sort((a,b)=>(a.feito?1:a.perdido?2:0)-(b.feito?1:b.perdido?2:0)),fecha=(a,b)=>(a.feitos>=(a.total??a.passos.length))-(b.feitos>=(b.total??b.passos.length));
  return (v.fases?.length?est('rota','⟦Rota⟧',`<span class="num">${passosTodos().filter(p=>!p.feito&&!p.perdido).length} ⟦passos pela frente⟧</span>`,`<div class="trilho" data-rolagem="rota">${[...v.fases].sort((a,b)=>acabou(a)-acabou(b)).map(f=>`<div class="monte"><p><b>${esc(f.nome)}</b> <span class="num">${f.feitos}⟦ de ⟧${f.passos.length}</span></p><div>${poe(f.passos).map(p=>`<button class="carta ${p.feito?'feito':p.perdido?'perdido':''}" data-ficha="p:${p.id}">${chao(p,1,150,160)}${figura(p)||`<span class="fig sem">${ic(DES.conquistas)}</span>`}<span class="txt"><small>${p.perdido?'⟦Já passou⟧':esc(p.local)}</small><b>${esc(p.nome)}</b></span>${p.feito?ok():''}</button>`).join('')}</div></div>`).join('')}</div>`):'')
  +(v.lendarios?.length?est('colecoes','⟦Coleções⟧','',`<div class="trilho" data-rolagem="colecoes">${[...v.lendarios].sort(fecha).map(g=>`<div class="monte"><p><b>${esc(g.nome)}</b> <span class="num">${g.feitos}⟦ de ⟧${g.total}</span></p><div>${poe(g.itens).map(i=>`<button class="peca ${i.feito?'feito':''}" data-ficha="i:${esc(i.chave)}">${figura(i)}<b>${esc(i.nome)}</b></button>`).join('')}</div></div>`).join('')}</div>`):'')
  +est('conquistas','⟦Conquistas⟧',filtroConq(),`<div class="trilho duas" data-rolagem="conquistas" id="grade">${grade()}</div>`)
  +(v.historico?.length?`<section class="estante" id="e-historico"><header><h3>⟦Histórico⟧</h3></header>${historico()}</section>`:'')}
/// Leva até uma estante da página inicial.
async function irEstante(id){await irSecao('geral');$('#e-'+id)?.scrollIntoView({behavior:quieto()?'auto':'smooth'})}
const secoesDoJogo=()=>[['geral','⟦Início⟧'],['mapa','⟦Mapa⟧'],['itens','⟦Itens⟧'],...(P.missoes?[['missoes',P.nomeMissoes??'⟦Missões⟧']]:[])];
const botoesNav=()=>secoesDoJogo().map(([k,t])=>`<button data-secao="${k}" aria-current="${secao==='itens'?k===(noDiario()?'missoes':'itens'):secao===k}">${ic(DES[k])}<span>${t}</span></button>`).join('');

// ---- modo e layout
const MODOS=[['escuro','⟦Escuro⟧'],['claro','⟦Claro⟧'],['auto','⟦Automático⟧']],sistema=matchMedia('(prefers-color-scheme:light)');
const mini=(l,x,y,w,h,r=4)=>`<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="${r}" style="fill:${l}"/>`,ARTE='#4a5164',PC='var(--mini)';
const LAYOUTS={
 palco:['⟦Palco⟧','⟦Arte em tela cheia e estantes⟧',mini(ARTE,0,0,160,52,0)+mini('var(--cor)',112,9,20,20,10)+mini('#fff',12,16,48,8,2)+mini('#fff',12,30,24,8,4)+[12,46,80,114].map(x=>mini(PC,x,59,30,23)).join('')],
 moldura:['⟦Moldura⟧','⟦Arte num quadro, cor dela ao fundo⟧',mini('var(--cor)',0,0,160,90,0).replace('style="','opacity=".3" style="')+mini(ARTE,10,8,140,40,8)+mini('var(--cor)',116,17,18,18,9)+mini('#fff',20,18,40,7,2)+mini('#fff',20,31,22,7,3)+mini(PC,10,54,140,28,8)+[18,46,74,102].map(x=>mini('var(--s3)',x,59,22,18)).join('')],
 mural:['⟦Mural⟧','⟦Tudo à vista, sem correr para o lado⟧',mini(ARTE,0,0,160,28,0)+mini('#fff',12,9,40,8,2)+[34,52,70].map(y=>[12,40,68,96,124].map(x=>mini(PC,x,y,24,14)).join('')).join('')],
 lateral:['⟦Lateral⟧','⟦Arte fixa de um lado, estantes do outro⟧',mini(ARTE,0,0,60,90,0)+mini('var(--cor)',22,16,20,20,10)+mini('#fff',8,52,38,8,2)+mini('#fff',8,66,24,8,4)+[8,36,64].map(y=>[68,99,130].map(x=>mini(PC,x,y,26,22)).join('')).join('')]};
let visual={};
const claroAgora=m=>m==='claro'||m==='auto'&&sistema.matches;
/// O programa guarda a escolha; `claro` já resolvido vai para o overlay e para a moldura da janela.
function usaVisual(n){visual=n;const r=document.documentElement;r.dataset.modo=(prova??claroAgora(n.modo))?'claro':'escuro';r.dataset.layout=n.layout;aplicaCores();for(const b of document.querySelectorAll('#visual [role=radio]'))b.setAttribute('aria-checked',(b.dataset.modoId??b.dataset.layoutId)===(b.dataset.modoId?n.modo:n.layout));suja?.()}
const gravaVisual=()=>{visual.claro=claroAgora(visual.modo);pede('visual',visual)};
function escolheVisual(o){if(o.modo)prova=null;const n={...visual,...o};n.claro=claroAgora(n.modo);if(n.modo===visual.modo&&n.layout===visual.layout)return;visual=n;gravaVisual();anima(()=>{usaVisual(visual);if(o.layout)$('#tela').scrollTop=0},'vira')}
sistema.addEventListener('change',()=>{if(visual.modo==='auto'){usaVisual(visual);gravaVisual()}});
function alternaVisual(){const d=$('#visual');if(!d.firstChild)d.innerHTML=`<header><h2>⟦Visual⟧</h2><div class="abas" role="radiogroup" aria-label="⟦Modo⟧">${MODOS.map(([k,t])=>`<button role="radio" data-modo-id="${k}">${t}</button>`).join('')}</div><p>⟦Claro e escuro valem também no overlay do jogo.⟧</p><button class="bt" data-abre-cores>${ic(PINCEL)}⟦Personalizar cores⟧</button><button class="x" data-fecha-visual aria-label="⟦Fechar⟧">${ic(X)}</button></header><div class="layouts" role="radiogroup" aria-label="⟦Layout⟧">${Object.entries(LAYOUTS).map(([k,[n,f,d]])=>`<button role="radio" data-layout-id="${k}"><svg viewBox="0 0 160 90" aria-hidden="true">${mini('var(--fundo)',0,0,160,90,0)}${d}</svg><b>${n}</b><small>${f}</small></button>`).join('')}</div><footer><b>⟦Idioma⟧</b><div class="abas" role="group" aria-label="⟦Idioma⟧">${[['auto','⟦Automático (do Windows)⟧'],['pt','Português'],['en','English']].map(([k,t])=>`<button data-idioma="${k}" aria-pressed="${(app.idioma??'auto')===k}">${t}</button>`).join('')}</div><p>⟦Trocar o idioma relê os nomes do jogo e leva um ou dois minutos.⟧</p></footer>`;
 usaVisual(visual);d.togglePopover();if(d.matches(':popover-open'))d.querySelector('.layouts [aria-checked=true]').focus()}

// ---- busca em tudo (Ctrl+K)
function achadosPaleta(q){const p=norm(q).split(/\s+/).filter(Boolean),bate=(...t)=>{const n=norm(t.join(' '));return p.every(x=>n.includes(x))},M=mundos[v?.id],l=[],poe=(a,i,n,s)=>l.push(`<button ${a}>${i}<span><b>${esc(n)}</b><small>${esc(s)}</small></span></button>`),x=d=>ic(d);
 if(v){for(const [a,t] of ESTANTES)if((a==='conquistas'||v[{rota:'fases',colecoes:'lendarios',historico:'historico'}[a]]?.length)&&bate(t))poe(`data-estante="${a}"`,x(DES[a]),t,'⟦Ir para⟧');if(temMundo())for(const [k,t] of secoesDoJogo().slice(1))if(bate(t))poe(`data-secao="${k}"`,x(DES[k]),t,'⟦Ir para⟧')}
 for(const [k,t] of MODOS)if(p.length&&bate('⟦modo visual tema⟧',t))poe(`data-modo-id="${k}"`,x(DES.visual),t,'⟦Modo⟧');for(const [k,[t]] of Object.entries(LAYOUTS))if(p.length&&bate('⟦layout visual tema⟧',t))poe(`data-layout-id="${k}"`,x(DES.visual),t,'⟦Layout⟧');if(p.length&&bate('⟦biblioteca jogos instalar remover⟧'))poe('data-biblioteca',x(LIVROS),'⟦Biblioteca⟧','⟦Ir para⟧');if(p.length&&bate('⟦personalizar cores visual tema paleta⟧'))poe('data-abre-cores',x(PINCEL),'⟦Personalizar cores⟧','⟦Visual⟧');for(const j of app?.jogos??[])if(j.id!==atual&&bate(j.jogo))poe(`data-jogo="${esc(j.id)}"`,`<i class="mini" style="background-image:url(${capa[j.id]??''})"></i>`,j.jogo,'⟦Jogo⟧');
 if(v){for(const o of passosTodos())if(p.length?bate(o.nome,o.local,o.da):!o.feito&&l.length<9)poe(`data-ficha="p:${o.id}"`,figura(o)||x(DES.rota),o.nome,`⟦Passo⟧, ${o.local}${o.feito?'⟦, feito⟧':''}`);
 if(p.length){for(const c of v.conquistas??[])if(bate(c.pt,c.dica))poe(`data-ficha="c:${esc(c.id)}"`,`<i class="foto">${fotoConq(c)}</i>`,c.pt,`⟦Conquista⟧${c.done?'⟦, feita⟧':''}`);if(M?.W&&l.length<40)for(const i of Object.values(M.W.itens)){if(l.length>=40)break;if(p.every(y=>i.b.includes(y)))poe(`data-item="${i.k}"`,`<img alt="" loading="lazy" src="/${M.id}/icones/item/${i.i}.png">`,i.n,GN[i.g]??'⟦Item⟧')}}}
 return l.slice(0,40).join('')||'<p class="vazio">⟦Nada com esse nome.⟧</p>'}
function abrePaleta(){const d=$('#paleta');if(d.open)return d.close();d.innerHTML=`<label>${ic(LUPA)}<input type="search" id="busca-tudo" placeholder="⟦Buscar passo, conquista, item ou visual⟧" aria-label="⟦Buscar em tudo⟧" autocomplete="off"></label><div id="achou">${achadosPaleta('')}</div>`;d.showModal();$('#busca-tudo').focus()}
document.addEventListener('input',e=>{if(e.target.id==='busca-tudo'){$('#achou').innerHTML=achadosPaleta(e.target.value);$('#achou').scrollTop=0}});

// Durante a animação a página não recebe o clique: ele encerra a animação e vai para o botão que está ali.
document.addEventListener('pointerdown',()=>animando?.skipTransition(),true);
document.addEventListener('click',e=>{if(e.isTrusted&&e.target===document.documentElement){const b=document.elementFromPoint(e.clientX,e.clientY)?.closest('button');if(b)return b.click()}
 if($('#visual').matches(':popover-open')&&!e.target.closest('#visual,#abre-visual,dialog'))$('#visual').hidePopover();
 if(e.target.id==='passo'||e.target.id==='paleta')return e.target.close();const b=e.target.closest('button');if(!b)return;const d=b.dataset;
 if(b.closest('#paleta'))$('#paleta').close();if(b.closest('#passo')&&(d.vai||d.ir||d.item||'fechaFicha' in d))$('#passo').close();
 if(b.id==='abre-visual')alternaVisual();else if(d.idioma){if(app.rodando)$('#visual footer p').textContent='⟦Feche o jogo para trocar o idioma.⟧';else if(d.idioma!==app.idioma)pede('idioma',{idioma:d.idioma})}else if('fechaVisual' in d)$('#visual').hidePopover();else if(d.modoId)escolheVisual({modo:d.modoId});else if(d.layoutId)escolheVisual({layout:d.layoutId});
 else if(d.estante)irEstante(d.estante);else if(d.ficha)abreFicha(d.ficha);
 else if(d.rola){const t=b.closest('.estante').querySelector('.trilho');t.scrollBy({left:d.rola*t.clientWidth*.85,behavior:quieto()?'auto':'smooth'})}});
document.addEventListener('keydown',e=>{const k=e.key.toLowerCase(),t=e.target;
 if(e.ctrlKey&&k==='k'){e.preventDefault();return abrePaleta()}if(e.ctrlKey&&k==='t'){e.preventDefault();return alternaVisual()}if(e.ctrlKey&&k==='b'){e.preventDefault();return abreBiblioteca()}if(e.ctrlKey||e.altKey||e.metaKey)return;
 const anda={arrowdown:1,arrowright:1,arrowup:-1,arrowleft:-1}[k];
 if(k==='escape'&&$('#visual').matches(':popover-open')&&!document.querySelector('dialog[open]'))return $('#visual').hidePopover();
 const grupo=t.closest?.('#visual [role=radiogroup]');if(grupo&&anda){e.preventDefault();const l=[...grupo.children],i=l.indexOf(document.activeElement);l[(i+anda+l.length)%l.length].focus();return}
 if($('#paleta').open){const l=[...document.querySelectorAll('#achou button')],i=l.indexOf(document.activeElement);if(k==='arrowdown'||k==='arrowup'){e.preventDefault();const n=i+(k==='arrowdown'?1:-1);n<0?$('#busca-tudo').focus():l[Math.min(n,l.length-1)]?.focus()}else if(k==='enter'&&t.id==='busca-tudo'){e.preventDefault();l[0]?.click()}return}});
