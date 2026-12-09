"""QA PDF Rust. Solo desarrollo: uv run --with pypdf --with pypdfium2 --with pillow python ..."""
from pathlib import Path
import json
import subprocess
import time
import xml.etree.ElementTree as ET

from pypdf import PdfReader
import pypdfium2 as pdfium

ROOT = Path(__file__).resolve().parents[2]
SII = "http://www.sii.cl/SiiDte"
ET.register_namespace("", SII)
ET.register_namespace("demo", "urn:almacen-local:pruebas")
RUN = ROOT / "native" / "target" / "receipt-qa" / str(time.time_ns())
RUN.mkdir(parents=True)
GENERATOR = ROOT / "native" / "target" / "debug" / "examples" / ("boleta_pdf.exe" if __import__("os").name == "nt" else "boleta_pdf")


def tag(name):
    return f"{{{SII}}}{name}"


def fixture(count, long=False, discounts=False):
    root = ET.parse(ROOT / "native/fixtures/boleta39-prueba.xml").getroot()
    document = root.find(tag("Documento"))
    for item in document.findall(tag("Detalle")):
        document.remove(item)
    total = 0
    for index in range(count):
        item = ET.SubElement(document, tag("Detalle"))
        name = f"Producto de prueba número {index + 1}"
        if long:
            name = "Ñandú & café con piñón, azúcar, limón y presentación familiar especialmente extensa " * 2
        discount = 100 if discounts and index == 0 else 0
        for key, value in [("NroLinDet", index + 1), ("NmbItem", name), ("QtyItem", 1), ("PrcItem", 1300)]:
            ET.SubElement(item, tag(key)).text = str(value)
        if discount:
            ET.SubElement(item, tag("DescuentoMonto")).text = str(discount)
        ET.SubElement(item, tag("MontoItem")).text = str(1300 - discount)
        total += 1300 - discount
    if discounts:
        discount = ET.SubElement(document, tag("DscRcgGlobal"))
        for key, value in [("NroLinDR", 1), ("TpoMov", "D"), ("TpoValor", "$"), ("ValorDR", 200)]:
            ET.SubElement(discount, tag(key)).text = str(value)
        total -= 200
    net = (total * 100 + 59) // 119
    totals = document.find(f"{tag('Encabezado')}/{tag('Totales')}")
    for name, value in [("MntNeto", net), ("IVA", total - net), ("MntTotal", total)]:
        totals.find(tag(name)).text = str(value)
    return root, total


def inspect(path, expected_total, render_all=False):
    reader = PdfReader(path, strict=True)
    texts = []
    heights = []
    for page in reader.pages:
        width = float(page.mediabox.width)
        height = float(page.mediabox.height)
        assert abs(width * 25.4 / 72 - 80) < 0.01
        assert 200 <= height <= 3600
        heights.append(height)

        def position(text, cm, tm, font, size):
            for line in text.splitlines():
                if not line:
                    continue
                x = tm[4]
                y = tm[5]
                assert x >= 9.9, (path, line, x)
                assert x + len(line) * size * 0.6 <= width - 9.9, (path, line)
                assert 0 < y < height, (path, line, y)

        text = page.extract_text(visitor_text=position)
        normalized = " ".join(text.split())
        assert "DOCUMENTO DE PRUEBA SIN VALIDEZ TRIBUTARIA" in normalized
        texts.append(text)
    combined = "\n".join(texts)
    assert f"$ {expected_total:,}".replace(",", ".") in combined
    assert "ESPACIO RESERVADO PDF417" in combined
    assert "NO ES UN TIMBRE TRIBUTARIO" in combined
    document = pdfium.PdfDocument(path)
    indexes = range(len(document)) if render_all else sorted({0, len(document) - 1})
    images = []
    for index in indexes:
        page = document[index]
        scale = 3 if len(document) == 1 else 1.4
        bitmap = page.render(scale=scale)
        image_path = RUN / f"{path.stem}-page-{index + 1}.png"
        bitmap.to_pil().save(image_path)
        images.append(str(image_path))
        bitmap.close()
        page.close()
    document.close()
    return {"pdf": str(path), "pages": len(reader.pages), "height_pt": heights, "images": images}


results = [inspect(ROOT / "output/pdf/boleta-prueba.pdf", 6380)]
for name, count, long, discounts in [("un-producto", 1, False, False), ("tildes-nombres-descuentos", 3, True, True), ("mil-productos", 1000, False, False)]:
    root, total = fixture(count, long, discounts)
    xml_path, pdf_path = RUN / f"{name}.xml", RUN / f"{name}.pdf"
    ET.ElementTree(root).write(xml_path, encoding="utf-8", xml_declaration=True)
    subprocess.run([str(GENERATOR), str(xml_path), str(pdf_path)], check=True, capture_output=True)
    results.append(inspect(pdf_path, total))
    if long:
        text = " ".join(PdfReader(pdf_path).pages[0].extract_text().split())
        assert "Ñandú & café" in text and "piñón" in text

assert results[1]["height_pt"][0] < results[0]["height_pt"][0]
assert results[-1]["pages"] > 1
(RUN / "results.json").write_text(json.dumps(results, ensure_ascii=False, indent=2), encoding="utf-8")
print(json.dumps(results, ensure_ascii=True))
