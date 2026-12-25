"""Rehace THIRD_PARTY_LICENSES.md. Correlo al cambiar dependencias: python instalador/licencias.py"""
import json, re, subprocess
from pathlib import Path

WIN = 'x86_64-pc-windows-msvc'
cargo = lambda *a: subprocess.run(['cargo', *a], capture_output=True, check=True, encoding='utf-8').stdout
usadas = {tuple(l.split()[:2]) for l in cargo('tree', '-e', 'normal', '--target', WIN, '--prefix', 'none').splitlines() if l}
paquetes = [p for p in json.loads(cargo('metadata', '--format-version', '1', '--filter-platform', WIN))['packages']
            if (p['name'], 'v' + p['version']) in usadas and p['source']]
textos, filas, sin = {}, [], []
for p in sorted(paquetes, key=lambda p: (p['name'], p['version'])):
    n = f"{p['name']} {p['version']}"
    filas.append(f"| [{n}]({p['repository'] or 'https://crates.io/crates/' + p['name']}) | {p['license'] or 'ver texto'} |")
    r = Path(p['manifest_path']).parent
    a = [f for f in r.iterdir() if f.is_file() and re.match(r'(?i)licen[sc]e|copying|copyright|notice|unlicense', f.name)]
    a += (r / 'LICENSES').glob('*') if (r / 'LICENSES').is_dir() else []
    if not a: sin.append(f"- {n}: {p['license']}. Autores: {', '.join(re.sub(r' *<.*?>', '', x) for x in p['authors']) or 'ver su repositorio'}")
    for f in a:
        textos.setdefault(f.read_text(encoding='utf-8', errors='replace').replace('\r\n', '\n').strip(), []).append(n)
s = ['# Licencias de terceros', '', 'Barra Shitakoi usa estas librerías de Rust. Cada una conserva su licencia y sus autores.',
     'Slint se usa bajo la *Slint Royalty-free Desktop, Mobile, and Web Applications License 2.0*.', '', '| Librería | Licencia |', '|---|---|', *filas, '', '## Sin archivo de licencia propio', '',
      'Su paquete solo nombra la licencia. El texto estándar de MIT y Apache-2.0 aparece más abajo.', '', *sin, '', '## Textos', '']
for t, n in textos.items():
    s += [f"### {', '.join(dict.fromkeys(n))}", '', '````text', t, '````', '']
Path(__file__).parent.parent.joinpath('THIRD_PARTY_LICENSES.md').write_text('\n'.join(s), encoding='utf-8', newline='\n')
print(len(filas), 'librerías;', len(textos), 'textos;', len(sin), 'sin archivo propio')
