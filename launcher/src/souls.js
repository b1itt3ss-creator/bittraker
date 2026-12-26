// Os Dark Souls no mapa e na lista de itens: o que muda em relação ao perfil padrão de mundo.js.
// Os jogos não têm mapa. O extrator desenha cada área a partir das fases, um desenho inteiro por andar.
// `mais` é o que muda de um para outro.
const FOGUEIRA=['fogueira','⟦Fogueiras⟧','⟦Fogueira⟧',0,'M12 3c1 3 4 4.500 4 8a4 4 0 0 1-8 0c0-1.500.700-2.500 1.500-3.500.500 1 1 1.500 1.500 1.500C11 7 11 5 12 3zM5 20l14-4M5 16l14 4'];
const souls=mais=>({peso:[[30,1],[95,2],[190,3],[310,4]],noMapa:true,inteiro:true,andarPadrao:0,viagem:'fogueira',nomeViagem:'⟦Fogueira⟧',faltaViagem:'⟦ainda não acesa⟧',papel:'#0b0c11',itensDe:1,CAM:[],LOCAIS:{},
 /// Pontos do desenho por metro.
 get escala(){return 1/(mundos[v?.id]?.W?.camadas[0]?.passo??.25)},
 TXT:{pego:'⟦Já pego⟧',outro:'⟦Falta aqui, mas você já tem outro⟧',ja:'⟦Já pego neste personagem⟧',sem:'⟦Os arquivos do jogo não ligam este item a um lugar.⟧',total:'⟦nesta área⟧'},
 GRUPOS:[
  ['⟦Viagem⟧','#e8c35a',[FOGUEIRA]],
  ['⟦Equipamento⟧','#8fc7ff',[['arma','⟦Armas⟧'],['escudo','⟦Escudos⟧'],['catalisador','⟦Cajados, talismãs e sinos⟧'],['armadura','⟦Armaduras⟧'],['anel','⟦Anéis⟧'],['municao','⟦Munição⟧','',1]]],
  ['⟦Magias⟧','#c79bff',[['feitico','⟦Feitiços⟧'],['piromancia','⟦Piromancias⟧'],['milagre','⟦Milagres⟧'],['tomo','⟦Tomos e pergaminhos⟧']]],
  ['⟦Melhorias⟧','#f0ead8',[['estus','⟦Fragmentos de Estus⟧'],['osso','⟦Fragmentos de osso⟧'],['titanita','⟦Titanita⟧'],['joia','⟦Joias de infusão⟧'],['carvao','⟦Hulhas⟧']]],
  ['⟦Chaves e pactos⟧','#f2a65a',[['chave','⟦Itens-chave⟧'],['cinza','⟦Cinzas para a loja⟧'],['pacto','⟦Itens de pacto⟧']]],
  ['⟦Consumo⟧','#a9aebb',[['brasa','⟦Braseiros⟧'],['alma','⟦Almas⟧','',1],['consumivel','⟦Consumíveis⟧','',1]]]],
 COMO:{bau:()=>'⟦Dentro de um baú⟧',inimigo:()=>'⟦Cai do inimigo que fica aqui⟧',chao:()=>'⟦No chão ou num corpo⟧'},SOBRE:{},
 adapta(M){const W=M.W;this.CAM=W.camadas.map((c,i)=>[''+i,c.n,[0,0,Math.ceil(c.w/256)-1,Math.ceil(c.h/256)-1]]);
  Object.values(W.itens).sort((a,b)=>a.n.localeCompare(b.n,'⟦pt-BR⟧',{numeric:true})).forEach((i,k)=>i.o=k);for(const k in W.itens){W.itens[k].ids=[k];W.itens[k].s=0}
  for(const m of W.marcas){m.l=W.camadas[m.p[2]].n;m.r='';if(!m.i){m.d=m.t;m.t=m.g[0];if(this.PESSOAS?.includes(m.t)){m.quem=m.f[0];m.f=[]}continue}
   m.t='item';m.como=['chao','bau','inimigo'][m.b??0];m.g=[...new Set(m.i.map(i=>W.itens[i[0]].g))];m.d=this.ciclo(W,m);m.nota=(m.q?`⟦, perto da fogueira⟧ ${m.q}`:'')+(m.d&&'. '+m.d)}},
 /// Em que andar cai uma posição do desenho: o chão mais perto, com a altura pesando o dobro.
 andarDe(c,x,y,alt){const d=c.chao;if(!d)return 0;const X=x*c.passo/d.l,Y=y*c.passo/d.l;let r=0,m=1e9;for(let i=0;i<d.v.length;i+=3){const a=Math.hypot(d.v[i]%d.w+.5-X,Math.floor(d.v[i]/d.w)+.5-Y)*d.l+Math.abs(d.v[i+2]-alt)*2;if(a<m){m=a;r=d.v[i+1]}}return r},
 /// Do mapa e da posição que o jogo usa (leste, altura, norte) para o desenho.
 onde(M,m,p){const k=`m${m[0]}_${String(m[1]).padStart(2,'0')}`,c=M.W.camadas.findIndex(c=>c.id===k);if(c<0)return null;const C=M.W.camadas[c],x=(p[0]-C.x)/C.passo,y=(-p[2]-C.z)/C.passo;return{x,y,c,alt:p[1],andar:this.andarDe(C,x,y,p[1])}},
 /// Entrega ao overlay o lugar de cada passo e os pontos de cada categoria, em metros do mundo.
 passos(M){if(v?.id!==M.id||!M.W)return;const W=M.W,passos={},marcas={},mundo=m=>{const c=W.camadas[m.p[2]];return [+(c.x+m.p[0]*c.passo).toFixed(1),+(c.z+m.p[1]*c.passo).toFixed(1),m.p[3]]};
  for(const p of passosTodos()){if(p.feito||p.perdido)continue;const m=marcaDe(p);if(m)passos[p.id]={c:m.p[2],p:mundo(m),n:[m.l,m.t==='fogueira'?m.n:m.q].filter(Boolean).join(', '),a:m.p[4]}}
  const {n,L,grupos,cats}=paraJogo();
  for(const m of W.marcas){if(!m.p||!existe(M,m))continue;(marcas[m.p[2]]??=[]).push([...mundo(m),m.g.map(g=>n.get(g)).filter(g=>g!==undefined),feita(M,m)?1:0,m.n??W.itens[m.i?.[0][0]]?.n??'',[m.d,textoPonto(m,feita(M,m)),m.i?.length>1||m.i?.[0][1]>1?m.i.map(i=>W.itens[i[0]].n+(i[1]>1?` ×${i[1]}`:'')).join(', '):''].filter(Boolean).join('\n'),m.p[4]])}
  const cem=x=>+(x*100).toFixed(1),andares=W.camadas.map((_,c)=>[...new Set(W.marcas.filter(m=>m.p?.[2]===c).map(m=>m.p[4]))].sort((a,b)=>a-b));
  const j={passos,cats,grupos,linhas:L,marcas,camadas:W.camadas.map((c,k)=>({n:c.n,x:cem(c.x),z:cem(c.z),w:c.w,h:c.h,passo:cem(c.passo),andares:(andares[k].length?andares[k]:[0]).map(a=>[a,0]),junto:false,mapa:+c.id.slice(1,3)*256+ +c.id.slice(4)})),vias:[],
   rotulos:this.rotulos(M).map(([n,x,y,c])=>[n,...mundo({p:[x,y,c]}).slice(0,2),c])},s=JSON.stringify(j);if(s!==M.passosJa){M.passosJa=s;pede('passos',{jogo:M.id,dados:j})}},
 /// Os anéis reforçados do jogo base estão no chão, mas só aparecem nos ciclos seguintes. Os das expansões aparecem desde o primeiro.
 ciclo(W,m){const n=m.i.map(i=>i[0][0]==='r'&&/\+(\d)$/.exec(W.itens[i[0]].n)?.[1]).find(Boolean);return !n||n==='3'&&W.camadas[m.p[2]].id>='m45'?'':n==='1'?'⟦Só aparece a partir do NG+.⟧':n==='2'?'⟦Só aparece a partir do NG++.⟧':'⟦Só aparece em ciclos de NG+ mais adiante.⟧'},
 /// Com o mapa afastado, o nome das fogueiras diz que parte da área é aquela.
 rotulos:M=>M.W.marcas.filter(m=>m.t==='fogueira').map(m=>[m.n,m.p[0],m.p[1],m.p[2],1]),
 /// Destino de um passo: `f:` a marca de uma fogueira, `i:` um item, `g:` uma categoria. Item e categoria levam ao primeiro que falta.
 alvo(M,p){const t=p.alvo[0],k=p.alvo.slice(2),l=M.W.marcas.filter(m=>t==='f'?(m.quem??m.f[0])===+k:t==='i'?m.i?.some(i=>i[0]===k):m.i&&m.g.includes(k));return l.find(m=>!feita(M,m))??l[0]??null},
 /// De que fogueira sair para chegar a um passo: a mais perto na mesma área, com a altura pesando o triplo.
 saida(M,m){if(m.t==='fogueira')return null;const k=1/this.escala,r=M.gracas.filter(g=>g.p[2]===m.p[2]).map(g=>[g,(m.p[0]-g.p[0])*k,(m.p[1]-g.p[1])*k,m.p[3]-g.p[3]]).sort((a,b)=>Math.hypot(a[1],a[2],a[3]*3)-Math.hypot(b[1],b[2],b[3]*3))[0];if(!r)return null;
  const [g,x,y,alt]=r,d=Math.hypot(x,y),lado=['⟦leste⟧','⟦sudeste⟧','⟦sul⟧','⟦sudoeste⟧','⟦oeste⟧','⟦noroeste⟧','⟦norte⟧','⟦nordeste⟧'][(Math.round(Math.atan2(y,x)/Math.PI*4)+8)%8];
  return{g,t:[d<4?'':`${mil(Math.round(d))} m, ${lado}`,Math.abs(alt)<5?'':`${Math.abs(Math.round(alt))} m ${alt>0?'⟦acima⟧':'⟦abaixo⟧'}`].filter(Boolean).join(', ')}},
 ...mais});
PERFIS.darksouls3=souls();
/// Do save do II ainda não saem os chefes: esses se marcam à mão.
const COM_CHEFE={ciclo:()=>'',SOBRE:{chefe:(m,f)=>f?'⟦Vencido.⟧':''}},CHEFE=['chefe','⟦Chefes⟧','⟦Chefe⟧',0,'M5 10a7 7 0 0 1 14 0v4l-2 2v4H7v-4l-2-2zM9 11v2M15 11v2M12 16v4'];
PERFIS.darksouls2=souls({...COM_CHEFE,peso:[[25,.5],[65,.5],[130,1],[210,2]],itensDe:2,GRUPOS:[
  ['⟦Viagem⟧','#e8c35a',[FOGUEIRA]],
  ['⟦Combate⟧','#ff7d5c',[CHEFE]],
  ['⟦Equipamento⟧','#8fc7ff',[['arma','⟦Armas⟧'],['escudo','⟦Escudos⟧'],['catalisador','⟦Cajados, talismãs e sinos⟧'],['armadura','⟦Armaduras⟧'],['anel','⟦Anéis⟧'],['municao','⟦Munição⟧','',1]]],
  ['⟦Magias⟧','#c79bff',[['feitico','⟦Feitiços⟧'],['milagre','⟦Milagres⟧'],['piromancia','⟦Piromancias⟧'],['sortilegio','⟦Sortilégios⟧']]],
  ['⟦Melhorias⟧','#f0ead8',[['estus','⟦Fragmentos de Estus⟧'],['osso','⟦Poeira de ossos⟧'],['titanita','⟦Titanita⟧'],['pedra','⟦Pedras de infusão⟧']]],
  ['⟦Chaves e pactos⟧','#f2a65a',[['chave','⟦Itens-chave⟧'],['abre','⟦Pedras de Pharros e ramos⟧'],['pacto','⟦Itens de pacto⟧'],['gesto','⟦Gestos⟧']]],
  ['⟦Consumo⟧','#a9aebb',[['efigie','⟦Efígies Humanas⟧'],['alma','⟦Almas⟧','',1],['consumivel','⟦Consumíveis⟧','',1]]]]});
const GENTE='M12 4a4 4 0 1 0 0 8 4 4 0 0 0 0-8zM4 21a8 8 0 0 1 16 0';
PERFIS.darksouls1=souls({...COM_CHEFE,peso:[[20,.5],[55,.5],[110,1],[180,2]],itensDe:3,PESSOAS:['loja','pessoa','lider'],GRUPOS:[
  ['⟦Viagem⟧','#e8c35a',[FOGUEIRA]],
  ['⟦Combate⟧','#ff7d5c',[CHEFE]],
  ['⟦Pessoas⟧','#7fd6a2',[['loja','⟦Lojas, ferreiros e mestres⟧','⟦Loja⟧',0,'M5 8h14l-1 13H6zM9 8V6a3 3 0 0 1 6 0v2'],['lider','⟦Líderes de pacto⟧','⟦Líder de pacto⟧',0,'M12 3l2.500 6H21l-5 4 2 7-6-4-6 4 2-7-5-4h6.500z'],['pessoa','⟦Personagens⟧','⟦Personagem⟧',0,GENTE]]],
  ['⟦Equipamento⟧','#8fc7ff',[['arma','⟦Armas⟧'],['escudo','⟦Escudos⟧'],['catalisador','⟦Catalisadores e talismãs⟧'],['armadura','⟦Armaduras⟧'],['anel','⟦Anéis⟧'],['municao','⟦Munição⟧','',1]]],
  ['⟦Magias⟧','#c79bff',[['feitico','⟦Feitiços⟧'],['piromancia','⟦Piromancias⟧'],['milagre','⟦Milagres⟧']]],
  ['⟦Melhorias⟧','#f0ead8',[['braseiro','⟦Braseiros de ferreiro⟧'],['titanita','⟦Titanita⟧'],['guardia','⟦Almas de Guardiã do Fogo⟧']]],
  ['⟦Chaves e pactos⟧','#f2a65a',[['chave','⟦Itens-chave⟧'],['pacto','⟦Itens de pacto⟧']]],
  ['⟦Consumo⟧','#a9aebb',[['humanidade','⟦Humanidade⟧'],['alma','⟦Almas⟧','',1],['consumivel','⟦Consumíveis⟧','',1]]]]});
