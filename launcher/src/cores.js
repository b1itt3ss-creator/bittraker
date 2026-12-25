// Personalizar cores: um painel ao lado da página, que muda tudo na hora. Cada modo (escuro e claro) guarda as suas.
// Só o que a pessoa mexeu é guardado; o resto segue o visual.css. As chaves são as mesmas de CORES em main.rs.
const CAMPOS=[['⟦Página⟧',[['destaque','⟦Destaque⟧','⟦Barras, chaves e avisos⟧'],['fundo','⟦Fundo⟧','⟦Atrás de tudo⟧'],['cartao','⟦Cartões⟧','⟦Itens e coleções⟧'],['botao','⟦Botão principal⟧','⟦Jogar e a aba aberta⟧']]],
 ['⟦Vidro⟧',[['vidro','⟦Cor do vidro⟧','⟦Barra, painéis e botões⟧'],['opacidade','⟦Opacidade⟧','',100,'%'],['desfoque','⟦Desfoque⟧','',60,' px']]],['⟦Textos⟧',[['texto','⟦Texto⟧','⟦Títulos e nomes⟧'],['suave','⟦Texto secundário⟧','⟦Lugares, contagens e dicas⟧']]]];
const PADRAO={escuro:{fundo:'#070708',cartao:'#141415',botao:'#ffffff',vidro:'#000000',opacidade:62,desfoque:26,texto:'#f3f4f7',suave:'#b6bac6'},claro:{fundo:'#f4f6fa',cartao:'#ffffff',botao:'#16171b',vidro:'#ffffff',opacidade:82,desfoque:26,texto:'#16171b',suave:'#555963'}};
const PRONTAS={escuro:[['⟦Preto⟧',{}],['⟦Grafite⟧',{fundo:'#0c0d11',vidro:'#1b1d25',opacidade:78,cartao:'#20232c'}],
  ['⟦Meia-noite⟧',{destaque:'#7db2ff',fundo:'#060b18',vidro:'#0a1530',opacidade:66,cartao:'#101d3d',texto:'#eef3ff',suave:'#a9b8d8'}],['⟦Vinho⟧',{destaque:'#ff8fa3',fundo:'#12060a',vidro:'#240a12',opacidade:66,cartao:'#2c0f19',texto:'#fff1f3',suave:'#d3b3bb'}],
  ['⟦Floresta⟧',{destaque:'#8fd6a0',fundo:'#06100a',vidro:'#0b1f14',opacidade:66,cartao:'#12291b',texto:'#effaf2',suave:'#aac4b2'}],['⟦Ametista⟧',{destaque:'#c3a2ff',fundo:'#0c0715',vidro:'#190d2e',opacidade:66,cartao:'#23143f',texto:'#f6f1ff',suave:'#bfb1d8'}],
  ['⟦Brasa⟧',{destaque:'#ffb066',fundo:'#100a06',vidro:'#21130a',opacidade:66,cartao:'#2b1a0f',texto:'#fff5ec',suave:'#d2bba8'}],['⟦Contraste⟧',{destaque:'#ffe14d',fundo:'#000000',vidro:'#000000',opacidade:94,desfoque:0,cartao:'#161616',texto:'#ffffff',suave:'#e2e2e2'}]],
 claro:[['⟦Padrão⟧',{}],['⟦Papel⟧',{destaque:'#b9772f',fundo:'#f6f0e4',vidro:'#fffaf0',cartao:'#fffdf8',botao:'#3a2c1c',texto:'#2a2118',suave:'#6b5d4c'}],['⟦Gelo⟧',{destaque:'#3b82c4',fundo:'#eef4fa',vidro:'#ffffff',cartao:'#ffffff',botao:'#17406b',texto:'#122033',suave:'#4f6076'}],
  ['⟦Rosa⟧',{destaque:'#d0567f',fundo:'#fbeff3',vidro:'#fff8fa',cartao:'#ffffff',botao:'#8c2f50',texto:'#331620',suave:'#7a5461'}],['⟦Menta⟧',{destaque:'#2f9e74',fundo:'#ecf7f1',vidro:'#f9fffc',cartao:'#ffffff',botao:'#1d5c44',texto:'#10281e',suave:'#4b6a5d'}],
  ['⟦Lavanda⟧',{destaque:'#7c5fd0',fundo:'#f3f0fb',vidro:'#fcfaff',cartao:'#ffffff',botao:'#46318c',texto:'#211a38',suave:'#5f5680'}]]};
const VOLTAR='M4 5v5h5M4.500 10a8 8 0 1 1-.5 4',PINCEL='M12 3a9 9 0 1 0 0 18c1.500 0 2-1 1.500-2.200-.6-1.500.3-2.800 2-2.800H18a3 3 0 0 0 3-3.300C20.600 7 16.800 3 12 3zM7.500 11v.01M10.500 7.500v.01M15 7.500v.01';

// ---- contas de cor
const canais=h=>[1,3,5].map(i=>parseInt(h.slice(i,i+2),16)),luz=h=>{const [r,g,b]=canais(h).map(x=>(x/=255)<=.04045?x/12.92:((x+.055)/1.055)**2.4);return .2126*r+.7152*g+.0722*b};
const contraste=(a,b)=>{const [x,y]=[luz(a),luz(b)];return (Math.max(x,y)+.05)/(Math.min(x,y)+.05)},porCima=h=>luz(h)>.3?'#0b0c10':'#ffffff';
const mescla=(a,b,n)=>{const x=canais(a),y=canais(b);return '#'+x.map((c,i)=>Math.round(c*n+y[i]*(1-n)).toString(16).padStart(2,'0')).join('')};
/// Qualquer cor do CSS em #rrggbb.
function emHex(c){const e=emHex.e??=Object.assign(document.createElement('canvas'),{width:1,height:1}).getContext('2d',{willReadFrequently:true});e.fillStyle='#000';e.fillStyle=c;e.fillRect(0,0,1,1);return '#'+[...e.getImageData(0,0,1,1).data].slice(0,3).map(x=>x.toString(16).padStart(2,'0')).join('')}

// ---- das escolhas para o CSS
let prova=null,guardando=0,pilha=[],gesto=null;
const modoAgora=()=>document.documentElement.dataset.modo??'escuro',minhas=(m=modoAgora())=>visual.cores?.[m]??{};
const corDoJogo=()=>cores[v?.id]??'#8ab4ff',valor=k=>minhas()[k]??(k==='destaque'?emHex(corDoJogo()):PADRAO[modoAgora()][k]);
function regras(c,m){const d={...PADRAO[m],...c},l=[],p=(k,x)=>l.push(`--${k}:${x}`),t=(a,n,b='transparent')=>`color-mix(in srgb,${a} ${n}%,${b})`,escuro=m==='escuro';
 if(c.destaque){p('escuro',porCima(c.destaque));if(escuro)p('tinta',`oklch(from ${c.destaque} max(l,.72) c h)`)}
 if(c.fundo){for(const k of ['fundo','mapa','nevoa'])p(k,c.fundo);p('papel',mescla(d.fundo,d.texto,.96));p('atras',t(c.fundo,64))}
 if(c.vidro||c.opacidade!=null){p('s1',t(d.vidro,d.opacidade));p('painel',t(d.vidro,Math.min(100,d.opacidade+10)));p('moldura',t(d.vidro,Math.max(0,d.opacidade-10)))}
 if(c.vidro){p('flut',t(c.vidro,94));p('toque',t(mescla(c.vidro,d.texto,.88),90))}
 if(c.desfoque!=null)p('vidro',`blur(${c.desfoque}px) saturate(1.5)`);
 if(c.cartao){p('peca',c.cartao);p('carta',`linear-gradient(150deg,${c.cartao},${mescla(c.cartao,'#000000',escuro?.45:.9)})`)}
 if(c.botao){p('forte',c.botao);p('sobre',porCima(c.botao))}
 if(c.texto){p('texto',c.texto);p('claro',mescla(d.texto,d.suave,.6));for(const [k,n] of [['s2',7],['s3',13],['veu',8],['trilha',24],['fio',12],['risco',10]])p(k,t(c.texto,n))}
 if(c.suave){p('suave',c.suave);p('apagado',mescla(d.suave,d.fundo,.7));p('borda',mescla(d.suave,d.fundo,.45))}
 return l.join(';')}
/// A arte do alto é sempre escura: no claro, dela só muda o botão.
function aplicaCores(){const e=$('#css-cores')??document.head.appendChild(Object.assign(document.createElement('style'),{id:'css-cores'})),c=visual.cores??{},b=c.claro?.botao,
  h=`html[data-modo=escuro][data-modo],html[data-modo=escuro][data-modo] .palco{${regras(c.escuro??{},'escuro')}}html[data-modo=claro][data-modo]{${regras(c.claro??{},'claro')}}${b?`html[data-modo=claro][data-modo] .palco{--forte:${b};--sobre:${porCima(b)}}`:''}`;
 if(e.textContent!==h)e.textContent=h;pinta();if($('#cores').matches(':popover-open'))mostraCores()}

// ---- mudar, desfazer e guardar
const guardaCores=()=>{clearTimeout(guardando);guardando=setTimeout(()=>{guardando=0;gravaVisual()},250)};
function poeCores(novo,m=modoAgora(),lembra=true){if(lembra){pilha.push([m,minhas(m)]);pilha=pilha.slice(-60)}visual={...visual,cores:{...visual.cores,[m]:novo}};aplicaCores();guardaCores()}
/// Arrastar um controle conta como uma mudança só na hora de desfazer.
function mudaCor(k,x){const n={...minhas()};if(x==null)delete n[k];else n[k]=x;const novo=gesto!==k;gesto=k;poeCores(n,modoAgora(),novo)}
function desfazCor(){const u=pilha.pop();if(!u)return;gesto=null;if(u[0]!==modoAgora())mostraModo(u[0]==='claro');poeCores(u[1],u[0],false)}
/// Mostra o outro modo só enquanto o painel está aberto, sem trocar o modo escolhido.
function mostraModo(claro){prova=claro;gesto=null;usaVisual(visual)}
const iguais=(a,b)=>{const f=o=>JSON.stringify(Object.entries(o).sort());return f(a)===f(b)};

// ---- o painel
const amostra=c=>{const d={...PADRAO[modoAgora()],...c};return `<i aria-hidden="true" style="background:${d.fundo}"><u style="background:${d.cartao}"></u><u style="background:${d.destaque??corDoJogo()}"></u><u style="background:${d.texto}"></u></i>`};
function abreCores(){const d=$('#cores');if(d.matches(':popover-open'))return fechaCores();if($('#visual').matches(':popover-open'))$('#visual').hidePopover();
 if(!d.firstChild)d.innerHTML=`<header><h2>⟦Personalizar cores⟧</h2><button class="x" data-fecha-cores aria-label="⟦Fechar⟧">${ic(X)}</button></header>
 <div class="corpo"><div class="abas" role="group" aria-label="⟦Modo que você está mudando⟧"><button data-cor-modo="escuro">⟦Modo escuro⟧</button><button data-cor-modo="claro">⟦Modo claro⟧</button></div>
 <h3>⟦Paletas⟧</h3><div class="paletas" id="paletas"></div>
 <form id="nova-paleta"><input type="text" maxlength="24" placeholder="⟦Nome da sua paleta⟧" aria-label="⟦Nome da sua paleta⟧" autocomplete="off" spellcheck="false"><button class="bt">⟦Salvar⟧</button></form>
 ${CAMPOS.map(([t,l])=>`<h3>${t}</h3>${l.map(([k,n,s,max,un])=>`<div class="cor" data-campo="${k}"><label for="c-${k}"><b>${n}</b>${s?`<small>${s}</small>`:''}</label><button class="x volta" data-volta="${k}" aria-label="⟦Voltar ${n} ao padrão⟧" title="⟦Voltar ao padrão⟧">${ic(VOLTAR)}</button>${max?`<input type="range" id="c-${k}" min="0" max="${max}" data-un="${un}"><output for="c-${k}"></output>`:`<input type="text" class="hex" maxlength="7" aria-label="⟦Código de ${n}⟧" autocomplete="off" spellcheck="false"><input type="color" id="c-${k}">`}</div>`).join('')}`).join('')}
 <p class="aten" id="leitura" role="status" hidden>${ic(ALERTA)}<span></span><button class="bt" data-arruma-texto>⟦Ajustar textos⟧</button></p>
 <label class="chave"><input type="checkbox" id="cores-jogo">⟦Usar também no overlay do jogo⟧</label></div>
 <footer><button class="bt" data-desfaz-cor>⟦Desfazer⟧</button><button class="bt" data-padrao-cor>⟦Voltar ao padrão⟧</button></footer>`;
 d.showPopover();mostraCores();d.querySelector('[data-cor-modo][aria-selected=true]').focus()}
function fechaCores(){$('#cores').hidePopover();if(prova!=null){prova=null;usaVisual(visual)}gesto=null}
function mostraCores(){const d=$('#cores'),m=modoAgora(),c=minhas(),meus=(visual.paletas??[]).map((p,i)=>[p.nome,p.cores,i,p.modo]).filter(p=>p[3]===m);
 for(const b of d.querySelectorAll('[data-cor-modo]'))b.setAttribute('aria-selected',b.dataset.corModo===m);
 const h=[...PRONTAS[m].map(([n,x],i)=>`<button data-pronta="${i}" aria-pressed="${iguais(x,c)}">${amostra(x)}<span>${n}</span></button>`),...meus.map(([n,x,i])=>`<div><button data-minha="${i}" aria-pressed="${iguais(x,c)}">${amostra(x)}<span>${esc(n)}</span></button><button class="x" data-apaga-paleta="${i}" aria-label="⟦Apagar a paleta ${esc(n)}⟧" title="⟦Apagar⟧">${ic(X)}</button></div>`)].join('');troca($('#paletas'),h);
 for(const e of d.querySelectorAll('.cor')){const k=e.dataset.campo,x=valor(k),[a]=e.querySelectorAll('#c-'+k),t=e.querySelector('.hex'),o=e.querySelector('output');if(a.value!==''+x)a.value=x;if(t&&document.activeElement!==t){t.value=x;t.removeAttribute('aria-invalid')}if(o)o.textContent=x+a.dataset.un;e.querySelector('.volta').style.visibility=k in c?'visible':'hidden'}
 const f=valor('fundo'),vi=mescla(valor('vidro'),f,valor('opacidade')/100),ca=valor('cartao'),ruim=[['⟦fundo⟧',f],['⟦vidro⟧',vi],['⟦cartões⟧',ca]].filter(([,b])=>contraste(valor('texto'),b)<4.5||contraste(valor('suave'),b)<3).map(x=>x[0]);
 $('#leitura').hidden=!ruim.length;$('#leitura span').textContent=ruim.length?`⟦Texto difícil de ler: ${ruim.join(', ').replace(/, ([^,]*)$/,' e $1')}.⟧`:'';$('#cores-jogo').checked=visual.noJogo!==false;
 d.querySelector('[data-desfaz-cor]').disabled=!pilha.length;d.querySelector('[data-padrao-cor]').disabled=!Object.keys(c).length}
{const d=document.querySelector('#cores');
 d.addEventListener('input',e=>{const t=e.target,k=t.closest('.cor')?.dataset.campo;if(!k)return;if(t.type==='range')return mudaCor(k,+t.value);if(t.type==='color')return mudaCor(k,t.value);
  const x=t.value.trim().toLowerCase().replace(/^#?/,'#'),h=/^#[0-9a-f]{3}$/.test(x)?'#'+[...x.slice(1)].map(a=>a+a).join(''):x,bom=/^#[0-9a-f]{6}$/.test(h);if(bom&&x.length===7)mudaCor(k,h);t.toggleAttribute('aria-invalid',!bom)});
 d.addEventListener('change',e=>{const t=e.target,k=t.closest('.cor')?.dataset.campo;if(t.id==='cores-jogo'){visual={...visual,noJogo:t.checked};return guardaCores()}
  if(k&&t.classList.contains('hex')){const x=t.value.trim().toLowerCase().replace(/^#?/,'#');if(/^#[0-9a-f]{3}$/.test(x))mudaCor(k,'#'+[...x.slice(1)].map(a=>a+a).join(''));t.value=valor(k);t.removeAttribute('aria-invalid')}gesto=null});
 d.addEventListener('submit',e=>{e.preventDefault();const t=e.target.querySelector('input'),nome=t.value.trim();if(!nome)return t.focus();const m=modoAgora(),l=(visual.paletas??[]).filter(p=>p.modo!==m||p.nome!==nome);visual={...visual,paletas:[...l,{nome,modo:m,cores:minhas()}].slice(-24)};t.value='';mostraCores();guardaCores()});
 // As teclas daqui não são atalhos do mapa.
 d.addEventListener('keydown',e=>{if(e.key==='Escape'){e.preventDefault();fechaCores();$('#abre-visual').focus()}else if(e.ctrlKey&&e.key.toLowerCase()==='z'&&!e.target.matches('[type=text]')){e.preventDefault();desfazCor()}if(!e.ctrlKey||e.key.toLowerCase()==='z')e.stopPropagation()})}
document.addEventListener('click',e=>{const b=e.target.closest('button');if(!b)return;const d=b.dataset,m=modoAgora();
 if('abreCores' in d)abreCores();else if('fechaCores' in d)fechaCores();else if(d.corModo)mostraModo(d.corModo==='claro');else if(d.volta){gesto=null;mudaCor(d.volta,null);gesto=null}
 else if(d.pronta){gesto=null;poeCores({...PRONTAS[m][d.pronta][1]})}else if(d.minha){gesto=null;poeCores({...visual.paletas[d.minha].cores})}
 else if(d.apagaPaleta){visual={...visual,paletas:visual.paletas.filter((_,i)=>i!==+d.apagaPaleta)};mostraCores();guardaCores()}
 else if('desfazCor' in d)desfazCor();else if('padraoCor' in d){gesto=null;poeCores({})}
 else if('arrumaTexto' in d){gesto=null;const bases=[valor('fundo'),mescla(valor('vidro'),valor('fundo'),valor('opacidade')/100),valor('cartao')],t=['#f3f4f7','#16171b'].sort((a,b)=>Math.min(...bases.map(x=>contraste(b,x)))-Math.min(...bases.map(x=>contraste(a,x))))[0];poeCores({...minhas(),texto:t,suave:mescla(t,valor('fundo'),.78)})}});
