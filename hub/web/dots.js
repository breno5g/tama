// Made by hub/graticule.mjs from the design system. Change it there.
// Dot-matrix numerals, drawn (not a font), 5x7 per glyph, square dots. The same shapes port to Cairo (GNOME) and
// Canvas (Android). Only numerals and their separators: units and words stay in the text font.
// A classic script (not a module) so the guide pages open straight from disk.
const GLYPHS = {
    '0': ['01110', '10001', '10001', '10001', '10001', '10001', '01110'],
    '1': ['00100', '01100', '00100', '00100', '00100', '00100', '01110'],
    '2': ['01110', '10001', '00001', '00010', '00100', '01000', '11111'],
    '3': ['11111', '00010', '00100', '00010', '00001', '10001', '01110'],
    '4': ['00010', '00110', '01010', '10010', '11111', '00010', '00010'],
    '5': ['11111', '10000', '11110', '00001', '00001', '10001', '01110'],
    '6': ['00110', '01000', '10000', '11110', '10001', '10001', '01110'],
    '7': ['11111', '00001', '00010', '00100', '01000', '01000', '01000'],
    '8': ['01110', '10001', '10001', '01110', '10001', '10001', '01110'],
    '9': ['01110', '10001', '10001', '01111', '00001', '00010', '01100'],
    ':': ['0', '0', '1', '0', '1', '0', '0'],
    '.': ['0', '0', '0', '0', '0', '0', '1'],
    ',': ['0', '0', '0', '0', '0', '1', '1'],
    '%': ['11001', '11010', '00010', '00100', '01000', '01011', '10011'],
    '-': ['000', '000', '000', '111', '000', '000', '000'],
};

/** SVG markup for `text` at `height` px. Below 20 px dots grow and the unlit ones hide, or they fade at bar size. */
export function dotsSvg(text, height, color, unlitColor) {
    const small = height < 20;
    const pitch = height / 7, half = pitch * (small ? 0.47 : 0.41);
    let x = 0, out = '';
    for (const ch of text) {
        const glyph = GLYPHS[ch];
        if (!glyph)
            continue;
        glyph.forEach((row, y) => [...row].forEach((bit, i) => {
            const fill = bit === '1' ? color : small ? null : unlitColor;
            if (fill)
                out += `<rect x="${(x + i * pitch + pitch / 2 - half).toFixed(2)}" y="${(y * pitch + pitch / 2 - half).toFixed(2)}" width="${(2 * half).toFixed(2)}" height="${(2 * half).toFixed(2)}" fill="${fill}"/>`;
        }));
        x += (glyph[0].length + 1) * pitch;
    }
    const width = Math.max(0, x - pitch);
    return `<svg width="${width.toFixed(1)}" height="${height}" viewBox="0 0 ${width.toFixed(2)} ${height}" role="img" aria-label="${text}">${out}</svg>`;
}
