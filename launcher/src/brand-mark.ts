// Written by design/icon.mjs. Do not edit by hand.
export const MARK_FACETS: readonly (readonly [string, string])[] = [
  ['#fff5da', 'M25 160.3L160.3 25L305.8 157.1L206.7 186.2Z'],
  ['#ffe7b1', 'M160.3 25L351.7 25L396.5 206.7L305.8 157.1Z'],
  ['#f99258', 'M351.7 25L487 160.3L425.6 305.8L396.5 206.7Z'],
  ['#8546a0', 'M487 160.3L487 351.7L376 396.5L425.6 305.8Z'],
  ['#4c3987', 'M487 351.7L351.7 487L276.9 425.6L376 396.5Z'],
  ['#5f3d92', 'M351.7 487L160.3 487L186.2 376L276.9 425.6Z'],
  ['#cc5680', 'M160.3 487L25 351.7L157.1 276.9L186.2 376Z'],
  ['#fec96d', 'M25 351.7L25 160.3L206.7 186.2L157.1 276.9Z'],
]
export const MARK_UMBRA = { x: 291.4, y: 291.4, r: 150, fill: '#0e0a1a' } as const
export const markSvg = (attrs: string): string => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 512" ${attrs}>`
  + MARK_FACETS.map(([fill, d]) => `<path fill="${fill}" stroke="${fill}" d="${d}"/>`).join('')
  + `<circle cx="${MARK_UMBRA.x}" cy="${MARK_UMBRA.y}" r="${MARK_UMBRA.r}" fill="${MARK_UMBRA.fill}"/></svg>`
