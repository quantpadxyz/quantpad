# quantpad dot-matrix font: 5x7 glyphs on an 8-row grid (row 7 is the descender). 'X' = on.
G = {
'0': ['.XXX.','X...X','X...X','X...X','X...X','X...X','.XXX.'],
'1': ['..X..','.XX..','..X..','..X..','..X..','..X..','.XXX.'],
'2': ['.XXX.','X...X','....X','...X.','..X..','.X...','XXXXX'],
'3': ['XXXXX','...X.','..X..','...X.','....X','X...X','.XXX.'],
'4': ['...X.','..XX.','.X.X.','X..X.','XXXXX','...X.','...X.'],
'5': ['XXXXX','X....','XXXX.','....X','....X','X...X','.XXX.'],
'6': ['..XX.','.X...','X....','XXXX.','X...X','X...X','.XXX.'],
'7': ['XXXXX','....X','...X.','..X..','.X...','.X...','.X...'],
'8': ['.XXX.','X...X','X...X','.XXX.','X...X','X...X','.XXX.'],
'9': ['.XXX.','X...X','X...X','.XXXX','....X','...X.','.XX..'],
'A': ['.XXX.','X...X','X...X','XXXXX','X...X','X...X','X...X'],
'B': ['XXXX.','X...X','X...X','XXXX.','X...X','X...X','XXXX.'],
'C': ['.XXX.','X...X','X....','X....','X....','X...X','.XXX.'],
'D': ['XXX..','X..X.','X...X','X...X','X...X','X..X.','XXX..'],
'E': ['XXXXX','X....','X....','XXXX.','X....','X....','XXXXX'],
'F': ['XXXXX','X....','X....','XXXX.','X....','X....','X....'],
'G': ['.XXX.','X...X','X....','X.XXX','X...X','X...X','.XXXX'],
'H': ['X...X','X...X','X...X','XXXXX','X...X','X...X','X...X'],
'I': ['XXX','.X.','.X.','.X.','.X.','.X.','XXX'],
'J': ['..XXX','...X.','...X.','...X.','...X.','X..X.','.XX..'],
'K': ['X...X','X..X.','X.X..','XX...','X.X..','X..X.','X...X'],
'L': ['X....','X....','X....','X....','X....','X....','XXXXX'],
'M': ['X...X','XX.XX','X.X.X','X.X.X','X...X','X...X','X...X'],
'N': ['X...X','X...X','XX..X','X.X.X','X..XX','X...X','X...X'],
'O': ['.XXX.','X...X','X...X','X...X','X...X','X...X','.XXX.'],
'P': ['XXXX.','X...X','X...X','XXXX.','X....','X....','X....'],
'Q': ['.XXX.','X...X','X...X','X...X','X.X.X','X..X.','.XX.X'],
'R': ['XXXX.','X...X','X...X','XXXX.','X.X..','X..X.','X...X'],
'S': ['.XXXX','X....','X....','.XXX.','....X','....X','XXXX.'],
'T': ['XXXXX','..X..','..X..','..X..','..X..','..X..','..X..'],
'U': ['X...X','X...X','X...X','X...X','X...X','X...X','.XXX.'],
'V': ['X...X','X...X','X...X','X...X','X...X','.X.X.','..X..'],
'W': ['X...X','X...X','X...X','X.X.X','X.X.X','X.X.X','.X.X.'],
'X': ['X...X','X...X','.X.X.','..X..','.X.X.','X...X','X...X'],
'Y': ['X...X','X...X','.X.X.','..X..','..X..','..X..','..X..'],
'Z': ['XXXXX','....X','...X.','..X..','.X...','X....','XXXXX'],
'+': ['.....','..X..','..X..','XXXXX','..X..','..X..','.....'],
'-': ['....','....','....','XXXX','....','....','....'],
',': ['..','..','..','..','..','XX','.X','X.'],
'.': ['..','..','..','..','..','XX','XX'],
'#': ['.X.X.','.X.X.','XXXXX','.X.X.','XXXXX','.X.X.','.X.X.'],
'/': ['....X','...X.','...X.','..X..','.X...','.X...','X....'],
':': ['..','XX','XX','..','XX','XX','..'],
'·': ['..','..','..','XX','..','..','..'],
'$': ['..X..','.XXXX','X.X..','.XXX.','..X.X','XXXX.','..X..'],
'%': ['XX..X','XX.X.','...X.','..X..','.X...','.X.XX','X..XX'],
'?': ['.XXX.','X...X','....X','...X.','..X..','.....','..X..'],
'!': ['X','X','X','X','X','.','X'],
'…': ['.......','.......','.......','.......','.......','.......','X.X.X..'],
' ': ['...','...','...','...','...','...','...'],
}
ROWS = 8
def norm():
    out = {}
    for k, rows in G.items():
        w = len(rows[0])
        assert all(len(r) == w for r in rows), k
        rows = rows + ['.' * w] * (ROWS - len(rows))
        out[k] = rows
    return out
if __name__ == '__main__':
    import json, sys
    f = norm()
    json.dump(f, open('pixfont.json', 'w'), ensure_ascii=False)
    ts = '// quantpad dot-matrix font: 5x7 glyphs on an 8-row grid (row 7 is the descender). Generated from brand/pixfont.py.\n'
    ts += 'export const PIX_ROWS = 8\nexport const PIX: Record<string, string[]> = ' + json.dumps(f, ensure_ascii=False) + '\n'
    ts += '''
/** Cells of `text` in the font: lowercase is drawn as uppercase; one empty column between glyphs. */
export function pixLayout(text: string, accent = ''): { cols: number; cells: { x: number; y: number; acc: boolean }[] } {
  const cells: { x: number; y: number; acc: boolean }[] = []
  let x = 0
  for (const raw of text) {
    const ch = PIX[raw] ? raw : PIX[raw.toUpperCase()] ? raw.toUpperCase() : '?'
    const g = PIX[ch]
    const acc = accent.includes(raw)
    g.forEach((row, y) => [...row].forEach((c, i) => c === 'X' && cells.push({ x: x + i, y, acc })))
    x += g[0].length + 1
  }
  return { cols: Math.max(0, x - 1), cells }
}
'''
    open(sys.argv[1] if len(sys.argv) > 1 else 'pixfont.ts', 'w').write(ts)
    print(len(f), 'glyphs')
