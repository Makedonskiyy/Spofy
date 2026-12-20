// First run cargo test -p spofy-trainer --lib export_online_gallery -- --ignored --test-threads=1
// Then run node scripts/online-hud-gallery.mjs from the repository root.
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const path = name => fileURLToPath(new URL('../' + name, import.meta.url));
const template = readFileSync(path('scripts/online-hud.html'), 'utf8');
const frames = Array.from({ length: 20 }, (_, i) => {
    const file = path('target/online-hud/' + String(i).padStart(2, '0') + '.png');
    return 'data:image/png;base64,' + readFileSync(file, 'base64');
});
const html = template
    .replace('__FONT__', readFileSync(path('assets/fonts/Inter-Medium.otf'), 'base64'))
    .replace('__FRAMES__', JSON.stringify(frames))
    .replace('</html>', () => '<!--\n' + readFileSync(path('assets/fonts/Inter-OFL.txt'), 'utf8') + '\n-->\n</html>');
mkdirSync(path('dist/'), { recursive: true });
const out = path('dist/Spofy-Online-HUD.html');
writeFileSync(out, html);
console.log(out);
