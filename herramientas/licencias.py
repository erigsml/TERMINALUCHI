"""Junta las licencias de todo lo que va dentro del programa.

Uso: python herramientas/licencias.py x86_64-pc-windows-msvc LICENCIAS-DE-TERCEROS.txt
"""
import json
import re
import subprocess
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parent.parent
ES_LICENCIA = re.compile(r"(licen[sc]e|copying|copyright|notice|unlicense)", re.I)


def dependencias(destino):
    """Solo lo que termina en el ejecutable: ni pruebas ni herramientas de compilación."""
    orden = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", destino]
    datos = json.loads(subprocess.run(orden, cwd=RAIZ, check=True, capture_output=True).stdout)
    nodos = {n["id"]: n for n in datos["resolve"]["nodes"]}
    raiz = datos["resolve"]["root"]
    vistos, faltan = set(), [raiz]
    while faltan:
        actual = faltan.pop()
        if actual in vistos:
            continue
        vistos.add(actual)
        faltan += [d["pkg"] for d in nodos[actual]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    paquetes = [p for p in datos["packages"] if p["id"] in vistos and p["id"] != raiz]
    return sorted(paquetes, key=lambda p: (p["name"], p["version"]))


def leer(ruta):
    texto = ruta.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
    if not texto:
        sys.exit(f"La licencia {ruta} está vacía")
    return texto


def textos(paquete):
    carpeta = Path(paquete["manifest_path"]).parent
    return [leer(f) for f in sorted(carpeta.iterdir()) if f.is_file() and ES_LICENCIA.match(f.name)]


def main(destino, salida):
    paquetes = dependencias(destino)
    propios = {p["id"]: textos(p) for p in paquetes}
    # Alguna biblioteca no trae el texto: sirve el de otra con la misma licencia.
    por_tipo = {p["license"]: propios[p["id"]] for p in paquetes if propios[p["id"]]}
    usan = {}
    for p in paquetes:
        suyos = propios[p["id"]] or por_tipo.get(p["license"])
        if not suyos:
            sys.exit(f"Falta el texto de la licencia de {p['name']} ({p['license']})")
        for t in suyos:
            usan.setdefault(t, []).append(f"{p['name']} {p['version']}")

    partes = ["Terminaluchi incluye el trabajo de estos proyectos. Gracias a todos.\n"]
    for p in paquetes:
        autores = ", ".join(a.split(" <")[0] for a in p["authors"])
        partes.append(f"- {p['name']} {p['version']} · {p['license']} · {p['repository'] or ''}" + (f" · {autores}" if autores else ""))
    partes.append("- Noto Color Emoji · OFL-1.1 · https://github.com/googlefonts/noto-emoji")
    partes.append("- Biblioteca estándar de Rust · MIT OR Apache-2.0 · https://github.com/rust-lang/rust")
    partes.append("- Iconos de marcas de Simple Icons · CC0-1.0 · https://simpleicons.org")
    usan[leer(RAIZ / "assets/NotoColorEmoji-LICENSE.txt")] = ["Noto Color Emoji"]
    for texto, quienes in usan.items():
        partes.append(f"\n{'=' * 80}\n{', '.join(quienes)}\n{'=' * 80}\n\n{texto}")
    Path(salida).write_text("\n".join(partes) + "\n", encoding="utf-8", newline="\n")
    print(f"{salida}: {len(paquetes)} bibliotecas, {len(usan)} textos")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    main(sys.argv[1], sys.argv[2])
