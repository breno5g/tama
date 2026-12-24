// Made by hub/graticule.mjs from the design system. Change it there.
// The state symbol (picked 2026-12-10): a 16 px 3 × 3 gauge of square dots. Lit dots count the steps walked; ended
// draws a diagonal. Each app maps its own states to `lit` and `kind`; this file only draws.
// A classic script (not a module) so the guide pages open straight from disk.

/** SVG for `lit` steps of 9 (null: ended), coloured by `kind` (pending, running, you, failed, done, ended). */
export function stateSymbolSvg(lit, kind, label) {
    let out = '';
    for (let i = 0; i < 9; i++) {
        const on = lit === null ? i % 4 === 0 : i < lit;
        out += `<rect x="${(i % 3) * 6}" y="${Math.floor(i / 3) * 6}" width="4" height="4" ${on ? 'fill="currentColor"' : 'class="off"'}/>`;
    }
    return `<svg class="sym ${kind}" viewBox="0 0 16 16" role="img" aria-label="${label}">${out}</svg>`;
}
