/* Le stanze del salotto: ogni stile letterario ha la sua illustrazione e i suoi colori (vedi css/tema.css). */

import { h, $$ } from "./base.js";

export const ATMOSFERE = {
  gotico: { n: "Gotico", d: "ven", t: "Ombre, luci fioche, tensione e mistero." },
  classico: { n: "Classico", d: "sip", t: "Prosa elegante, ritmo posato, descrizioni ricche." },
  noir: { n: "Noir", d: "cit", t: "Frasi asciutte, dialoghi taglienti, segreti." },
  fantasy_epico: { n: "Fantasy epico", d: "cas", t: "Tono solenne, giuramenti antichi, mondi vasti." },
  intimista: { n: "Intimista", d: "fin", t: "Sguardi, silenzi e sfumature, da vicino." },
  contemporaneo: { n: "Contemporaneo", d: "cit", t: "Italiano di oggi, dialoghi spontanei." },
  erotico: { n: "Erotico", d: "sip", t: "Desiderio e tensione. Quanto mostrare lo decide la modalit\u00e0 esplicita." },
  personalizzato: { n: "Tuo stile", d: "fin", t: "Segue le istruzioni che scrivi tu." }
};
export const atm = k => (ATMOSFERE[k] ? k : "gotico");

let uid = 0;
const R=n=>{const x=Math.sin(n*127.1)*43758.5;return x-Math.floor(x)};
const DIS={
 ven(g){let s='';
  s+=`<circle cx="905" cy="92" r="78" fill="var(--glow)" opacity=".12"/><circle cx="905" cy="92" r="42" fill="var(--glow)" opacity=".92"/><circle cx="890" cy="82" r="8" fill="var(--room)" opacity=".18"/><circle cx="917" cy="103" r="11" fill="var(--room)" opacity=".15"/>`;
  s+=`<g fill="color-mix(in oklab,var(--room) 82%,#fff)" opacity=".55"><path d="M0 330V232h70v-26h54v26h90v-40h60v40h120v-20h80v20h90v-52h30l10-80 10 80h26v52h110v-32h70v32h120v-22h90v22h170v98z"/><path d="M688 232c0-52 24-70 52-78 28 8 52 26 52 78z"/><path d="M737 154v-26h6v26z"/></g>`;
  const P=[[0,150,226],[150,122,180],[272,176,250],[448,110,168],[840,130,200],[970,230,262]];
  P.forEach(([x,w,h],i)=>{const y=336-h;s+=`<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="color-mix(in oklab,var(--deep) ${i%2?86:100}%,var(--room))"/><path d="M${x} ${y}h${w}v7h-${w}z" fill="var(--room)" opacity=".8"/><rect x="${x+w-9}" y="${y}" width="9" height="${h}" fill="#000" opacity=".22"/>`;
   const n=Math.floor((w-14)/32);for(let r=0;r<Math.floor((h-36)/62);r++)for(let c=0;c<n;c++){const X=x+14+c*32,Y=y+30+r*62,l=R(i*31+r*7+c*3)>.52;s+=`<path d="M${X} ${Y+36}V${Y+10}Q${X} ${Y+2} ${X+9} ${Y-8}Q${X+18} ${Y+2} ${X+18} ${Y+10}V${Y+36}z" fill="${l?'var(--glow)':'#000'}" opacity="${l?.92:.3}"/>`+(l?`<path d="M${X+9} ${Y-6}v42M${X} ${Y+14}h18" stroke="var(--deep)" stroke-width="1.6"/>`:'');}
   s+=`<path d="M${x+w/2-13} 336v-30q0-15 13-19 13 4 13 19v30z" fill="#000" opacity=".45"/>`});
  s+=`<path d="M558 336q0-104 141-104t141 104h-34q0-68-107-68t-107 68z" fill="color-mix(in oklab,var(--deep) 60%,var(--room))"/><path d="M552 262q147-62 294 0v-9q-147-64-294 0z" fill="var(--room)"/>`;
  s+=`<rect y="334" width="1200" height="90" fill="url(#${g})"/>`;
  for(let i=0;i<34;i++){const x=R(i)*1200,y=344+R(i+50)*70;s+=`<rect x="${x}" y="${y}" width="${24+R(i+9)*60}" height="2.4" rx="1" fill="var(--glow)" opacity="${.12+R(i+3)*.4}"/>`}
  s+=`<g transform="translate(660 336)"><path d="M-104 12q20 26 106 26t112-34q4-12 10-20-22 30-120 30t-108-2z" fill="#071317"/><path d="M38 14v-46" stroke="#071317" stroke-width="7"/><circle cx="38" cy="-40" r="8" fill="#071317"/><path d="M30-33h16l5 34h-26z" fill="#071317"/><path d="M46-20 88 40" stroke="#071317" stroke-width="3"/><circle cx="-76" cy="4" r="5" fill="var(--glow)"/><circle cx="-76" cy="4" r="15" fill="var(--glow)" opacity=".22"/></g>`;
  s+='<g stroke="#fff" stroke-width="1.1" opacity=".2">';for(let i=0;i<80;i++){const x=R(i+200)*1240,y=R(i+300)*400;s+=`<path d="M${x} ${y}l-8 25"/>`}return s+'</g>'},
 cit(g){let s=`<circle cx="860" cy="196" r="112" fill="var(--glow)" opacity=".9"/><circle cx="860" cy="196" r="170" fill="var(--glow)" opacity=".1"/><g fill="color-mix(in oklab,var(--room) 74%,#fff)" opacity=".5">`;
  for(let i=0;i<16;i++){const h=90+R(i+4)*150;s+=`<rect x="${i*78}" y="${390-h}" width="66" height="${h}"/>`}s+='</g>';
  for(let i=0;i<11;i++){const w=84+R(i)*36,x=i*112-8,h=130+R(i+20)*150,y=392-h;if(i==6||i==7)continue;s+=`<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="var(--deep)"/>`;if(R(i+8)>.5)s+=`<path d="M${x+w/2} ${y}v-34" stroke="var(--deep)" stroke-width="4"/>`;for(let a=0;a<Math.floor(h/28);a++)for(let b=0;b<4;b++)if(R(i*9+a*5+b)>.6)s+=`<rect x="${x+13+b*17}" y="${y+13+a*27}" width="9" height="14" fill="var(--glow)" opacity=".8"/>`}
  s+=`<rect y="388" width="1200" height="40" fill="var(--deep)"/><path d="M590 176 486 392h226z" fill="var(--glow)" opacity=".17"/><path d="M584 392V174q0-20 22-20" fill="none" stroke="#0a0b0d" stroke-width="7"/><path d="M588 152h30l6 14h-42z" fill="#0a0b0d"/><g fill="#0a0b0d"><path d="M638 392l5-66q-6-32 17-36 23 4 17 36l6 66h-17l-6-40-6 40z"/><circle cx="660" cy="280" r="11"/><path d="M641 276q19-9 38 0l-7-3-3-15h-18l-3 15z"/></g>`;return s},
 cas(){let s=`<circle cx="300" cy="104" r="56" fill="var(--glow)" opacity=".92"/><circle cx="300" cy="104" r="104" fill="var(--glow)" opacity=".1"/>`;for(let i=0;i<44;i++)s+=`<circle cx="${R(i)*1200}" cy="${R(i+70)*190}" r="${1+R(i+5)*1.5}" fill="#fff" opacity=".75"/>`;
  s+=`<path d="M0 330 150 190l80 70 130-140 150 170 90-70 150 120 160-170 130 130 160-110v230H0z" fill="color-mix(in oklab,var(--room) 70%,#fff)" opacity=".6"/><path d="M360 120l-46 50 26-6 14 18 20-22 24 10zM910 170l-34 37 22-5 14 14 18-16 16 4z" fill="#fff" opacity=".75"/><path d="M0 360 190 270l170 80 190-90 170 90 210-120 270 120v80H0z" fill="color-mix(in oklab,var(--deep) 55%,var(--room))"/>`;
  s+=`<g fill="var(--deep)"><path d="M720 372V232h34v-20h18v20h22v-86h46v86h30v-44h38v44h26v140z"/><path d="M786 148l31-70 31 70zM860 190l29-54 29 54zM714 234l23-44 23 44z"/><path d="M816 80V52h22l-8 7 8 7h-22z" fill="var(--acc)"/></g><g fill="var(--glow)"><path d="M810 196v-20q7-13 14 0v20zM882 230v-16q7-11 14 0v16zM731 262v-14q6-10 12 0v14zM770 290v-16q7-11 14 0v16z"/></g><path d="M0 424v-46q300-44 620-14t580-10v70z" fill="color-mix(in oklab,var(--deep) 80%,#000)"/>`;return s},
 fin(){let s=`<rect width="1200" height="430" fill="var(--room)"/><path d="M0 0h1200v24H0z" fill="var(--deep)" opacity=".5"/><rect x="420" y="46" width="340" height="270" fill="var(--deep)"/><rect x="434" y="60" width="312" height="242" fill="color-mix(in oklab,var(--deep) 60%,#8fb4d8)"/><circle cx="672" cy="112" r="24" fill="var(--glow)" opacity=".9"/><path d="M434 302v-52q60-34 110-8t90-14 112 16v58z" fill="var(--deep)"/><path d="M590 60v242M434 176h312" stroke="var(--deep)" stroke-width="11"/><g fill="color-mix(in oklab,var(--room) 62%,#fff)"><path d="M404 34h104q8 170-74 292h-46q22-140 16-292z"/><path d="M776 34H672q-8 170 74 292h46q-22-140-16-292z"/></g><path d="M430 34q6 150-26 292M470 34q2 150-48 292M750 34q-6 150 26 292M710 34q-2 150 48 292" stroke="var(--room)" stroke-width="5" fill="none" opacity=".7"/><rect x="380" y="24" width="420" height="13" rx="6" fill="var(--deep)"/>`;
  s+=`<rect y="352" width="1200" height="80" fill="var(--deep)"/><circle cx="910" cy="196" r="150" fill="var(--glow)" opacity=".16"/><path d="M872 212l20-58h42l20 58z" fill="var(--glow)"/><path d="M913 212v96" stroke="var(--deep)" stroke-width="7"/><path d="M820 308h190v11H820zM836 319h10v40h-10zM984 319h10v40h-10z" fill="color-mix(in oklab,var(--deep) 80%,#000)"/><path d="M846 298h48v10h-48zM850 289h42v9h-42z" fill="var(--acc)"/><path d="M190 360v-92q0-52 58-52t58 52v30h22v62z" fill="var(--acc)"/><path d="M174 296q0-18 18-18t18 18v40h96v-40q0-18 18-18t18 18v72H174z" fill="color-mix(in oklab,var(--acc) 72%,#000)"/>`;return s},
 sip(){let s=`<rect width="1200" height="430" fill="var(--deep)"/><path d="M600-60 330 420h540z" fill="var(--glow)" opacity=".2"/><ellipse cx="600" cy="386" rx="262" ry="28" fill="var(--glow)" opacity=".5"/>`;
  s+=`<g fill="color-mix(in oklab,var(--deep) 78%,#000)"><path d="M536 384v-96q0-60 58-60t58 60v96h-12v-22h-92v22z"/><path d="M518 312q0-16 15-16t15 16v32h92v-32q0-16 15-16t15 16v50H518z"/><path d="M706 384v-120h5v120zM690 384h37v6h-37z"/><path d="M688 264l11-32h20l11 32z" fill="var(--glow)"/></g>`;
  for(const d of[0,1]){s+=`<g transform="${d?'translate(1200 0) scale(-1 1)':''}">`;for(let i=0;i<9;i++){const x=i*42;s+=`<path d="M${x} 0h44q${-6-i*2} 220 ${-i*7} 430h-46q${i*4}-210 2-430z" fill="color-mix(in oklab,var(--acc) ${i%2?64:84}%,${i%2?'#000':'var(--room)'})"/>`}s+='</g>'}
  for(let i=0;i<10;i++)s+=`<path d="M${i*120} 0h120v30q-60 58-120 0z" fill="color-mix(in oklab,var(--acc) ${i%2?74:88}%,#000)"/><path d="M${i*120} 28q60 58 120 0v7q-60 60-120 0z" fill="var(--glow)" opacity=".75"/>`;return s}
};

function scena(k) {
  const p = ATMOSFERE[atm(k)], g = "g" + (++uid), f = "h" + uid;
  return `<svg viewBox="0 0 1200 420" preserveAspectRatio="xMidYMax slice" aria-hidden="true"><defs><linearGradient id="${f}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="var(--deep)"/><stop offset="1" stop-color="color-mix(in oklab,var(--room) 82%,#fff)"/></linearGradient><linearGradient id="${g}" x1="0" y1="0" x2="0" y2="1"><stop stop-color="var(--room)"/><stop offset="1" stop-color="var(--deep)"/></linearGradient></defs><rect width="1200" height="430" fill="url(#${f})"/>${DIS[p.d](g)}</svg>`;
}
const CAPELLI = [
  '<path d="M12 21q-2-13 8-13t8 13q3 3-1 7l-2-11q-6 0-9-3-3 4-2 13-4-2-2-6z"/><circle cx="20" cy="7.5" r="3.6"/>',
  '<path d="M13 17q-1-9 7-9t7 9l-2-4q-5 1-9-1z"/>',
  '<path d="M11 31q-1-23 9-23t9 23l-4-2q1-9 0-13-6 0-9-3-2 5-1 16z"/>',
  '<path d="M13 16q0-9 8-8 6 0 6 8l-3-4h-8zM15 23q5 9 10 0l-1 6q-4 3-8 0z"/>'
];
function cammeo(colore, seme) {
  let n = 0;
  for (const c of String(seme)) n = (n * 31 + c.charCodeAt(0)) >>> 0;
  const k = /^#[0-9a-f]{6}$/i.test(colore) ? colore : "#a39a8c";
  return `<svg viewBox="0 0 40 40" aria-hidden="true"><circle cx="20" cy="20" r="20" fill="${k}"/><clipPath id="k${++uid}"><circle cx="20" cy="20" r="20"/></clipPath><g clip-path="url(#k${uid})"><path d="M5 42q0-13 15-13t15 13z" fill="#1f1b22"/><path d="M17 24h6v8q-3 3-6 0z" fill="#e9cdb8"/><ellipse cx="20" cy="19" rx="6" ry="7.6" fill="#f3dccb"/><g fill="#2b2029">${CAPELLI[n % 4]}</g></g></svg>`;
}

/* Le figure si disegnano una volta sola: la pagina porta solo un segnaposto data-f. */
export const fondale = (k, classe = "") => h`<span class="fondale ${classe}" data-f="s|${atm(k)}"></span>`;
export const ritratto = p => h`<span class="cam" data-f="c|${(p && (p.avatar_accent || p.colore)) || ""}|${(p && (p.id || p.name)) || ""}"></span>`;
export function riempi(dove) {
  for (const n of $$("[data-f]", dove)) {
    if (n.fatto === n.dataset.f) continue;
    n.fatto = n.dataset.f;
    const [t, a, b] = n.fatto.split("|");
    if (a === undefined) continue;
    n.innerHTML = t === "s" ? scena(a) : cammeo(a, b);
  }
}
