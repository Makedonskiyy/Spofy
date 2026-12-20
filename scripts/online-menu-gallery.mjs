// Run the ignored export_online_menu test first. Output is a standalone local file.
import { readFileSync, writeFileSync } from 'node:fs';
const path = name => new URL('../dist/'+name, import.meta.url);
const labels = [
  'Играть', 'Сессии', 'Игроки', 'Режимы', 'Настройки сессии', 'Интерфейс и чат', 'Сеть',
  'Ввод кода', 'Пароль', 'Прокрутка списка', 'Подтверждение', 'Ультраширокий экран', 'Интерфейс в 4K',
  'English · 32:9', '简体中文', 'Deutsch', 'Français', 'Português', 'Türkçe', 'Italiano', 'Español', '繁體中文',
  'Карточка игрока', 'Блокировка игрока', 'Xbox', 'PlayStation', 'Изменение значения', 'Наведение на вкладку',
  'PlayStation · подтверждение', 'Xbox · ввод кода', 'Длинные имена'
];
const frames = labels.map((label, i) => {
  const name = 'online-menu/' + String(i).padStart(2, '0') + '.png';
  return [label, 'data:image/png;base64,' + readFileSync(path(name), 'base64')];
});
const html = `<!doctype html><html lang="ru"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Menyoo Online · Меню</title>
<style>
*{box-sizing:border-box}body{margin:0;background:#0d0e10;color:white;font:16px 'Segoe UI',sans-serif}
nav{display:flex;align-items:center;gap:12px;padding:12px 2vw;border-bottom:1px solid #303236;flex-wrap:wrap}
b{margin-right:auto}b span{color:#48aeff}button,a,select{font:inherit;cursor:pointer;background:#202227;color:inherit;padding:8px 12px;border:1px solid #34383e;border-radius:8px;text-decoration:none}
button:hover,a:hover{color:#48aeff}small{color:#abb1bb}img{display:block;width:100%;height:calc(100dvh - 68px);object-fit:contain;cursor:zoom-in}
body.zoom img{width:auto;height:auto;max-width:none;cursor:zoom-out}body.zoom nav{position:sticky;top:0;left:0;background:#111214}
@media(max-width:850px){nav{gap:7px}b{width:100%}button,a,select{font-size:13px;padding:8px}img{height:auto}}
</style>
<nav><b>Menyoo <span>Online</span></b><small id="count"></small>
<button id="prev" aria-label="Назад">←</button><select id="menu" aria-label="Кадр"></select><button id="next" aria-label="Вперёд">→</button><a id="save">PNG ↓</a></nav>
<img id="screen" alt="Меню">
<script>
const frames=${JSON.stringify(frames)};
const el=id=>document.getElementById(id);
let n=0;
frames.forEach(([text],i)=>el('menu').add(new Option(text,i)));
function set(k){
 n=(k+frames.length)%frames.length;
 const [label,url]=frames[n];
 el('menu').value=String(n);
 el('screen').src=el('save').href=url;
 el('screen').alt=label;
 el('save').download='Menyoo-'+(n+1)+'.png';
 el('count').textContent=(n+1)+' / '+frames.length;
}
el('menu').onchange=e=>set(Number(e.target.value));
el('next').onclick=()=>set(n+1);el('prev').onclick=()=>set(n-1);
document.onkeydown=e=>{
 if(e.target.tagName==='SELECT')return;
 if(e.key==='ArrowRight')set(n+1);
 if(e.key==='ArrowLeft')set(n-1);
};
el('screen').onclick=()=>{document.body.classList.toggle('zoom');window.scrollTo(0,0)};
set(0);
</script></html>`;
writeFileSync(path('Menyoo-Online-Menu.html'),html);
