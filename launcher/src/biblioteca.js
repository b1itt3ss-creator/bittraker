// A biblioteca: os jogos com suporte. Cada um é um módulo que se instala e se remove; em cinza, os que não estão aqui.
const LIVROS='M5 4v16M10 4v16M14.500 4.600l4.500 15';
const LIXO='M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5';
/// `apagando`: o jogo que pede confirmação na capa. `livroAberto`: o jogo com os detalhes abertos.
let capasBib={},apagando=null,livroAberto=null;
const mb=b=>b>=1e6?Math.round(b/1048576)+' MB':'⟦menos de 1 MB⟧';
/// Capa que a Steam já baixou; sem ela, a da loja.
const retrato=j=>capasBib[j.id]?.capa??`https://cdn.steamstatic.com/steam/apps/${j.appid}/library_600x900.jpg`;
/// O que está acontecendo com o jogo.
function comoVai(j){const m=app.mundos?.[j.id];return{pondo:j.estado==='instalando',lendo:j.aqui&&m?.estado==='preparando',mapa:j.aqui&&m?.estado==='pronto'?m.mapa:null,rodando:app.rodando?.jogo===j.id&&['abrindo','aberto'].includes(app.rodando.estado)}}
/// Na grade só ficam a capa e o nome; o resto está nos detalhes.
function livro(j){const {pondo,lendo,mapa}=comoVai(j),faz=mapa?.estado==='compilando',livre=capasBib[j.id]?.bytes,nome=esc(j.nome);
 const selo=j.estado==='erro'?'⟦Não deu certo⟧':pondo?(j.aqui?'⟦Atualizando…⟧':'⟦Baixando…⟧'):lendo?'⟦Lendo o jogo…⟧':faz?'⟦Compilando o mapa⟧':!j.aqui?'':j.velho?'⟦Versão nova⟧':'';
 const canto=apagando===j.id?`<div class="certeza" role="alertdialog" aria-labelledby="certeza-t" aria-describedby="certeza-d"><h4 id="certeza-t">⟦Desinstalar ${esc(j.nome)}?⟧</h4><p id="certeza-d">${livre?`⟦Libera ⟧${mb(livre)}. `:''}⟦Sai só o que o Bittraker baixou. O jogo, o save e suas marcações ficam.⟧</p><div class="pes"><button class="bt um" data-apaga-jogo="${j.id}">⟦Desinstalar⟧</button><button class="bt" data-fica>⟦Cancelar⟧</button></div></div>`:j.aqui&&!j.ocupado?`<button class="lixo" data-remove="${j.id}" aria-label="⟦Desinstalar ${esc(j.nome)}⟧" title="⟦Desinstalar⟧">${ic(LIXO)}</button>`:'';
 return `<article class="livro ${j.aqui?'':'fora'}" style="--c:${j.cor}"><div class="quadro"><button class="capa" data-livro="${j.id}" aria-label="${nome}${j.aqui?'':'⟦, não instalado⟧'}" ${apagando===j.id?'inert':''}><img alt="" src="${retrato(j)}">${selo?`<span class="etiqueta">${selo}</span>`:''}${faz?`<span class="fio"><i style="width:${(mapa.foi||0)*100}%"></i></span>`:pondo||lendo?'<span class="anda"><i></i></span>':''}</button>${canto}</div><h3>${nome}</h3></article>`}
/// Os detalhes de um jogo: o que ele traz, quanto ocupa e o botão de baixar ou de abrir.
function fichaDe(j){const {pondo,lendo,mapa,rodando}=comoVai(j);
 const nota=j.estado==='erro'?`<p class="nota ruim" role="alert">${esc(j.texto)}</p>`:pondo?`<p class="nota" role="status">${j.aqui?'⟦Atualizando…⟧':'⟦Baixando…⟧'}</p>`:mapa?.estado==='compilando'?`<p class="nota">⟦Compilando o mapa. É só uma vez.⟧</p>${barraMapa(j.id,mapa)}`:lendo?'<p class="nota" role="status">⟦Lendo o mapa e os itens do jogo. Leva um ou dois minutos.⟧</p>':!j.naSteam?'<p class="nota">⟦O jogo não está instalado na Steam. O mapa e os itens saem dele.⟧</p>':j.velho?`<p class="nota">${rodando?'⟦Há uma versão nova. Ela entra quando você fechar o jogo.⟧':'⟦Há uma versão nova.⟧'}</p>`:'';
 const peso=j.aqui?(capasBib[j.id]?.bytes?'⟦Ocupa ⟧'+mb(capasBib[j.id].bytes):'')+(rodando?'⟦ · aberto agora⟧':''):'⟦Vai ocupar cerca de ⟧'+j.espaco+' MB',trava=j.ocupado?'aria-disabled="true"':'';
 const pes=!j.aqui?`<button class="bt um" data-instalar="${j.id}" ${trava}>${j.estado==='erro'?'⟦Tentar de novo⟧':pondo?'⟦Baixando…⟧':'⟦Baixar⟧'}</button>`:`<button class="bt um" data-abre-jogo="${j.id}">⟦Abrir⟧</button>${j.velho?`<button class="bt" data-instalar="${j.id}" ${trava}>⟦Atualizar⟧</button>`:''}${j.ocupado?'':`<button class="bt" data-remove="${j.id}">⟦Desinstalar⟧</button>`}`;
 return `<article class="ficha ${j.aqui?'':'fora'}" style="--c:${j.cor}"><img class="fundo" alt="" src="${retrato(j)}"><img class="capa" alt="" src="${retrato(j)}"><div><h3>${esc(j.nome)}</h3><p class="num">${[j.versao?`⟦Versão ${esc(j.versao)}⟧`:'',peso].filter(Boolean).join(' · ')}</p><p>${esc(j.resumo)}</p><ul>${j.traz.map(t=>`<li>${ic(VISTO)}${esc(t)}</li>`).join('')}</ul>${nota}${pondo||lendo?'<div class="anda"><i></i></div>':''}${apagando===j.id?`<div class="pergunta" role="alertdialog" aria-labelledby="certeza-t" aria-describedby="certeza-d"><h4 id="certeza-t">⟦Desinstalar ${esc(j.nome)}?⟧</h4><p id="certeza-d">${capasBib[j.id]?.bytes?`⟦Libera ⟧${mb(capasBib[j.id].bytes)}. `:''}⟦Sai só o que o Bittraker baixou. O jogo, o save e suas marcações ficam.⟧</p><div class="pes"><button class="bt um" data-apaga-jogo="${j.id}">⟦Desinstalar⟧</button><button class="bt" data-fica>⟦Cancelar⟧</button></div></div>`:`<div class="pes">${pes}</div>`}</div></article>`}
/// Só mexe na página quando algo mudou. O tamanho em disco é pedido de novo quando um jogo entra, sai ou termina de ler o mapa.
function mostraBiblioteca(){mostraVersao();const d=$('#biblioteca'),l=app.biblioteca??[];if(!d.open){if(app.jogos.length||mostraBiblioteca.ja)return;mostraBiblioteca.ja=true;return abreBiblioteca()}
 const agora=l.map(j=>j.id+j.aqui+app.mundos?.[j.id]?.estado+app.mundos?.[j.id]?.mapa?.estado).join();if(mostraBiblioteca.de!==agora){mostraBiblioteca.de=agora;pede('biblioteca')}
 const j=l.find(j=>j.id===livroAberto),g=$('#livros'),b=$('[data-volta-biblioteca]');if(l.find(x=>x.id===apagando)?.aqui===false)apagando=null;
 // Redesenhar não pode tirar o foco de quem está no teclado.
 const a=document.activeElement,k=g.contains(a)&&Object.entries(a.dataset)[0];
 g.classList.toggle('livros',!j);d.classList.toggle('na-ficha',!!j);b.ariaLabel=b.title=j?'⟦Voltar à biblioteca⟧':'⟦Fechar a biblioteca⟧';troca(g,j?fichaDe(j):[...l].sort((a,b)=>b.aqui-a.aqui).map(livro).join(''));
 if(k&&!a.isConnected){focaBib(k[0],k[1]);if(!g.contains(document.activeElement))g.querySelector('.pes button')?.focus()}}
const focaBib=(k,x)=>[...$('#livros').querySelectorAll('button')].find(b=>b.dataset[k]===x)?.focus();
/// Um passo para trás: a confirmação, os detalhes e, por fim, a biblioteca.
function voltaBiblioteca(){if(apagando){const j=apagando;apagando=null;mostraBiblioteca();focaBib('remove',j)}else if(livroAberto){const j=livroAberto;livroAberto=null;mostraBiblioteca();$('#rola').scrollTop=voltaBiblioteca.em??0;focaBib('livro',j)}else $('#biblioteca').close()}
function capasDaBiblioteca(c){capasBib=c;mostraBiblioteca()}
function abreBiblioteca(){const d=$('#biblioteca');if(d.open)return d.close();for(const x of document.querySelectorAll('dialog[open]'))x.close();for(const x of ['#visual','#cores'])if($(x).matches(':popover-open'))x==='#cores'?fechaCores():$(x).hidePopover();
 if(!$('#livros')){d.innerHTML=`<header><button class="x" data-volta-biblioteca>${ic(VOLTA)}</button><div><h2>⟦Biblioteca⟧</h2><p>⟦Os jogos que o Bittraker acompanha. Baixe só os que você joga.⟧</p></div></header><div id="rola"><div class="livros" id="livros"></div><footer id="sobre"></footer></div>`;d.addEventListener('cancel',e=>{if(e.target===d&&(apagando||livroAberto)){e.preventDefault();voltaBiblioteca()}})}
 apagando=livroAberto=null;mostraBiblioteca.de=null;d.tabIndex=-1;d.showModal();d.focus();mostraBiblioteca()}
/// A versão nova: um botão no alto quando está pronta (ou logo depois de trocar) e o andamento no pé da biblioteca.
let viuNovidade=false;
function mostraVersao(){const a=app.atualiza??{},b=$('#nova'),jogando=['abrindo','aberto'].includes(app.rodando?.estado),pronta=a.estado==='pronta'&&!jogando,feita=a.estado==='feita'&&!viuNovidade;
 b.hidden=!pronta&&!feita;if(!b.hidden){b.textContent=pronta?'⟦Atualizar para ⟧'+a.versao:'⟦Novidades da ⟧'+a.versao;b.title=pronta?'⟦Fecha e abre o Bittraker na versão nova. Suas marcações ficam.⟧':'⟦Abre a página da versão no GitHub⟧'}
 const s=$('#sobre');if(!s)return;const t={procurando:'⟦Procurando versão nova…⟧',baixando:'⟦Baixando a ⟧'+a.versao+'…',pronta:'⟦A ⟧'+a.versao+'⟦ está pronta⟧'+(jogando?'⟦. Feche o jogo para atualizar.⟧':'⟦ e entra na próxima vez que você abrir.⟧'),'em-dia':'⟦Está na última versão.⟧',feita:'⟦Acabou de ser atualizado.⟧',erro:a.texto}[a.estado]??'';
 troca(s,`<span>Bittraker ${esc(app.versao??'')}</span><span role="status">${esc(t)}</span>${pronta?'<button class="bt" data-atualizar>⟦Atualizar agora⟧</button>':['procurando','baixando','pronta'].includes(a.estado)?'':'<button class="bt" data-procurar>⟦Procurar atualização⟧</button>'}`)}
document.addEventListener('click',e=>{const b=e.target.closest('button');if(!b)return;const d=b.dataset;
 if('atualizar' in d||b.id==='nova'&&app.atualiza.estado==='pronta')return pede('atualizar');if('procurar' in d)return pede('procurar');if(b.id==='nova'){viuNovidade=true;b.hidden=true;return pede('abrir',{url:app.repo+'/releases/tag/v'+app.versao})}
 if('biblioteca' in d)abreBiblioteca();else if('voltaBiblioteca' in d)voltaBiblioteca();else if(d.livro){voltaBiblioteca.em=$('#rola').scrollTop;apagando=null;livroAberto=d.livro;mostraBiblioteca();$('#rola').scrollTop=0;$('#livros .pes button')?.focus()}else if(d.abreJogo){$('#biblioteca').close();trocaJogo(d.abreJogo)}
 else if(d.instalar)b.ariaDisabled!=='true'&&pede('instalar',{jogo:d.instalar});else if(d.remove){apagando=d.remove;mostraBiblioteca();$('[data-fica]').focus()}else if('fica' in d)voltaBiblioteca();else if(d.apagaJogo){apagando=null;mostraBiblioteca();livroAberto?$('#livros .pes button')?.focus():focaBib('livro',d.apagaJogo);pede('remover',{jogo:d.apagaJogo})}});

// ---- a ordem dos jogos no alto: arrastar, ou Ctrl e uma seta com o jogo em foco
let arrasto=null;
function ordena(l){app.jogos.sort((a,b)=>l.indexOf(a.id)-l.indexOf(b.id));lateral();pede('ordem',{ordem:l})}
const muda=(de,para)=>{const l=app.jogos.map(j=>j.id);l.splice(para,0,...l.splice(de,1));ordena(l)};
{const barra=document.getElementById('jogos');
 barra.addEventListener('pointerdown',e=>{const b=e.target.closest('.item');if(b&&!arrasto&&!e.button&&e.pointerType!=='touch')arrasto={b,x:e.clientX,agora:e.clientX,dedo:e.pointerId}});
 const segue=()=>{const a=arrasto,passo=a.onde[1]-a.onde[0],dx=Math.max(a.onde[0]-a.onde[a.i],Math.min(a.onde.at(-1)-a.onde[a.i],a.agora-a.x+barra.scrollLeft-a.rolou));a.n=a.i+Math.round(dx/passo);
  a.l.forEach((x,k)=>x.style.translate=(k===a.i?dx:k>a.i&&k<=a.n?-passo:k<a.i&&k>=a.n?passo:0)+'px')},
 // Com jogos fora da vista, segurar perto da ponta corre a barra.
 corre=a=>{if(arrasto!==a||a.solto)return;const r=barra.getBoundingClientRect(),v=a.agora<r.left+40?-8:a.agora>r.right-40?8:0;if(v){barra.scrollLeft+=v;segue()}requestAnimationFrame(()=>corre(a))},
 /// O clique que sobra do arrasto não abre jogo nenhum.
 cala=e=>e.stopImmediatePropagation(),
 solta=vale=>{const a=arrasto;if(!a||a.solto)return;if(!a.l){arrasto=null;setTimeout(lateral);return}
  a.solto=true;addEventListener('click',cala,true);setTimeout(()=>removeEventListener('click',cala,true),60);if(!vale){a.agora=a.x+a.rolou-barra.scrollLeft;segue()}a.b.classList.remove('na-mao');a.b.style.translate=a.onde[a.n]-a.onde[a.i]+'px';
  setTimeout(()=>{arrasto=null;barra.classList.remove('ordenando');a.n===a.i?lateral():muda(a.i,a.n)},quieto()?0:170)};
 addEventListener('pointermove',e=>{const a=arrasto;if(!a||a.solto||e.pointerId!==a.dedo)return;a.agora=e.clientX;
  if(!a.l){if(Math.abs(a.agora-a.x)<6||barra.children.length<2)return;a.l=[...barra.children];a.i=a.l.indexOf(a.b);a.onde=a.l.map(x=>x.offsetLeft);a.rolou=barra.scrollLeft;barra.setPointerCapture(a.dedo);barra.classList.add('ordenando');a.b.classList.add('na-mao');corre(a)}
  segue()});
 addEventListener('pointerup',e=>{const a=arrasto;if(a?.dedo!==e.pointerId)return;if(a.l&&!a.solto){a.agora=e.clientX;segue()}solta(true)});addEventListener('pointercancel',()=>solta(false));
 addEventListener('keydown',e=>{if(e.key==='Escape'&&arrasto?.l){e.stopImmediatePropagation();return solta(false)}
  const b=e.target.closest?.('#jogos .item'),d={ArrowLeft:-1,ArrowRight:1}[e.key];if(!b||!d||!e.ctrlKey||arrasto)return;e.preventDefault();const i=[...barra.children].indexOf(b),n=i+d;if(n<0||n>=app.jogos.length)return;muda(i,n)},true)}
