// Grava jogos/<jogo>/jogo.json e en.json a partir da rota escrita em português e inglês, lado a lado. Usado pelo rota.mjs de cada Dark Souls.
// Um passo é [conquista, nome, lugar, como fazer (um texto ou uma lista: o caminho e o que fazer lá), destino no mapa, aviso]; o destino é `f:` marca de fogueira ou chefe, `i:` item ou `g:` categoria.
import fs from 'fs';
/// `nomes`: a conquista de cada passo. `ach` e `id`: como a Steam e o Bittraker chamam a conquista de número n. `todas`: a que sai com as outras.
export function grava(jogo,{fases,nomes,ach,id,todas,dados}){
 const en={},t=p=>{if(p[0]!==p[1])en[p[0]]=p[1];return p[0]};
 const fs1=fases.map(([k,nome,nota,ps])=>({id:k,nome:t(nome),...(nota?{nota:t(nota)}:{}),passos:ps.map(([n,nm,lo,co,al,av])=>({id:id(n),nome:t(nm),da:t(nomes[n].map((x,i)=>(i?'Achievement: ':'Conquista: ')+x)),local:t(lo),como:(Array.isArray(co[0])?co:[co]).map(t),auto:[{ach:ach(n)}],...(al?{alvo:al}:{}),...(av?{aviso:t(av)}:{})}))}));
 const todos=fs1.flatMap(f=>f.passos),quantos=Object.keys(nomes).length;
 if(todos.length!==quantos||new Set(todos.map(p=>p.id)).size!==quantos)throw Error(`faltam passos: ${todos.length} de ${quantos}`);
 const {abrir,...resto}=dados,sai={...resto,abrir:{...abrir,...Object.fromEntries(['nota','dica'].filter(k=>abrir[k]).map(k=>[k,t(abrir[k])]))},fases:fs1,lendarios:[],conquistas:{[todas]:t([`Sai sozinha quando as outras ${quantos} estiverem feitas.`,`Unlocks by itself once the other ${quantos} are done.`])},passoDaConquista:Object.fromEntries(todos.map(p=>[p.auto[0].ach,p.id]))};
 const d=new URL(`../jogos/${jogo}/`,import.meta.url);fs.mkdirSync(d,{recursive:true});for(const [n,v] of [['jogo.json',sai],['en.json',en]])fs.writeFileSync(new URL(n,d),JSON.stringify(v,null,1)+'\n');
}
