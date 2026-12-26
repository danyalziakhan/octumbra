// Draws the Octumbra mark and writes every file made from it. Needs Microsoft Edge.
// Run: node design/icon.mjs
// Eight facets step from full light to full shadow around the umbra.
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { execFileSync } from 'node:child_process'
const root = path.join(import.meta.dirname, '..')
const R = 250, UMBRA = 150, OFF = 50, TWIST = 0.5, INK = '#0e0a1a'
const AXIS = -Math.PI * 3 / 4          // The umbra moves away from the light, toward the lower right.
const LIGHT = AXIS + 0.2               // Turned a little, so no two facets are equally bright.
const RAMP = [[255, 247, 224], [255, 208, 112], [249, 146, 88], [204, 86, 128], [124, 68, 164], [74, 56, 134]]
const at = (r, a, cx = 0, cy = 0) => [+(256 + cx + r * Math.cos(a)).toFixed(1), +(256 + cy + r * Math.sin(a)).toFixed(1)]
const colour = t => {
  const x = t * (RAMP.length - 1), i = Math.min(RAMP.length - 2, Math.floor(x))
  return '#' + RAMP[i].map((v, c) => Math.round(v + (RAMP[i + 1][c] - v) * (x - i)).toString(16).padStart(2, '0')).join('')
}
const cx = -OFF * Math.cos(AXIS), cy = -OFF * Math.sin(AXIS)
const facets = [...Array(8)].map((_, k) => {
  const m = AXIS + k * Math.PI / 4, a = m - Math.PI / 8, b = m + Math.PI / 8
  return { fill: colour((1 - Math.cos(m - LIGHT)) / 2),
    points: [at(R, a), at(R, b), at(UMBRA * .9, b + TWIST, cx, cy), at(UMBRA * .9, a + TWIST, cx, cy)] }
})
const [ux, uy] = at(0, 0, cx, cy)
const d = p => 'M' + p.map(q => q.join(' ')).join('L') + 'Z'
const body = facets.map((f, k) => `<path class="oct-facet" style="--k:${k}" fill="${f.fill}" stroke="${f.fill}" d="${d(f.points)}"/>`).join('')
  + `<circle class="oct-umbra" cx="${ux}" cy="${uy}" r="${UMBRA}" fill="${INK}"/>`
const svg = (attrs = '') => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512"${attrs}>${body}</svg>`
const put = (file, data) => { fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true }); fs.writeFileSync(path.join(root, file), data) }

put('design/octumbra.svg', svg(' role="img" aria-label="Octumbra"') + '\n')
put('launcher/public/brand/octumbra.svg', svg(' role="img" aria-label="Octumbra"') + '\n')
put('launcher/src/brand-mark.ts', `// Written by design/icon.mjs. Do not edit by hand.
export const MARK_FACETS: readonly (readonly [string, string])[] = [
${facets.map(f => `  ['${f.fill}', '${d(f.points)}'],`).join('\n')}
]
export const MARK_UMBRA = { x: ${ux}, y: ${uy}, r: ${UMBRA}, fill: '${INK}' } as const
export const markSvg = (attrs: string): string => \`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" \${attrs}>\`
  + MARK_FACETS.map(([fill, d]) => \`<path fill="\${fill}" stroke="\${fill}" d="\${d}"/>\`).join('')
  + \`<circle cx="\${MARK_UMBRA.x}" cy="\${MARK_UMBRA.y}" r="\${MARK_UMBRA.r}" fill="\${MARK_UMBRA.fill}"/></svg>\`
`)
const f32 = v => v.toFixed(1)
const rgb = h => `Rgb([${[1, 3, 5].map(i => '0x' + h.slice(i, i + 2)).join(', ')}])`
put('crates/larp-overlay/src/mark.rs', `//! The Octumbra mark in a 512 x 512 square. Written by \`design/icon.mjs\`. Do not edit by hand.
use crate::Rgb;

pub const FACETS: [(Rgb, [(f32, f32); 4]); 8] = [
${facets.map(f => `    (${rgb(f.fill)}, [${f.points.map(p => `(${p.map(f32).join(', ')})`).join(', ')}]),`).join('\n')}
];
pub const UMBRA: (Rgb, (f32, f32), f32) = (${rgb(INK)}, (${f32(ux)}, ${f32(uy)}), ${f32(UMBRA)});
`)
const html = path.join(root, 'launcher/index.html')
fs.writeFileSync(html, fs.readFileSync(html, 'utf8').replace(/<svg class="boot-splash-mark"[\s\S]*?<\/svg>/, () =>
  svg().replace('<svg ', '<svg class="boot-splash-mark" width="124" height="124" aria-hidden="true" ')))

// Windows icon: one PNG per size, each drawn at its own size.
const edge = ['C:/Program Files (x86)', 'C:/Program Files'].map(p => p + '/Microsoft/Edge/Application/msedge.exe').find(fs.existsSync)
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'octumbra-icon-'))
const sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256]
// Headless Edge has a minimum window size, so the page draws every size itself and returns the PNGs.
fs.writeFileSync(path.join(tmp, 'p.html'), `<body><script>
const s=${JSON.stringify(svg())};const i=new Image();i.src='data:image/svg+xml;base64,'+btoa(s.replace('<svg ','<svg width="512" height="512" '));
i.decode().then(()=>{document.body.textContent=JSON.stringify(${JSON.stringify(sizes)}.map(n=>{
const c=document.createElement('canvas');c.width=c.height=n;const x=c.getContext('2d');
const big=document.createElement('canvas');let m=n*8;big.width=big.height=m;big.getContext('2d').drawImage(i,0,0,m,m);
let src=big;while(m>n){const h=document.createElement('canvas');h.width=h.height=m/2;const y=h.getContext('2d');y.imageSmoothingQuality='high';y.drawImage(src,0,0,m/2,m/2);src=h;m/=2}
x.drawImage(src,0,0);return c.toDataURL('image/png').split(',')[1]}))})</script>`)
const dom = execFileSync(edge, ['--headless=new', '--disable-gpu', `--user-data-dir=${tmp}/profile`, '--virtual-time-budget=5000', '--dump-dom', 'file:///' + path.join(tmp, 'p.html').replaceAll('\\', '/')], { maxBuffer: 1 << 26 }).toString()
const pngs = JSON.parse(dom.match(/\["[A-Za-z0-9+/=",]+"\]/)[0]).map(b => Buffer.from(b, 'base64'))
const head = Buffer.alloc(6 + 16 * sizes.length); head.writeUInt16LE(1, 2); head.writeUInt16LE(sizes.length, 4)
let offset = head.length
sizes.forEach((n, i) => { const o = 6 + 16 * i
  head[o] = head[o + 1] = n % 256; head.writeUInt16LE(1, o + 4); head.writeUInt16LE(32, o + 6)
  head.writeUInt32LE(pngs[i].length, o + 8); head.writeUInt32LE(offset, o + 12); offset += pngs[i].length })
const ico = Buffer.concat([head, ...pngs])
put('launcher/src-tauri/icons/icon.ico', ico)
put('launcher/src-tauri/icons/icon.png', pngs[sizes.indexOf(256)])
try { fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 }) } catch {}
console.log('icon', ico.length, 'bytes,', sizes.join(' '))
