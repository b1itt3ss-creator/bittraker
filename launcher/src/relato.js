// Reportar um problema: a pessoa escreve, vê o que vai junto e o GitHub abre com o relato pronto. Nada é enviado por aqui.
const BANDEIRA='M5 21V4M5 4.500c5-3 9 3 14 0v9.500c-5 3-9-3-14 0';
const TIPOS=[['guia','⟦Passo ou guia errado⟧'],['mapa','⟦Ponto errado no mapa⟧'],['jogo','⟦Overlay no jogo⟧'],['app','⟦O programa⟧'],['ideia','⟦Ideia⟧'],['outro','⟦Outro⟧']];
const relato={tipo:'guia',assunto:'',texto:'',de:null};
/// O que a pessoa estava vendo: um passo, item ou conquista (chave de `acha`), ou um ponto do mapa.
function sobreRelato(){const d=relato.de;if(d?.ponto)return `⟦Ponto⟧: ${d.ponto}`;const o=d?.k?acha(d.k):null;if(!o)return '';return `${{p:'⟦Passo⟧',i:'⟦Item⟧',c:'⟦Conquista⟧'}[d.k[0]]}: ${o.nome??o.pt}${d.k[0]==='p'?` (${o.id})`:''}`}
/// Só o que ajuda a achar o defeito. Nome do personagem, conta e save ficam de fora.
const juntoRelato=()=>[`Bittraker ${app.versao}`,v&&`${v.jogo} ${app.biblioteca?.find(j=>j.id===v.id)?.versao??''}`.trim(),sobreRelato(),v&&!relato.de?`⟦Próximo passo⟧: ${proximo()?.nome??'⟦nenhum⟧'}`:'',`⟦Idioma⟧: ⟦pt-BR⟧`,v&&app.sem?.[v.id]?.length?`⟦Desligado no jogo⟧: ${app.sem[v.id].join(', ')}`:''].filter(Boolean);
const tituloRelato=()=>{const t=relato.texto.trim().split('\n')[0],s=relato.de?sobreRelato().replace(/^[^:]+: /,''):'';return `[${v?.jogo??'Bittraker'}] ${relato.tipo==='outro'?relato.assunto.trim()+': ':''}${s?s+': ':''}${t.length>70?t.slice(0,69)+'…':t}`};
const corpoRelato=()=>`**${TIPOS.find(t=>t[0]===relato.tipo)[1]}${relato.tipo==='outro'?': '+relato.assunto.trim():''}**\n\n${relato.texto.trim()}\n\n---\n${juntoRelato().map(l=>'- '+l).join('\n')}`;
function abreRelato(de){const d=$('#relato');for(const x of document.querySelectorAll('dialog[open]'))x.close();if($('#visual').matches(':popover-open'))$('#visual').hidePopover();
 relato.de=de??null;if(de)relato.tipo=de.ponto?'mapa':'guia';
 d.innerHTML=`<header><h2>⟦Reportar um problema⟧</h2><button class="x" data-fecha-relato aria-label="⟦Fechar⟧">${ic(X)}</button></header><div class="tipos" role="group" aria-label="⟦Tipo⟧">${TIPOS.map(([k,t])=>`<button data-tipo="${k}" aria-pressed="${k===relato.tipo}">${t}</button>`).join('')}</div>
 <div class="assunto" ${relato.tipo==='outro'?'':'hidden'}><label for="relato-assunto">⟦Qual é o assunto?⟧</label><input id="relato-assunto" type="text" maxlength="60" autocomplete="off" value="${esc(relato.assunto)}"></div>
 <label for="relato-texto">⟦O que aconteceu, e o que você esperava?⟧</label><textarea id="relato-texto" rows="6" maxlength="3000">${esc(relato.texto)}</textarea>
 <div class="junto"><b>⟦Vai junto⟧</b><ul>${juntoRelato().map(l=>`<li>${esc(l)}</li>`).join('')}</ul></div>
 <div class="pe"><button class="bt forte" data-envia-relato>⟦Abrir no GitHub⟧</button><button class="bt" data-copia-relato>⟦Copiar o texto⟧</button></div><p id="relato-diz" role="status">⟦O relato é público e só é enviado quando você confirmar lá, com uma conta do GitHub.⟧</p>`;
 d.showModal();$('#relato-texto').focus()}
const dizRelato=t=>{$('#relato-diz').textContent=t};
async function copiaRelato(t){try{await navigator.clipboard.writeText(t)}catch{const a=document.createElement('textarea');a.value=t;$('#relato').append(a);a.select();document.execCommand('copy');a.remove()}}
async function enviaRelato(so){if(relato.tipo==='outro'&&!relato.assunto.trim()){dizRelato('⟦Escreva o assunto primeiro.⟧');return $('#relato-assunto').focus()}if(!relato.texto.trim()){dizRelato('⟦Escreva o que aconteceu primeiro.⟧');return $('#relato-texto').focus()}
 if(so){await copiaRelato(tituloRelato()+'\n\n'+corpoRelato());return dizRelato('⟦Copiado.⟧')}
 const base=app.repo+'/issues/new?title='+encodeURIComponent(tituloRelato())+'&body=';let url=base+encodeURIComponent(corpoRelato());
 // O Windows corta endereços muito longos: aí o texto vai pela área de transferência.
 if(url.length>2000){await copiaRelato(corpoRelato());url=base+encodeURIComponent('⟦Cole aqui o texto (Ctrl+V).⟧');dizRelato('⟦O texto é longo, então foi copiado. Cole na página que abriu.⟧')}else dizRelato('⟦Abri o GitHub no navegador. Confira e envie por lá.⟧');
 pede('abrir',{url})}
document.addEventListener('input',e=>{if(e.target.id==='relato-texto')relato.texto=e.target.value;else if(e.target.id==='relato-assunto')relato.assunto=e.target.value});
document.addEventListener('click',e=>{if(e.target.id==='relato')return e.target.close();const b=e.target.closest('button');if(!b)return;const d=b.dataset;
 if('relata' in d||d.relataPonto)abreRelato(d.relata?{k:d.relata}:d.relataPonto?{ponto:d.relataPonto}:null);
 else if('fechaRelato' in d)$('#relato').close();else if('enviaRelato' in d)enviaRelato();else if('copiaRelato' in d)enviaRelato(1);
 else if(d.tipo){relato.tipo=d.tipo;for(const x of b.parentNode.children)x.setAttribute('aria-pressed',x===b);const o=d.tipo==='outro';$('#relato .assunto').hidden=!o;$(o?'#relato-assunto':'#relato-texto').focus()}});
document.addEventListener('keydown',e=>{if(e.ctrlKey&&e.key.toLowerCase()==='r'){e.preventDefault();$('#relato').open?$('#relato').close():abreRelato()}});
